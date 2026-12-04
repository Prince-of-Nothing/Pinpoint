//! Live updates for the native client (ADR 0030).
//!
//! One background task per channel keeps a server-sent event stream open. Each signal
//! means the data behind it changed, so the app fetches it again. While a stream is
//! down, the app falls back to its timed refresh. Every (re)connect starts with a full
//! refresh, because signals sent while the client was disconnected are not replayed.

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;

use crate::backend::DynBackend;

/// Longest a reconnect waits after a failed attempt.
const MAX_BACKOFF: Duration = Duration::from_secs(30);
/// First reconnect wait; doubles up to [`MAX_BACKOFF`].
const MIN_BACKOFF: Duration = Duration::from_secs(1);
/// How often an idle follower checks whether it should connect (signed in and online).
const IDLE_CHECK: Duration = Duration::from_secs(5);
/// A line longer than this is not a signal; the decoder drops it instead of growing without bound.
const MAX_LINE_BYTES: usize = 64 * 1024;

/// One area the native client follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// The inbox, open thread and read state.
    Messages,
    /// Friends' locations, shares, friend requests and SOS alerts.
    Locations,
}

impl Channel {
    /// The endpoint that streams this channel.
    pub fn path(self) -> &'static str {
        match self {
            Self::Messages => "/api/v1/messages/stream",
            Self::Locations => "/api/v1/locations/stream",
        }
    }

    /// The event name the server sends for this channel.
    pub fn event_name(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Locations => "locations",
        }
    }
}

/// What a stream tells the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The channel's data changed: fetch it again.
    Changed,
    /// Signals may have been missed: fetch everything.
    Resync,
}

/// Whether each channel's stream is open, so the timed refresh knows what it may skip.
#[derive(Debug, Default)]
pub struct LiveStatus {
    messages: AtomicBool,
    locations: AtomicBool,
    /// Counts the message refreshes done for signals, so the messages screen can reload an
    /// open thread exactly once per change.
    message_refreshes: AtomicU64,
}

impl LiveStatus {
    fn flag(&self, channel: Channel) -> &AtomicBool {
        match channel {
            Channel::Messages => &self.messages,
            Channel::Locations => &self.locations,
        }
    }

    pub fn is_connected(&self, channel: Channel) -> bool {
        self.flag(channel).load(Ordering::Relaxed)
    }

    fn set(&self, channel: Channel, connected: bool) {
        self.flag(channel).store(connected, Ordering::Relaxed);
    }

    /// The number of message refreshes so far.
    pub fn message_refreshes(&self) -> u64 {
        self.message_refreshes.load(Ordering::Relaxed)
    }

    pub(crate) fn bump_messages(&self) {
        self.message_refreshes.fetch_add(1, Ordering::Relaxed);
    }
}

/// A complete server-sent event: its name and its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    pub name: String,
    pub data: String,
}

/// Reads a `text/event-stream` body. Feed it bytes as they arrive; it returns each event
/// once its blank terminating line has come in. Comment lines (the server's keep-alive)
/// are read and dropped.
#[derive(Debug, Default)]
pub struct SseDecoder {
    pending: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
}

impl SseDecoder {
    /// Consume `bytes` and return the events they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        self.pending.extend_from_slice(bytes);
        let mut events = Vec::new();
        while let Some(end) = self.pending.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line[..line.len() - 1]).into_owned();
            let text = text.strip_suffix('\r').unwrap_or(&text).to_string();
            self.line(&text, &mut events);
        }
        if self.pending.len() > MAX_LINE_BYTES {
            self.pending.clear();
        }
        events
    }

    fn line(&mut self, line: &str, events: &mut Vec<SseEvent>) {
        if line.is_empty() {
            // A blank line ends the event. Without data there is nothing to dispatch.
            let name = self.event.take();
            if !self.data.is_empty() {
                events.push(SseEvent {
                    name: name.unwrap_or_else(|| "message".to_string()),
                    data: std::mem::take(&mut self.data).join("\n"),
                });
            }
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
    }
}

/// The signal an event means for `channel`, if it means one.
fn signal_for(channel: Channel, event: &SseEvent) -> Option<Signal> {
    if event.name == channel.event_name() {
        Some(Signal::Changed)
    } else if event.name == "resync" {
        Some(Signal::Resync)
    } else {
        None
    }
}

