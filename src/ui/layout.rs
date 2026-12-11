//! Layout breakpoints and margins for the app shell: the wide-screen width, the drawer overlay width and the central margin.

use super::egui;

/// Desktop width (pt) at which the drawer moves from a bottom sheet to a
/// right-hand side panel.
pub(super) const WIDE_LAYOUT_MIN_WIDTH: f32 = 820.0;

/// Below this width the open drawer overlays the map instead of reserving
/// 380 pt. The map screen needs 300 pt for details + 320 pt for the map +
/// 24 pt gap, so a 380 pt panel leaves too little room below 1100 pt.
pub(super) const DRAWER_OVERLAY_MAX_WIDTH: f32 = 1100.0;

pub(super) fn is_wide_width(width: f32) -> bool {
    width >= WIDE_LAYOUT_MIN_WIDTH
}

/// Side margin of the central panel. Phone screens other than the map keep a
/// 16 pt gutter, so headings and cards share one left edge. The map stays
/// full bleed, and desktop keeps its own layout.
pub(super) fn central_margin(compact: bool, on_map: bool) -> egui::Margin {
    if compact && !on_map {
        egui::Margin::symmetric(16, 0)
    } else {
        egui::Margin::same(0)
    }
}

pub(super) fn drawer_overlays_map(width: f32) -> bool {
    width < DRAWER_OVERLAY_MAX_WIDTH
}

/// Bottom-sheet height used by the compact "More" drawer.
pub(super) fn compact_nav_height(screen_height: f32) -> f32 {
    (screen_height * 0.82).clamp(320.0, 520.0)
}
