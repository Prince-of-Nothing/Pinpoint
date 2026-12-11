//! Per-feature UI state. `PinpointAppUI` owns one value of each struct here, so
//! a screen's inputs and flags live beside that screen's code. Fields are
//! `pub(super)`: only the `ui` module tree reads and writes them.

use super::crash_dialog::CrashDialog;
use super::route::RoutePlan;
use super::share_sheet;
use super::track_card;
use eframe::egui;
use std::sync::Arc;
use std::sync::Mutex;

/// State for the Admin group. See `PinpointAppUI`.
pub(super) struct AdminState {
    // Admin screen
    pub(super) search_query: String,
    pub(super) tab: String,
    pub(super) loaded: bool,
    pub(super) diag_filter: String,
    pub(super) reset_password: String,
    pub(super) reset_mfa: bool,
    pub(super) new_email: String,
    pub(super) new_name: String,
    pub(super) new_role: String,
    pub(super) new_password: String,
}

impl Default for AdminState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            tab: "overview".to_string(),
            loaded: false,
            diag_filter: String::new(),
            reset_password: String::new(),
            reset_mfa: false,
            new_email: String::new(),
            new_name: String::new(),
            new_role: "resident".to_string(),
            new_password: String::new(),
        }
    }
}

/// State for the Kiosk group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct KioskState {
    // Kiosk screen state
    pub(super) token_input: String,
    pub(super) note_input: String,
    pub(super) consent_accepted: bool,
}

/// State for the Pin group. See `PinpointAppUI`.
pub(super) struct PinLockState {
    // On-device PIN app lock
    pub(super) enabled: bool,
    pub(super) locked: bool,
    pub(super) armed: bool,
    pub(super) input: String,
    pub(super) error: Option<String>,
    pub(super) retry_at: Option<std::time::Instant>,
    pub(super) focus_requested: bool,
    pub(super) setup: String,
    pub(super) setup_confirm: String,
    pub(super) biometric_auto_prompted: bool,
}

impl PinLockState {
    /// Built from the stored lock settings in `PinpointAppUI::new`: a configured
    /// lock starts locked, with focus on the PIN field.
    pub(super) fn new(enabled: bool, retry_at: Option<std::time::Instant>) -> Self {
        Self {
            enabled,
            locked: enabled,
            armed: false,
            input: String::new(),
            error: None,
            retry_at,
            focus_requested: enabled,
            setup: String::new(),
            setup_confirm: String::new(),
            biometric_auto_prompted: false,
        }
    }
}

/// State for the Crash group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct CrashState {
    // Crash reporting
    pub(super) dialog: Option<CrashDialog>,
    pub(super) checked: bool,
}

/// State for the Tracks group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct TrackState {
    // Tracks: GPS recording on this device (see src/tracks.rs)
    pub(super) recorder: crate::tracks::TrackRecorder,
    pub(super) name: String,
    pub(super) last_fix: Option<std::time::Instant>,
    pub(super) confirm_discard: bool,
    pub(super) confirm_delete: Option<String>,
    /// Summaries kept between frames; see `track_card::TrackCache`.
    pub(super) cache: track_card::TrackCache,
    pub(super) selected: Option<String>,
    pub(super) import_text: String,
}

/// State for the Bookmarks group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct BookmarkState {
    // Bookmarks
    pub(super) name: String,
    pub(super) lat: String,
    pub(super) lon: String,
    pub(super) import_text: String,
}

/// State for the Sharing group. See `PinpointAppUI`.
pub(super) struct SharingState {
    // Sharing screen
    pub(super) direction: String,
    pub(super) precision: String,
    pub(super) duration: String,
    pub(super) selected_friendship: Option<i64>,
    // Per-friend sharing sheet
    pub(super) sheet: Option<share_sheet::ShareSheet>,
}

