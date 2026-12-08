//! One palette and one egui `Style` for the whole native client.
//!
//! Screen modules must not hard-code colors; they read the semantic constants
//! here or use [`card`] / [`primary_button`]. The palette mirrors
//! `web/app/app.css` so desktop, Android and the web shell read as one product.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2,
};

/// The semantic colours of one theme. The values mirror the custom properties
/// in `web/app/app.css`; a test fails when either side changes alone.
#[allow(dead_code)] // The light palette is read by the parity test until the theme switch lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_2: Color32,
    pub border: Color32,
    /// The edge of a field or an outlined button. It must reach 3:1 against
    /// the panel, because the edge is the only cue that a control is there.
    pub control_border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    /// Sunflower: the colour for "shared right now", never a button or link.
    pub live: Color32,
    pub danger: Color32,
}

/// Forest-night theme, the palette the native client draws with
/// (`[data-theme="dark"]` in the web shell).
pub(crate) const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x0e, 0x1f, 0x17),
    panel: Color32::from_rgb(0x15, 0x29, 0x1f),
    panel_2: Color32::from_rgb(0x1b, 0x33, 0x27),
    border: Color32::from_rgb(0x2a, 0x43, 0x34),
    control_border: Color32::from_rgb(0x6e, 0x8c, 0x7a),
    text: Color32::from_rgb(0xe6, 0xee, 0xe6),
    muted: Color32::from_rgb(0x9f, 0xb2, 0xa5),
    accent: Color32::from_rgb(0xa7, 0xd8, 0xb6),
    accent_ink: Color32::from_rgb(0x0e, 0x1f, 0x17),
    live: Color32::from_rgb(0xf4, 0xc2, 0x1b),
    danger: Color32::from_rgb(0xf0, 0x85, 0x7a),
};

/// Limestone theme (`:root` in the web shell). Not applied yet.
#[allow(dead_code)] // Read by the parity test until the theme switch lands.
pub(crate) const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xe9, 0xec, 0xe6),
    panel: Color32::from_rgb(0xf8, 0xfa, 0xf6),
    panel_2: Color32::from_rgb(0xee, 0xf1, 0xeb),
    border: Color32::from_rgb(0xd3, 0xda, 0xcf),
    control_border: Color32::from_rgb(0x6f, 0x82, 0x76),
    text: Color32::from_rgb(0x16, 0x26, 0x1d),
    muted: Color32::from_rgb(0x55, 0x68, 0x5c),
    accent: Color32::from_rgb(0x18, 0x38, 0x2a),
    accent_ink: Color32::from_rgb(0xf8, 0xfa, 0xf6),
    live: Color32::from_rgb(0xf4, 0xc2, 0x1b),
    danger: Color32::from_rgb(0xb4, 0x23, 0x18),
};

pub const BG: Color32 = DARK.bg;
pub const PANEL: Color32 = DARK.panel;
pub const PANEL_2: Color32 = DARK.panel_2;
pub const BORDER: Color32 = DARK.border;
pub const CONTROL_BORDER: Color32 = DARK.control_border;
/// The surface of a focused or pressed control. Text on it is `TEXT` (9.6:1);
/// the focus itself is the 2 px accent ring around it. The accent fill used
/// before put `TEXT` at 1.35:1 on the button.
pub const FOCUS_FILL: Color32 = Color32::from_rgb(0x24, 0x40, 0x2f);
pub const TEXT: Color32 = DARK.text;
pub const MUTED: Color32 = DARK.muted;
pub const ACCENT: Color32 = DARK.accent;
pub const ACCENT_INK: Color32 = DARK.accent_ink;
pub const DANGER: Color32 = DARK.danger;
pub const SUCCESS: Color32 = Color32::from_rgb(0x8f, 0xc9, 0x9f);

/// Fill for a surface that floats over content (the map's search pill, its
/// controls and chips, the sharing strip and the tab bar). It is the panel
/// colour at 93% opacity (238 of 255): near-solid, so text on it reads as it
/// does on a card, with the map only faintly showing beneath.
pub fn float_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), 238)
}

