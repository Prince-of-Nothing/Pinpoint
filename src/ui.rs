//! UI module for Pinpoint Desktop using eframe/egui.
//!
//! All network work is spawned on a dedicated tokio runtime; the UI thread
//! only ever reads/writes plain state. Failures from the app layer are
//! surfaced through `PinpointApp::error_message` and shown in the header.
//!
//! Per-screen rendering lives in `ui/` submodule files (one per screen);
//! this file keeps the app shell, pending actions, header/toolbar and the
//! `eframe::App` dispatcher.

pub(crate) mod about;
mod actions;
pub(crate) mod admin;
pub(crate) mod auth;
pub(crate) mod bookmarks;
mod chrome;
pub(crate) mod crash_dialog;
mod drawer_state;
pub(crate) mod emergency;
pub(crate) mod fonts;
mod frame;
mod friends;
pub(crate) mod keychain_gate;
pub(crate) mod kiosk;
mod layout;
pub(crate) mod live_strip;
mod lock_screen;
pub(crate) mod map;
pub(crate) mod messages;
mod nav_drawer;
pub(crate) mod phone_tabs;
pub(crate) mod place_watch;
pub(crate) mod places;
pub(crate) mod profile;
pub(crate) mod qr;
pub(crate) mod route;
mod screenshot;
pub(crate) mod share_sheet;
pub(crate) mod sharing;
mod sheet_gate;
mod spot_pick;
mod state;
use drawer_state::{drawer_changes, escape_dismisses};
use layout::{central_margin, compact_nav_height, drawer_overlays_map, is_wide_width};
use sheet_gate::{
    draw_sheet_input_gate, overlay_click_dismisses, sheet_click_dismisses, sheet_focus_guard,
    sheet_input_blocked,
};
pub(crate) mod theme;
pub(crate) mod today;
pub(crate) mod tokens;
pub(crate) mod track_card;
pub(crate) mod trips;
mod update_prompt;

use crate::app::{CurrentScreen, PinpointApp};
use crate::backend::DynBackend;
use crate::i18n::{self, key, Lang};
use crash_dialog::CrashDialog;
use eframe::egui::{self, Align, RichText};
use std::sync::Arc;
use tokio::runtime::Runtime;

#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub(crate) enum PendingAction {
    Login {
        email: String,
        password: String,
        totp: Option<String>,
    },
    Register {
        email: String,
        password: String,
        full_name: String,
    },
    Logout,
    RestorePersistedSession,
    AnonymousSignIn,
    DeleteAccount {
        confirm: String,
        password: Option<String>,
    },
    RecoverAnonymous {
        code: String,
    },
    SendFriendRequest {
        handle: String,
    },
    RespondFriendship {
        id: i64,
        action: String,
    },
    CreateShare {
        friendship_id: i64,
        direction: String,
        precision: String,
    },
    ToggleShare {
        share_id: i64,
        is_active: bool,
    },
    ChangePassword {
        current: Option<String>,
        new_password: String,
        confirm: String,
    },
    CreateNote {
        latitude: f64,
        longitude: f64,
        label: String,
        message: String,
    },
    DeleteNote {
        id: i64,
    },
    RefreshToday,
    SearchPlaces {
        query: String,
    },
    DeleteShare {
        share_id: i64,
    },
    CreateShareEx {
        friendship_id: i64,
        direction: String,
        precision: String,
        duration_hours: Option<i64>,
    },
    SaveShare {
        friendship_id: i64,
        share_id: Option<i64>,
        enabled: bool,
        precision: String,
        /// `None` keeps the existing expiry (existing shares only).
        duration_hours: Option<i64>,
        /// Optional owner-visible name; an empty string clears it.
        label: String,
        /// Whether this friend also sees routes the owner shares.
        share_route: bool,
    },
    ShareRoute {
        destination_name: String,
        destination: (f64, f64),
        path: Vec<(f64, f64)>,
        duration_s: i64,
    },
    StopRouteShare,
    DeleteFriendship {
        id: i64,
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
    Route {
        from: (f64, f64),
        to: (f64, f64),
        mode: String,
    },
    PlanRoute {
        from: (f64, f64),
        to: (f64, f64),
        mode: String,
        via: Vec<(f64, f64)>,
        avoid: Vec<String>,
    },
    Poi {
        lat: f64,
        lon: f64,
        category: String,
    },
    Reverse {
        lat: f64,
        lon: f64,
    },
    UpdateProfile {
        full_name: String,
    },
    PublishGpsLocation,
    Locate,
    RefreshMessages,
    LoadMessageThread {
        friend_id: i64,
    },
    SendMessage {
        friend_id: i64,
        text: String,
    },
    ExportGpx {
        name: String,
    },
    DownloadTilePack {
        center_lat: f64,
        center_lon: f64,
        zoom: u8,
    },
    RefreshAll,
    CheckForUpdates,
    RefreshSessions,
    RevokeSession {
        id: String,
        current: bool,
    },
    LogoutAll,
    SubmitDiagnostic {
        category: String,
        message: String,
    },
    KioskResolveToken {
        token: String,
    },
    KioskSubmitCheckIn {
        request: crate::webapp::kiosk::KioskCheckInRequest,
    },
    AdminLoadOverview,
    AdminLoadUsers,
    AdminLoadAudit,
    AdminLoadDiagnostics {
        status: Option<String>,
    },
    AdminUpdateUser {
        id: i64,
        role: Option<String>,
        is_active: Option<bool>,
        must_change_password: Option<bool>,
    },
    AdminDeleteUser {
        id: i64,
    },
    AdminResetPassword {
        id: i64,
        password: String,
        reset_mfa: bool,
    },
    AdminCreateUser {
        email: String,
        full_name: String,
        role: String,
        password: String,
    },
    AdminUpdateReport {
        id: i64,
        status: String,
    },
}

