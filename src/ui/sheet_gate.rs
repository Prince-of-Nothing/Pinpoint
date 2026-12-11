//! Sheet and modal input gating: which pointer and keyboard input the open sheets and drawer may take.

use super::egui;

/// A click left of the overlay panel dismisses it; clicks on the panel do not.
pub(super) fn overlay_click_dismisses(click: Option<egui::Pos2>, panel_left: f32) -> bool {
    matches!(click, Some(pos) if pos.x < panel_left)
}

/// A tap above the compact bottom sheet dismisses it; taps on the sheet do not.
pub(super) fn sheet_click_dismisses(click: Option<egui::Pos2>, panel_top: f32) -> bool {
    matches!(click, Some(pos) if pos.y < panel_top)
}

/// Any modal sheet blocks pointer input to the page behind it.
pub(super) fn sheet_input_blocked(share: bool, route: bool, place: bool, publish: bool) -> bool {
    share || route || place || publish
}

/// Scroll is consumed only where the gate is the hovered layer, so a sheet
/// above it can still scroll its own content.
pub(super) fn gate_consumes_scroll(modal_open: bool, gate_hovered: bool) -> bool {
    modal_open && gate_hovered
}

pub(super) fn sheet_gate_sense() -> egui::Sense {
    egui::Sense::click_and_drag().difference(egui::Sense::focusable_noninteractive())
}

/// Transparent full-screen gate below the foreground sheets; it consumes map
/// clicks, drags and wheel scroll without dimming the page.
pub(super) fn draw_sheet_input_gate(ctx: &egui::Context) {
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

pub(super) fn is_sheet_layer(layer: egui::LayerId) -> bool {
    matches!(layer.order, egui::Order::Middle | egui::Order::Foreground)
}

/// Keep keyboard focus on the open sheet while the gate is active. egui has no
/// modal focus lock, so the sheet's layer is registered as modal and focus that
/// escapes to the page is sent back to the last control inside the sheet.
pub(super) fn sheet_focus_guard(ctx: &egui::Context, active: bool, last: &mut Option<egui::Id>) {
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
