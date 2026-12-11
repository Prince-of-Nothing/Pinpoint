use crate::backend::DynBackend;
use crate::models::*;
use crate::osm::{MapCapabilities, Route, SearchPlace};
use crate::patterns::state::StateContext;
use crate::security::message_crypto::{open, seal, MessageIdentity, MessagePublicBundle};
use crate::security::{AuditLogger, KeyManager, RateLimiter};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A mutation that failed because all backends were unavailable.
/// Queued locally and replayed when a backend comes back online.
#[derive(Debug, Clone)]
pub enum PendingMutation {
    PublishLocation {
        lat: f64,
        lon: f64,
        accuracy: f64,
    },
    CreateShare {
        friendship_id: i64,
        direction: String,
        precision: String,
    },
    UpdateShare {
        share_id: i64,
        is_active: Option<bool>,
        precision: Option<String>,
        duration_hours: Option<i64>,
        label: Option<String>,
    },
    DeleteShare {
        share_id: i64,
    },
    CreateShareWithExpiry {
        friendship_id: i64,
        direction: String,
        precision: String,
        duration_hours: Option<i64>,
        label: Option<String>,
    },
    DeleteFriendship {
        id: i64,
    },
    SendFriendRequest {
        identifier: String,
    },
    RespondFriendship {
        id: i64,
        action: String,
    },
    CreateCheckIn {
        lat: f64,
        lon: f64,
        note: String,
        kind: String,
    },
    TriggerEmergency {
        lat: f64,
        lon: f64,
    },
    UpdateUser {
        id: i64,
        full_name: String,
    },
    ChangePassword {
        current_password: Option<String>,
        new_password: String,
        confirm_password: String,
    },
    MFAVerify {
        code: String,
    },
    MFADisable {
        code: String,
    },
}

impl PendingMutation {
    /// Human-readable description for UI display.
    pub fn description(&self) -> &str {
        match self {
            PendingMutation::PublishLocation { .. } => "Publish location",
            PendingMutation::CreateShare { .. } => "Create location share",
            PendingMutation::UpdateShare { .. } => "Update location share",
            PendingMutation::DeleteShare { .. } => "Delete location share",
            PendingMutation::CreateShareWithExpiry { .. } => "Create share with expiry",
            PendingMutation::DeleteFriendship { .. } => "Delete friendship",
            PendingMutation::SendFriendRequest { .. } => "Send friend request",
            PendingMutation::RespondFriendship { .. } => "Respond to friendship",
            PendingMutation::CreateCheckIn { .. } => "Create check-in",
            PendingMutation::TriggerEmergency { .. } => "Trigger emergency",
            PendingMutation::UpdateUser { .. } => "Update profile",
            PendingMutation::ChangePassword { .. } => "Change password",
            PendingMutation::MFAVerify { .. } => "Verify MFA",
            PendingMutation::MFADisable { .. } => "Disable MFA",
        }
    }
}

/// Core application state/logic shared by desktop/mobile clients.
///
/// Depends on [`DynBackend`] (the modular backend abstraction) rather than a
/// concrete HTTP client, so changed backend architectures only require a new
/// adapter implementation.
/// Keychain entry for the opaque session cookie + CSRF snapshot.
const SESSION_SECRET: &str = "session_snapshot";

/// What a Locate request ended with. The UI shows it and nothing more.
#[derive(Debug, Clone, PartialEq)]
pub enum LocateOutcome {
    /// Location permission is not granted, so the device was not asked.
    PermissionDenied,
    /// A fix was found and is now the person's own marker.
    Located { latitude: f64, longitude: f64 },
    /// The device had no fix to give.
    NoFix,
}

pub struct PinpointApp {
    data: Arc<Mutex<AppData>>,
    backend: DynBackend,
    is_loading: Arc<Mutex<bool>>,
    screenshot_path: Option<String>,
    screenshot_mode: bool,
    screenshot_counter: Arc<Mutex<i32>>,
    screenshot_taken: Arc<Mutex<bool>>,
    current_screen: Arc<Mutex<CurrentScreen>>,
    error_message: Arc<Mutex<Option<String>>>,
    notice_message: Arc<Mutex<Option<String>>>,
    offline_mode: Arc<Mutex<bool>>,
    /// True only when the mobile backend fell back to loopback because the
    /// configured URL was rejected. No persisted session or login is trusted.
    backend_unavailable: Arc<Mutex<bool>>,
    /// Mutations that failed because all backends were down.
    /// Replayed automatically when connectivity is restored.
    pending_mutations: Arc<Mutex<Vec<PendingMutation>>>,
    state_context: Arc<Mutex<StateContext>>,
    rate_limiter: Arc<Mutex<RateLimiter>>,
    audit_logger: Arc<AuditLogger>,
    key_manager: Arc<KeyManager>,
    /// Set when the keychain needs a passphrase first (Linux without a Secret
    /// Service). The UI asks for it, then attaches the keychain.
    keychain_passphrase_dir: Option<std::path::PathBuf>,
    /// Per-account message identity (X25519 + Ed25519). The keychain entry is
    /// namespaced by the account key so two accounts never share keys.
    message_identity: Arc<Mutex<Option<(String, MessageIdentity)>>>,
    message_key_published: Arc<AtomicBool>,
    /// Set when the UI swaps to a new backend; the polling thread exits.
    auto_refresh_stop: Arc<AtomicBool>,
    /// Which live streams are open, and how many message signals arrived (ADR 0030).
    live: Arc<crate::live::LiveStatus>,
    /// Lets background tasks ask the UI to draw again after their data changed.
    repaint_hook: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum CurrentScreen {
    #[default]
    Map,
    Register,
    Login,
    Today,
    Messages,
    Friends,
    Sharing,
    Places,
    Bookmarks,
    Trips,
    Emergency,
    Profile,
    About,
    Admin,
    ChangePassword,
    Kiosk,
}

impl PinpointApp {
    /// Saved places as map pins. On-device only; never synced.
    fn bookmark_pins() -> Vec<(String, f64, f64)> {
        crate::bookmarks::BookmarkStore::default_location().map_pins()
    }

    /// Fresh per-session data with on-device bookmarks. No demo friends:
    /// real users publish and share their own locations.
    fn fresh_data() -> AppData {
        AppData {
            map_bookmark_pins: Self::bookmark_pins(),
            ..Default::default()
        }
    }

    /// Re-read bookmarks after the user adds or removes a saved place.
    pub fn refresh_bookmarks(&self) {
        let pins = Self::bookmark_pins();
        if let Ok(mut data) = self.data.lock() {
            data.bookmarks_count = pins.len();
            data.map_bookmark_pins = pins;
        }
    }

    /// Create the app with any [`DynBackend`] implementation (REST v1 by default,
    /// swappable for changed backend architectures).
    pub fn new(backend: DynBackend, screenshot_path: Option<String>) -> Self {
        let screenshot_mode = screenshot_path.is_some();
        // Seed demo friend locations so the map is functional offline
        // before any server connection. These are example locations
        // around Chicago for demonstration purposes only.
        let data = Self::fresh_data();

        // Persist the active encryption key in the OS keychain when one is
        // available (Windows Credential Manager / macOS Keychain / Linux
        // Secret Service), falling back to an in-memory key otherwise.
        let data_dir = crate::platform::app_data_dir();
        let mut keychain_passphrase_dir = None;
        let key_manager = match crate::security::keychain::open_default(data_dir.clone()) {
            Ok(kc) => KeyManager::with_keychain(kc),
            Err(error)
                if error
                    .downcast_ref::<crate::security::keychain::PassphraseRequired>()
                    .is_some() =>
            {
                keychain_passphrase_dir = data_dir;
                KeyManager::new()
            }
            Err(_) => KeyManager::new(),
        };
        if key_manager.load_or_generate().is_none() {
            let _ = key_manager.generate_key();
        }
        Self {
            data: Arc::new(Mutex::new(data)),
            backend,
            is_loading: Arc::new(Mutex::new(false)),
            screenshot_path,
            screenshot_mode,
            screenshot_counter: Arc::new(Mutex::new(0)),
            screenshot_taken: Arc::new(Mutex::new(false)),
            current_screen: Arc::new(Mutex::new(CurrentScreen::Map)),
            error_message: Arc::new(Mutex::new(None)),
            notice_message: Arc::new(Mutex::new(None)),
            offline_mode: Arc::new(Mutex::new(true)),
            backend_unavailable: Arc::new(Mutex::new(false)),
            pending_mutations: Arc::new(Mutex::new(Vec::new())),
            state_context: Arc::new(Mutex::new(StateContext::new())),
            rate_limiter: Arc::new(Mutex::new(RateLimiter::with_defaults())),
            // No console sink: the desktop app's audit events name the signed-in account by
            // email, and a console or log line would copy that address out of the app.
            audit_logger: Arc::new(AuditLogger::new()),
            key_manager: Arc::new(key_manager),
            keychain_passphrase_dir,
            message_identity: Arc::new(Mutex::new(None)),
            message_key_published: Arc::new(AtomicBool::new(false)),
            auto_refresh_stop: Arc::new(AtomicBool::new(false)),
            live: Arc::new(crate::live::LiveStatus::default()),
            repaint_hook: Mutex::new(None),
        }
    }