#[cfg(target_os = "android")]
static ANDROID_UI_CONTEXT: std::sync::Mutex<Option<egui::Context>> = std::sync::Mutex::new(None);

/// Keep a clone of the egui context so JNI callbacks (new share, biometric
/// result) can wake an idle UI thread.
#[cfg(target_os = "android")]
pub fn store_android_context(ctx: &egui::Context) {
    if let Ok(mut guard) = ANDROID_UI_CONTEXT.lock() {
        if guard.is_none() {
            *guard = Some(ctx.clone());
        }
    }
}

#[cfg(target_os = "android")]
pub fn android_wake() {
    if let Ok(guard) = ANDROID_UI_CONTEXT.lock() {
        if let Some(ctx) = guard.as_ref() {
            ctx.request_repaint();
        }
    }
}

pub struct PinpointAppUI {
    app: Arc<PinpointApp>,
    rt: Runtime,
    /// Current UI language (auto-detected from the OS locale; overridable).
    lang: Lang,
    auth: state::AuthState,
    friends: state::FriendsState,
    today: state::TodayState,
    sharing: state::SharingState,
    map_view: state::MapViewState,
    places: state::PlacesState,
    route_planner: state::RoutePlannerState,
    trips: state::TripsState,
    tracks: state::TrackState,
    bookmarks: state::BookmarkState,
    account: state::AccountState,
    emergency: state::EmergencyState,
    crash: state::CrashState,
    admin: state::AdminState,
    kiosk: state::KioskState,
    // Optional native MapLibre map window (feature `map-webview`).
    #[cfg(all(
        feature = "map-webview",
        not(target_arch = "wasm32"),
        not(target_os = "android"),
        not(target_os = "ios")
    ))]
    map_window: crate::map_window::MapWindowLauncher,
    session_restore_attempted: bool,
    theme_installed: bool,
    /// The font and text size last handed to egui.
    applied_font: Option<String>,
    applied_text_size: Option<u8>,
    shell: state::ShellState,
    messages: state::MessagesState,
    pin: state::PinLockState,
    /// Passphrase gate for the keychain, shown only when it must be unlocked first.
    keychain_gate: Option<keychain_gate::KeychainGate>,
    server: state::ServerState,
    // On-device preferences and launch update check
    prefs: crate::prefs::LocalPrefs,
    prefs_store: crate::prefs::PrefsStore,
    updates: state::UpdateState,
}