/// Elevation for a floating surface: a soft, low shadow instead of a hard edge.
pub fn float_shadow() -> egui::Shadow {
    themed_shadow(&DARK, 8, 24, 170)
}

/// A shadow for `palette`, so it follows the theme. The dark theme keeps the
/// black shadow at `dark_alpha`. The light theme takes the web's `--shadow`
/// tint (green-black at about 12%), so a light background never gets a black
/// smear.
fn themed_shadow(palette: &Palette, offset_y: i8, blur: u8, dark_alpha: u8) -> egui::Shadow {
    let bg = palette.bg;
    let average = (u16::from(bg.r()) + u16::from(bg.g()) + u16::from(bg.b())) / 3;
    let color = if average < 128 {
        Color32::from_black_alpha(dark_alpha)
    } else {
        Color32::from_rgba_unmultiplied(16, 40, 28, 31)
    };
    egui::Shadow {
        offset: [0, offset_y],
        blur,
        spread: 0,
        color,
    }
}

/// Card radius in points; used by [`card`] and matching custom frames.
pub const CARD_RADIUS: u8 = 14;

/// Install the palette, type scale and widget metrics once, at startup.
pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG;
    visuals.text_edit_bg_color = Some(BG);
    visuals.faint_bg_color = PANEL_2;
    visuals.code_bg_color = PANEL_2;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = ACCENT;
    visuals.error_fg_color = DANGER;
    visuals.weak_text_color = Some(MUTED);
    visuals.selection = egui::style::Selection {
        bg_fill: ACCENT,
        stroke: Stroke::new(1.0_f32, ACCENT_INK),
    };

    let rounded = CornerRadius::same(12);
    let outline = Stroke::new(1.0_f32, BORDER);

    // Secondary widgets are outline-only; only the selected/pressed state
    // fills with the accent, so the primary action on a screen stands out.
    let noninteractive = egui::style::WidgetVisuals {
        bg_fill: PANEL_2,
        weak_bg_fill: PANEL_2,
        bg_stroke: outline,
        corner_radius: rounded,
        fg_stroke: Stroke::new(1.0_f32, TEXT),
        expansion: 0.0,
    };
    visuals.widgets = egui::style::Widgets {
        noninteractive,
        inactive: egui::style::WidgetVisuals {
            bg_fill: PANEL_2,
            weak_bg_fill: Color32::TRANSPARENT,
            bg_stroke: Stroke::new(1.0_f32, CONTROL_BORDER),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, TEXT),
            expansion: 0.0,
        },
        hovered: egui::style::WidgetVisuals {
            bg_fill: PANEL_2,
            weak_bg_fill: PANEL_2,
            bg_stroke: Stroke::new(1.0_f32, ACCENT),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, TEXT),
            expansion: 0.0,
        },
        // Focused or pressed. The fill stays a dark surface so the label keeps
        // `TEXT`, which `strong_text_color()` also reads. Focus is the 2 px
        // accent ring. Primary buttons set their own accent fill and ink.
        active: egui::style::WidgetVisuals {
            bg_fill: FOCUS_FILL,
            weak_bg_fill: FOCUS_FILL,
            bg_stroke: Stroke::new(2.0_f32, ACCENT),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, TEXT),
            expansion: 0.0,
        },
        open: egui::style::WidgetVisuals {
            bg_fill: PANEL_2,
            weak_bg_fill: PANEL_2,
            bg_stroke: Stroke::new(1.0_f32, ACCENT),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, TEXT),
            expansion: 0.0,
        },
    };
    style.visuals = visuals;

    // 44 pt minimum touch target, readable 15 pt body, calm spacing.
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 10.0);
    style.spacing.interact_size = Vec2::new(44.0, 44.0);
    style.spacing.menu_margin = Margin::same(12);
    style.spacing.window_margin = Margin::same(16);
    style.spacing.combo_width = 120.0;
    style.spacing.scroll.bar_width = 8.0;
    // Keep scrollbars out of the way until the pointer is over them.
    style.spacing.scroll.dormant_handle_opacity = 0.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(26.0)),
        (TextStyle::Body, FontId::proportional(15.0)),
        (TextStyle::Button, FontId::proportional(15.0)),
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();

    // The Android font size setting zooms the whole interface, so text and
    // touch targets grow together. The default size leaves the zoom at 1.0.
    ctx.set_zoom_factor(zoom_for_text_scale(crate::platform::system_text_scale()));
    ctx.set_style(style);
}

