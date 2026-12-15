//! One palette and one egui `Style` for the whole native client.
//!
//! Screen modules must not hard-code colors; they read the semantic constants
//! here or use [`card`] / [`primary_button`]. The palette comes from
//! `design/tokens.json` through `tokens.rs`, which also writes the web custom
//! properties, so desktop, Android and the web shell read as one product.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2,
};

use super::tokens;

/// The semantic colours of one theme. The values come from `tokens.rs`, which is
/// generated from `design/tokens.json`.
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
    /// The ink on the live fill (the sunflower status).
    pub live_ink: Color32,
    /// The surface of a focused or pressed control.
    pub focus_fill: Color32,
    /// Text colour for a positive state.
    pub success: Color32,
}

/// Forest-night theme, chosen under Profile and settings
/// (`[data-theme="dark"]` in the web shell).
pub(crate) const DARK: Palette = Palette {
    bg: tokens::dark::BG,
    panel: tokens::dark::PANEL,
    panel_2: tokens::dark::PANEL_2,
    border: tokens::dark::BORDER,
    control_border: tokens::dark::CONTROL_BORDER,
    text: tokens::dark::TEXT,
    muted: tokens::dark::MUTED,
    accent: tokens::dark::ACCENT,
    accent_ink: tokens::dark::ACCENT_INK,
    live: tokens::dark::LIVE,
    danger: tokens::dark::DANGER,
    live_ink: tokens::dark::LIVE_INK,
    focus_fill: tokens::dark::FOCUS_FILL,
    success: tokens::dark::SUCCESS,
};

/// Limestone theme (`:root` in the web shell), the default.
pub(crate) const LIGHT: Palette = Palette {
    bg: tokens::light::BG,
    panel: tokens::light::PANEL,
    panel_2: tokens::light::PANEL_2,
    border: tokens::light::BORDER,
    control_border: tokens::light::CONTROL_BORDER,
    text: tokens::light::TEXT,
    muted: tokens::light::MUTED,
    accent: tokens::light::ACCENT,
    accent_ink: tokens::light::ACCENT_INK,
    live: tokens::light::LIVE,
    danger: tokens::light::DANGER,
    live_ink: tokens::light::LIVE_INK,
    focus_fill: tokens::light::FOCUS_FILL,
    success: tokens::light::SUCCESS,
};

thread_local! {
    /// The palette the frame draws with on this thread. Dark until the first frame applies the
    /// saved choice.
    static ACTIVE: std::cell::Cell<Palette> = const { std::cell::Cell::new(DARK) };
}

/// The palette in use. The UI thread draws every frame, so one thread-local is enough.
pub(crate) fn active() -> Palette {
    ACTIVE.with(std::cell::Cell::get)
}

/// One colour theme offered under Profile and settings.
pub(crate) struct Theme {
    /// Saved in preferences, and the web's `data-theme` value.
    pub id: &'static str,
    pub name: &'static str,
    pub palette: Palette,
}

macro_rules! palette {
    ($theme:ident) => {
        Palette {
            bg: tokens::$theme::BG,
            panel: tokens::$theme::PANEL,
            panel_2: tokens::$theme::PANEL_2,
            border: tokens::$theme::BORDER,
            control_border: tokens::$theme::CONTROL_BORDER,
            text: tokens::$theme::TEXT,
            muted: tokens::$theme::MUTED,
            accent: tokens::$theme::ACCENT,
            accent_ink: tokens::$theme::ACCENT_INK,
            live: tokens::$theme::LIVE,
            danger: tokens::$theme::DANGER,
            live_ink: tokens::$theme::LIVE_INK,
            focus_fill: tokens::$theme::FOCUS_FILL,
            success: tokens::$theme::SUCCESS,
        }
    };
}

/// Every theme, the default first.
pub(crate) const THEMES: [Theme; 6] = [
    Theme {
        id: "light",
        name: "Limestone",
        palette: LIGHT,
    },
    Theme {
        id: "dark",
        name: "Forest night",
        palette: DARK,
    },
    Theme {
        id: "midnight",
        name: "Midnight",
        palette: palette!(midnight),
    },
    Theme {
        id: "sand",
        name: "Sand",
        palette: palette!(sand),
    },
    Theme {
        id: "ocean",
        name: "Ocean",
        palette: palette!(ocean),
    },
    Theme {
        id: "contrast",
        name: "High contrast",
        palette: palette!(contrast),
    },
];