impl PinpointAppUI {
    /// Create the UI with a modular backend (desktop/mobile). Pass any
    /// `DynBackend` to adapt to changed backend architectures.
    pub fn new(backend: DynBackend, screenshot_path: Option<String>) -> Self {
        let app = Arc::new(PinpointApp::new(backend, screenshot_path));
        #[cfg(target_os = "android")]
        crate::platform::register_android_app(Arc::downgrade(&app));
        PinpointApp::start_auto_refresh(Arc::clone(&app));
        let lock_store = crate::app_lock::LockStore::default_location();
        let lock_enabled = lock_store.is_configured();
        let lock_remaining = lock_store.lockout_remaining();
        let prefs_store = crate::prefs::PrefsStore::default_location();
        let prefs = prefs_store.load();
        app.set_wifi_allowed(prefs.wifi_location);
        let initial_server_url = if prefs.server_url.trim().is_empty() {
            app.backend_url()
        } else {
            prefs.server_url.clone()
        };
        let keychain_gate = app
            .keychain_passphrase_dir()
            .map(|dir| keychain_gate::KeychainGate::new(dir.to_path_buf()));
        let mut ui = Self {
            app,
            keychain_gate,
            rt: Runtime::new().expect("Failed to create tokio runtime"),
            lang: Lang::system(),
            auth: state::AuthState::default(),
            friends: state::FriendsState::default(),
            today: state::TodayState::default(),
            sharing: state::SharingState::default(),
            map_view: state::MapViewState::default(),
            places: state::PlacesState::default(),
            route_planner: state::RoutePlannerState::default(),
            trips: state::TripsState::default(),
            tracks: state::TrackState::default(),
            bookmarks: state::BookmarkState::default(),
            account: state::AccountState::default(),
            emergency: state::EmergencyState::default(),
            crash: state::CrashState::default(),
            admin: state::AdminState::default(),
            kiosk: state::KioskState::default(),
            #[cfg(all(
                feature = "map-webview",
                not(target_arch = "wasm32"),
                not(target_os = "android"),
                not(target_os = "ios")
            ))]
            map_window: crate::map_window::MapWindowLauncher::new(),
            session_restore_attempted: false,
            theme_installed: false,
            applied_font: None,
            applied_text_size: None,
            shell: state::ShellState::default(),
            messages: state::MessagesState::default(),
            pin: state::PinLockState::new(
                lock_enabled,
                lock_remaining.map(|remaining| std::time::Instant::now() + remaining),
            ),
            server: state::ServerState::new(initial_server_url),
            prefs,
            prefs_store,
            updates: state::UpdateState::default(),
        };
        if ui.app.screenshot_mode() {
            ui.seed_screenshot_state();
        }
        ui
    }

    /// Mark the mobile offline fallback as untrusted so it cannot restore or
    /// accept a session over the shared loopback endpoint.
    pub fn set_backend_unavailable(&self, unavailable: bool) {
        self.app.set_backend_unavailable(unavailable);
    }

    /// Persist the on-device preferences. A failure is non-fatal: the choice
    /// still applies for this session.
    fn save_prefs(&self) {
        let _ = self.prefs_store.save(&self.prefs);
    }

    /// Rebuild the app against `raw_url` and persist the choice. The old
    /// session and E2E key are discarded so they never cross servers.
    pub fn switch_backend(&mut self, raw_url: &str) -> Result<(), String> {
        let trimmed = raw_url.trim();
        let url = if trimmed.is_empty() {
            crate::platform::default_backend_url()
        } else {
            trimmed.to_string()
        };
        let backend = crate::backend::build_default_backend(&url).map_err(|e| e.to_string())?;
        let old = Arc::clone(&self.app);
        old.stop_auto_refresh();
        old.forget_local_identity();
        let app = Arc::new(PinpointApp::new(backend, None));
        #[cfg(target_os = "android")]
        crate::platform::register_android_app(Arc::downgrade(&app));
        PinpointApp::start_auto_refresh(Arc::clone(&app));
        self.app = app;
        self.session_restore_attempted = false;
        self.account.sessions_requested = false;
        self.auth.login_password.clear();
        self.auth.login_totp.clear();
        self.account.mfa_code.clear();
        self.account.name.clear();
        self.prefs.server_url = if url == crate::platform::default_backend_url() {
            String::new()
        } else {
            url.clone()
        };
        self.save_prefs();
        self.server.url_input = url;
        self.server.error = None;
        self.app.set_screen(crate::app::CurrentScreen::Login);
        Ok(())
    }

    /// Focus the map on a coordinate, marking the viewport initialized so the
    /// first render does not overwrite it with the default/demo centre.
    pub(crate) fn focus_map_at(&mut self, latitude: f64, longitude: f64) {
        self.app.set_screen(CurrentScreen::Map);
        let data = self.app.data();
        let mut data = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.map_center_lat = latitude;
        data.map_center_lon = longitude;
        data.map_zoom = 15;
    }

    /// Centre the map on a coordinate without changing the zoom.
    pub(crate) fn center_map_at(&mut self, latitude: f64, longitude: f64) {
        self.app.set_screen(CurrentScreen::Map);
        let data = self.app.data();
        let mut data = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.map_center_lat = latitude;
        data.map_center_lon = longitude;
    }

    /// Apply an Android `pinpoint://` or `geo:` launch URI.
    pub fn apply_deep_link(&mut self, link: crate::mobile::MobileDeepLink) {
        match link {
            crate::mobile::MobileDeepLink::Geo {
                latitude,
                longitude,
                ..
            } => {
                self.focus_map_at(latitude, longitude);
            }
            crate::mobile::MobileDeepLink::Screen(screen) => self.app.set_screen(screen),
            crate::mobile::MobileDeepLink::Kiosk { token } => {
                self.app.set_screen(CurrentScreen::Kiosk);
                if let Some(token) = token {
                    self.kiosk.token_input = token;
                }
            }
        }
    }

    /// Compatibility constructor for the concrete REST client.
    pub fn new_rest(
        api_client: Arc<crate::api::ApiClient>,
        screenshot_path: Option<String>,
    ) -> Self {
        Self::new(api_client as DynBackend, screenshot_path)
    }

    pub fn set_offline_mode(&mut self, offline: bool) {
        self.app.set_offline_mode(offline);
    }

    /// True when the process was started with `--screenshot`.
    pub fn screenshot_mode(&self) -> bool {
        self.app.screenshot_mode()
    }

    /// Share plain text: the Android system share sheet, or the clipboard on
    /// desktop. Used for `geo:` links and kiosk deep links.
    pub(crate) fn share_text(&mut self, ctx: &egui::Context, text: &str) {
        #[cfg(target_os = "android")]
        {
            let _ = ctx;
            if let Err(error) = crate::platform::share_text(text) {
                self.app
                    .set_error(Some(format!("Could not open the share sheet: {error}")));
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            match crash_dialog::copy_to_clipboard(ctx, text) {
                Ok(()) => self
                    .app
                    .set_notice(Some("Link copied to the clipboard.".to_string())),
                Err(error) => self
                    .app
                    .set_error(Some(format!("Could not copy the link: {error}"))),
            }
        }
    }

    pub fn set_screen(&mut self, screen: CurrentScreen) {
        self.app.set_screen(screen);
    }

    /// Touch/narrow layout: always on phones, below 820 pt on desktop.
    fn is_compact(ctx: &egui::Context) -> bool {
        cfg!(any(target_os = "android", target_os = "ios"))
            || !is_wide_width(ctx.screen_rect().width())
    }

    /// True while the one-time recovery-code modal is on screen.
    pub(crate) fn recovery_code_visible(&self) -> bool {
        self.app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recovery_code
            .is_some()
    }

    fn spawn_action(&mut self, action: PendingAction, ctx: &egui::Context) {
        let app = Arc::clone(&self.app);
        let note_saved = Arc::clone(&self.today.saved);
        let restore_draft = Arc::clone(&self.messages.draft_restore);
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            actions::run(&app, &note_saved, &restore_draft, action).await;
            repaint.request_repaint();
        });
        ctx.request_repaint();
    }
}

