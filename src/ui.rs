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
pub(crate) mod crash_dialog;
pub(crate) mod emergency;
pub(crate) mod friends;
pub(crate) mod keychain_gate;
pub(crate) mod kiosk;
pub(crate) mod live_strip;
pub(crate) mod map;
pub(crate) mod messages;
pub(crate) mod phone_tabs;
pub(crate) mod place_watch;
pub(crate) mod places;
pub(crate) mod profile;
pub(crate) mod qr;
pub(crate) mod route;
pub(crate) mod share_sheet;
pub(crate) mod sharing;
mod state;
pub(crate) mod theme;
pub(crate) mod today;
pub(crate) mod track_card;
pub(crate) mod trips;

use crate::app::{CurrentScreen, PinpointApp};
use crate::backend::DynBackend;
use crate::i18n::{self, key, Lang};
use crash_dialog::CrashDialog;
use eframe::egui::{self, Align, RichText};
use std::sync::Arc;
use tokio::runtime::Runtime;

/// Desktop width (pt) at which the drawer moves from a bottom sheet to a
/// right-hand side panel.
const WIDE_LAYOUT_MIN_WIDTH: f32 = 820.0;

/// Below this width the open drawer overlays the map instead of reserving
/// 380 pt. The map screen needs 300 pt for details + 320 pt for the map +
/// 24 pt gap, so a 380 pt panel leaves too little room below 1100 pt.
const DRAWER_OVERLAY_MAX_WIDTH: f32 = 1100.0;

fn is_wide_width(width: f32) -> bool {
    width >= WIDE_LAYOUT_MIN_WIDTH
}

/// Side margin of the central panel. Phone screens other than the map keep a
/// 16 pt gutter, so headings and cards share one left edge. The map stays
/// full bleed, and desktop keeps its own layout.
fn central_margin(compact: bool, on_map: bool) -> egui::Margin {
    if compact && !on_map {
        egui::Margin::symmetric(16, 0)
    } else {
        egui::Margin::same(0)
    }
}

fn drawer_overlays_map(width: f32) -> bool {
    width < DRAWER_OVERLAY_MAX_WIDTH
}

/// A click left of the overlay panel dismisses it; clicks on the panel do not.
fn overlay_click_dismisses(click: Option<egui::Pos2>, panel_left: f32) -> bool {
    matches!(click, Some(pos) if pos.x < panel_left)
}

/// Bottom-sheet height used by the compact "More" drawer.
fn compact_nav_height(screen_height: f32) -> f32 {
    (screen_height * 0.82).clamp(320.0, 520.0)
}

/// A tap above the compact bottom sheet dismisses it; taps on the sheet do not.
fn sheet_click_dismisses(click: Option<egui::Pos2>, panel_top: f32) -> bool {
    matches!(click, Some(pos) if pos.y < panel_top)
}

/// Any modal sheet blocks pointer input to the page behind it.
fn sheet_input_blocked(share: bool, route: bool, place: bool, publish: bool) -> bool {
    share || route || place || publish
}

/// Scroll is consumed only where the gate is the hovered layer, so a sheet
/// above it can still scroll its own content.
fn gate_consumes_scroll(modal_open: bool, gate_hovered: bool) -> bool {
    modal_open && gate_hovered
}

fn sheet_gate_sense() -> egui::Sense {
    egui::Sense::click_and_drag().difference(egui::Sense::focusable_noninteractive())
}

/// Transparent full-screen gate below the foreground sheets; it consumes map
/// clicks, drags and wheel scroll without dimming the page.
fn draw_sheet_input_gate(ctx: &egui::Context) {
    egui::Area::new(egui::Id::new("sheet_input_gate"))
        .order(egui::Order::Middle)
        .fixed_pos(ctx.screen_rect().min)
        // Click and drag without FOCUSABLE: the gate blocks the page behind it
        // but stays out of the Tab chain.
        .sense(sheet_gate_sense())
        .show(ctx, |ui| {
            let (_, response) =
                ui.allocate_exact_size(ctx.screen_rect().size(), sheet_gate_sense());
            if gate_consumes_scroll(true, response.hovered()) {
                ui.input_mut(|input| {
                    input.raw_scroll_delta = egui::Vec2::ZERO;
                    input.smooth_scroll_delta = egui::Vec2::ZERO;
                });
            }
        });
}

fn is_sheet_layer(layer: egui::LayerId) -> bool {
    matches!(layer.order, egui::Order::Middle | egui::Order::Foreground)
}

/// Keep keyboard focus on the open sheet while the gate is active. egui has no
/// modal focus lock, so the sheet's layer is registered as modal and focus that
/// escapes to the page is sent back to the last control inside the sheet.
fn sheet_focus_guard(ctx: &egui::Context, active: bool, last: &mut Option<egui::Id>) {
    if !active {
        *last = None;
        return;
    }
    let focused = ctx.memory(|memory| memory.focused());
    let layer_of = |id| ctx.read_response(id).map(|response| response.layer_id);
    let focused_layer = focused.and_then(layer_of);
    let last_layer = last.and_then(layer_of);
    let modal_layer = focused_layer
        .filter(|layer| is_sheet_layer(*layer))
        .or_else(|| last_layer.filter(|layer| is_sheet_layer(*layer)));
    if let Some(layer) = modal_layer {
        ctx.memory_mut(|memory| memory.set_modal_layer(layer));
    }
    match focused_layer {
        Some(layer) if is_sheet_layer(layer) => *last = focused,
        // Tab past the last control clears focus so it can wrap within the
        // modal layer; none must not be restored or the last control traps it.
        None => {}
        _ => {
            if let Some(target) = *last {
                ctx.memory_mut(|memory| memory.request_focus(target));
            }
        }
    }
}