/// The theme saved as `id`, or the default for one this version does not know.
pub(crate) fn theme_by_id(id: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

/// True when a palette is drawn on a light ground.
pub(crate) fn is_light_palette(palette: Palette) -> bool {
    let [r, g, b, _] = palette.bg.to_array();
    u16::from(r) + u16::from(g) + u16::from(b) > 3 * 128
}

/// True when the palette in use is a light one.
pub(crate) fn is_light() -> bool {
    is_light_palette(active())
}

/// Match the frame to the chosen theme. The egui style is rebuilt only when it changes.
pub(crate) fn sync_theme(ctx: &egui::Context, id: &str) {
    let palette = theme_by_id(id).palette;
    if active() != palette {
        ACTIVE.with(|cell| cell.set(palette));
        apply(ctx);
    }
}

pub fn bg_col() -> Color32 {
    active().bg
}
pub fn panel_col() -> Color32 {
    active().panel
}
pub fn panel2_col() -> Color32 {
    active().panel_2
}
pub fn border_col() -> Color32 {
    active().border
}
pub fn control_border_col() -> Color32 {
    active().control_border
}
/// The surface of a focused or pressed control. Text on it is the text colour; the focus itself
/// is the 2 px accent ring around it.
pub fn focus_fill_col() -> Color32 {
    active().focus_fill
}
pub fn text_col() -> Color32 {
    active().text
}
pub fn muted_col() -> Color32 {
    active().muted
}
pub fn accent_col() -> Color32 {
    active().accent
}
pub fn accent_ink_col() -> Color32 {
    active().accent_ink
}
pub fn danger_col() -> Color32 {
    active().danger
}
pub fn success_col() -> Color32 {
    active().success
}
// Read by the live-status surfaces once they take the palette accessors; the contrast test reads the fields.
#[allow(dead_code)]
pub fn live_col() -> Color32 {
    active().live
}
// Read by the live-status surfaces once they take the palette accessors; the contrast test reads the fields.
#[allow(dead_code)]
pub fn live_ink_col() -> Color32 {
    active().live_ink
}

/// Fill for a surface that floats over content (the map's search pill, its
/// controls and chips, the sharing strip and the tab bar). It is the panel
/// colour at 93% opacity (238 of 255): near-solid, so text on it reads as it
/// does on a card, with the map only faintly showing beneath.
pub fn float_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(panel_col().r(), panel_col().g(), panel_col().b(), 238)
}

/// Elevation for a floating surface: a soft, low shadow instead of a hard edge.
pub fn float_shadow() -> egui::Shadow {
    themed_shadow(&active(), 8, 24, 170)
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

/// Inner padding of a text field, so it is as tall and easy to hit as a button.
pub(crate) const FIELD_MARGIN: Margin = Margin::symmetric(12, 10);

/// Card radius in points; used by [`card`] and matching custom frames.
pub const CARD_RADIUS: u8 = 14;

/// Install the palette, type scale and widget metrics once, at startup.
pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if is_light() {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visuals.panel_fill = bg_col();
    visuals.window_fill = panel_col();
    visuals.extreme_bg_color = bg_col();
    visuals.text_edit_bg_color = Some(panel2_col());
    visuals.faint_bg_color = panel2_col();
    visuals.code_bg_color = panel2_col();
    visuals.window_stroke = Stroke::new(1.0_f32, border_col());
    visuals.window_corner_radius = CornerRadius::same(crate::ui::tokens::radius::LG);
    visuals.menu_corner_radius = CornerRadius::same(crate::ui::tokens::radius::MD);
    visuals.hyperlink_color = accent_col();
    visuals.warn_fg_color = accent_col();
    visuals.error_fg_color = danger_col();
    visuals.weak_text_color = Some(muted_col());
    visuals.selection = egui::style::Selection {
        bg_fill: accent_col(),
        stroke: Stroke::new(1.0_f32, accent_ink_col()),
    };

    let rounded = CornerRadius::same(crate::ui::tokens::radius::MD);
    let outline = Stroke::new(1.0_f32, border_col());

    // Secondary widgets are outline-only; only the selected/pressed state
    // fills with the accent, so the primary action on a screen stands out.
    let noninteractive = egui::style::WidgetVisuals {
        bg_fill: panel2_col(),
        weak_bg_fill: panel2_col(),
        bg_stroke: outline,
        corner_radius: rounded,
        fg_stroke: Stroke::new(1.0_f32, text_col()),
        expansion: 0.0,
    };
    visuals.widgets = egui::style::Widgets {
        noninteractive,
        inactive: egui::style::WidgetVisuals {
            bg_fill: panel2_col(),
            weak_bg_fill: Color32::TRANSPARENT,
            bg_stroke: Stroke::new(1.0_f32, control_border_col()),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, text_col()),
            expansion: 0.0,
        },
        hovered: egui::style::WidgetVisuals {
            bg_fill: panel2_col(),
            weak_bg_fill: panel2_col(),
            bg_stroke: Stroke::new(1.0_f32, accent_col()),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, text_col()),
            expansion: 0.0,
        },
        // Focused or pressed. The fill stays a dark surface so the label keeps
        // `text_col()`, which `strong_text_color()` also reads. Focus is the 2 px
        // accent ring. Primary buttons set their own accent fill and ink.
        active: egui::style::WidgetVisuals {
            bg_fill: focus_fill_col(),
            weak_bg_fill: focus_fill_col(),
            bg_stroke: Stroke::new(2.0_f32, accent_col()),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, text_col()),
            expansion: 0.0,
        },
        open: egui::style::WidgetVisuals {
            bg_fill: panel2_col(),
            weak_bg_fill: panel2_col(),
            bg_stroke: Stroke::new(1.0_f32, accent_col()),
            corner_radius: rounded,
            fg_stroke: Stroke::new(1.0_f32, text_col()),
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
        (
            TextStyle::Heading,
            FontId::proportional(crate::ui::tokens::type_scale::DISPLAY),
        ),
        (
            TextStyle::Body,
            FontId::proportional(crate::ui::tokens::type_scale::BODY),
        ),
        (
            TextStyle::Button,
            FontId::proportional(crate::ui::tokens::type_scale::BODY),
        ),
        (
            TextStyle::Small,
            FontId::proportional(crate::ui::tokens::type_scale::CAPTION),
        ),
        (
            TextStyle::Monospace,
            FontId::monospace(crate::ui::tokens::type_scale::LABEL),
        ),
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
    themed_shadow(&active(), 6, 22, 160)
}