impl PinpointAppUI {
    /// Re-lock when the app comes back from the background, so a borrowed or
    /// unlocked phone cannot see cached locations.
    fn update_focus_lock(&mut self, ctx: &egui::Context) {
        if !self.pin.enabled {
            return;
        }
        if !ctx.input(|i| i.focused) {
            self.pin.armed = true;
        } else if self.pin.armed {
            self.pin.armed = false;
            if !self.pin.locked {
                self.pin.locked = true;
                self.pin.input.clear();
                self.pin.error = None;
                self.pin.focus_requested = true;
                self.pin.biometric_auto_prompted = false;
                tracing::info!("app lock: re-locked after returning to the foreground");
            }
        }
    }
}

impl PinpointAppUI {
    /// Any visible modal sheet that should isolate the page behind it.
    fn sheet_gate_active(&self, ctx: &egui::Context) -> bool {
        let on_map = self.app.current_screen() == CurrentScreen::Map;
        let compact = Self::is_compact(ctx);
        sheet_input_blocked(
            self.sharing.sheet.is_some(),
            on_map && self.route_planner.plan.open,
            on_map && compact && self.shell.selected_place.is_some(),
            on_map && compact && self.shell.publish_open,
        )
    }
}

impl eframe::App for PinpointAppUI {
    /// Everything egui lays out (panels, dialogs, floating controls) goes inside the
    /// window with its edges taken off.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let system_top = if cfg!(any(target_os = "android", target_os = "ios")) {
            layout::PHONE_STATUS_BAR
        } else {
            0.0
        };
        if let Some(screen) = raw_input.screen_rect {
            raw_input.screen_rect = Some(layout::safe_rect(
                screen,
                self.prefs.edge_permille,
                system_top,
            ));
        }
    }

    /// The colour of the free band round the edges.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::bg_col().to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_frame(ctx) {
            return;
        }
        self.tick_background(ctx);
        if self.capture_screenshot(ctx) {
            return;
        }
        let compact = Self::is_compact(ctx);
        let auth_screen = matches!(
            self.app.current_screen(),
            CurrentScreen::Login | CurrentScreen::Register
        );
        self.draw_chrome(ctx, compact, auth_screen);
        self.draw_central_panel(ctx, compact);
        self.draw_overlays(ctx);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod central_margin_tests;
