//! Security event log: failed sign-ins, lockouts, second-factor and recovery failures,
//! and denied or rate-limited requests.
//!
//! Every event is one `warn` line on the `pinpoint::security` target, with the signal,
//! the account id when one is known, and the route. Client addresses and e-mail
//! addresses are never written to the log.
//!
//! Spike alert: when one signal fires [`SPIKE_THRESHOLD`] times within [`SPIKE_WINDOW`],
//! one `error` line with `alert = true` is written for that window. Each replica counts
//! its own events, so the alert is an early warning per process, not a fleet-wide count.
//! Point the log pipeline's alert rule at `alert = true`.

use std::collections::HashMap;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// What happened. The names are part of the log format; keep them stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Signal {
    /// A sign-in was refused for a wrong password or an unknown account.
    SignInFailed,
    /// A sign-in was refused because the account is locked.
    AccountLocked,
    /// An authenticator code was wrong, or was refused by the code limit.
    MfaFailed,
    /// A password change was refused for a wrong current password.
    PasswordChangeFailed,
    /// An e-mail change was confirmed with a wrong code.
    EmailCodeFailed,
    /// An anonymous account's recovery code was refused.
    RecoveryFailed,
    /// An OAuth callback failed its state check or the provider refused it.
    OAuthRejected,
    /// A cookie-authenticated write was refused for a missing or wrong CSRF token.
    CsrfRejected,
    /// A request was refused with 403 (wrong role, not a friend, not the owner, and so on).
    Denied,
    /// A request was refused with 429.
    RateLimited,
}

impl Signal {
    /// Stable name used as the `signal` field.
    pub fn name(self) -> &'static str {
        match self {
            Signal::SignInFailed => "sign_in_failed",
            Signal::AccountLocked => "account_locked",
            Signal::MfaFailed => "mfa_failed",
            Signal::PasswordChangeFailed => "password_change_failed",
            Signal::EmailCodeFailed => "email_code_failed",
            Signal::RecoveryFailed => "recovery_failed",
            Signal::OAuthRejected => "oauth_rejected",
            Signal::CsrfRejected => "csrf_rejected",
            Signal::Denied => "denied",
            Signal::RateLimited => "rate_limited",
        }
    }
}

/// Events of one signal within [`SPIKE_WINDOW`] that count as a spike.
pub const SPIKE_THRESHOLD: usize = 30;
/// The window a spike is counted in. One alert is raised per window at most.
pub const SPIKE_WINDOW: Duration = Duration::from_secs(60);

/// The last [`SPIKE_THRESHOLD`] event times of one signal, and when it last alerted.
#[derive(Default)]
struct Recent {
    times: VecDeque<Instant>,
    alerted_at: Option<Instant>,
}

fn recent() -> &'static Mutex<HashMap<Signal, Recent>> {
    static RECENT: OnceLock<Mutex<HashMap<Signal, Recent>>> = OnceLock::new();
    RECENT.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Count one event at `now`. Returns the threshold when this event starts a spike alert.
///
/// The deque never holds more than [`SPIKE_THRESHOLD`] times, so memory stays bounded
/// however hard a client pushes. A spike is exactly the case where the threshold-th most
/// recent event is still inside the window.
fn note(signal: Signal, now: Instant) -> Option<usize> {
    let mut map = recent().lock().unwrap_or_else(PoisonError::into_inner);
    note_in(&mut map, signal, now)
}

fn note_in(map: &mut HashMap<Signal, Recent>, signal: Signal, now: Instant) -> Option<usize> {
    let entry = map.entry(signal).or_default();
    if entry.times.len() == SPIKE_THRESHOLD {
        entry.times.pop_front();
    }
    entry.times.push_back(now);
    if entry.times.len() < SPIKE_THRESHOLD {
        return None;
    }
    let oldest = *entry.times.front()?;
    if now.duration_since(oldest) >= SPIKE_WINDOW {
        return None;
    }
    let quiet = entry
        .alerted_at
        .is_none_or(|at| now.duration_since(at) >= SPIKE_WINDOW);
    if !quiet {
        return None;
    }
    entry.alerted_at = Some(now);
    Some(SPIKE_THRESHOLD)
}

/// Record one security event. `actor` is the account id when the request is tied to one.
pub fn record(signal: Signal, actor: Option<i64>, route: &str) {
    tracing::warn!(
        target: "pinpoint::security",
        signal = signal.name(),
        actor = ?actor,
        route,
        "security event"
    );
    if let Some(count) = note(signal, Instant::now()) {
        tracing::error!(
            target: "pinpoint::security",
            alert = true,
            signal = signal.name(),
            count,
            window_secs = SPIKE_WINDOW.as_secs(),
            "security event spike"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed `count` events for `signal` into `map`, `gap` apart, starting at `start`.
    fn feed(
        map: &mut HashMap<Signal, Recent>,
        signal: Signal,
        start: Instant,
        count: usize,
        gap: Duration,
    ) -> Vec<Option<usize>> {
        (0..count)
            .map(|i| note_in(map, signal, start + gap * i as u32))
            .collect()
    }

    #[test]
    fn a_spike_alerts_once_when_the_threshold_falls_inside_the_window() {
        let mut map = HashMap::new();
        let start = Instant::now();
        let results = feed(
            &mut map,
            Signal::Denied,
            start,
            SPIKE_THRESHOLD + 5,
            Duration::from_millis(10),
        );
        let alerts: Vec<_> = results
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_some())
            .collect();
        assert_eq!(alerts.len(), 1, "one alert per window: {alerts:?}");
        assert_eq!(
            alerts[0].0,
            SPIKE_THRESHOLD - 1,
            "the threshold-th event alerts"
        );
        assert_eq!(*alerts[0].1, Some(SPIKE_THRESHOLD));
    }

    #[test]
    fn events_spread_beyond_the_window_never_alert() {
        // One event every 61 seconds: no 60-second window holds the threshold.
        let mut map = HashMap::new();
        let start = Instant::now();
        let results = feed(
            &mut map,
            Signal::RateLimited,
            start,
            SPIKE_THRESHOLD * 2,
            Duration::from_secs(61),
        );
        assert!(results.iter().all(Option::is_none), "{results:?}");
    }

    #[test]
    fn a_new_window_can_alert_again() {
        let mut map = HashMap::new();
        let start = Instant::now();
        let first = feed(
            &mut map,
            Signal::OAuthRejected,
            start,
            SPIKE_THRESHOLD,
            Duration::from_millis(1),
        );
        assert!(first.last().unwrap().is_some());
        // Quiet for longer than a window, then another burst.
        let later = start + SPIKE_WINDOW * 3;
        let second = feed(
            &mut map,
            Signal::OAuthRejected,
            later,
            SPIKE_THRESHOLD,
            Duration::from_millis(1),
        );
        assert!(second.last().unwrap().is_some());
    }

    #[test]
    fn signal_names_are_stable() {
        assert_eq!(Signal::SignInFailed.name(), "sign_in_failed");
        assert_eq!(Signal::AccountLocked.name(), "account_locked");
        assert_eq!(Signal::Denied.name(), "denied");
        assert_eq!(Signal::RateLimited.name(), "rate_limited");
    }
}
