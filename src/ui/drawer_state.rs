//! Drawer and escape-key handling: what one frame of input opens, closes or leaves alone.

use super::{CurrentScreen, Lang};

/// Plain state changes requested by one frame of the "More" drawer.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct DrawerChanges {
    pub(super) screen: Option<CurrentScreen>,
    pub(super) lang: Option<Lang>,
    pub(super) publish_open: Option<bool>,
    pub(super) refresh: bool,
    pub(super) close: bool,
}

/// Escape dismisses a surface unless a dialog or sheet above it owns the
/// keyboard.
pub(super) fn escape_dismisses(escape: bool, blocked: bool) -> bool {
    escape && !blocked
}

pub(super) fn drawer_changes(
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