/// A filled, rounded, consistently padded card. Replaces bare `ui.group(...)`.
pub fn card<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(panel_col())
        .stroke(Stroke::new(1.0_f32, border_col()))
        .shadow(card_shadow())
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(20))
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
    ui.label(
        RichText::new(text.into())
            .size(crate::ui::tokens::type_scale::BODY_LG)
            .strong()
            .color(text_col()),
    );
}

/// Muted supporting line under a card heading.
pub fn caption(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text.into())
            .size(crate::ui::tokens::type_scale::CAPTION)
            .color(muted_col()),
    );
}

/// A visible name above a text field. The placeholder disappears once the user
/// types, so it cannot be the only label. The name is also linked to the field,
/// so a screen reader announces it when the field takes focus.
pub fn labelled_field(
    ui: &mut egui::Ui,
    name: &str,
    add_field: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let name_response = ui.label(
        RichText::new(name)
            .size(crate::ui::tokens::type_scale::LABEL)
            .color(muted_col()),
    );
    add_field(ui).labelled_by(name_response.id)
}

/// The five button variants. Every native button is one of these. A plain `ui.button`
/// is Secondary: `apply` styles unfilled widgets as outlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Every variant is named for the screens that adopt it; the contrast test below covers all five.
#[allow(dead_code)]
pub(crate) enum ButtonVariant {
    /// The single accent action of a card or screen.
    Primary,
    /// An outline control: the default look of an unfilled widget.
    Secondary,
    /// A destructive action: the danger colour as its fill.
    Danger,
    /// Text only, for a low-emphasis action.
    Ghost,
    /// A round icon control, 44 pt square, on a floating surface.
    Icon,
}

impl ButtonVariant {
    #[allow(dead_code)] // Read by the contrast test; the screens use the variants directly.
    pub(crate) const ALL: [ButtonVariant; 5] = [
        ButtonVariant::Primary,
        ButtonVariant::Secondary,
        ButtonVariant::Danger,
        ButtonVariant::Ghost,
        ButtonVariant::Icon,
    ];
}

