//! Live updates over server-sent events (ADR 0030).
//!
//! A client keeps one `text/event-stream` open per area instead of asking again
//! every few seconds. The stream carries only a signal: `event: messages` or
//! `event: locations` means "something you can see in that area changed, fetch it
//! again". The payload never says what changed or who changed it, so every access
//! rule stays in the GET handlers the client calls next.
//!
//! Signals come from two places:
//! * the handler that made the change, straight away, when it runs in this process;
//! * [`changed_streams`], which compares the store before and after each refresh
//!   from Postgres. That covers changes made by other replicas and other services,
//!   and it runs on the same five-second tick that keeps replicas in step.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::extract::{Extension, State};
use axum::http::HeaderValue;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream::unfold;
use tokio::sync::broadcast::{self, error::RecvError};

use super::handlers::require_current_user;
use super::locations_handlers::visible_share;
use super::state::{AppState, Store};
use super::CurrentUser;
use crate::models::{EmergencyAlert, FriendLocation, Friendship, LocationShare, Message};

/// Silence longer than this gets a comment line, so gateways and phones keep the connection open.
pub const KEEP_ALIVE: Duration = Duration::from_secs(20);

/// Signals a stream may fall behind by before it is told to fetch everything again.
const BUFFER: usize = 16;
/// Open streams one user may hold for one kind of signal (their devices and tabs, with room to spare).
pub const MAX_STREAMS_PER_KIND: usize = 8;

/// The two areas a client can subscribe to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// Inbox, thread and read state of the caller.
    Messages,
    /// Friends' locations, shares, friend requests and SOS alerts the caller can see.
    Locations,
}

impl EventKind {
    /// The SSE event name sent to the client.
    pub fn name(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Locations => "locations",
        }
    }
}

/// Subscriber registry: one broadcast channel per (user, area) that has a live stream.
///
/// Entries exist only while a stream is open, so the map never grows with users who
/// are offline.
pub struct EventHub {
    channels: Mutex<HashMap<(i64, EventKind), broadcast::Sender<()>>>,
}

impl std::fmt::Debug for EventHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventHub").finish_non_exhaustive()
    }
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}

