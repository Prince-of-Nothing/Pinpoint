//! The fonts offered under Profile and settings. Ubuntu and Hack come with egui; the rest
//! are embedded from `src/ui/fonts/` (SIL Open Font License).

use super::egui;
use egui::{FontData, FontDefinitions, FontFamily};

/// `(id saved in preferences, name shown)`, the default first.
pub(crate) const FONTS: [(&str, &str); 5] = [
    ("", "Ubuntu"),
    ("sans", "Noto Sans"),
    ("serif", "Noto Serif"),
    ("readable", "Atkinson Hyperlegible"),
    ("mono", "Hack (fixed width)"),
];

/// egui's definitions with the chosen font tried first. The others stay behind it, so a
/// character it lacks (an emoji, say) still shows.
pub(crate) fn definitions(id: &str) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let embedded: Option<&'static [u8]> = match id {
        "sans" => Some(include_bytes!("fonts/NotoSans-Regular.ttf")),
        "serif" => Some(include_bytes!("fonts/NotoSerif-Regular.ttf")),
        "readable" => Some(include_bytes!("fonts/AtkinsonHyperlegible-Regular.ttf")),
        _ => None,
    };
    let first = match embedded {
        Some(bytes) => {
            fonts.font_data.insert(
                id.to_string(),
                std::sync::Arc::new(FontData::from_static(bytes)),
            );
            Some(id.to_string())
        }
        None if id == "mono" => Some("Hack".to_string()),
        None => None,
    };
    if let Some(name) = first {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, name);
    }
    fonts
}

pub(crate) fn apply(ctx: &egui::Context, id: &str) {
    ctx.set_fonts(definitions(id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_offered_font_loads_and_draws_romanian_and_cyrillic_text() {
        for (id, name) in FONTS {
            let fonts = definitions(id);
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            // Fonts take effect at the start of a frame.
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            let font = egui::FontId::proportional(crate::ui::tokens::type_scale::BODY);
            let drawn = ctx.fonts(|f| f.has_glyphs(&font, "Chișinău, Țară, Привет"));
            assert!(drawn, "{name}");
        }
    }
}