impl Default for SharingState {
    fn default() -> Self {
        Self {
            direction: "to_friend".to_string(),
            precision: "exact".to_string(),
            duration: String::new(),
            selected_friendship: None,
            sheet: None,
        }
    }
}

/// State for the Friends group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct FriendsState {
    // Friends screen
    pub(super) handle: String,
    /// Nicknames on this device, read once and refreshed after each save.
    pub(super) nickname_cache: Option<std::collections::BTreeMap<i64, String>>,
    /// The friend whose nickname is being edited, and the text typed so far.
    pub(super) nickname_target: Option<i64>,
    pub(super) nickname_draft: String,
}

/// State for the Messages group. See `PinpointAppUI`.
pub(super) struct MessagesState {
    // E2E messages
    pub(super) selected: Option<i64>,
    /// The composer's text for the open chat.
    pub(super) draft: String,
    /// Unsent text for each friend. A chat's draft never shows in another chat.
    pub(super) drafts: std::collections::HashMap<i64, String>,
    /// The account the drafts belong to. Drafts are dropped when another account
    /// opens the messages screen.
    pub(super) drafts_owner: Option<i64>,
    /// Ask the composer for focus once after a chat is opened and loaded.
    pub(super) focus_composer: bool,
    /// Text of a failed send, with the friend it was sent to. It goes back to that
    /// friend's chat, not to whichever chat is open now.
    pub(super) draft_restore: Arc<Mutex<Option<(i64, String)>>>,
    pub(super) loaded: bool,
    pub(super) poll_at: Option<std::time::Instant>,
    /// Message refreshes from live signals already seen by the messages screen (ADR 0030).
    pub(super) seen_refreshes: u64,
}

impl Default for MessagesState {
    fn default() -> Self {
        Self {
            selected: None,
            draft: String::new(),
            drafts: std::collections::HashMap::new(),
            drafts_owner: None,
            focus_composer: false,
            draft_restore: Arc::new(Mutex::new(None)),
            loaded: false,
            poll_at: None,
            seen_refreshes: 0,
        }
    }
}

/// State for the Map_view group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct MapViewState {
    // Map screen: persistent publish inputs (a fresh String every frame
    // would swallow typing)
    pub(super) publish_lat: String,
    pub(super) publish_lon: String,
    // Search query input (results live in AppData)
    pub(super) search_query: String,
    /// First map view asked for location; a grant retries the fix once.
    pub(super) location_prompted: bool,
    pub(super) location_pending: bool,
    /// Locate was pressed and stays on: fixes keep coming (see `ui/map.rs`).
    pub(super) follow_me: bool,
    pub(super) last_follow_fix: Option<std::time::Instant>,
    /// Last point reported by the Android MapLibre WebView bridge.
    pub(super) webview_click: Option<(f64, f64)>,
}

/// State for the Shell group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct ShellState {
    /// Last keyboard focus inside a modal sheet; restored if focus escapes.
    pub(super) sheet_focus_guard: Option<egui::Id>,
    // Mobile shell
    pub(super) nav_open: bool,
    pub(super) publish_open: bool,
    /// Ask the compact publish sheet's close control for focus once.
    pub(super) publish_focus: bool,
    pub(super) selected_place: Option<crate::osm::SearchPlace>,
    /// Ask the compact place sheet's close control for focus once.
    pub(super) place_focus: bool,
}

/// State for the Route_planner group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct RoutePlannerState {
    // Route planner
    pub(super) plan: RoutePlan,
    pub(super) result_seq: u64,
    pub(super) nav_last_fix: Option<std::time::Instant>,
    pub(super) nav_gps_warned: bool,
}