    /// Convenience constructor from the concrete REST client (kept for
    /// compatibility with existing call sites).
    pub fn new_rest(
        api_client: Arc<crate::api::ApiClient>,
        screenshot_path: Option<String>,
    ) -> Self {
        Self::new(api_client as DynBackend, screenshot_path)
    }

    pub fn data(&self) -> Arc<Mutex<AppData>> {
        Arc::clone(&self.data)
    }

    pub fn backend(&self) -> DynBackend {
        Arc::clone(&self.backend)
    }

    pub fn backend_url(&self) -> String {
        self.backend.backend_url().to_string()
    }

    /// Start live updates (ADR 0030) and the timed refresh. One thread, never blocks the UI
    /// thread; the streams and the timer only run while signed in and online.
    ///
    /// Messages and locations arrive as signals on their own streams. The timer covers
    /// everything else, and covers the two areas too while their stream is down.
    pub fn start_auto_refresh(app: Arc<Self>) {
        std::thread::spawn(move || {
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(_) => return,
            };
            rt.block_on(async move {
                for channel in [
                    crate::live::Channel::Messages,
                    crate::live::Channel::Locations,
                ] {
                    let (active_app, signal_app) = (Arc::clone(&app), Arc::clone(&app));
                    tokio::spawn(crate::live::follow(
                        app.backend(),
                        channel,
                        Arc::clone(&app.live),
                        Arc::clone(&app.auto_refresh_stop),
                        move || active_app.is_signed_in() && !active_app.is_offline_mode(),
                        move |signal| {
                            let app = Arc::clone(&signal_app);
                            async move { app.on_live_signal(channel, signal).await }
                        },
                    ));
                }
                loop {
                    if app.auto_refresh_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let interval = app
                        .data()
                        .lock()
                        .map(|d| d.settings.refresh_interval_secs)
                        .unwrap_or(30);
                    if interval == 0 {
                        // Polling disabled — idle.
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                        continue;
                    }
                    let secs = interval.clamp(5, 3600);
                    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                    if app.auto_refresh_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if app.is_signed_in() && !app.is_offline_mode() {
                        if app.live.is_connected(crate::live::Channel::Messages)
                            && app.live.is_connected(crate::live::Channel::Locations)
                        {
                            // Both areas arrive as signals; only the rest is left to the timer.
                            let _ = app.refresh_today().await;
                        } else {
                            let _ = app.refresh_all().await;
                        }
                    }
                }
            });
        });
    }

    /// Stop the polling thread owned by this app instance. The UI calls this
    /// before replacing the app on a backend switch.
    pub fn stop_auto_refresh(&self) {
        self.auto_refresh_stop.store(true, Ordering::Relaxed);
    }

    /// Live stream state and the message-signal counter, read by the messages screen.
    pub fn live(&self) -> &crate::live::LiveStatus {
        &self.live
    }