/// One button in `variant`. Each variant's text passes 4.5:1 on its own fill, in both themes.
pub(crate) fn button(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    variant: ButtonVariant,
) -> egui::Response {
    let text = text.into();
    let (label, fill, stroke) = match variant {
        ButtonVariant::Primary => (
            RichText::new(text).strong().color(accent_ink_col()),
            accent_col(),
            Stroke::NONE,
        ),
        ButtonVariant::Secondary => (
            RichText::new(text).color(text_col()),
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, control_border_col()),
        ),
        ButtonVariant::Danger => (
            RichText::new(text).strong().color(accent_ink_col()),
            danger_col(),
            Stroke::NONE,
        ),
        ButtonVariant::Ghost => (
            RichText::new(text).color(accent_col()),
            Color32::TRANSPARENT,
            Stroke::NONE,
        ),
        ButtonVariant::Icon => (
            RichText::new(text).color(text_col()),
            float_fill(),
            Stroke::new(1.0_f32, control_border_col()),
        ),
    };
    let button = egui::Button::new(label)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(crate::ui::tokens::radius::MD));
    let button = match variant {
        ButtonVariant::Icon => button
            .corner_radius(CornerRadius::same(crate::ui::tokens::radius::PILL))
            .min_size(Vec2::splat(44.0)),
        _ => button,
    };
    ui.add(button)
}

/// The single accent action of a card or screen.
pub fn primary_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    button(ui, text, ButtonVariant::Primary)
}

/// The corner radius of a floating sheet: the radius-lg token.
pub(crate) const SHEET_RADIUS: u8 = tokens::radius::LG;
/// The inner padding of a sheet: the space-4 token.
pub(crate) const SHEET_PADDING: f32 = tokens::space::SPACE_4;

/// The spoken name of a close control. The glyph alone reads as a multiplication sign.
pub(crate) const CLOSE_NAME: &str = "Close";

/// The corners of a floating sheet: all four at the sheet radius.
pub(crate) fn sheet_corners() -> CornerRadius {
    CornerRadius::same(SHEET_RADIUS)
}

/// The frame of a sheet: a surface, a border, the sheet corners and space-4 padding. The first
/// row holds `add_title` on the left and the close control on the right; `add_body` draws below
/// it. Scrolling stays with the body, because each sheet's height differs.
pub(crate) fn sheet_frame(
    ui: &mut egui::Ui,
    corners: CornerRadius,
    panel: Color32,
    border: Color32,
    add_title: impl FnOnce(&mut egui::Ui),
    add_body: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let mut close = None;
    egui::Frame::new()
        .fill(panel)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(corners)
        .inner_margin(Margin::same(SHEET_PADDING as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                add_title(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_control = button(ui, "×", ButtonVariant::Icon);
                    close_control.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, CLOSE_NAME)
                    });
                    close = Some(close_control);
                });
            });
            add_body(ui)
        });
    close.expect("the sheet frame always draws its close control")
}