/// The zoom that follows the system font size. It is capped at 1.5 so the
/// phone layouts still fit their width, and a non-finite value keeps 1.0.
pub(crate) fn zoom_for_text_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(1.0, 1.5)
    } else {
        1.0
    }
}

/// Elevation for a card on the page: a soft, low shadow, so a card lifts off
/// the background instead of relying on its border alone.
pub fn card_shadow() -> egui::Shadow {
    themed_shadow(&DARK, 6, 22, 160)
}

/// A filled, rounded, consistently padded card. Replaces bare `ui.group(...)`.
pub fn card<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .shadow(card_shadow())
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents)
}

/// Like [`card`], but fills the available width. Used for dashboard columns so
/// every card lines up instead of shrink-wrapping its copy.
pub fn full_card<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    card(ui, |ui| {
        let width = ui.available_width();
        ui.set_min_width(width);
        add_contents(ui)
    })
}

/// Card heading: larger and stronger than body, never a raw `ui.label`.
pub fn card_title(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).size(18.0).strong().color(TEXT));
}

/// Muted supporting line under a card heading.
pub fn caption(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).size(12.0).color(MUTED));
}

/// A visible name above a text field. The placeholder disappears once the user
/// types, so it cannot be the only label. The name is also linked to the field,
/// so a screen reader announces it when the field takes focus.
pub fn labelled_field(
    ui: &mut egui::Ui,
    name: &str,
    add_field: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let name_response = ui.label(RichText::new(name).size(13.0).color(MUTED));
    add_field(ui).labelled_by(name_response.id)
}

/// The single accent action of a card or screen.
pub fn primary_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let text = RichText::new(text.into()).strong().color(ACCENT_INK);
    ui.add(
        egui::Button::new(text)
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(12)),
    )
}