impl EventHub {
    pub fn new() -> Self {
        Self {
            channels: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<(i64, EventKind), broadcast::Sender<()>>> {
        self.channels.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether any stream is open. A refresh skips the diff when nobody listens.
    pub fn has_subscribers(&self) -> bool {
        !self.lock().is_empty()
    }

    /// Open a stream for one user and area. Dropping the result closes it.
    pub fn subscribe(self: &Arc<Self>, user_id: i64, kind: EventKind) -> Subscription {
        let key = (user_id, kind);
        let receiver = self
            .lock()
            .entry(key)
            .or_insert_with(|| broadcast::channel(BUFFER).0)
            .subscribe();
        Subscription {
            hub: Arc::clone(self),
            key,
            receiver,
        }
    }

    /// Like `subscribe`, but `None` once the user already holds `MAX_STREAMS_PER_KIND`
    /// open streams for this kind. Each open stream holds a task and a receiver, so a
    /// signed-in client must not be able to open them without limit.
    pub fn try_subscribe(self: &Arc<Self>, user_id: i64, kind: EventKind) -> Option<Subscription> {
        let key = (user_id, kind);
        let mut channels = self.lock();
        let sender = channels
            .entry(key)
            .or_insert_with(|| broadcast::channel(BUFFER).0);
        if sender.receiver_count() >= MAX_STREAMS_PER_KIND {
            return None;
        }
        let receiver = sender.subscribe();
        drop(channels);
        Some(Subscription {
            hub: Arc::clone(self),
            key,
            receiver,
        })
    }

    /// Signal `kind` to each listed user who has a stream open.
    pub fn publish(&self, users: impl IntoIterator<Item = i64>, kind: EventKind) {
        self.publish_changes(users.into_iter().map(|user| (user, kind)));
    }

    /// Signal each (user, area) pair that has a stream open.
    pub fn publish_changes(&self, changes: impl IntoIterator<Item = (i64, EventKind)>) {
        let channels = self.lock();
        for key in changes {
            if let Some(sender) = channels.get(&key) {
                // No receiver left means nobody is listening; nothing to do.
                let _ = sender.send(());
            }
        }
    }

    fn release(&self, key: (i64, EventKind)) {
        let mut channels = self.lock();
        // Called from `Drop` while this stream's own receiver still exists, so one
        // receiver left means this was the last listener.
        if channels
            .get(&key)
            .is_some_and(|sender| sender.receiver_count() <= 1)
        {
            channels.remove(&key);
        }
    }
}

/// One open stream. Dropping it removes the registry entry when it was the last listener.
pub struct Subscription {
    hub: Arc<EventHub>,
    key: (i64, EventKind),
    receiver: broadcast::Receiver<()>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.hub.release(self.key);
    }
}

/// How often an open event stream re-checks its session. A revoked, expired or
/// deactivated session stops receiving signals within this window.
pub const SESSION_RECHECK: Duration = Duration::from_secs(30);

/// The refusal for a user who already holds the maximum number of open streams of a kind.
fn too_many_streams() -> Response {
    super::error_with_status(
        axum::http::StatusCode::TOO_MANY_REQUESTS,
        "TOO_MANY_STREAMS",
        "Too many open live-update streams. Close one and try again.",
    )
}

/// Answer a subscription as an SSE response that stays open while its session is live.
fn live_stream(
    state: AppState,
    session_id: String,
    subscription: Subscription,
    kind: EventKind,
) -> Response {
    live_stream_checked(state, session_id, subscription, kind, SESSION_RECHECK)
}

fn live_stream_checked(
    state: AppState,
    session_id: String,
    subscription: Subscription,
    kind: EventKind,
    recheck: Duration,
) -> Response {
    let ticks = tokio::time::interval_at(tokio::time::Instant::now() + recheck, recheck);
    let events = unfold(
        (subscription, state, session_id, ticks),
        move |(mut subscription, state, session_id, mut ticks)| async move {
            loop {
                tokio::select! {
                    received = subscription.receiver.recv() => {
                        let event = match received {
                            Ok(()) => Event::default().event(kind.name()).data("changed"),
                            // Missed signals: the client must fetch everything, not only this area.
                            Err(RecvError::Lagged(_)) => Event::default().event("resync").data("missed"),
                            Err(RecvError::Closed) => return None,
                        };
                        return Some((
                            Ok::<Event, Infallible>(event),
                            (subscription, state, session_id, ticks),
                        ));
                    }
                    _ = ticks.tick() => {
                        // Ends the stream (the client then reconnects and meets the 401).
                        if !state.stored_session_is_live(&session_id).await {
                            return None;
                        }
                    }
                }
            }
        },
    );
    let mut response = Sse::new(events)
        .keep_alive(KeepAlive::new().interval(KEEP_ALIVE).text("keep-alive"))
        .into_response();
    // Buffering proxies must pass each signal on as it arrives.
    response
        .headers_mut()
        .insert("x-accel-buffering", HeaderValue::from_static("no"));
    response
}

/// `GET /api/v1/messages/stream`: signals when the caller's inbox, threads or read state change.
pub async fn messages_stream(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> Response {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(response) => return response,
    };
    let Some(subscription) = state.events.try_subscribe(cu.user_id, EventKind::Messages) else {
        return too_many_streams();
    };
    live_stream(state, cu.session_id, subscription, EventKind::Messages)
}

/// `GET /api/v1/locations/stream`: signals when friends' locations, shares, friend requests or SOS alerts the caller can see change.
pub async fn locations_stream(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> Response {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(response) => return response,
    };
    let Some(subscription) = state.events.try_subscribe(cu.user_id, EventKind::Locations) else {
        return too_many_streams();
    };
    live_stream(state, cu.session_id, subscription, EventKind::Locations)
}

/// Friends who can see `owner`'s location right now: an accepted friendship with a visible share.
pub fn location_viewers(store: &Store, owner: i64) -> Vec<i64> {
    store
        .friendships
        .iter()
        .filter(|f| f.status == "accepted" && (f.requester_id == owner || f.receiver_id == owner))
        .map(|f| {
            if f.requester_id == owner {
                f.receiver_id
            } else {
                f.requester_id
            }
        })
        .filter(|viewer| visible_share(store, *viewer, owner).is_some())
        .collect()
}

/// The two people a friendship joins.
fn friendship_parties(friendship: &Friendship) -> [i64; 2] {
    [friendship.requester_id, friendship.receiver_id]
}

/// The owner of a share and the friend it is shared with, when the friendship is still in `store`.
fn share_parties(store: &Store, share: &LocationShare) -> Vec<i64> {
    let mut parties = vec![share.owner_id];
    if let Some(friendship) = store
        .friendships
        .iter()
        .find(|f| f.id == share.friendship_id)
    {
        parties.extend(friendship_parties(friendship));
    }
    parties
}

/// The (user, area) pairs whose view changed between two stores: a refresh from Postgres.
///
/// `messages` and `locations` say which areas this process owns. A process signals only
/// those, so the messages service and the locations service never announce each other's
/// changes twice. Friendship changes count for both areas, because they decide who may
/// see messages and locations.
pub fn changed_streams(
    before: &Store,
    after: &Store,
    messages: bool,
    locations: bool,
) -> Vec<(i64, EventKind)> {
    let mut changed: HashSet<(i64, EventKind)> = HashSet::new();

    if messages {
        let seen: HashMap<i64, Option<&str>> = before
            .messages
            .iter()
            .map(|m: &Message| (m.id, m.read_at.as_deref()))
            .collect();
        for message in &after.messages {
            match seen.get(&message.id) {
                None => {
                    changed.insert((message.sender_id, EventKind::Messages));
                    changed.insert((message.recipient_id, EventKind::Messages));
                }
                // Read state changes on the recipient's side only.
                Some(read_at) if *read_at != message.read_at.as_deref() => {
                    changed.insert((message.recipient_id, EventKind::Messages));
                }
                Some(_) => {}
            }
        }
    }

    if locations {
        let seen: HashMap<i64, &FriendLocation> =
            before.locations.iter().map(|l| (l.user_id, l)).collect();
        for location in &after.locations {
            if seen.get(&location.user_id).copied() != Some(location) {
                changed.extend(
                    location_viewers(after, location.user_id)
                        .into_iter()
                        .map(|viewer| (viewer, EventKind::Locations)),
                );
            }
        }

        let seen: HashMap<i64, &EmergencyAlert> =
            before.emergencies.iter().map(|e| (e.id, e)).collect();
        for alert in &after.emergencies {
            if seen.get(&alert.id).copied() != Some(alert) {
                changed.extend(
                    location_viewers(after, alert.user_id)
                        .into_iter()
                        .map(|viewer| (viewer, EventKind::Locations)),
                );
            }
        }

        let seen: HashMap<i64, &LocationShare> = before.shares.iter().map(|s| (s.id, s)).collect();
        for share in &after.shares {
            if seen.get(&share.id).copied() != Some(share) {
                changed.extend(
                    share_parties(after, share)
                        .into_iter()
                        .map(|user| (user, EventKind::Locations)),
                );
            }
        }
        let remaining: HashSet<i64> = after.shares.iter().map(|s| s.id).collect();
        for share in &before.shares {
            if !remaining.contains(&share.id) {
                changed.extend(
                    share_parties(before, share)
                        .into_iter()
                        .map(|user| (user, EventKind::Locations)),
                );
            }
        }
    }

    let seen: HashMap<i64, &Friendship> = before.friendships.iter().map(|f| (f.id, f)).collect();
    for friendship in &after.friendships {
        if seen.get(&friendship.id).copied() != Some(friendship) {
            add_friendship_parties(&mut changed, friendship, messages, locations);
        }
    }
    let remaining: HashSet<i64> = after.friendships.iter().map(|f| f.id).collect();
    for friendship in &before.friendships {
        if !remaining.contains(&friendship.id) {
            add_friendship_parties(&mut changed, friendship, messages, locations);
        }
    }

    changed.into_iter().collect()
}

fn add_friendship_parties(
    changed: &mut HashSet<(i64, EventKind)>,
    friendship: &Friendship,
    messages: bool,
    locations: bool,
) {
    for user in friendship_parties(friendship) {
        if messages {
            changed.insert((user, EventKind::Messages));
        }
        if locations {
            changed.insert((user, EventKind::Locations));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast::error::TryRecvError;

    fn friendship(id: i64, requester: i64, receiver: i64, status: &str) -> Friendship {
        Friendship {
            id,
            requester_id: requester,
            receiver_id: receiver,
            requester_name: String::new(),
            receiver_name: String::new(),
            status: status.to_string(),
            created_at: None,
            responded_at: None,
        }
    }

    fn share(id: i64, friendship_id: i64, owner: i64) -> LocationShare {
        LocationShare {
            id,
            friendship_id,
            owner_id: owner,
            direction: "to_friend".to_string(),
            precision_level: "exact".to_string(),
            is_active: true,
            last_location_update_at: None,
            expires_at: None,
            label: None,
            share_route: false,
        }
    }

    fn location(user_id: i64, updated_at: &str) -> FriendLocation {
        FriendLocation {
            user_id,
            user_name: format!("user {user_id}"),
            latitude: 47.0,
            longitude: 28.8,
            precision_level: "exact".to_string(),
            updated_at: updated_at.to_string(),
            accuracy: None,
        }
    }

    fn message(id: i64, sender: i64, recipient: i64, read_at: Option<&str>) -> Message {
        Message {
            id,
            sender_id: sender,
            recipient_id: recipient,
            ephemeral_public_key: String::new(),
            salt_to: String::new(),
            nonce_to: String::new(),
            ciphertext_to: String::new(),
            salt_from: String::new(),
            nonce_from: String::new(),
            ciphertext_from: String::new(),
            signature: String::new(),
            created_at: "2026-12-04T10:00:00Z".to_string(),
            read_at: read_at.map(str::to_string),
        }
    }

    fn alert(id: i64, user_id: i64, resolved: bool) -> EmergencyAlert {
        EmergencyAlert {
            id,
            user_id,
            user_name: String::new(),
            latitude: 47.0,
            longitude: 28.8,
            created_at: "2026-12-04T10:00:00Z".to_string(),
            resolved,
        }
    }

    /// Alice (1) and Bob (2) are friends; Carol (3) is not. Bob sees Alice's location.
    fn sharing_store() -> Store {
        let mut store = Store::new();
        store.friendships.push(friendship(10, 1, 2, "accepted"));
        store.friendships.push(friendship(11, 1, 3, "pending"));
        store.shares.push(share(20, 10, 1));
        store
    }

    #[tokio::test]
    async fn a_subscriber_hears_only_its_own_user_and_area() {
        let hub = Arc::new(EventHub::new());
        let mut bob = hub.subscribe(2, EventKind::Messages);
        let _carol = hub.subscribe(3, EventKind::Messages);

        hub.publish([2], EventKind::Messages);
        assert!(bob.receiver.try_recv().is_ok());

        hub.publish([2], EventKind::Locations);
        assert!(matches!(bob.receiver.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn the_registry_forgets_a_user_once_their_last_stream_closes() {
        let hub = Arc::new(EventHub::new());
        assert!(!hub.has_subscribers());
        let first = hub.subscribe(2, EventKind::Locations);
        let second = hub.subscribe(2, EventKind::Locations);
        assert!(hub.has_subscribers());
        drop(first);
        assert!(hub.has_subscribers(), "a second tab keeps the entry");
        drop(second);
        assert!(!hub.has_subscribers());
    }

    #[test]
    fn a_new_message_signals_both_people_and_a_read_receipt_only_the_reader() {
        let before = Store::new();
        let mut after = Store::new();
        after.messages.push(message(1, 1, 2, None));
        let mut sent = changed_streams(&before, &after, true, false);
        sent.sort_by_key(|(user, _)| *user);
        assert_eq!(
            sent,
            vec![(1, EventKind::Messages), (2, EventKind::Messages)]
        );

        let mut read = Store::new();
        read.messages
            .push(message(1, 1, 2, Some("2026-12-04T10:05:00Z")));
        assert_eq!(
            changed_streams(&after, &read, true, false),
            vec![(2, EventKind::Messages)]
        );
    }

    #[test]
    fn an_unchanged_store_signals_nothing() {
        let store = sharing_store();
        assert!(changed_streams(&store, &store, true, true).is_empty());
    }

    #[test]
    fn a_process_signals_only_the_areas_it_owns() {
        let before = Store::new();
        let mut after = Store::new();
        after.messages.push(message(1, 1, 2, None));
        assert!(changed_streams(&before, &after, false, true).is_empty());
    }

    #[test]
    fn a_location_change_reaches_only_friends_with_a_visible_share() {
        let before = sharing_store();
        let mut after = sharing_store();
        after.locations.push(location(1, "2026-12-04T10:00:00Z"));
        assert_eq!(
            changed_streams(&before, &after, false, true),
            vec![(2, EventKind::Locations)]
        );
    }

    #[test]
    fn a_pending_friend_gets_no_location_signal() {
        let mut store = sharing_store();
        store.locations.push(location(1, "2026-12-04T10:00:00Z"));
        assert_eq!(location_viewers(&store, 1), vec![2]);
    }

    #[test]
    fn an_sos_alert_signals_the_friends_who_can_see_the_location() {
        let before = sharing_store();
        let mut after = sharing_store();
        after.emergencies.push(alert(5, 1, false));
        assert_eq!(
            changed_streams(&before, &after, false, true),
            vec![(2, EventKind::Locations)]
        );
    }

    #[test]
    fn a_friendship_that_is_accepted_signals_both_people_in_both_areas() {
        let before = sharing_store();
        // Carol's pending request (friendship 11) becomes accepted; Alice and Bob are unchanged.
        let mut after = sharing_store();
        after.friendships[1] = friendship(11, 1, 3, "accepted");
        let mut changed = changed_streams(&before, &after, true, true);
        changed.sort_by_key(|(user, kind)| (*user, kind.name()));
        assert_eq!(
            changed,
            vec![
                (1, EventKind::Locations),
                (1, EventKind::Messages),
                (3, EventKind::Locations),
                (3, EventKind::Messages),
            ]
        );
    }

    /// A router holding only the messages stream. `user` stands in for the session the
    /// real middleware would read from the cookie.
    fn stream_app(state: AppState, user: Option<i64>) -> axum::Router {
        use axum::middleware::{from_fn, Next};
        axum::Router::new()
            .route(
                "/api/v1/messages/stream",
                axum::routing::get(messages_stream),
            )
            .layer(from_fn(
                move |mut req: axum::http::Request<axum::body::Body>, next: Next| async move {
                    if let Some(user_id) = user {
                        req.extensions_mut().insert(CurrentUser {
                            user_id,
                            session_id: String::new(),
                            csrf_token: String::new(),
                            mfa_pending: false,
                        });
                    }
                    next.run(req).await
                },
            ))
            .with_state(state)
    }

    fn stream_request() -> axum::http::Request<axum::body::Body> {
        axum::http::Request::get("/api/v1/messages/stream")
            .body(axum::body::Body::empty())
            .unwrap()
    }

    #[test]
    fn a_user_cannot_hold_unlimited_streams_of_one_kind() {
        let hub = Arc::new(EventHub::new());
        let held: Vec<Subscription> = (0..MAX_STREAMS_PER_KIND)
            .map(|_| {
                hub.try_subscribe(7, EventKind::Messages)
                    .expect("within the cap")
            })
            .collect();
        assert!(
            hub.try_subscribe(7, EventKind::Messages).is_none(),
            "one stream past the cap is refused"
        );
        assert!(
            hub.try_subscribe(7, EventKind::Locations).is_some(),
            "the cap is per kind"
        );
        assert!(
            hub.try_subscribe(8, EventKind::Messages).is_some(),
            "the cap is per user"
        );
        drop(held);
        assert!(
            hub.try_subscribe(7, EventKind::Messages).is_some(),
            "closing streams frees their slots"
        );
    }

    #[tokio::test]
    async fn a_revoked_session_ends_its_stream() {
        let state = AppState::new();
        let (raw, _csrf) = state.create_session(2, "email", false).await;
        let stored = state
            .get_session(&raw)
            .await
            .expect("the session exists")
            .session_id;
        let subscription = state.events.subscribe(2, EventKind::Messages);
        let response = live_stream_checked(
            state.clone(),
            stored.clone(),
            subscription,
            EventKind::Messages,
            Duration::from_millis(10),
        );
        // Sign-out, logout-all or a password change deletes the stored session.
        state.delete_session(&stored).await;
        let body = tokio::time::timeout(
            Duration::from_secs(5),
            axum::body::to_bytes(response.into_body(), 1024),
        )
        .await
        .expect("the stream ends once its session is revoked")
        .expect("the body is readable");
        assert!(
            !String::from_utf8_lossy(&body).contains("event:"),
            "no signal after revocation"
        );
    }

    #[tokio::test]
    async fn a_stream_needs_a_signed_in_caller() {
        use tower::ServiceExt;
        let response = stream_app(AppState::new(), None)
            .oneshot(stream_request())
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_published_signal_reaches_the_open_stream_as_an_event() {
        use futures_util::StreamExt;
        use tower::ServiceExt;
        let state = AppState::new();
        let hub = Arc::clone(&state.events);
        let response = stream_app(state, Some(2))
            .oneshot(stream_request())
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        assert_eq!(response.headers()["x-accel-buffering"], "no");

        hub.publish([2], EventKind::Messages);
        let mut frames = response.into_body().into_data_stream();
        let chunk = tokio::time::timeout(Duration::from_secs(5), frames.next())
            .await
            .expect("the signal arrives")
            .expect("the stream stays open")
            .expect("a frame");
        let text = String::from_utf8_lossy(&chunk).to_string();
        assert!(text.contains("event: messages\ndata: changed"), "{text}");
    }

    #[test]
    fn a_removed_share_signals_its_owner_and_friend() {
        let before = sharing_store();
        let mut after = sharing_store();
        after.shares.clear();
        let mut changed = changed_streams(&before, &after, false, true);
        changed.sort_by_key(|(user, _)| *user);
        assert_eq!(
            changed,
            vec![(1, EventKind::Locations), (2, EventKind::Locations)]
        );
    }
}