    /// Register the UI's repaint request, so a signal that changes the data draws at once.
    pub fn set_repaint_hook(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self
            .repaint_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(hook));
    }

    fn request_repaint(&self) {
        let hook = self
            .repaint_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// Fetch again what a live signal says changed (ADR 0030). A resync fetches everything.
    async fn on_live_signal(
        self: &Arc<Self>,
        channel: crate::live::Channel,
        signal: crate::live::Signal,
    ) {
        use crate::live::{Channel, Signal};
        match (channel, signal) {
            (_, Signal::Resync) => {
                let _ = self.refresh_all().await;
            }
            (Channel::Messages, Signal::Changed) => {
                let _ = self.refresh_messages().await;
            }
            (Channel::Locations, Signal::Changed) => {
                let _ = self.refresh_friendships().await;
                let _ = self.refresh_shares().await;
                let _ = self.refresh_friend_locations().await;
            }
        }
        // The messages screen reloads an open thread when it sees the counter move.
        if channel == Channel::Messages || signal == Signal::Resync {
            self.live.bump_messages();
        }
        self.request_repaint();
    }

    /// Drop the persisted session and per-user E2E key. Used when switching
    /// backends so a cookie or key from one server is never reused on another.
    pub fn forget_local_identity(&self) {
        self.clear_persisted_session();
        self.clear_message_session(true);
    }

    /// Drop the in-memory message identity. `delete_secret` is only for
    /// account deletion or a backend switch; normal logout keeps the
    /// per-account key so returning users can read their old messages.
    fn clear_message_session(&self, delete_secret: bool) {
        let account = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(|user| (Self::account_storage_key(user), user.id));
        *self
            .message_identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        self.message_key_published.store(false, Ordering::Relaxed);
        if let Some((account, id)) = account.filter(|_| delete_secret) {
            self.key_manager
                .delete_secret(&Self::message_identity_secret(&account));
            self.key_manager
                .delete_secret(&Self::message_verifications_secret(&account));
            self.key_manager
                .delete_secret(&Self::message_bundles_secret(&account));
            // Identities stored before the account nonce used the bare id.
            let legacy = id.to_string();
            if legacy != account {
                self.key_manager
                    .delete_secret(&Self::message_identity_secret(&legacy));
                self.key_manager
                    .delete_secret(&Self::message_verifications_secret(&legacy));
                self.key_manager
                    .delete_secret(&Self::message_bundles_secret(&legacy));
            }
        }
    }

    /// Namespace local secrets by the server-issued nonce, not the numeric id:
    /// a reset database can give a new account an id that an old account used.
    fn account_storage_key(user: &crate::models::User) -> String {
        if user.account_nonce.is_empty() {
            user.id.to_string()
        } else {
            format!("{}:{}", user.id, user.account_nonce)
        }
    }

    fn message_identity_secret(account: &str) -> String {
        format!("message_identity_{account}")
    }

    fn message_verifications_secret(account: &str) -> String {
        format!("message_verified_{account}")
    }

    fn message_bundles_secret(account: &str) -> String {
        format!("message_bundles_{account}")
    }

    /// Load the account's locally verified safety numbers. Never sent to the
    /// server; a missing or corrupt entry just starts unverified.
    fn load_message_verifications(&self) {
        let Some(account) = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(Self::account_storage_key)
        else {
            return;
        };
        let verified = self
            .key_manager
            .load_secret(&Self::message_verifications_secret(&account))
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .message_verified = verified;
    }

    /// Load the public bundles previously seen for each peer. They are public
    /// keys, kept only to verify messages signed before a peer rotated.
    fn load_message_bundles(&self) {
        let Some(account) = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(Self::account_storage_key)
        else {
            return;
        };
        let bundles = self
            .key_manager
            .load_secret(&Self::message_bundles_secret(&account))
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .message_peer_bundles = bundles;
    }

    /// Remember a peer bundle (public key only) if it is new. Persists the
    /// cache so history remains verifiable after an app restart.
    fn remember_peer_bundle(&self, friend_id: i64, bundle: &MessagePublicBundle) -> bool {
        let Some(account) = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(Self::account_storage_key)
        else {
            return false;
        };
        let raw = {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let cache = data.message_peer_bundles.entry(friend_id).or_default();
            if !cache_peer_bundle(cache, bundle) {
                return false;
            }
            serde_json::to_string(&data.message_peer_bundles).unwrap_or_default()
        };
        self.key_manager
            .persist_secret(&Self::message_bundles_secret(&account), raw.as_bytes());
        true
    }

    /// Record that the user compared and accepted the pair safety number.
    /// A later key change no longer matches and shows as "changed".
    pub fn verify_message_peer(&self, friend_id: i64, safety: &str) {
        if friend_id <= 0 || safety.is_empty() {
            return;
        }
        let Some(account) = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(Self::account_storage_key)
        else {
            return;
        };
        let raw = {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.message_verified.insert(friend_id, safety.to_string());
            serde_json::to_string(&data.message_verified).unwrap_or_default()
        };
        self.key_manager.persist_secret(
            &Self::message_verifications_secret(&account),
            raw.as_bytes(),
        );
    }

    pub fn set_loading(&self, loading: bool) {
        *self
            .is_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = loading;
    }

    pub fn is_loading(&self) -> bool {
        *self
            .is_loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn screenshot_path(&self) -> Option<String> {
        self.screenshot_path.clone()
    }

    pub fn screenshot_mode(&self) -> bool {
        self.screenshot_mode
    }

    pub fn screenshot_counter(&self) -> i32 {
        *self
            .screenshot_counter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn increment_screenshot_counter(&self) {
        *self
            .screenshot_counter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
    }

    pub fn screenshot_taken(&self) -> bool {
        *self
            .screenshot_taken
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_screenshot_taken(&self, taken: bool) {
        *self
            .screenshot_taken
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = taken;
    }

    pub fn current_screen(&self) -> CurrentScreen {
        self.current_screen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_screen(&self, screen: CurrentScreen) {
        *self
            .current_screen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = screen.clone();
        let _ = self
            .state_context
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_state(screen);
    }

    pub fn state_context(&self) -> Arc<Mutex<StateContext>> {
        Arc::clone(&self.state_context)
    }

    pub fn rate_limiter(&self) -> Arc<Mutex<RateLimiter>> {
        Arc::clone(&self.rate_limiter)
    }

    pub fn audit_logger(&self) -> Arc<AuditLogger> {
        Arc::clone(&self.audit_logger)
    }

    pub fn key_manager(&self) -> Arc<KeyManager> {
        Arc::clone(&self.key_manager)
    }

    /// The data folder whose keychain waits for a passphrase, if one does.
    pub fn keychain_passphrase_dir(&self) -> Option<&std::path::Path> {
        self.keychain_passphrase_dir.as_deref()
    }

    /// Load (or generate) the current account's message identity. The keychain
    /// entry is per account key so two accounts on one device never share keys.
    fn ensure_message_identity(&self) -> Option<MessageIdentity> {
        let account = Self::account_storage_key(
            self.data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .user
                .as_ref()?,
        );
        let mut slot = self
            .message_identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, identity)) = slot.as_ref() {
            if *cached == account {
                return Some(identity.clone());
            }
        }
        let secret_name = Self::message_identity_secret(&account);
        let identity = self
            .key_manager
            .load_secret(&secret_name)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|raw| MessageIdentity::from_secret_bundle(&raw))
            .unwrap_or_else(MessageIdentity::generate);
        self.key_manager
            .persist_secret(&secret_name, identity.secret_bundle().as_bytes());
        *slot = Some((account, identity.clone()));
        Some(identity)
    }

    /// Public bundle for diagnostics / the account screen. Never the secret.
    pub fn message_public_bundle(
        &self,
    ) -> Option<crate::security::message_crypto::MessagePublicBundle> {
        self.ensure_message_identity()
            .map(|identity| identity.public_bundle())
    }

    /// Publish the public bundle once per signed-in session. Failure is
    /// non-fatal: the next refresh retries before friends try to message.
    pub async fn publish_message_key(&self) -> anyhow::Result<()> {
        if self.message_key_published.load(Ordering::Relaxed) {
            return Ok(());
        }
        let Some(identity) = self.ensure_message_identity() else {
            return Ok(());
        };
        self.backend
            .publish_message_key(&identity.public_bundle())
            .await?;
        self.message_key_published.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Refresh the inbox rows and unread badge. No plaintext leaves the app.
    pub async fn refresh_messages(&self) -> anyhow::Result<()> {
        if !self.is_signed_in() || self.is_offline_mode() {
            return Ok(());
        }
        self.publish_message_key().await?;
        let conversations = self.backend.message_conversations().await?;
        let unread = self.backend.unread_messages().await?;
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.message_conversations = conversations;
        data.unread_messages = unread;
        Ok(())
    }

    /// "Load older": fetch the page before the oldest message shown and put it above
    /// the list. The page is dropped if the open conversation changed while it loaded.
    pub async fn load_older_messages(&self, friend_id: i64) -> anyhow::Result<()> {
        let oldest = {
            let data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !data.message_has_older {
                return Ok(());
            }
            match data.message_messages.first() {
                Some(message) => message.id,
                None => return Ok(()),
            }
        };
        let page = self
            .backend
            .message_thread(friend_id, Some(oldest), MESSAGE_PAGE)
            .await?;
        if !is_open_thread_reply(self.open_message_friend(), friend_id) {
            return Ok(());
        }
        let Some(identity) = self.ensure_message_identity() else {
            return Ok(());
        };
        let me = self.current_user_id();
        let my_public = identity.public_bundle();
        let peer_bundles = self.peer_bundles_for(friend_id, page.peer.key.as_ref());
        let older = Self::decrypt_page(
            &identity,
            &my_public,
            me,
            &peer_bundles,
            &page.messages,
            None,
        );
        let page_len = page.messages.len();
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The list may have changed while the page loaded (a reload, or another friend).
        if data.message_messages.first().map(|message| message.id) != Some(oldest) {
            return Ok(());
        }
        data.message_messages.splice(0..0, older);
        data.message_has_older = page_len >= MESSAGE_PAGE;
        Ok(())
    }

    /// Newest bundle first, then previously seen ones. A peer that signed in on a new
    /// device rotates its Ed25519 key; old messages still verify against the bundle
    /// they were signed with.
    fn peer_bundles_for(
        &self,
        friend_id: i64,
        current: Option<&MessagePublicBundle>,
    ) -> Vec<MessagePublicBundle> {
        let data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut cached = data
            .message_peer_bundles
            .get(&friend_id)
            .cloned()
            .unwrap_or_default();
        if let Some(current) = current {
            if !cached.iter().any(|known| known == current) {
                cached.push(current.clone());
            }
        }
        cached
    }

    fn current_user_id(&self) -> i64 {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(|user| user.id)
            .unwrap_or(0)
    }

    /// Opens one page of envelopes, oldest first in and out. Mine open with my own
    /// bundle; theirs with each peer bundle, newest first. A message that opens with
    /// none has `text: None`. `marked_read` is the time the page was marked read, if it was.
    fn decrypt_page(
        identity: &MessageIdentity,
        my_public: &MessagePublicBundle,
        me: i64,
        peer_bundles: &[MessagePublicBundle],
        messages: &[Message],
        marked_read: Option<&str>,
    ) -> Vec<DecryptedMessage> {
        messages
            .iter()
            .map(|message| {
                let mine = message.sender_id == me;
                let sealed = message.sealed();
                let text = if mine {
                    open(
                        identity,
                        my_public,
                        message.sender_id,
                        message.recipient_id,
                        &sealed,
                        false,
                    )
                } else {
                    peer_bundles.iter().rev().find_map(|key| {
                        open(
                            identity,
                            key,
                            message.sender_id,
                            message.recipient_id,
                            &sealed,
                            true,
                        )
                    })
                };
                DecryptedMessage {
                    id: message.id,
                    sender_id: message.sender_id,
                    mine,
                    text,
                    created_at: message.created_at.clone(),
                    read_at: if mine {
                        message.read_at.clone()
                    } else if let Some(now) = marked_read {
                        Some(now.to_owned())
                    } else {
                        message.read_at.clone()
                    },
                }
            })
            .collect()
    }

    /// Record which friend's conversation the messages screen shows (`None` for the inbox).
    pub fn set_open_message_friend(&self, friend_id: Option<i64>) {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .message_open_friend = friend_id;
    }

    fn open_message_friend(&self) -> Option<i64> {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .message_open_friend
    }

    /// Fetch, verify and decrypt one thread. Incoming messages are marked read
    /// after a successful load; failures leave `text = None` rather than
    /// showing ciphertext as if it were a message.
    pub async fn load_message_thread(&self, friend_id: i64) -> anyhow::Result<()> {
        self.publish_message_key().await?;
        let thread = self
            .backend
            .message_thread(friend_id, None, MESSAGE_PAGE)
            .await?;
        // The reply may come back after the user has opened another friend. Only the
        // conversation on screen is written, so one friend's messages never replace another's.
        if !is_open_thread_reply(self.open_message_friend(), friend_id) {
            return Ok(());
        }
        let Some(identity) = self.ensure_message_identity() else {
            return Ok(());
        };
        let me = {
            let data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.user.as_ref().map(|user| user.id).unwrap_or(0)
        };
        let my_public = identity.public_bundle();
        let peer_key = thread.peer.key.clone();
        if let Some(key) = &peer_key {
            self.remember_peer_bundle(friend_id, key);
        }
        let peer_bundles = self.peer_bundles_for(friend_id, peer_key.as_ref());
        // Skip the write when there is nothing new: polling an open thread
        // must not update every row's read timestamp every five seconds.
        let has_unread = thread
            .messages
            .iter()
            .any(|message| message.sender_id == friend_id && message.read_at.is_none());
        let marked_read = has_unread && self.backend.mark_messages_read(friend_id).await.is_ok();
        let read_now = chrono::Utc::now().to_rfc3339();
        let page_len = thread.messages.len();
        let page = Self::decrypt_page(
            &identity,
            &my_public,
            me,
            &peer_bundles,
            &thread.messages,
            marked_read.then_some(read_now.as_str()),
        );
        {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let merged = merge_newest_page(&data.message_messages, page);
            // Older messages already loaded above the page are kept, so the flag stays as it was.
            data.message_has_older = if merged.len() > page_len {
                data.message_has_older
            } else {
                page_len >= MESSAGE_PAGE
            };
            data.message_peer = Some(thread.peer);
            data.message_messages = merged;
            data.unread_messages = data
                .message_conversations
                .iter()
                .filter(|conversation| conversation.user_id != friend_id)
                .map(|conversation| conversation.unread)
                .sum();
        }
        self.refresh_messages().await?;
        Ok(())
    }

    /// Seal and send one text message. The server receives ciphertext only.
    pub async fn send_message(&self, friend_id: i64, text: String) -> anyhow::Result<()> {
        self.publish_message_key().await?;
        let Some(identity) = self.ensure_message_identity() else {
            return Err(anyhow::anyhow!("Sign in required."));
        };
        let me = {
            let data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.user
                .as_ref()
                .map(|user| user.id)
                .ok_or_else(|| anyhow::anyhow!("Sign in required."))?
        };
        let cached = {
            let data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.message_peer
                .as_ref()
                .filter(|peer| peer.user_id == friend_id)
                .and_then(|peer| peer.key.clone())
        };
        // Fetch fresh so a key rotation on the friend's new device is picked
        // up; fall back to the cached bundle if the endpoint is unavailable.
        let peer_key = match self.backend.get_message_key(friend_id).await? {
            Some(key) => key,
            None => cached.ok_or_else(|| {
                anyhow::anyhow!("This friend has not enabled encrypted messages yet.")
            })?,
        };
        let sealed = seal(&identity, &peer_key, me, friend_id, &text)
            .ok_or_else(|| anyhow::anyhow!("Message must be between 1 and 2000 characters."))?;
        self.backend.send_message(friend_id, &sealed).await?;
        self.load_message_thread(friend_id).await?;
        Ok(())
    }

    pub fn is_signed_in(&self) -> bool {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .is_some()
    }

    pub fn is_offline_mode(&self) -> bool {
        *self
            .offline_mode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_offline_mode(&self, offline: bool) {
        *self
            .offline_mode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = offline;
    }

    /// A release fallback with no configured backend. Do not auto-restore
    /// sessions or accept credentials through the shared loopback endpoint.
    pub fn is_backend_unavailable(&self) -> bool {
        *self
            .backend_unavailable
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_backend_unavailable(&self, unavailable: bool) {
        *self
            .backend_unavailable
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = unavailable;
    }

    /// Returns the number of pending (unsynced) mutations.
    pub fn pending_mutation_count(&self) -> usize {
        self.pending_mutations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Returns descriptions of all pending mutations (for UI display).
    pub fn pending_mutation_descriptions(&self) -> Vec<String> {
        self.pending_mutations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|m| m.description().to_string())
            .collect()
    }

    /// Queue a mutation for later replay when a backend becomes available.
    fn queue_mutation(&self, mutation: PendingMutation) {
        self.pending_mutations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(mutation);
        self.set_offline_mode(true);
    }

    /// Replay all pending mutations against the current backend.
    /// Returns the number of mutations still pending after the sync attempt.
    pub async fn sync_pending_mutations(&self) -> usize {
        let pending = {
            let mut guard = self
                .pending_mutations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let count = guard.len();
            if count == 0 {
                return 0;
            }
            // Clone the list, clear the queue, replay one by one.
            let mutations = guard.clone();
            guard.clear();
            mutations
        };

        let mut still_pending = Vec::new();
        for mutation in pending {
            let result = self.replay_mutation(&mutation).await;
            if result.is_err() {
                // Put it back at the front of the queue.
                still_pending.push(mutation);
            }
        }

        let remaining = still_pending.len();
        if remaining > 0 {
            let mut guard = self
                .pending_mutations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.extend(still_pending);
        }

        remaining
    }

    /// Replay a single pending mutation.
    async fn replay_mutation(&self, mutation: &PendingMutation) -> anyhow::Result<()> {
        match mutation {
            PendingMutation::PublishLocation { lat, lon, accuracy } => {
                self.backend.publish_location(*lat, *lon, *accuracy).await?;
                self.refresh_friend_locations().await?;
                self.refresh_my_location().await?;
            }
            PendingMutation::CreateShare {
                friendship_id,
                direction,
                precision,
            } => {
                self.backend
                    .create_location_share(*friendship_id, direction, precision)
                    .await?;
                self.refresh_shares().await?;
            }
            PendingMutation::UpdateShare {
                share_id,
                is_active,
                precision,
                duration_hours,
                label,
            } => {
                self.backend
                    .update_location_share(
                        *share_id,
                        *is_active,
                        precision.clone(),
                        *duration_hours,
                        label.clone(),
                    )
                    .await?;
                self.refresh_shares().await?;
            }
            PendingMutation::DeleteShare { share_id } => {
                self.backend.delete_share(*share_id).await?;
                self.refresh_shares().await?;
            }
            PendingMutation::CreateShareWithExpiry {
                friendship_id,
                direction,
                precision,
                duration_hours,
                label,
            } => {
                self.backend
                    .create_share_with_expiry(
                        *friendship_id,
                        direction,
                        precision,
                        *duration_hours,
                        label.as_deref(),
                    )
                    .await?;
                self.refresh_shares().await?;
            }
            PendingMutation::DeleteFriendship { id } => {
                self.backend.delete_friendship(*id).await?;
                self.refresh_friendships().await?;
                self.refresh_shares().await?;
            }
            PendingMutation::SendFriendRequest { identifier } => {
                self.backend.send_friend_request(identifier).await?;
                self.refresh_friendships().await?;
            }
            PendingMutation::RespondFriendship { id, action } => {
                self.backend.respond_to_friendship(*id, action).await?;
                self.refresh_friendships().await?;
                self.refresh_shares().await?;
            }
            PendingMutation::CreateCheckIn {
                lat,
                lon,
                note,
                kind,
            } => {
                self.backend.create_check_in(*lat, *lon, note, kind).await?;
                self.refresh_check_ins().await?;
            }
            PendingMutation::TriggerEmergency { lat, lon } => {
                self.backend.trigger_emergency(*lat, *lon).await?;
                self.refresh_emergencies().await?;
                self.refresh_shares().await?;
            }
            PendingMutation::UpdateUser { id, full_name } => {
                self.backend
                    .update_user(*id, serde_json::json!({ "full_name": full_name }))
                    .await?;
                self.refresh_users().await?;
            }
            PendingMutation::ChangePassword {
                current_password,
                new_password,
                confirm_password,
            } => {
                self.backend
                    .change_password(current_password.as_deref(), new_password, confirm_password)
                    .await?;
            }
            PendingMutation::MFAVerify { code } => {
                self.backend.mfa_verify(code).await?;
            }
            PendingMutation::MFADisable { code } => {
                self.backend.mfa_disable(code).await?;
            }
        }
        Ok(())
    }

    pub fn requires_sign_in(&self, screen: CurrentScreen) -> bool {
        self.state_context
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_state(screen.clone())
            .map(|s| s.requires_auth())
            .unwrap_or(matches!(
                screen,
                CurrentScreen::Friends
                    | CurrentScreen::Sharing
                    | CurrentScreen::Messages
                    | CurrentScreen::Admin
                    | CurrentScreen::ChangePassword
            ))
    }

    pub fn error_message(&self) -> Option<String> {
        self.error_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_error(&self, msg: Option<String>) {
        if msg.is_some() {
            *self
                .notice_message
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
        *self
            .error_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = msg;
    }

    pub fn notice_message(&self) -> Option<String> {
        self.notice_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_notice(&self, msg: Option<String>) {
        if msg.is_some() {
            *self
                .error_message
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
        *self
            .notice_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = msg;
    }

    /// Applies a successful login/register: records the user, chooses the
    /// initial screen (forced password change first when the server
    /// demands it) and refreshes the visible data.
    fn apply_signed_in(&self, user: User) {
        self.clear_message_session(false);
        let forced_change = user.must_change_password;
        {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.state = if user.role == "admin" {
                AppState::Admin
            } else {
                AppState::Main
            };
            data.must_change_password = forced_change;
            data.user = Some(user);
            data.message_conversations.clear();
            data.message_peer = None;
            data.message_messages.clear();
            data.message_verified.clear();
            data.message_peer_bundles.clear();
            data.unread_messages = 0;
        }
        self.load_message_verifications();
        self.load_message_bundles();
        self.persist_session();
        if forced_change {
            self.set_screen(CurrentScreen::ChangePassword);
        } else {
            self.set_screen(CurrentScreen::Map);
        }
    }

    pub async fn login(
        &self,
        email: String,
        password: String,
        totp: Option<String>,
    ) -> anyhow::Result<()> {
        let email_valid = crate::security::validation::validate_email(&email);
        if !email_valid.is_valid() {
            self.set_error(Some(email_valid.errors.join("; ")));
            return Err(anyhow::anyhow!(email_valid.errors.join("; ")));
        }
        if !self
            .rate_limiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .check("api_login")
            .is_allowed()
        {
            self.set_error(Some("Rate limited — try again shortly.".to_string()));
            return Err(anyhow::anyhow!("Rate limited — try again shortly."));
        }
        self.set_loading(true);
        self.set_error(None);

        let result = self
            .backend
            .login_with_totp(&email, &password, totp.as_deref())
            .await;

        self.set_loading(false);

        match result {
            Ok(user) => {
                self.audit_logger
                    .log_event("auth", "login", Some(&email), "success");
                self.set_offline_mode(false);
                self.apply_signed_in(user);
                if self.current_screen() == CurrentScreen::Map {
                    self.refresh_all().await;
                }
                Ok(())
            }
            Err(e) => {
                self.audit_logger
                    .log_event("auth", "login", Some(&email), "failure");
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    pub async fn register(
        &self,
        email: String,
        password: String,
        full_name: String,
    ) -> anyhow::Result<()> {
        for v in [
            crate::security::validation::validate_email(&email),
            crate::security::validation::validate_password(&password),
            crate::security::validation::validate_name(&full_name),
        ] {
            if !v.is_valid() {
                self.set_error(Some(v.errors.join("; ")));
                return Err(anyhow::anyhow!(v.errors.join("; ")));
            }
        }
        self.set_loading(true);
        self.set_error(None);

        let result = self.backend.register(&email, &password, &full_name).await;

        self.set_loading(false);

        match result {
            Ok(user) => {
                self.audit_logger
                    .log_event("auth", "register", Some(&email), "success");
                self.set_offline_mode(false);
                self.apply_signed_in(user);
                if self.current_screen() == CurrentScreen::Map {
                    self.refresh_all().await;
                }
                Ok(())
            }
            Err(e) => {
                self.audit_logger
                    .log_event("auth", "register", Some(&email), "failure");
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    /// Logs out only after the server confirms the revocation; a failed
    /// server-side logout keeps local state and surfaces the error so the
    /// UI never claims a logout that did not happen.
    pub async fn logout(&self) -> anyhow::Result<()> {
        self.set_loading(true);
        let result = self.backend.logout().await;
        self.set_loading(false);

        match result {
            Ok(()) => {}
            // An expired session is a successful sign-out: there is nothing
            // left on the server to revoke.
            Err(e) if Self::is_unauthorized(&e) => {}
            Err(e) => {
                self.audit_logger
                    .log_event("auth", "logout", None, "failure");
                self.set_error(Some(format!("Logout failed: {e}")));
                return Err(e);
            }
        }
        self.audit_logger
            .log_event("auth", "logout", None, "success");
        self.end_local_session();
        self.set_screen(CurrentScreen::Map);
        self.set_offline_mode(true);
        self.set_notice(Some("Signed out.".to_string()));
        Ok(())
    }

    /// Drops private local state without a server round trip; used by sign-out
    /// and by a session the server has already forgotten.
    fn end_local_session(&self) {
        self.clear_message_session(false);
        self.clear_persisted_session();
        let fresh = Self::fresh_data();
        *self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = fresh;
    }

    pub fn has_persisted_session(&self) -> bool {
        self.key_manager.load_secret(SESSION_SECRET).is_some()
    }

    fn persist_session(&self) {
        if let Some(raw) = self.backend.export_session() {
            self.key_manager
                .persist_secret(SESSION_SECRET, raw.as_bytes());
        }
    }

    fn clear_persisted_session(&self) {
        self.key_manager.delete_secret(SESSION_SECRET);
    }

    /// Restore the opaque cookie snapshot and validate it with `/auth/me`.
    pub async fn restore_persisted_session(&self) -> anyhow::Result<()> {
        let raw = self
            .key_manager
            .load_secret(SESSION_SECRET)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| anyhow::anyhow!("no persisted session"))?;
        self.backend.import_session(&raw)?;
        match self.restore_session().await {
            Ok(()) => {
                self.persist_session();
                Ok(())
            }
            Err(e) => {
                self.clear_persisted_session();
                self.set_screen(CurrentScreen::Login);
                Err(e)
            }
        }
    }

    /// Restore a persisted session by asking `/auth/me`; the caller decides
    /// whether to show the login screen on failure.
    pub async fn restore_session(&self) -> anyhow::Result<()> {
        self.set_loading(true);
        let result = self.backend.me().await;
        self.set_loading(false);
        match result {
            Ok(user) => {
                self.set_offline_mode(false);
                self.apply_signed_in(user);
                if self.current_screen() == CurrentScreen::Map {
                    self.refresh_all().await;
                }
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    /// Create a device-bound anonymous account and return its one-time
    /// recovery code. The code is never logged.
    pub async fn sign_in_anonymous(&self, device_name: String) -> anyhow::Result<String> {
        if self.is_signed_in() {
            return Err(anyhow::anyhow!("A session is already active."));
        }
        self.set_loading(true);
        self.set_error(None);
        let result = self.backend.anonymous(&device_name).await;
        self.set_loading(false);
        match result {
            Ok((user, code)) => {
                self.set_offline_mode(false);
                self.apply_signed_in(user);
                self.refresh_all().await;
                Ok(code)
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    /// Restore an anonymous account with a recovery code; the server rotates
    /// the code and returns the new one.
    pub async fn recover_anonymous(&self, code: String) -> anyhow::Result<String> {
        self.set_loading(true);
        self.set_error(None);
        let result = self.backend.recover_account(&code).await;
        self.set_loading(false);
        match result {
            Ok((user, new_code)) => {
                self.set_offline_mode(false);
                self.apply_signed_in(user);
                self.refresh_all().await;
                Ok(new_code)
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    pub async fn refresh_sessions(&self) -> anyhow::Result<()> {
        let sessions = self.backend.list_sessions().await?;
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sessions = sessions;
        Ok(())
    }

    pub async fn revoke_session(&self, id: String) -> anyhow::Result<()> {
        self.backend.revoke_session(&id).await?;
        self.refresh_sessions().await
    }

    /// Revoke every server session. Local state is cleared even when the
    /// network call fails, matching the web client's fail-safe behavior.
    pub async fn logout_all(&self) -> anyhow::Result<()> {
        let result = self.backend.logout_all().await;
        self.end_local_session();
        self.set_screen(CurrentScreen::Map);
        self.set_offline_mode(true);
        match result {
            Ok(()) => {
                self.set_notice(Some("Signed out on every device.".to_string()));
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(format!(
                    "Signed out locally; server revoke failed: {e}"
                )));
                Err(e)
            }
        }
    }

    /// Delete the signed-in user's account and all local identity material.
    /// The server cascades profile, friendships, shares, current location,
    /// check-ins, emergencies and sessions before responding.
    pub async fn delete_my_account(
        &self,
        confirm: String,
        current_password: Option<String>,
    ) -> anyhow::Result<()> {
        self.backend
            .delete_my_account(&confirm, current_password.as_deref())
            .await?;
        self.clear_message_session(true);
        self.clear_persisted_session();
        {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.user = None;
            data.sessions.clear();
        }
        self.pending_mutations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.set_screen(CurrentScreen::Login);
        self.set_offline_mode(true);
        self.set_notice(Some("Account deleted.".to_string()));
        Ok(())
    }

    pub async fn submit_diagnostic(
        &self,
        category: String,
        message: String,
    ) -> anyhow::Result<i64> {
        let platform = crate::platform::Platform::current().label().to_lowercase();
        self.backend
            .submit_diagnostic(&category, &message, &platform)
            .await
    }

    /// Changes the password; returns the user to the login screen when the
    /// server revoked sessions (regular change), otherwise keeps the
    /// session (forced change).
    pub async fn change_password(
        &self,
        current_password: Option<String>,
        new_password: String,
        confirm_password: String,
    ) -> anyhow::Result<()> {
        self.set_loading(true);
        self.set_error(None);

        let result = self
            .backend
            .change_password(
                current_password.as_deref(),
                &new_password,
                &confirm_password,
            )
            .await;

        self.set_loading(false);

        match result {
            Ok(sessions_revoked) => {
                if sessions_revoked {
                    self.clear_persisted_session();
                    let fresh = Self::fresh_data();
                    *self
                        .data
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = fresh;
                    // The server revoked every session, including this one;
                    // return to the login screen instead of an empty map.
                    self.set_screen(CurrentScreen::Login);
                    self.set_offline_mode(true);
                    self.set_notice(Some(
                        "Password changed. Your other sessions were signed out; please sign in again."
                            .to_string(),
                    ));
                } else {
                    {
                        let mut data = self
                            .data
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        data.must_change_password = false;
                    }
                    self.set_screen(CurrentScreen::Map);
                    self.set_notice(Some("Password changed.".to_string()));
                    self.refresh_all().await;
                }
                Ok(())
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::ChangePassword {
                    current_password,
                    new_password,
                    confirm_password,
                });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn refresh_all(&self) {
        let screen = self
            .current_screen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if screen == CurrentScreen::Login || screen == CurrentScreen::Register {
            return;
        }
        // Each section loads independently: one failure must not hide the
        // rest. Surface the first refresh failure instead of dropping it.
        let mut first_error: Option<anyhow::Error> = None;
        for result in [
            self.refresh_friendships().await,
            self.refresh_shares().await,
            self.refresh_friend_locations().await,
            self.refresh_today().await,
            self.refresh_messages().await,
        ] {
            if first_error.is_none() {
                first_error = result.err();
            }
        }
        if let Some(error) = first_error {
            if Self::is_unauthorized(&error) {
                // The sliding session expired while the app was open: return
                // to sign-in instead of leaving every action failing.
                self.end_local_session();
                self.set_error(None);
                self.set_screen(CurrentScreen::Login);
                self.set_notice(Some("Session expired. Sign in again.".to_string()));
                return;
            }
            self.set_error(Some(error.to_string()));
        }
    }

    pub async fn refresh_friendships(&self) -> anyhow::Result<()> {
        let friendships = self.backend.get_friendships().await?;
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.friendships = friendships;
        Ok(())
    }

    pub async fn refresh_shares(&self) -> anyhow::Result<()> {
        let shares = self.backend.get_location_shares().await?;
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.shares = shares;
        Ok(())
    }

    pub async fn refresh_friend_locations(&self) -> anyhow::Result<()> {
        let locations = self.backend.get_friend_locations().await?;
        crate::map_friends::publish(&locations);
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.locations = locations;
        Ok(())
    }

    /// `shortcut:` the backend layer flattens the HTTP status into the error
    /// text, so the 401 is detected from the envelope code or status prefix.
    /// Upgrade to a typed error if the backend layer ever exposes one.
    fn is_unauthorized(error: &anyhow::Error) -> bool {
        let text = error.to_string();
        text.starts_with("UNAUTHENTICATED") || text.starts_with("401")
    }

    /// Owner-only trail and private notes for the Today screen.
    pub async fn refresh_today(&self) -> anyhow::Result<()> {
        let user_id = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(|u| u.id);
        let history = self.backend.get_location_history().await;
        let notes = self.backend.get_place_notes().await;
        let mut data = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A logout or account switch while these were in flight must not write
        // the previous account's private lists into the new session.
        if data.user.as_ref().map(|u| u.id) != user_id {
            return Ok(());
        }
        // An expired session keeps the old lists on screen, so drop them.
        if history.as_ref().err().is_some_and(Self::is_unauthorized)
            || notes.as_ref().err().is_some_and(Self::is_unauthorized)
        {
            data.history.clear();
            data.notes.clear();
            let error = history
                .as_ref()
                .err()
                .or(notes.as_ref().err())
                .map(|e| e.to_string())
                .unwrap_or_else(|| "Sign in required.".to_string());
            return Err(anyhow::anyhow!(error));
        }
        // Load both lists independently: a notes failure still keeps history.
        let mut first_error: Option<String> = None;
        match history {
            Ok(history) => data.history = history,
            Err(e) => first_error = Some(e.to_string()),
        }
        match notes {
            Ok(notes) => data.notes = notes,
            Err(e) => {
                if first_error.is_none() {
                    first_error = Some(e.to_string());
                }
            }
        }
        match first_error {
            Some(error) => Err(anyhow::anyhow!(error)),
            None => Ok(()),
        }
    }

    pub async fn create_place_note(
        &self,
        latitude: f64,
        longitude: f64,
        label: String,
        message: String,
    ) -> anyhow::Result<PlaceNote> {
        // Same limits as the server so an over-long note fails locally.
        let label = label.trim().to_string();
        let message = message.trim().to_string();
        if label.chars().count() > 120 {
            self.set_error(Some("Label must be at most 120 characters.".to_string()));
            return Err(anyhow::anyhow!("Label must be at most 120 characters."));
        }
        if message.is_empty() || message.chars().count() > 2000 {
            self.set_error(Some("Message must be 1..2000 characters.".to_string()));
            return Err(anyhow::anyhow!("Message must be 1..2000 characters."));
        }
        let note = self
            .backend
            .create_place_note(latitude, longitude, &label, &message, None)
            .await?;
        self.refresh_today().await?;
        Ok(note)
    }

    pub async fn delete_place_note(&self, id: i64) -> anyhow::Result<()> {
        self.backend.delete_place_note(id).await?;
        self.refresh_today().await?;
        Ok(())
    }

    pub async fn send_friend_request(&self, identifier: String) -> anyhow::Result<()> {
        let identifier = identifier.trim().trim_start_matches('@').to_string();
        if identifier.is_empty() {
            self.set_error(Some("Enter a username or email.".to_string()));
            return Err(anyhow::anyhow!("Enter a username or email."));
        }
        if identifier.contains('@') {
            let v = crate::security::validation::validate_email(&identifier);
            if !v.is_valid() {
                self.set_error(Some(v.errors.join("; ")));
                return Err(anyhow::anyhow!(v.errors.join("; ")));
            }
        } else if identifier.len() > 64
            || !identifier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            self.set_error(Some(
                "Usernames look like calm-otter-42 (letters, digits, dashes).".to_string(),
            ));
            return Err(anyhow::anyhow!("Invalid username."));
        }
        self.set_loading(true);
        self.set_error(None);
        let result = self.backend.send_friend_request(&identifier).await;
        self.set_loading(false);
        if result.is_ok() {
            self.audit_logger
                .log_event("friends", "send_request", Some(&identifier), "success");
            if let Err(e) = self.refresh_friendships().await {
                self.set_error(Some(e.to_string()));
            }
        } else {
            self.audit_logger
                .log_event("friends", "send_request", Some(&identifier), "failure");
            self.queue_mutation(PendingMutation::SendFriendRequest { identifier });
            self.set_error(Some(format!(
                "All backends unavailable — queued for sync ({} pending)",
                self.pending_mutation_count()
            )));
        }
        result
    }

    pub async fn respond_friendship(&self, id: i64, action: String) -> anyhow::Result<()> {
        self.set_loading(true);
        let result = self.backend.respond_to_friendship(id, &action).await;
        self.set_loading(false);
        match &result {
            Ok(()) => {
                if let Err(e) = self.refresh_friendships().await {
                    self.set_error(Some(e.to_string()));
                } else if let Err(e) = self.refresh_shares().await {
                    self.set_error(Some(e.to_string()));
                }
            }
            Err(_e) => {
                self.queue_mutation(PendingMutation::RespondFriendship { id, action });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
            }
        }
        result
    }

    pub async fn create_share(
        &self,
        friendship_id: i64,
        direction: String,
        precision: String,
    ) -> anyhow::Result<()> {
        self.set_loading(true);
        let result = self
            .backend
            .create_location_share(friendship_id, &direction, &precision)
            .await;
        self.set_loading(false);
        match &result {
            Ok(()) => {
                if let Err(e) = self.refresh_shares().await {
                    self.set_error(Some(e.to_string()));
                }
            }
            Err(_e) => {
                self.queue_mutation(PendingMutation::CreateShare {
                    friendship_id,
                    direction,
                    precision,
                });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
            }
        }
        result
    }

    pub async fn update_share(
        &self,
        share_id: i64,
        is_active: Option<bool>,
        precision: Option<String>,
        duration_hours: Option<i64>,
        label: Option<String>,
    ) -> anyhow::Result<()> {
        self.set_loading(true);
        let result = self
            .backend
            .update_location_share(
                share_id,
                is_active,
                precision.clone(),
                duration_hours,
                label.clone(),
            )
            .await;
        self.set_loading(false);
        match &result {
            Ok(()) => {
                if let Err(e) = self.refresh_shares().await {
                    self.set_error(Some(e.to_string()));
                }
            }
            Err(_e) => {
                self.queue_mutation(PendingMutation::UpdateShare {
                    share_id,
                    is_active,
                    precision,
                    duration_hours,
                    label,
                });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
            }
        }
        result
    }

    /// Read the current device fix without publishing it. The caller decides
    /// whether to show a self marker, centre the map, or publish.
    pub fn locate(&self) -> Option<(f64, f64, f64)> {
        crate::platform::default_gps_provider().current_position()
    }

    /// The Locate action. The device's last fix is used when there is one; otherwise the
    /// device is asked once, after `on_fetching` has run so the UI can say so. A fix
    /// becomes the person's own marker and centres the map.
    pub async fn locate_me(&self, on_fetching: impl FnOnce()) -> LocateOutcome {
        if crate::platform::ensure_location_permission()
            != crate::platform::LocationPermission::Granted
        {
            return LocateOutcome::PermissionDenied;
        }
        let fix = match self.locate() {
            Some(fix) => Some(fix),
            None => {
                on_fetching();
                tokio::task::spawn_blocking(|| {
                    crate::platform::request_single_fix(std::time::Duration::from_secs(20))
                })
                .await
                .ok()
                .flatten()
            }
        };
        let Some((lat, lon, accuracy)) = fix else {
            return LocateOutcome::NoFix;
        };
        let data = self.data();
        let mut d = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (user_id, user_name) = d
            .user
            .as_ref()
            .map(|u| (u.id, u.full_name.clone()))
            .unwrap_or((0, "Me".to_string()));
        d.my_location = Some(FriendLocation {
            user_id,
            user_name,
            latitude: lat,
            longitude: lon,
            precision_level: "exact".to_string(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            accuracy: Some(accuracy),
        });
        d.map_center_lat = lat;
        d.map_center_lon = lon;
        d.map_zoom = d.map_zoom.max(14);
        LocateOutcome::Located {
            latitude: lat,
            longitude: lon,
        }
    }

    /// Publish the device's current GPS fix (if any). Returns an error
    /// when no GPS provider is available (desktop / unsupported target)
    /// or the fix cannot be obtained, so callers can fall back to a
    /// manual location.
    pub async fn publish_my_location(&self) -> anyhow::Result<()> {
        let provider = crate::platform::default_gps_provider();
        let fix = match provider.current_position() {
            Some(fix) => Some(fix),
            // No provider has a recent last-known fix: actively request one
            // without blocking a tokio worker.
            None => tokio::task::spawn_blocking(|| {
                crate::platform::request_single_fix(std::time::Duration::from_secs(8))
            })
            .await
            .ok()
            .flatten(),
        };
        match fix {
            Some((lat, lon, accuracy)) => self.publish_location(lat, lon, accuracy).await,
            None => {
                self.set_error(Some(
                    "No GPS fix available. Wait for a location fix (or open a maps app once) and try again."
                        .to_string(),
                ));
                Err(anyhow::anyhow!("No GPS fix available."))
            }
        }
    }

    pub async fn publish_location(&self, lat: f64, lon: f64, accuracy: f64) -> anyhow::Result<()> {
        let v = crate::security::validation::validate_location(lat, lon, Some(accuracy));
        if !v.is_valid() {
            self.set_error(Some(v.errors.join("; ")));
            return Err(anyhow::anyhow!(v.errors.join("; ")));
        }
        if !self
            .rate_limiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .check("api_general")
            .is_allowed()
        {
            self.set_error(Some("Rate limited — try again shortly.".to_string()));
            return Err(anyhow::anyhow!("Rate limited — try again shortly."));
        }
        let result = self.backend.publish_location(lat, lon, accuracy).await;
        match result {
            Ok(()) => {
                self.audit_logger
                    .log_event("location", "publish", None, "success");
                tracing::info!("location published");
                self.set_notice(Some("Location published.".to_string()));
                if let Err(e) = self.refresh_friend_locations().await {
                    self.set_error(Some(e.to_string()));
                }
                if let Err(e) = self.refresh_my_location().await {
                    self.set_error(Some(e.to_string()));
                }
                if let Err(e) = self.refresh_today().await {
                    self.set_error(Some(e.to_string()));
                }
            }
            Err(e) => {
                // Queue for replay when a backend comes back.
                self.queue_mutation(PendingMutation::PublishLocation { lat, lon, accuracy });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                return Err(e);
            }
        }
        Ok(())
    }

    // ---- Maximum-feature additions ----
    pub async fn refresh_users(&self) -> anyhow::Result<()> {
        let users = self.backend.list_users().await?;
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .users = users;
        Ok(())
    }

    pub async fn admin_load_overview(&self) -> anyhow::Result<()> {
        let overview = self.backend.admin_overview().await?;
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .admin_overview = Some(overview);
        Ok(())
    }

    pub async fn admin_load_users(&self) -> anyhow::Result<()> {
        let users = self.backend.admin_users().await?;
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .admin_users = users;
        Ok(())
    }

    pub async fn admin_create_user(
        &self,
        email: String,
        full_name: String,
        role: String,
        password: String,
    ) -> anyhow::Result<()> {
        self.backend
            .admin_create_user(&email, &full_name, &role, &password)
            .await?;
        self.admin_load_users().await
    }

    pub async fn admin_update_user(&self, id: i64, body: serde_json::Value) -> anyhow::Result<()> {
        self.backend.admin_update_user(id, body).await?;
        self.admin_load_users().await
    }

    pub async fn admin_delete_user(&self, id: i64) -> anyhow::Result<()> {
        self.backend.admin_delete_user(id).await?;
        self.admin_load_users().await
    }

    /// Issue a temporary password, revoke the target's sessions and force a
    /// rotation at the next sign-in (server-side).
    pub async fn admin_reset_password(
        &self,
        id: i64,
        password: String,
        reset_mfa: bool,
    ) -> anyhow::Result<()> {
        self.backend
            .admin_reset_password(id, &password, reset_mfa)
            .await?;
        self.admin_load_users().await
    }

    pub async fn admin_load_diagnostics(&self, status: Option<String>) -> anyhow::Result<()> {
        let (reports, total, open) = self.backend.admin_diagnostics(status.as_deref()).await?;
        let data = self.data();
        let mut d = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        d.admin_reports = reports;
        d.admin_report_total = total;
        d.admin_report_open = open;
        Ok(())
    }

    pub async fn admin_update_report(&self, id: i64, status: String) -> anyhow::Result<()> {
        self.backend.admin_update_report(id, &status).await?;
        self.admin_load_diagnostics(None).await
    }

    pub async fn admin_load_audit(&self) -> anyhow::Result<()> {
        let entries = self.backend.admin_audit().await?;
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .admin_audit = entries;
        Ok(())
    }

    pub async fn refresh_my_location(&self) -> anyhow::Result<()> {
        match self.backend.get_my_location().await {
            Ok(loc) => {
                self.data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .my_location = Some(loc);
                Ok(())
            }
            Err(_) => Ok(()), // 404 when never published — not an error
        }
    }

    pub async fn map_capabilities(&self) -> anyhow::Result<MapCapabilities> {
        self.backend.map_capabilities().await
    }

    pub async fn map_search(
        &self,
        query: &str,
        lat: Option<f64>,
        lon: Option<f64>,
        limit: usize,
    ) -> anyhow::Result<Vec<SearchPlace>> {
        self.backend.map_search(query, lat, lon, limit).await
    }

    pub async fn map_reverse(&self, lat: f64, lon: f64) -> anyhow::Result<SearchPlace> {
        self.backend.map_reverse(lat, lon).await
    }

    pub async fn map_route(
        &self,
        from: (f64, f64),
        to: (f64, f64),
        mode: &str,
        via: &[(f64, f64)],
        avoid: &[String],
        alternatives: bool,
    ) -> anyhow::Result<Vec<Route>> {
        self.backend
            .map_route(from, to, mode, via, avoid, alternatives)
            .await
    }

    pub async fn refresh_check_ins(&self) -> anyhow::Result<()> {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .check_ins = self.backend.list_check_ins().await?;
        Ok(())
    }

    pub async fn refresh_emergencies(&self) -> anyhow::Result<()> {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .emergencies = self.backend.list_emergencies().await?;
        Ok(())
    }

    pub async fn delete_share(&self, share_id: i64) -> anyhow::Result<()> {
        let result = self.backend.delete_share(share_id).await;
        match result {
            Ok(()) => {
                self.audit_logger
                    .log_event("shares", "delete", None, "success");
                self.refresh_shares().await
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::DeleteShare { share_id });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn create_share_with_expiry(
        &self,
        friendship_id: i64,
        direction: String,
        precision: String,
        duration_hours: Option<i64>,
        label: Option<String>,
    ) -> anyhow::Result<()> {
        let result = self
            .backend
            .create_share_with_expiry(
                friendship_id,
                &direction,
                &precision,
                duration_hours,
                label.as_deref(),
            )
            .await;
        match result {
            Ok(()) => self.refresh_shares().await,
            Err(e) => {
                self.queue_mutation(PendingMutation::CreateShareWithExpiry {
                    friendship_id,
                    direction,
                    precision,
                    duration_hours,
                    label,
                });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn delete_friendship(&self, id: i64) -> anyhow::Result<()> {
        let result = self.backend.delete_friendship(id).await;
        match result {
            Ok(()) => {
                self.refresh_friendships().await?;
                self.refresh_shares().await
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::DeleteFriendship { id });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn create_check_in(
        &self,
        lat: f64,
        lon: f64,
        note: String,
        kind: String,
    ) -> anyhow::Result<()> {
        let result = self.backend.create_check_in(lat, lon, &note, &kind).await;
        match result {
            Ok(()) => {
                self.audit_logger
                    .log_event("checkins", "create", None, "success");
                self.refresh_check_ins().await
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::CreateCheckIn {
                    lat,
                    lon,
                    note,
                    kind,
                });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn trigger_emergency(&self, lat: f64, lon: f64) -> anyhow::Result<()> {
        let result = self.backend.trigger_emergency(lat, lon).await;
        match result {
            Ok(()) => {
                self.audit_logger
                    .log_event("emergency", "trigger", None, "success");
                self.set_notice(Some(
                    "Emergency alert sent. Paused shares stay paused.".to_string(),
                ));
                self.refresh_emergencies().await?;
                self.refresh_shares().await
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::TriggerEmergency { lat, lon });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn update_profile(&self, full_name: String) -> anyhow::Result<()> {
        let v = crate::security::validation::validate_name(&full_name);
        if !v.is_valid() {
            self.set_error(Some(v.errors.join("; ")));
            return Err(anyhow::anyhow!(v.errors.join("; ")));
        }
        let my_id = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .user
            .as_ref()
            .map(|u| u.id);
        let Some(id) = my_id else {
            self.set_error(Some("Sign in required".to_string()));
            return Err(anyhow::anyhow!("Sign in required"));
        };
        let result = self
            .backend
            .update_user(id, serde_json::json!({ "full_name": full_name }))
            .await;
        match result {
            Ok(()) => self.refresh_users().await,
            Err(e) => {
                self.queue_mutation(PendingMutation::UpdateUser { id, full_name });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    /// Starts enrolment with the account password, which the server checks first.
    pub async fn mfa_enroll(&self, password: &str) -> anyhow::Result<()> {
        let result = self.backend.mfa_enroll(password).await;
        match result {
            Ok((key, uri)) => {
                let mut data = self
                    .data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                data.totp_pending_secret = Some(key);
                data.totp_pending_uri = Some(uri);
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    pub async fn mfa_verify(&self, code: String) -> anyhow::Result<()> {
        let result = self.backend.mfa_verify(code.trim()).await;
        match result {
            Ok(()) => {
                let mut data = self
                    .data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                data.mfa_enabled = true;
                data.totp_pending_secret = None;
                data.totp_pending_uri = None;
                Ok(())
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::MFAVerify { code });
                self.set_error(Some(format!(
                    "All backends unavailable — queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    pub async fn mfa_disable(&self, code: String) -> anyhow::Result<()> {
        let result = self.backend.mfa_disable(code.trim()).await;
        match result {
            Ok(()) => {
                let mut data = self
                    .data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                data.mfa_enabled = false;
                data.totp_pending_secret = None;
                data.totp_pending_uri = None;
                Ok(())
            }
            Err(e) => {
                self.queue_mutation(PendingMutation::MFADisable { code });
                self.set_error(Some(format!(
                    "All backends unavailable - queued for sync ({} pending)",
                    self.pending_mutation_count()
                )));
                Err(e)
            }
        }
    }

    /// Restores a waiting email code, so its confirm step survives a reload.
    pub async fn load_email_change(&self) {
        match self.backend.email_change_status().await {
            Ok(change) => {
                self.data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .email_change = change;
            }
            Err(e) => self.set_error(Some(e.to_string())),
        }
    }

    /// Asks for a code at the new address. The account's email does not change until the
    /// code is entered. A failed request keeps nothing: the server has not started a change.
    pub async fn request_email_change(
        &self,
        new_email: String,
        current_password: String,
        totp: String,
    ) -> anyhow::Result<()> {
        let new_email = new_email.trim().to_ascii_lowercase();
        let check = crate::security::validation::validate_email(&new_email);
        if !check.is_valid() {
            let message = check.errors.join("; ");
            self.set_error(Some(message.clone()));
            return Err(anyhow::anyhow!(message));
        }
        if current_password.is_empty() {
            self.set_error(Some("Enter your current password.".to_string()));
            return Err(anyhow::anyhow!("Enter your current password."));
        }
        self.set_loading(true);
        self.set_error(None);
        let totp = Some(totp.trim()).filter(|code| !code.is_empty());
        let result = self
            .backend
            .request_email_change(&new_email, &current_password, totp)
            .await;
        self.set_loading(false);
        match result {
            Ok(expires_in_seconds) => {
                self.data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .email_change = Some(crate::models::EmailChange {
                    new_email,
                    expires_in_seconds,
                });
                // The same notice for every address: the page cannot tell whether a code went out.
                self.set_notice(Some(
                    "Code requested. If that address can receive mail, the code is on its way."
                        .to_string(),
                ));
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    /// Applies the change with the six-digit code. The account's email changes only here.
    pub async fn confirm_email_change(&self, code: String) -> anyhow::Result<()> {
        let code = code.trim().to_string();
        if !crate::models::is_six_digit_code(&code) {
            self.set_error(Some("Enter the six-digit code.".to_string()));
            return Err(anyhow::anyhow!("Enter the six-digit code."));
        }
        let waiting = self
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .email_change
            .clone();
        let Some(waiting) = waiting else {
            let message = "There is no pending code. Ask for a new one.";
            self.set_error(Some(message.to_string()));
            return Err(anyhow::anyhow!(message));
        };
        self.set_loading(true);
        self.set_error(None);
        let result = self.backend.confirm_email_change(&code).await;
        self.set_loading(false);
        match result {
            Ok(()) => {
                {
                    let mut data = self
                        .data
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    data.email_change = None;
                    if let Some(user) = data.user.as_mut() {
                        user.email = waiting.new_email;
                    }
                }
                self.set_notice(Some("Email changed.".to_string()));
                Ok(())
            }
            Err(e) => {
                // The server decides whether the code still stands: a wrong code keeps the
                // step, and a code it has ended goes back to the request form.
                self.load_email_change().await;
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    /// Cancels the waiting change on the server, then forgets it locally.
    pub async fn cancel_email_change(&self) -> anyhow::Result<()> {
        self.set_loading(true);
        self.set_error(None);
        let result = self.backend.cancel_email_change().await;
        self.set_loading(false);
        match result {
            Ok(()) => {
                self.data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .email_change = None;
                self.set_notice(Some("Email change cancelled.".to_string()));
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }

    pub async fn refresh_mfa_status(&self) -> anyhow::Result<()> {
        match self.backend.mfa_status().await {
            Ok(enabled) => {
                self.data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .mfa_enabled = enabled;
                Ok(())
            }
            Err(e) => {
                self.set_error(Some(e.to_string()));
                Err(e)
            }
        }
    }
}

/// Messages per thread page. The server returns the newest page; "Load older" asks for
/// the page before the oldest message shown.
const MESSAGE_PAGE: usize = 50;

/// Whether a loaded thread may be written to the screen: only when it is the
/// conversation the messages screen shows now.
fn is_open_thread_reply(open: Option<i64>, loaded_friend: i64) -> bool {
    open == Some(loaded_friend)
}

/// The thread after a reload of the newest page. Older messages already loaded above
/// the page stay, so polling does not drop what "Load older" fetched. The page is
/// oldest first, so its first message is the boundary.
fn merge_newest_page(
    current: &[DecryptedMessage],
    page: Vec<DecryptedMessage>,
) -> Vec<DecryptedMessage> {
    let Some(boundary) = page.first().map(|message| message.id) else {
        return page;
    };
    let mut merged: Vec<DecryptedMessage> = current
        .iter()
        .filter(|message| message.id < boundary)
        .cloned()
        .collect();
    merged.extend(page);
    merged
}

#[cfg(test)]
mod poisoned_lock_tests {
    use super::*;

    /// Poisons a shared lock: a thread panics while it holds the lock.
    fn poison<T: Send + 'static>(shared: &Arc<Mutex<T>>) {
        let shared = Arc::clone(shared);
        let _ = std::thread::spawn(move || {
            let _guard = shared.lock();
            panic!("a panic while the lock is held, for the test");
        })
        .join();
    }

    #[test]
    fn a_poisoned_lock_does_not_stop_the_app_reading_its_queue_or_its_screens() {
        let backend = crate::backend::build_default_backend("http://127.0.0.1:1")
            .expect("the default backend builds without a server");
        let app = PinpointApp::new(backend, None);
        poison(&app.pending_mutations);
        poison(&app.state_context);
        // Each read recovers the lock's contents instead of panicking on the poison.
        assert!(app.pending_mutation_descriptions().is_empty());
        let _ = app.requires_sign_in(CurrentScreen::Map);
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn a_reload_of_the_newest_page_keeps_the_older_messages_already_loaded() {
        let row = |id: i64| DecryptedMessage {
            id,
            sender_id: 9001,
            mine: false,
            text: Some(format!("message {id}")),
            created_at: "2026-12-01T10:00:00Z".to_owned(),
            read_at: None,
        };
        // Ids 41..=50 came in with "Load older"; 51..=100 are the newest page.
        let current: Vec<DecryptedMessage> = (41..=100).map(row).collect();
        let page: Vec<DecryptedMessage> = (51..=100).map(row).collect();
        let merged = merge_newest_page(&current, page);
        assert_eq!(merged.len(), 60);
        assert_eq!(merged.first().map(|message| message.id), Some(41));
        assert_eq!(merged.last().map(|message| message.id), Some(100));
        // An empty page means an empty conversation, so nothing is kept.
        assert!(merge_newest_page(&current, Vec::new()).is_empty());
    }

    #[test]
    fn a_late_thread_reply_is_written_only_for_the_open_friend() {
        // The inbox is open: no thread may be written.
        assert!(!is_open_thread_reply(None, 9001));
        // Carol is open: Bob's late reply is dropped, Carol's is kept.
        assert!(!is_open_thread_reply(Some(9002), 9001));
        assert!(is_open_thread_reply(Some(9002), 9002));
    }

    #[test]
    fn account_storage_key_separates_a_reused_id() {
        let user = |nonce: &str| -> User {
            serde_json::from_value(serde_json::json!({
                "id": 7,
                "account_nonce": nonce,
                "email": "user@example.invalid",
                "full_name": "User",
                "role": "resident",
                "is_active": true,
                "must_change_password": false,
            }))
            .unwrap()
        };
        assert_eq!(PinpointApp::account_storage_key(&user("a")), "7:a");
        assert_ne!(
            PinpointApp::account_storage_key(&user("a")),
            PinpointApp::account_storage_key(&user("b"))
        );
        // An older server sends no nonce; the id alone keeps the old behavior.
        assert_eq!(PinpointApp::account_storage_key(&user("")), "7");
    }

    #[test]
    fn unauthorized_is_detected_from_the_rendered_error() {
        // `ApiClient` renders the envelope code first, and a non-JSON body as
        // `{status}: {snippet}`; both forms must count as a lost session.
        assert!(PinpointApp::is_unauthorized(&anyhow::anyhow!(
            "UNAUTHENTICATED: Sign in required."
        )));
        assert!(PinpointApp::is_unauthorized(&anyhow::anyhow!(
            "401: Unauthorized"
        )));
        assert!(!PinpointApp::is_unauthorized(&anyhow::anyhow!(
            "FORBIDDEN: Admin only."
        )));
        assert!(!PinpointApp::is_unauthorized(&anyhow::anyhow!(
            "error sending request: connection refused"
        )));
    }
}