/// The wordmark: eframe ships no serif face, so a larger semibold sans.
pub fn wordmark(ui: &mut egui::Ui) {
    ui.label(RichText::new("Pinpoint").size(24.0).strong().color(TEXT));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_shadows_follow_the_palette() {
        // The dark theme keeps the shadow the premium look was approved with.
        assert_eq!(
            themed_shadow(&DARK, 8, 24, 170).color,
            Color32::from_black_alpha(170)
        );
        // The light theme takes the web's soft green-black tint, not a black smear.
        let light = themed_shadow(&LIGHT, 8, 24, 170).color;
        assert_ne!(light, Color32::from_black_alpha(170));
        assert!(light.a() < 50, "light shadow alpha {}", light.a());
    }

    /// The web shell stylesheet, the source both palettes must match.
    const WEB_CSS: &str = include_str!("../../web/app/app.css");

    /// WCAG relative luminance of an opaque sRGB colour.
    fn luminance(c: Color32) -> f32 {
        let channel = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    /// WCAG contrast ratio between two opaque colours, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn focused_and_pressed_controls_keep_readable_text() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let active = ctx.style().visuals.widgets.active;
        assert!(
            contrast(TEXT, active.weak_bg_fill) >= 4.5,
            "focused label {:.2}:1",
            contrast(TEXT, active.weak_bg_fill)
        );
        assert!(contrast(active.fg_stroke.color, FOCUS_FILL) >= 4.5);
        // The focus ring must stand out from the surface it sits on.
        assert!(contrast(ACCENT, BG) >= 3.0);
    }

    #[test]
    fn control_edges_reach_three_to_one_on_both_themes() {
        for (name, palette) in [("dark", DARK), ("light", LIGHT)] {
            assert!(
                contrast(palette.control_border, palette.panel_2) >= 3.0,
                "{name} control border on panel-2"
            );
            assert!(
                contrast(palette.control_border, palette.bg) >= 3.0,
                "{name} control border on bg"
            );
        }
    }

    #[test]
    fn light_muted_text_reaches_four_point_five_on_every_surface() {
        for surface in [LIGHT.bg, LIGHT.panel, LIGHT.panel_2] {
            assert!(
                contrast(LIGHT.muted, surface) >= 4.5,
                "light muted on {surface:?}"
            );
        }
    }

    fn strip_css_comments(css: &str) -> String {
        let mut out = String::new();
        let mut rest = css;
        while let Some(open) = rest.find("/*") {
            out.push_str(&rest[..open]);
            rest = match rest[open..].find("*/") {
                Some(close) => &rest[open + close + 2..],
                None => "",
            };
        }
        out.push_str(rest);
        out
    }

    /// The `--name: value` declarations in the block that opens with `selector`.
    fn web_tokens(selector: &str) -> Vec<(String, String)> {
        let css = strip_css_comments(WEB_CSS);
        let start = css
            .find(selector)
            .unwrap_or_else(|| panic!("app.css has no `{selector}` block"));
        let body_start = start + css[start..].find('{').expect("block opening") + 1;
        let body_end = body_start + css[body_start..].find('}').expect("block closing");
        css[body_start..body_end]
            .split(';')
            .filter_map(|declaration| {
                let (name, value) = declaration.split_once(':')?;
                let name = name.trim().strip_prefix("--")?;
                Some((name.to_string(), value.trim().to_string()))
            })
            .collect()
    }

    fn hex_colour(value: &str) -> Color32 {
        let hex = value
            .strip_prefix('#')
            .filter(|hex| hex.len() == 6)
            .unwrap_or_else(|| panic!("not a #rrggbb colour: {value}"));
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex channel");
        Color32::from_rgb(channel(0), channel(2), channel(4))
    }

    fn assert_palette_matches_web(selector: &str, palette: Palette) {
        let tokens = web_tokens(selector);
        let pairs = [
            ("bg", palette.bg),
            ("panel", palette.panel),
            ("panel-2", palette.panel_2),
            ("border", palette.border),
            ("control-border", palette.control_border),
            ("text", palette.text),
            ("muted", palette.muted),
            ("accent", palette.accent),
            ("accent-ink", palette.accent_ink),
            ("live", palette.live),
            ("danger", palette.danger),
        ];
        for (name, expected) in pairs {
            let value = tokens
                .iter()
                .find(|(token, _)| token == name)
                .map(|(_, value)| value.as_str())
                .unwrap_or_else(|| panic!("`{selector}` in app.css has no --{name}"));
            assert_eq!(
                hex_colour(value),
                expected,
                "--{name} in `{selector}` differs from theme.rs"
            );
        }
    }

    #[test]
    fn dark_palette_matches_the_web_dark_theme() {
        assert_palette_matches_web("[data-theme=\"dark\"] {", DARK);
    }

    #[test]
    fn light_palette_matches_the_web_light_theme() {
        assert_palette_matches_web(":root {", LIGHT);
    }

    #[test]
    fn the_system_font_size_zooms_within_limits() {
        assert_eq!(zoom_for_text_scale(1.0), 1.0);
        assert_eq!(zoom_for_text_scale(0.85), 1.0);
        assert_eq!(zoom_for_text_scale(1.3), 1.3);
        assert_eq!(zoom_for_text_scale(2.0), 1.5);
        assert_eq!(zoom_for_text_scale(f32::NAN), 1.0);
    }

    #[test]
    fn body_text_is_readable_and_targets_are_tall_enough() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let style = ctx.style();
        assert_eq!(style.text_styles[&TextStyle::Body].size, 15.0);
        assert!(style.spacing.interact_size.y >= 44.0);
    }
}