/// Plain state changes requested by one frame of the "More" drawer.
#[derive(Debug, Default, PartialEq, Eq)]
struct DrawerChanges {
    screen: Option<CurrentScreen>,
    lang: Option<Lang>,
    publish_open: Option<bool>,
    refresh: bool,
    close: bool,
}

/// Escape dismisses a surface unless a dialog or sheet above it owns the
/// keyboard.
fn escape_dismisses(escape: bool, blocked: bool) -> bool {
    escape && !blocked
}

fn drawer_changes(
    chosen: Option<CurrentScreen>,
    chosen_lang: Option<Lang>,
    publish: bool,
    refresh: bool,
    compact: bool,
) -> DrawerChanges {
    let mut changes = DrawerChanges {
        screen: chosen,
        lang: chosen_lang,
        ..Default::default()
    };
    changes.close = changes.screen.is_some();
    if publish {
        changes.screen = Some(CurrentScreen::Map);
        // The sheet flag only feeds the compact map; desktop already shows the
        // publish card in the map details column.
        changes.publish_open = Some(compact);
        changes.close = true;
    }
    if refresh {
        changes.refresh = true;
        changes.close = true;
    }
    changes
}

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
    PublishLocation {
        lat: f64,
        lon: f64,
        accuracy: f64,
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
    },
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

    /// Give `--screenshot` a deterministic native map instead of the login
    /// screen. Uses example data only; no session or backend call.
    fn seed_screenshot_state(&mut self) {
        // A screenshot artifact should show real tiles when the local backend
        // is reachable; `main` still sets offline mode for normal launches.
        self.set_offline_mode(false);
        let now = chrono::Utc::now().to_rfc3339();
        let data = self.app.data();
        let mut data = data.lock().unwrap();
        data.user = Some(crate::models::User {
            id: 1,
            username: "demo-user".into(),
            account_nonce: String::new(),
            email: "demo@example.invalid".into(),
            full_name: "Demo User".into(),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".into(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
        });
        data.locations = vec![
            crate::models::FriendLocation {
                user_id: 2,
                user_name: "Sam".into(),
                latitude: 47.0245,
                longitude: 28.8322,
                precision_level: "exact".into(),
                updated_at: now.clone(),
                accuracy: Some(10.0),
            },
            crate::models::FriendLocation {
                user_id: 3,
                user_name: "Mira".into(),
                latitude: 47.0055,
                longitude: 28.8500,
                precision_level: "approximate".into(),
                updated_at: now,
                accuracy: Some(800.0),
            },
        ];
        data.my_location = Some(crate::models::FriendLocation {
            user_id: 1,
            user_name: "Demo User".into(),
            latitude: 47.0105,
            longitude: 28.8638,
            precision_level: "exact".into(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            accuracy: Some(8.0),
        });
        data.map_center_lat = 47.0105;
        data.map_center_lon = 28.8638;
        data.map_zoom = 13;
        // Evidence hook: open the drawer for the wide/narrow screenshots.
        if std::env::var("PINPOINT_SCREENSHOT_DRAWER").is_ok() {
            self.shell.nav_open = true;
        }
        if std::env::var("PINPOINT_SCREENSHOT_ROUTE").is_ok() {
            self.route_planner.plan.origin =
                Some(route::RoutePoint::new(47.0245, 28.8322, "Sam (start)"));
            self.route_planner.plan.destination = Some(route::RoutePoint::new(
                47.0055,
                28.8500,
                "Mira (destination)",
            ));
            self.route_planner.plan.routes = vec![crate::osm::Route {
                points: vec![
                    (47.0245, 28.8322),
                    (47.0180, 28.8420),
                    (47.0110, 28.8460),
                    (47.0055, 28.8500),
                ],
                distance_m: 2800.0,
                duration_s: 480.0,
                steps: vec![
                    crate::osm::RouteStep {
                        text: "Head south-east on Bulevardul Grigore Vieru".into(),
                        distance_m: Some(600.0),
                        duration_s: Some(110.0),
                        location: None,
                    },
                    crate::osm::RouteStep {
                        text: "Continue on Strada București".into(),
                        distance_m: Some(1200.0),
                        duration_s: Some(190.0),
                        location: None,
                    },
                    crate::osm::RouteStep {
                        text: "Arrive at Mira's pin".into(),
                        distance_m: Some(1000.0),
                        duration_s: Some(180.0),
                        location: None,
                    },
                ],
                summary: "Bulevardul Grigore Vieru".into(),
                legs: vec![crate::osm::RouteLeg {
                    distance_m: 2800.0,
                    duration_s: 480.0,
                }],
            }];
            self.route_planner.plan.selected = 0;
            self.route_planner.plan.open = true;
            self.route_planner.plan.apply_selected(&mut data);
        }
        drop(data);
        self.app.set_screen(CurrentScreen::Map);
        // Evidence hook: seeded screenshots can target About.
        if std::env::var("PINPOINT_SCREENSHOT_SCREEN").as_deref() == Ok("about") {
            self.app.set_screen(CurrentScreen::About);
        }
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

    /// Record the check time, persist it, and start a GitHub releases check.
    /// Manual checks are always allowed; launch checks are throttled by
    /// [`crate::prefs::update_check_due`].
    fn request_update_check(&mut self, ctx: &egui::Context) {
        self.prefs.last_update_check_unix = crate::prefs::now_unix();
        self.prefs.last_update_check_version = crate::update::current_version().to_string();
        self.save_prefs();
        self.spawn_action(PendingAction::CheckForUpdates, ctx);
    }

    /// Dismiss the banner for one release tag; a later release shows it again.
    fn dismiss_update_banner(&mut self) {
        let tag = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            match &data.update_status {
                crate::update::UpdateStatus::Available { latest, .. } => latest.tag.clone(),
                _ => return,
            }
        };
        self.prefs.dismissed_update_tag = tag;
        self.save_prefs();
    }

    /// Non-blocking banner shown when a newer GitHub release exists. It is
    /// deliberately visible on every screen except About (which has its own
    /// update card) and remembers a per-release dismissal.
    fn draw_update_banner(&mut self, ui: &mut egui::Ui) {
        if self.app.current_screen() == CurrentScreen::About {
            return;
        }
        let latest = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            crate::update::banner_release(&data.update_status, &self.prefs.dismissed_update_tag)
                .cloned()
        };
        let Some(latest) = latest else { return };
        egui::Frame::new()
            .fill(theme::PANEL_2)
            .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Pinpoint {} is available (you have {}).",
                                latest.tag,
                                crate::update::current_version()
                            ))
                            .size(14.0)
                            .strong()
                            .color(theme::TEXT),
                        );
                        if cfg!(target_os = "android") {
                            if let Some(download) = latest.download_url() {
                                if ui.button("Download APK").clicked() {
                                    let _ = webbrowser::open(download);
                                }
                            }
                        }
                        if ui.button("What's new").clicked() {
                            self.app.set_screen(CurrentScreen::About);
                        }
                        if ui.button("Later").clicked() {
                            self.dismiss_update_banner();
                        }
                    });
                    let summary = crate::update::notes_plain(&latest.notes)
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if !summary.is_empty() {
                        theme::caption(ui, summary);
                    }
                });
            });
        ui.add_space(6.0);
    }

    /// Open the release-notes dialog once per available tag. Dismissing it
    /// stores the tag, so a later launch does not nag for the same release.
    fn maybe_open_update_dialog(&mut self) {
        let tag = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            crate::update::banner_release(&data.update_status, &self.prefs.dismissed_update_tag)
                .map(|latest| latest.tag.clone())
        };
        if let Some(tag) = tag {
            if self.updates.dialog_for.as_deref() != Some(tag.as_str()) {
                self.updates.dialog_for = Some(tag);
                self.updates.dialog_open = true;
            }
        }
    }

    fn draw_update_dialog(&mut self, ctx: &egui::Context) {
        if !self.updates.dialog_open {
            return;
        }
        let latest = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            match &data.update_status {
                crate::update::UpdateStatus::Available { latest, .. } => Some(latest.clone()),
                _ => None,
            }
        };
        let Some(latest) = latest else {
            self.updates.dialog_open = false;
            return;
        };
        // The dialog is topmost; Escape dismisses it like "Later" does.
        if escape_dismisses(ctx.input(|i| i.key_pressed(egui::Key::Escape)), false) {
            self.updates.dialog_open = false;
            self.dismiss_update_banner();
            self.updates.dialog_for = None;
            return;
        }
        let mut open = self.updates.dialog_open;
        let mut close_and_dismiss = false;
        egui::Window::new(format!("Pinpoint {} is available", latest.tag))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "You have {}. Here is what changed:",
                        crate::update::current_version()
                    ))
                    .size(12.0),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("update_dialog_notes")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(crate::update::notes_plain(&latest.notes)).size(12.0),
                        );
                    });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if cfg!(target_os = "android") {
                        if let Some(download) = latest.download_url() {
                            if theme::primary_button(ui, "Download APK").clicked() {
                                let _ = webbrowser::open(download);
                            }
                        }
                    }
                    if ui.button("Open release page").clicked() {
                        let _ = webbrowser::open(&latest.url);
                    }
                    if ui.button("Later").clicked() {
                        close_and_dismiss = true;
                    }
                });
                if cfg!(target_os = "android") {
                    if let Some(name) = latest.apk_name() {
                        let size = latest
                            .assets
                            .iter()
                            .find(|asset| asset.name == name)
                            .map(|asset| asset.size)
                            .unwrap_or(0);
                        ui.label(
                            RichText::new(format!(
                                "{name} · {:.1} MB · direct download",
                                size as f64 / 1_048_576.0
                            ))
                            .size(10.0)
                            .color(theme::MUTED),
                        );
                    }
                }
            });
        self.updates.dialog_open = open && !close_and_dismiss;
        if close_and_dismiss || !self.updates.dialog_open {
            self.dismiss_update_banner();
            self.updates.dialog_for = None;
        }
    }

    /// Focus the map on a coordinate, marking the viewport initialized so the
    /// first render does not overwrite it with the default/demo centre.
    pub(crate) fn focus_map_at(&mut self, latitude: f64, longitude: f64) {
        self.app.set_screen(CurrentScreen::Map);
        let data = self.app.data();
        let mut data = data.lock().unwrap();
        data.map_center_lat = latitude;
        data.map_center_lon = longitude;
        data.map_zoom = 15;
    }

    /// Centre the map on a coordinate without changing the zoom.
    pub(crate) fn center_map_at(&mut self, latitude: f64, longitude: f64) {
        self.app.set_screen(CurrentScreen::Map);
        let data = self.app.data();
        let mut data = data.lock().unwrap();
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
        self.app.data().lock().unwrap().recovery_code.is_some()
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

    fn draw_header_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let signed_in = self.app.is_signed_in();
        let lang = self.lang;

        if Self::is_compact(ctx) {
            // Android/iOS status bar sits over the window; leave a safe inset.
            ui.add_space(28.0);
            if self.app.current_screen() == CurrentScreen::Map {
                // The phone map puts account actions beside search, not in a
                // separate header row. Keep offline/error/loading visible.
                self.draw_compact_status(ui, lang);
                ui.add_space(6.0);
                return;
            }
            let auth_screen = matches!(
                self.app.current_screen(),
                CurrentScreen::Login | CurrentScreen::Register
            );
            let mut back = false;
            let mut nav_open = self.shell.nav_open;
            let mut sign_in = false;
            let avatar_name = self
                .app
                .data()
                .lock()
                .unwrap()
                .user
                .as_ref()
                .map(|user| user.full_name.clone());
            ui.horizontal(|ui| {
                // Signed in, the lead is the avatar that opens the menu with
                // Account; signed out, it stays the plain menu button.
                let lead_clicked = if auth_screen {
                    ui.add(egui::Button::new("←").min_size(egui::vec2(44.0, 44.0)))
                        .clicked()
                } else if signed_in {
                    phone_tabs::avatar_button(ui, avatar_name.as_deref()).clicked()
                } else {
                    ui.add(egui::Button::new("☰").min_size(egui::vec2(44.0, 44.0)))
                        .clicked()
                };
                if lead_clicked {
                    if auth_screen {
                        back = true;
                    } else {
                        nav_open = !nav_open;
                    }
                }
                // Compact wordmark: the desktop one is too tall for a phone row.
                ui.label(
                    RichText::new("Pinpoint")
                        .size(18.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    // Signed in, Sign out lives in the More menu behind the
                    // avatar, not in every header.
                    if !auth_screen
                        && !signed_in
                        && theme::primary_button(ui, i18n::t(lang, key::SIGN_IN)).clicked()
                    {
                        sign_in = true;
                    }
                });
            });
            self.shell.nav_open = nav_open;
            if back {
                self.app.set_screen(CurrentScreen::Map);
            }
            if sign_in {
                self.app.set_screen(CurrentScreen::Login);
            }
            self.draw_compact_status(ui, lang);
            ui.add_space(6.0);
            return;
        }

        ui.horizontal(|ui| {
            theme::wordmark(ui);
            if self.app.is_offline_mode() {
                ui.label(
                    RichText::new(i18n::t(lang, key::OFFLINE_MODE))
                        .size(11.0)
                        .strong()
                        .color(theme::ACCENT),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if self.app.is_loading() {
                    ui.spinner();
                }
                // Language picker (works for every registered language).
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(self.lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::all() {
                            if ui
                                .selectable_label(self.lang == *l, l.native_name())
                                .clicked()
                            {
                                self.lang = *l;
                            }
                        }
                    });
                if signed_in {
                    if ui.button(i18n::t(lang, key::SIGN_OUT)).clicked() {
                        self.spawn_action(PendingAction::Logout, ctx);
                    }
                    if let Some(user) = &self.app.data().lock().unwrap().user {
                        egui::Frame::new()
                            .fill(theme::PANEL_2)
                            .stroke(egui::Stroke::new(1.0_f32, theme::BORDER))
                            .corner_radius(egui::CornerRadius::same(18))
                            .inner_margin(egui::Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&user.email).size(12.0).color(theme::MUTED));
                            });
                    }
                } else {
                    if theme::primary_button(ui, i18n::t(lang, key::SIGN_IN)).clicked() {
                        self.app.set_screen(CurrentScreen::Login);
                    }
                    ui.label(
                        RichText::new("Private location sharing for trusted friends")
                            .size(12.0)
                            .color(theme::MUTED),
                    );
                }
            });
        });
        if let Some(notice) = self.app.notice_message() {
            ui.colored_label(theme::SUCCESS, notice);
        }
        if let Some(err) = self.app.error_message() {
            ui.colored_label(theme::DANGER, err);
        }
        ui.add_space(4.0);
    }

    /// Compact status line shared by the phone header and the map's search row.
    fn draw_compact_status(&self, ui: &mut egui::Ui, lang: Lang) {
        let offline = self.app.is_offline_mode();
        let status = self
            .app
            .error_message()
            .map(|text| (text, theme::DANGER))
            .or_else(|| self.app.notice_message().map(|text| (text, theme::SUCCESS)));
        if offline || status.is_some() || self.app.is_loading() {
            ui.horizontal_wrapped(|ui| {
                if self.app.is_loading() {
                    ui.spinner();
                }
                if offline {
                    ui.label(
                        RichText::new(i18n::t(lang, key::OFFLINE_MODE))
                            .size(11.0)
                            .strong()
                            .color(theme::ACCENT),
                    );
                }
                if let Some((text, color)) = status {
                    ui.colored_label(color, text);
                }
            });
        }
    }

    fn draw_main_toolbar(&mut self, ui: &mut egui::Ui) {
        if Self::is_compact(ui.ctx()) {
            return;
        }
        let lang = self.lang;
        let is_admin = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            data.user
                .as_ref()
                .map(|u| {
                    (u.role.eq_ignore_ascii_case("admin")
                        || u.role.eq_ignore_ascii_case("administrator"))
                        && u.is_active
                })
                .unwrap_or(false)
        };
        let screens = [
            (CurrentScreen::Map, key::MAP),
            (CurrentScreen::Today, "Today"),
            (CurrentScreen::Messages, "Messages"),
            (CurrentScreen::Friends, key::FRIENDS),
            (CurrentScreen::Sharing, key::SHARING),
            (CurrentScreen::Places, key::PLACES),
            (CurrentScreen::Bookmarks, key::SAVED),
            (CurrentScreen::Trips, key::TRIPS),
            (CurrentScreen::Emergency, key::EMERGENCY),
            (CurrentScreen::Profile, key::PROFILE),
            (CurrentScreen::Admin, key::ADMIN),
            (CurrentScreen::Kiosk, key::KIOSK),
            (CurrentScreen::ChangePassword, key::PASSWORD),
        ];
        ui.horizontal(|ui| {
            // Room for the "More" drawer button plus Refresh.
            let trailing_width = 190.0;
            let tabs_width = (ui.available_width() - trailing_width).max(240.0);
            ui.allocate_ui_with_layout(
                egui::vec2(tabs_width, 44.0),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("screen_tabs")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (screen, key_str) in screens {
                                    if screen == CurrentScreen::Admin && !is_admin {
                                        continue;
                                    }
                                    let selected = self.app.current_screen() == screen;
                                    if ui
                                        .add(egui::Button::selectable(
                                            selected,
                                            RichText::new(i18n::t(lang, key_str)).size(14.0),
                                        ))
                                        .clicked()
                                    {
                                        self.app.set_screen(screen);
                                    }
                                }
                            });
                        });
                },
            );
            if ui
                .add(egui::Button::selectable(
                    self.shell.nav_open,
                    RichText::new("More ☰").size(14.0),
                ))
                .clicked()
            {
                self.shell.nav_open = !self.shell.nav_open;
            }
            if ui.button(i18n::t(lang, key::REFRESH)).clicked() {
                let app = self.app.clone();
                let rt = Arc::new(Runtime::new().expect("tokio"));
                // Fire-and-forget refresh on a throwaway runtime thread.
                std::thread::spawn(move || {
                    rt.block_on(async move {
                        let _ = app.refresh_all().await;
                        let _ = app.refresh_my_location().await;
                        let _ = app.refresh_check_ins().await;
                        let _ = app.refresh_emergencies().await;
                    });
                });
            }
        });
        ui.add_space(6.0);
    }

    fn draw_sign_in_required(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, feature: &str) {
        let lang = self.lang;
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading(i18n::t(lang, key::SIGN_IN_REQUIRED));
            ui.add_space(16.0);
            ui.label(i18n::t(lang, key::SIGN_IN_TO_USE).replace("{feature}", feature));
            ui.add_space(24.0);
            theme::card(ui, |ui| {
                ui.label(i18n::t(lang, key::SIGN_IN));
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.auth.login_email)
                        .hint_text("Email")
                        .desired_width(250.0),
                );
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.auth.login_password)
                        .password(true)
                        .hint_text("Password")
                        .desired_width(250.0),
                );
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.auth.login_totp)
                        .hint_text("Authenticator code (if MFA is on)")
                        .desired_width(250.0),
                );
                ui.add_space(16.0);
                if ui.button(i18n::t(lang, key::SIGN_IN)).clicked()
                    && !self.auth.login_email.is_empty()
                    && !self.auth.login_password.is_empty()
                {
                    let email = self.auth.login_email.clone();
                    let password = std::mem::take(&mut self.auth.login_password);
                    let totp = {
                        let code = std::mem::take(&mut self.auth.login_totp);
                        let code = code.trim();
                        if code.is_empty() {
                            None
                        } else {
                            Some(code.to_string())
                        }
                    };
                    self.spawn_action(
                        PendingAction::Login {
                            email,
                            password,
                            totp,
                        },
                        ctx,
                    );
                }
                ui.add_space(8.0);
                ui.label(i18n::t(lang, key::OFFLINE_MAP_HINT));
                ui.add_space(8.0);
                if ui.button(i18n::t(lang, key::GO_TO_MAP)).clicked() {
                    self.app.set_screen(CurrentScreen::Map);
                }
            });
            ui.add_space(24.0);
        });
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

    #[cfg(target_os = "android")]
    fn tick_android_biometric(&mut self) {
        if !self.prefs.biometric_unlock {
            return;
        }
        if !self.pin.biometric_auto_prompted {
            self.pin.biometric_auto_prompted = true;
            if !crate::platform::biometric_supported() {
                self.prefs.biometric_unlock = false;
                self.save_prefs();
                self.pin.error = Some("Biometrics are unavailable here; use your PIN.".to_string());
                return;
            }
            let _ = crate::platform::start_biometric();
        }
        match crate::platform::poll_biometric() {
            crate::platform::BiometricStatus::Success => {
                self.pin.locked = false;
                self.pin.input.clear();
                self.pin.error = None;
                self.pin.retry_at = None;
                self.pin.biometric_auto_prompted = false;
                tracing::info!("app lock: unlocked with biometrics");
            }
            crate::platform::BiometricStatus::Failed => {
                if self.pin.error.is_none() {
                    self.pin.error = Some("Biometrics cancelled; use your PIN.".to_string());
                }
            }
            crate::platform::BiometricStatus::Unavailable => {
                self.prefs.biometric_unlock = false;
                self.save_prefs();
                self.pin.error = Some("Biometrics are unavailable here; use your PIN.".to_string());
            }
            _ => {}
        }
    }

    fn draw_lock_screen(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "android")]
        {
            self.tick_android_biometric();
            if !self.pin.locked {
                return;
            }
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.label(RichText::new("Pinpoint is locked").size(24.0).strong());
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Enter your on-device PIN to view locations.")
                            .size(13.0)
                            .color(theme::MUTED),
                    );
                    ui.add_space(20.0);
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.pin.input)
                            .password(true)
                            .char_limit(12)
                            .hint_text("PIN")
                            .desired_width(160.0),
                    );
                    if self.pin.focus_requested {
                        response.request_focus();
                        self.pin.focus_requested = false;
                    }
                    let submitted =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(10.0);
                    let retry_secs = self
                        .pin
                        .retry_at
                        .and_then(|at| at.checked_duration_since(std::time::Instant::now()))
                        .map(|d| d.as_secs() + 1)
                        .unwrap_or(0);
                    let can_try = retry_secs == 0 && !self.pin.input.is_empty();
                    if ui
                        .add_enabled(can_try, egui::Button::new("Unlock"))
                        .clicked()
                        || (submitted && can_try)
                    {
                        self.attempt_unlock();
                    }
                    if retry_secs > 0 {
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                        ui.label(
                            RichText::new(format!("Try again in {retry_secs}s."))
                                .size(12.0)
                                .color(theme::ACCENT),
                        );
                    } else if let Some(error) = &self.pin.error {
                        ui.label(RichText::new(error).size(12.0).color(theme::DANGER));
                    }
                    #[cfg(target_os = "android")]
                    if self.prefs.biometric_unlock && crate::platform::biometric_supported() {
                        ui.add_space(8.0);
                        if ui.button("Unlock with biometrics").clicked() {
                            self.pin.error = None;
                            self.pin.biometric_auto_prompted = true;
                            let _ = crate::platform::start_biometric();
                        }
                    }
                });
            });
    }

    fn attempt_unlock(&mut self) {
        let store = crate::app_lock::LockStore::default_location();
        match store.attempt(&self.pin.input) {
            crate::app_lock::LockAttempt::Unlocked => {
                self.pin.locked = false;
                self.pin.input.clear();
                self.pin.error = None;
                self.pin.retry_at = None;
                tracing::info!("app lock: unlocked");
            }
            crate::app_lock::LockAttempt::Wrong {
                failures,
                retry_after_ms,
            } => {
                let secs = retry_after_ms.div_ceil(1000);
                self.pin.retry_at = Some(
                    std::time::Instant::now() + std::time::Duration::from_millis(retry_after_ms),
                );
                self.pin.error = Some(if failures >= 3 {
                    format!("Wrong PIN ({secs}s lockout).")
                } else {
                    "Wrong PIN.".to_string()
                });
                self.pin.input.clear();
                self.pin.focus_requested = true;
            }
            crate::app_lock::LockAttempt::LockedOut { retry_after_ms } => {
                let secs = retry_after_ms.div_ceil(1000);
                self.pin.retry_at = Some(
                    std::time::Instant::now() + std::time::Duration::from_millis(retry_after_ms),
                );
                self.pin.error = Some(format!("Locked. Try again in {secs}s."));
                self.pin.input.clear();
                self.pin.focus_requested = true;
            }
        }
    }

    /// The "More" drawer: a bottom sheet on phones/narrow windows and a right
    /// side panel on wide desktop windows.
    fn draw_nav_drawer(&mut self, ctx: &egui::Context, compact: bool) {
        let modal_open = self.crash.dialog.is_some()
            || self.updates.dialog_open
            || self.sharing.sheet.is_some()
            || self.route_planner.plan.open
            || self.shell.publish_open
            || self.shell.selected_place.is_some()
            || self.recovery_code_visible();
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape_dismisses(escape, modal_open) {
            self.shell.nav_open = false;
            return;
        }
        let screen_width = ctx.screen_rect().width();
        let screen_height = ctx.screen_rect().height();
        let compact_height = compact_nav_height(screen_height);
        let click = ctx.input(|i| {
            if i.pointer.any_click() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if compact {
            if !modal_open && sheet_click_dismisses(click, screen_height - compact_height) {
                self.shell.nav_open = false;
                return;
            }
        } else if drawer_overlays_map(screen_width)
            && overlay_click_dismisses(click, screen_width - 380.0)
        {
            self.shell.nav_open = false;
            return;
        }
        let lang = self.lang;
        let current = self.app.current_screen();
        let signed_in = self.app.is_signed_in();
        let mut chosen: Option<CurrentScreen> = None;
        let mut chosen_lang: Option<Lang> = None;
        let mut publish_requested = false;
        let mut refresh_requested = false;
        let mut sign_out_requested = false;
        let (is_admin, update_available, unread_messages) = {
            let data = self.app.data();
            let data = data.lock().unwrap();
            let is_admin = data
                .user
                .as_ref()
                .map(|u| {
                    (u.role.eq_ignore_ascii_case("admin")
                        || u.role.eq_ignore_ascii_case("administrator"))
                        && u.is_active
                })
                .unwrap_or(false);
            (
                is_admin,
                data.update_status.is_available(),
                data.unread_messages,
            )
        };
        let frame = egui::Frame::NONE
            .fill(theme::PANEL)
            .inner_margin(egui::Margin::symmetric(12, 6));
        let mut draw = |ui: &mut egui::Ui| {
            if compact {
                let (handle, _) =
                    ui.allocate_exact_size(egui::vec2(42.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(handle, 2.0, theme::BORDER);
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("More").size(22.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("×").clicked() {
                        chosen = Some(current.clone());
                    }
                });
            });
            theme::caption(
                ui,
                if compact {
                    "Places, saved pins and settings. The tabs stay at the bottom."
                } else {
                    "Places, saved pins and settings."
                },
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let tile_width = (ui.available_width() - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    for (label, icon, primary, requested) in [
                        ("Publish", "+", true, &mut publish_requested),
                        ("Refresh", "↻", false, &mut refresh_requested),
                    ] {
                        let ink = if primary {
                            theme::ACCENT_INK
                        } else {
                            theme::TEXT
                        };
                        let button = egui::Button::new(
                            RichText::new(format!("{icon}\n{label}"))
                                .size(14.0)
                                .strong()
                                .color(ink),
                        )
                        .fill(if primary {
                            theme::ACCENT
                        } else {
                            theme::PANEL_2
                        })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if primary {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            },
                        ))
                        .corner_radius(egui::CornerRadius::same(14))
                        .min_size(egui::vec2(tile_width, 64.0));
                        if ui.add(button).clicked() {
                            *requested = true;
                        }
                    }
                });
                ui.add_space(8.0);
                let mut tools: Vec<(CurrentScreen, &str, &str)> = vec![
                    (CurrentScreen::Messages, "Messages", "M"),
                    (CurrentScreen::Places, "Places", "P"),
                    (CurrentScreen::Bookmarks, "Saved", "B"),
                    (CurrentScreen::Trips, "Trips", "T"),
                    (CurrentScreen::Emergency, "SOS", "!"),
                    (CurrentScreen::Profile, "Profile", "U"),
                    (
                        CurrentScreen::About,
                        if update_available {
                            "Update!"
                        } else {
                            "Updates"
                        },
                        "U",
                    ),
                    (CurrentScreen::Admin, "Admin", "A"),
                    (CurrentScreen::Kiosk, "Kiosk", "K"),
                    (CurrentScreen::ChangePassword, "Password", "PW"),
                ];
                if !is_admin {
                    tools.retain(|(screen, _, _)| *screen != CurrentScreen::Admin);
                }
                if compact {
                    // Chats is a tab on the phone, so the menu does not repeat it.
                    tools.retain(|(screen, _, _)| *screen != CurrentScreen::Messages);
                }
                egui::Grid::new("mobile_tools_grid")
                    .num_columns(2)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for (index, (screen, label, icon)) in tools.iter().enumerate() {
                            let selected = current == *screen;
                            let tile_label =
                                if *screen == CurrentScreen::Messages && unread_messages > 0 {
                                    format!("{icon}\n{label} ({unread_messages})")
                                } else {
                                    format!("{icon}\n{label}")
                                };
                            let button = egui::Button::new(
                                RichText::new(tile_label)
                                    .size(13.0)
                                    .strong()
                                    .color(if selected {
                                        theme::ACCENT_INK
                                    } else {
                                        theme::TEXT
                                    }),
                            )
                            .fill(if selected {
                                theme::ACCENT
                            } else {
                                theme::PANEL_2
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if selected {
                                    theme::ACCENT
                                } else {
                                    theme::BORDER
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(14))
                            .min_size(egui::vec2(tile_width, 66.0));
                            if ui.add(button).clicked() {
                                chosen = Some(screen.clone());
                            }
                            if index % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(8.0);
                if signed_in {
                    // Sign out sits apart from the tools, in the danger colour,
                    // so it is not hit by accident while reaching for a tile.
                    let sign_out_button = egui::Button::new(
                        RichText::new(i18n::t(lang, key::SIGN_OUT)).color(theme::DANGER),
                    )
                    .fill(theme::PANEL_2)
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER))
                    .min_size(egui::vec2(ui.available_width(), 44.0));
                    if ui.add(sign_out_button).clicked() {
                        sign_out_requested = true;
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Language").size(12.0));
                    egui::ComboBox::from_id_salt("mobile_lang")
                        .selected_text(lang.native_name())
                        .show_ui(ui, |ui| {
                            for l in Lang::all() {
                                if ui.selectable_label(lang == *l, l.native_name()).clicked() {
                                    chosen_lang = Some(*l);
                                }
                            }
                        });
                });
            });
        };
        if compact {
            egui::TopBottomPanel::bottom("mobile_nav")
                .resizable(false)
                .exact_height(compact_height)
                .frame(frame)
                .show(ctx, &mut draw);
        } else if drawer_overlays_map(screen_width) {
            egui::Area::new(egui::Id::new("desktop_nav_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(screen_width - 380.0, 0.0))
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.set_min_height(ctx.screen_rect().height());
                    frame.show(ui, |ui| draw(ui));
                });
        } else {
            egui::SidePanel::right("desktop_nav")
                .resizable(false)
                .exact_width(380.0)
                .frame(frame)
                .show(ctx, &mut draw);
        }
        let changes = drawer_changes(
            chosen,
            chosen_lang,
            publish_requested,
            refresh_requested,
            compact,
        );
        if let Some(screen) = changes.screen {
            self.app.set_screen(screen);
        }
        if let Some(lang) = changes.lang {
            self.lang = lang;
        }
        if let Some(publish_open) = changes.publish_open {
            self.shell.publish_open = publish_open;
            self.shell.publish_focus = publish_open;
        }
        if changes.close {
            self.shell.nav_open = false;
        }
        if changes.refresh {
            self.spawn_action(PendingAction::RefreshAll, ctx);
        }
        if sign_out_requested {
            self.spawn_action(PendingAction::Logout, ctx);
            self.shell.nav_open = false;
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_installed {
            self.theme_installed = true;
            theme::apply(ctx);
            // Live signals arrive on background threads; they wake the UI through this.
            let repaint_ctx = ctx.clone();
            self.app
                .set_repaint_hook(move || repaint_ctx.request_repaint());
        }
        #[cfg(target_os = "android")]
        store_android_context(ctx);
        // Nothing of the app is shown until the keychain is open (Linux only).
        if let Some(gate) = self.keychain_gate.as_mut() {
            if !gate.show(ctx, &self.app) {
                return;
            }
            self.keychain_gate = None;
        }
        if self.pin.enabled {
            self.update_focus_lock(ctx);
            if self.pin.locked {
                self.draw_lock_screen(ctx);
                return;
            }
        }
        if !self.app.is_signed_in() {
            self.account.delete_confirm.clear();
            self.account.delete_password.clear();
        }
        if !self.crash.checked {
            self.crash.checked = true;
            if let Some(stored) = crate::crash::pending_report() {
                self.crash.dialog = Some(CrashDialog::from_pending(stored));
            }
        }
        if !self.updates.check_started {
            self.updates.check_started = true;
            if self.prefs.update_check_on_launch
                && crate::prefs::update_check_due_for(
                    self.prefs.last_update_check_unix,
                    crate::prefs::now_unix(),
                    &self.prefs.last_update_check_version,
                    crate::update::current_version(),
                )
            {
                self.request_update_check(ctx);
            }
        }
        self.maybe_open_update_dialog();
        self.sync_route_results();
        self.tick_navigation();
        self.tick_track_recording(ctx);
        self.tick_place_alerts(ctx);
        if !self.session_restore_attempted {
            self.session_restore_attempted = true;
            if self.app.has_persisted_session() && !self.app.is_backend_unavailable() {
                self.spawn_action(PendingAction::RestorePersistedSession, ctx);
            }
        }
        #[cfg(target_os = "android")]
        if let Some(text) = crate::platform::take_shared_text() {
            if let Some(link) = crate::mobile::MobileDeepLink::parse_shared(&text) {
                tracing::info!(?link, "android: applied shared deep link");
                self.apply_deep_link(link);
            } else {
                tracing::warn!("android: shared text had no location or kiosk link");
                self.app.set_notice(Some(format!("Shared text: {text}")));
            }
        }
        if Self::is_compact(ctx) && self.shell.selected_place.is_none() {
            if let Some(place) = self.app.data().lock().unwrap().selected_place.clone() {
                self.shell.selected_place = Some(place);
            }
        }
        // Screenshot mode: request a real window capture once the first
        // frames have settled, then write it and close.
        if self.app.screenshot_mode() && !self.app.screenshot_taken() {
            self.app.increment_screenshot_counter();
            let frame = self.app.screenshot_counter();
            if frame == 121 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                ctx.request_repaint();
            } else if frame > 121 {
                let captured = ctx.input(|input| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Screenshot { image, .. } => Some(Arc::clone(image)),
                        _ => None,
                    })
                });
                if let Some(image) = captured {
                    if let Some(path) = self.app.screenshot_path().clone() {
                        let mut rgba = Vec::with_capacity(image.pixels.len().saturating_mul(4));
                        for pixel in &image.pixels {
                            rgba.extend_from_slice(&pixel.to_array());
                        }
                        if let Some(buffer) = image::RgbaImage::from_raw(
                            image.size[0] as u32,
                            image.size[1] as u32,
                            rgba,
                        ) {
                            let _ = buffer.save(&path);
                        }
                    }
                    self.app.set_screenshot_taken(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                if frame > 400 {
                    // A backend without readback support must not hang CI.
                    self.app.set_screenshot_taken(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                ctx.request_repaint();
            }
        }

        let compact = Self::is_compact(ctx);
        let auth_screen = matches!(
            self.app.current_screen(),
            CurrentScreen::Login | CurrentScreen::Register
        );
        if self.shell.nav_open {
            self.draw_nav_drawer(ctx, compact);
        }

        if compact && !auth_screen && !self.shell.nav_open {
            // Android 15 draws edge-to-edge; the bar reserves room for the
            // gesture navigation bar below its tabs.
            let unread = self.app.data().lock().unwrap().unread_messages;
            if let Some(screen) = phone_tabs::draw_tab_bar(ctx, &self.app.current_screen(), unread)
            {
                self.app.set_screen(screen);
            }
        }

        if self.sheet_gate_active(ctx) {
            draw_sheet_input_gate(ctx);
        }
        let on_map = self.app.current_screen() == CurrentScreen::Map;
        let panel = if compact {
            egui::CentralPanel::default().frame(
                egui::Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(central_margin(compact, on_map)),
            )
        } else {
            egui::CentralPanel::default()
        };
        panel.show(ctx, |ui| {
            self.draw_header_bar(ui, ctx);
            self.draw_update_banner(ui);
            // The People tab holds Friends and Sharing; the switch moves
            // between them without a bottom tab of its own.
            if compact
                && matches!(
                    self.app.current_screen(),
                    CurrentScreen::Friends | CurrentScreen::Sharing
                )
            {
                let current = self.app.current_screen();
                if let Some(screen) = phone_tabs::draw_people_switch(ui, &current) {
                    self.app.set_screen(screen);
                }
            }
            let auth_screen = matches!(
                self.app.current_screen(),
                CurrentScreen::Login | CurrentScreen::Register
            );
            let forced_password = self.app.current_screen() == CurrentScreen::ChangePassword
                && self.app.data().lock().unwrap().must_change_password;
            if !auth_screen && !forced_password {
                self.draw_main_toolbar(ui);
            }

            match self.app.current_screen() {
                CurrentScreen::Map => {
                    self.draw_map_screen(ui, ctx);
                }
                CurrentScreen::Today => {
                    if self.app.is_signed_in() {
                        self.draw_today_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Today");
                    }
                }
                CurrentScreen::Messages => {
                    if self.app.is_signed_in() {
                        self.draw_messages_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Messages");
                    }
                }
                CurrentScreen::Login => self.draw_login_form(ui, ctx),
                CurrentScreen::Register => self.draw_register(ui, ctx),
                CurrentScreen::Places => self.draw_places_screen(ui, ctx),
                CurrentScreen::Bookmarks => self.draw_bookmarks_screen(ui, ctx),
                CurrentScreen::Trips => {
                    if self.app.is_signed_in() {
                        self.draw_trips_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Trips");
                    }
                }
                CurrentScreen::Emergency => {
                    if self.app.is_signed_in() {
                        self.draw_emergency_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Emergency");
                    }
                }
                CurrentScreen::Profile => {
                    if self.app.is_signed_in() {
                        self.draw_profile_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Profile");
                    }
                }
                CurrentScreen::About => self.draw_about_screen(ui, ctx),
                CurrentScreen::Friends => {
                    if self.app.is_signed_in() {
                        self.draw_friends_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Friends");
                    }
                }
                CurrentScreen::Sharing => {
                    if self.app.is_signed_in() {
                        self.draw_sharing_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Sharing");
                    }
                }
                CurrentScreen::Admin => {
                    if self.app.is_signed_in() {
                        self.draw_admin_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Admin");
                    }
                }
                CurrentScreen::Kiosk => {
                    self.draw_kiosk_screen(ui, ctx);
                }
                CurrentScreen::ChangePassword => {
                    if self.app.is_signed_in() {
                        self.draw_change_password_screen(ui, ctx);
                    } else {
                        self.draw_sign_in_required(ui, ctx, "Change Password");
                    }
                }
            }
        });

        self.draw_share_sheet(ctx);
        self.draw_recovery_code(ctx);
        self.draw_crash_dialog(ctx);
        self.draw_update_dialog(ctx);
        let gate_active = self.sheet_gate_active(ctx);
        sheet_focus_guard(ctx, gate_active, &mut self.shell.sheet_focus_guard);

        // Request repaint for animation/screenshot
        if self.app.screenshot_mode() && !self.app.screenshot_taken() {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod central_margin_tests;
