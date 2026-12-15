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

/// The choices offered for the free band round the window, in tenths of a percent of each side.
pub(super) const EDGE_CHOICES: [u16; 4] = [0, 25, 50, 100];

/// "None", "2.5%", "5%" ...
pub(super) fn edge_label(permille: u16) -> String {
    match permille {
        0 => "None".to_string(),
        p if p % 10 == 0 => format!("{}%", p / 10),
        p => format!("{}.{}%", p / 10, p % 10),
    }
}

/// Room the phone's status bar takes at the top, which egui is not told about.
pub(super) const PHONE_STATUS_BAR: f32 = 28.0;

/// The part of the window that may hold controls and text: `permille` thousandths of its
/// width and height are left free on every side, and the top is never less than `system_top`.
pub(super) fn safe_rect(screen: egui::Rect, permille: u16, system_top: f32) -> egui::Rect {
    let share = f32::from(permille.min(200)) / 1000.0;
    let x = (screen.width() * share).round();
    let y = (screen.height() * share).round();
    egui::Rect::from_min_max(
        egui::pos2(screen.min.x + x, screen.min.y + y.max(system_top)),
        egui::pos2(screen.max.x - x, screen.max.y - y),
    )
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

#[cfg(test)]
mod safe_area_tests {
    use super::*;

    fn window(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))
    }

    #[test]
    fn two_and_a_half_percent_of_each_side_is_left_free() {
        let safe = safe_rect(window(1000.0, 800.0), 25, 0.0);
        assert_eq!(safe.min, egui::pos2(25.0, 20.0));
        assert_eq!(safe.max, egui::pos2(975.0, 780.0));
        assert_eq!(edge_label(25), "2.5%");
        assert_eq!(edge_label(100), "10%");
        assert_eq!(edge_label(0), "None");
    }

    #[test]
    fn a_status_bar_taller_than_the_band_wins_at_the_top_only() {
        let safe = safe_rect(window(400.0, 400.0), 25, PHONE_STATUS_BAR);
        assert_eq!(safe.min, egui::pos2(10.0, 28.0));
        assert_eq!(safe.max, egui::pos2(390.0, 390.0));
        assert_eq!(
            safe_rect(window(400.0, 400.0), 0, 0.0),
            window(400.0, 400.0)
        );
    }
}