/// The wordmark: eframe ships no serif face, so a larger semibold sans.
pub fn wordmark(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("Pinpoint")
            .size(crate::ui::tokens::type_scale::DISPLAY)
            .strong()
            .color(text_col()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_shadows_follow_the_palette() {
        // The dark theme keeps the shadow the premium look was approved with.
        assert_eq!(
            themed_shadow(&active(), 8, 24, 170).color,
            Color32::from_black_alpha(170)
        );
        // The light theme takes the web's soft green-black tint, not a black smear.
        let light = themed_shadow(&LIGHT, 8, 24, 170).color;
        assert_ne!(light, Color32::from_black_alpha(170));
        assert!(light.a() < 50, "light shadow alpha {}", light.a());
    }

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
            contrast(text_col(), active.weak_bg_fill) >= 4.5,
            "focused label {:.2}:1",
            contrast(text_col(), active.weak_bg_fill)
        );
        assert!(contrast(active.fg_stroke.color, focus_fill_col()) >= 4.5);
        // The focus ring must stand out from the surface it sits on.
        assert!(contrast(accent_col(), bg_col()) >= 3.0);
    }

    #[test]
    fn control_edges_reach_three_to_one_on_both_themes() {
        for (name, palette) in THEMES.iter().map(|t| (t.id, t.palette)) {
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

    /// Every `.rs` file under `src/`, except the generated token file itself.
    fn source_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("src is readable") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                source_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && !path.ends_with("ui/tokens.rs")
            {
                out.push(path);
            }
        }
    }

    #[test]
    fn native_text_sizes_come_from_the_type_steps_not_literals() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        source_files(&src, &mut files);
        let calls = [".size(", "FontId::proportional(", "FontId::monospace("];
        let mut offenders = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).expect("source is readable");
            for (number, line) in text.lines().enumerate() {
                for call in calls {
                    for (at, _) in line.match_indices(call) {
                        let rest = line[at + call.len()..].trim_start();
                        if rest.starts_with(|c: char| c.is_ascii_digit()) {
                            offenders.push(format!("{}:{}", file.display(), number + 1));
                        }
                    }
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "literal font sizes, use tokens::type_scale instead: {offenders:?}"
        );
    }

    #[test]
    fn text_styles_use_the_six_type_steps() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let steps = [12.0_f32, 14.0, 15.0, 17.0, 20.0, 26.0];
        for (style, font) in ctx.style().text_styles.iter() {
            assert!(steps.contains(&font.size), "{style:?} is {} pt", font.size);
        }
    }

    #[test]
    fn native_corner_radii_come_from_the_radius_tokens_not_literals() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        source_files(&src, &mut files);
        let mut offenders = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).expect("source is readable");
            for (number, line) in text.lines().enumerate() {
                for (at, _) in line.match_indices("CornerRadius::same(") {
                    let rest = line[at + "CornerRadius::same(".len()..].trim_start();
                    if rest.starts_with(|c: char| c.is_ascii_digit()) {
                        offenders.push(format!("{}:{}", file.display(), number + 1));
                    }
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "literal corner radii, use tokens::radius instead: {offenders:?}"
        );
    }

    #[test]
    fn button_variants_are_five_and_their_text_passes_contrast() {
        assert_eq!(ButtonVariant::ALL.len(), 5);
        for (name, palette) in THEMES.iter().map(|t| (t.id, t.palette)) {
            assert!(
                contrast(palette.accent_ink, palette.accent) >= 4.5,
                "{name} primary text"
            );
            assert!(
                contrast(palette.accent_ink, palette.danger) >= 4.5,
                "{name} danger text"
            );
            assert!(
                contrast(palette.text, palette.panel) >= 4.5,
                "{name} secondary text on the panel"
            );
            assert!(
                contrast(palette.accent, palette.panel) >= 4.5,
                "{name} ghost text on the panel"
            );
        }
    }

    #[test]
    fn sheet_frame_carries_the_radius_and_padding_tokens() {
        assert_eq!(SHEET_RADIUS, tokens::radius::LG);
        assert_eq!(SHEET_PADDING, tokens::space::SPACE_4);
        assert_eq!(
            sheet_corners(),
            egui::CornerRadius::same(tokens::radius::LG)
        );
    }

    #[test]
    fn every_theme_meets_its_contrast_targets() {
        for theme in &THEMES {
            let (name, p) = (theme.id, theme.palette);
            for surface in [p.bg, p.panel, p.panel_2] {
                for (what, ink) in [
                    ("text", p.text),
                    ("muted text", p.muted),
                    ("accent text", p.accent),
                    ("danger text", p.danger),
                    ("success text", p.success),
                ] {
                    assert!(
                        contrast(ink, surface) >= 4.5,
                        "{name} {what} on {surface:?}"
                    );
                }
            }
            for (what, ink, fill) in [
                ("live ink", p.live_ink, p.live),
                ("primary label", p.accent_ink, p.accent),
                ("danger label", p.accent_ink, p.danger),
                ("text on focus", p.text, p.focus_fill),
            ] {
                assert!(contrast(ink, fill) >= 4.5, "{name} {what}");
            }
            assert!(contrast(p.accent, p.focus_fill) >= 3.0, "{name} focus ring");
            assert!(
                contrast(p.control_border, p.panel) >= 3.0,
                "{name} control edge"
            );
        }
    }

    #[test]
    fn theme_ids_are_unique_and_unknown_ones_fall_back_to_the_default() {
        let mut ids: Vec<_> = THEMES.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), THEMES.len());
        assert_eq!(theme_by_id("no-such-theme").id, "light");
    }

    #[test]
    fn the_theme_preference_defaults_to_light() {
        assert!(crate::prefs::LocalPrefs::default().light_theme);
    }

    #[test]
    fn map_category_chips_reach_the_44_point_target() {
        let height = std::hint::black_box(crate::ui::map::CHIP_MIN_HEIGHT);
        assert!(
            height >= 44.0,
            "map chips are {height} pt tall, the target is 44 pt"
        );
    }

    #[test]
    fn the_sheet_close_control_is_spoken_as_close() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                sheet_frame(
                    ui,
                    sheet_corners(),
                    panel_col(),
                    border_col(),
                    |ui| {
                        ui.label("Route");
                    },
                    |_| {},
                );
            });
        });
        let update = output
            .platform_output
            .accesskit_update
            .expect("the frame produces an accessibility tree");
        let spoken: Vec<String> = update
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        assert!(
            spoken.iter().any(|label| label == "Close"),
            "the close control is not spoken as Close; spoken names: {spoken:?}"
        );
    }
}