/// Keep `channel` open until `stop` is set.
///
/// `active` says whether live updates are wanted right now (signed in and online). Each
/// signal, and the catch-up after every connect, is passed to `on_signal`, which fetches
/// the data again. `status` records whether the stream is open.
pub async fn follow<F, Fut>(
    backend: DynBackend,
    channel: Channel,
    status: Arc<LiveStatus>,
    stop: Arc<AtomicBool>,
    active: impl Fn() -> bool,
    mut on_signal: F,
) where
    F: FnMut(Signal) -> Fut,
    Fut: Future<Output = ()>,
{
    let mut backoff = MIN_BACKOFF;
    while !stop.load(Ordering::Relaxed) {
        if !active() {
            status.set(channel, false);
            tokio::time::sleep(IDLE_CHECK).await;
            continue;
        }
        match backend.open_event_stream(channel.path()).await {
            Ok(response) => {
                status.set(channel, true);
                backoff = MIN_BACKOFF;
                // Anything sent while the stream was down is gone: catch up first.
                on_signal(Signal::Resync).await;
                let mut decoder = SseDecoder::default();
                let mut body = response.bytes_stream();
                while let Some(chunk) = body.next().await {
                    let Ok(chunk) = chunk else { break };
                    for event in decoder.push(&chunk) {
                        if let Some(signal) = signal_for(channel, &event) {
                            on_signal(signal).await;
                        }
                    }
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                }
                status.set(channel, false);
            }
            Err(_) => status.set(channel, false),
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
    status.set(channel, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(name: &str, data: &str) -> SseEvent {
        SseEvent {
            name: name.to_string(),
            data: data.to_string(),
        }
    }

    #[test]
    fn a_named_event_is_dispatched_when_its_blank_line_arrives() {
        let mut decoder = SseDecoder::default();
        assert!(decoder.push(b"event: messages\ndata: changed\n").is_empty());
        assert_eq!(decoder.push(b"\n"), vec![event("messages", "changed")]);
    }

    #[test]
    fn an_event_split_across_chunks_is_joined() {
        let mut decoder = SseDecoder::default();
        assert!(decoder.push(b"event: loc").is_empty());
        assert!(decoder.push(b"ations\nda").is_empty());
        assert_eq!(
            decoder.push(b"ta: changed\n\n"),
            vec![event("locations", "changed")]
        );
    }

    #[test]
    fn keep_alive_comments_produce_nothing() {
        let mut decoder = SseDecoder::default();
        assert!(decoder.push(b": keep-alive\n\n: keep-alive\n\n").is_empty());
    }

    #[test]
    fn crlf_line_endings_are_read_the_same_way() {
        let mut decoder = SseDecoder::default();
        assert_eq!(
            decoder.push(b"event: resync\r\ndata: missed\r\n\r\n"),
            vec![event("resync", "missed")]
        );
    }

    #[test]
    fn an_event_without_a_name_is_a_message_and_one_without_data_is_dropped() {
        let mut decoder = SseDecoder::default();
        assert_eq!(
            decoder.push(b"data: hello\n\n"),
            vec![event("message", "hello")]
        );
        assert!(decoder.push(b"event: messages\n\n").is_empty());
        // The name of the dropped event must not carry over to the next one.
        assert_eq!(
            decoder.push(b"data: next\n\n"),
            vec![event("message", "next")]
        );
    }

    #[test]
    fn multi_line_data_is_joined_with_newlines() {
        let mut decoder = SseDecoder::default();
        assert_eq!(
            decoder.push(b"data: one\ndata: two\n\n"),
            vec![event("message", "one\ntwo")]
        );
    }

    #[test]
    fn an_oversized_line_is_discarded_not_buffered() {
        let mut decoder = SseDecoder::default();
        let junk = vec![b'x'; MAX_LINE_BYTES + 1];
        assert!(decoder.push(&junk).is_empty());
        assert!(decoder.pending.is_empty());
    }

    #[test]
    fn each_channel_listens_to_its_own_event_and_to_resync() {
        let messages = event("messages", "changed");
        let locations = event("locations", "changed");
        let resync = event("resync", "missed");
        assert_eq!(
            signal_for(Channel::Messages, &messages),
            Some(Signal::Changed)
        );
        assert_eq!(signal_for(Channel::Messages, &locations), None);
        assert_eq!(
            signal_for(Channel::Locations, &locations),
            Some(Signal::Changed)
        );
        assert_eq!(
            signal_for(Channel::Locations, &resync),
            Some(Signal::Resync)
        );
    }

    #[test]
    fn status_is_kept_per_channel() {
        let status = LiveStatus::default();
        status.set(Channel::Messages, true);
        assert!(status.is_connected(Channel::Messages));
        assert!(!status.is_connected(Channel::Locations));
    }
}