/// State for the Account group. See `PinpointAppUI`.
pub(super) struct AccountState {
    // Profile
    pub(super) name: String,
    pub(super) diagnostic_category: String,
    pub(super) diagnostic_message: String,
    pub(super) sessions_requested: bool,
    // MFA
    pub(super) mfa_code: String,
    // Email change: the request form and the code step
    pub(super) email_status_requested: bool,
    pub(super) email_new: String,
    pub(super) email_password: String,
    pub(super) email_totp: String,
    pub(super) email_code: String,
    // Password screen
    pub(super) password_current: String,
    pub(super) password_new: String,
    pub(super) password_confirm: String,
    // Account deletion
    pub(super) delete_confirm: String,
    pub(super) delete_password: String,
}

impl Default for AccountState {
    fn default() -> Self {
        Self {
            name: String::new(),
            diagnostic_category: "map".to_string(),
            diagnostic_message: String::new(),
            sessions_requested: false,
            mfa_code: String::new(),
            email_status_requested: false,
            email_new: String::new(),
            email_password: String::new(),
            email_totp: String::new(),
            email_code: String::new(),
            password_current: String::new(),
            password_new: String::new(),
            password_confirm: String::new(),
            delete_confirm: String::new(),
            delete_password: String::new(),
        }
    }
}

/// State for the Auth group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct AuthState {
    // Sign-in / sign-up form state
    pub(super) login_email: String,
    pub(super) login_password: String,
    pub(super) login_totp: String,
    pub(super) show_recover_form: bool,
    pub(super) recover_code_input: String,
    pub(super) register_email: String,
    pub(super) register_password: String,
    pub(super) register_full_name: String,
    /// Debounce the anonymous button so a double tap cannot create two accounts.
    pub(super) anonymous_busy_until: Option<std::time::Instant>,
}

/// State for the Today group. See `PinpointAppUI`.
pub(super) struct TodayState {
    // Today screen: private notes composer
    pub(super) label: String,
    pub(super) message: String,
    /// Draft of the last note the server confirmed, so the composer clears
    /// only after the POST succeeds (and only if it was not edited since).
    pub(super) saved: Arc<Mutex<Option<(String, String)>>>,
}

impl Default for TodayState {
    fn default() -> Self {
        Self {
            label: String::new(),
            message: String::new(),
            saved: Arc::new(Mutex::new(None)),
        }
    }
}

/// State for the Places group. See `PinpointAppUI`.
pub(super) struct PlacesState {
    // Places screen
    pub(super) poi_category: String,
    pub(super) reverse_label: String,
    /// Arrival and leave state for saved places (see `ui/place_watch.rs`).
    pub(super) watch: crate::place_alerts::PlaceWatch,
    pub(super) last_check: Option<std::time::Instant>,
}

impl Default for PlacesState {
    fn default() -> Self {
        Self {
            poi_category: "food".to_string(),
            reverse_label: String::new(),
            watch: crate::place_alerts::PlaceWatch::default(),
            last_check: None,
        }
    }
}

/// State for the Trips group. See `PinpointAppUI`.
pub(super) struct TripsState {
    // Trips / check-ins
    pub(super) lat: String,
    pub(super) lon: String,
    pub(super) note: String,
    pub(super) kind: String,
}

impl Default for TripsState {
    fn default() -> Self {
        Self {
            lat: String::new(),
            lon: String::new(),
            note: String::new(),
            kind: "manual".to_string(),
        }
    }
}

/// State for the Emergency group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct EmergencyState {
    // Emergency
    pub(super) lat: String,
    pub(super) lon: String,
}

/// State for the Server group. See `PinpointAppUI`.
pub(super) struct ServerState {
    // Backend server setting (empty saved value = platform default)
    pub(super) url_input: String,
    pub(super) error: Option<String>,
}

impl ServerState {
    /// Starts from the saved server address, or the platform default when none is saved.
    pub(super) fn new(url_input: String) -> Self {
        Self {
            url_input,
            error: None,
        }
    }
}

/// State for the Updates group. See `PinpointAppUI`.
#[derive(Default)]
pub(super) struct UpdateState {
    pub(super) check_started: bool,
    pub(super) dialog_open: bool,
    pub(super) dialog_for: Option<String>,
}
