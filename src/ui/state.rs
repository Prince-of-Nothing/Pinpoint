//! Per-feature UI state. `PinpointAppUI` owns one value of each struct here, so
//! a screen's inputs and flags live beside that screen's code. Fields are
//! `pub(super)`: only the `ui` module tree reads and writes them.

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
pub(super) struct KioskState {
    // Kiosk screen state
    pub(super) token_input: String,
    pub(super) note_input: String,
    pub(super) consent_accepted: bool,
}

impl Default for KioskState {
    fn default() -> Self {
        Self {
            token_input: String::new(),
            note_input: String::new(),
            consent_accepted: false,
        }
    }
}
