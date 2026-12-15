//! Generated from design/tokens.json by tools/design-tokens/generate.mjs.
//! Do not edit by hand: run `node tools/design-tokens/generate.mjs`.

#![allow(dead_code)] // Every token is named here; screens and the light theme read them over time.

use eframe::egui::Color32;

/// Limestone colours: the light theme.
pub mod light {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const PANEL: Color32 = Color32::from_rgb(0xf8, 0xfa, 0xf6);
    pub const PANEL_2: Color32 = Color32::from_rgb(0xee, 0xf1, 0xeb);
    pub const BORDER: Color32 = Color32::from_rgb(0xd3, 0xda, 0xcf);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x6f, 0x82, 0x76);
    pub const TEXT: Color32 = Color32::from_rgb(0x16, 0x26, 0x1d);
    pub const MUTED: Color32 = Color32::from_rgb(0x55, 0x68, 0x5c);
    pub const ACCENT: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0xf8, 0xfa, 0xf6);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xb4, 0x23, 0x18);
    pub const GLASS: Color32 = Color32::from_rgb(0xf8, 0xfa, 0xf6);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0xf8, 0xfa, 0xf6);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0x8a, 0x53, 0x00);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0xff, 0xf8, 0xe6);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0xdd, 0xe6, 0xdf);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x2f, 0x6b, 0x3f);
}

/// Forest-night colours: the dark theme.
pub mod dark {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0x0e, 0x1f, 0x17);
    pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x29, 0x1f);
    pub const PANEL_2: Color32 = Color32::from_rgb(0x1b, 0x33, 0x27);
    pub const BORDER: Color32 = Color32::from_rgb(0x2a, 0x43, 0x34);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x6e, 0x8c, 0x7a);
    pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xee, 0xe6);
    pub const MUTED: Color32 = Color32::from_rgb(0x9f, 0xb2, 0xa5);
    pub const ACCENT: Color32 = Color32::from_rgb(0xa7, 0xd8, 0xb6);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0x0e, 0x1f, 0x17);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xf0, 0x85, 0x7a);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0x24, 0x40, 0x2f);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x8f, 0xc9, 0x9f);
    pub const GLASS: Color32 = Color32::from_rgb(0x15, 0x29, 0x1f);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0x15, 0x29, 0x1f);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0xa7, 0xd8, 0xb6);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0x1f, 0x17, 0x08);
}

/// Midnight colours: a blue dark theme.
pub mod midnight {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0x0b, 0x10, 0x20);
    pub const PANEL: Color32 = Color32::from_rgb(0x12, 0x1a, 0x2e);
    pub const PANEL_2: Color32 = Color32::from_rgb(0x18, 0x22, 0x3a);
    pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x32, 0x4f);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x6b, 0x7c, 0xa8);
    pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xec, 0xf7);
    pub const MUTED: Color32 = Color32::from_rgb(0x9a, 0xa8, 0xc7);
    pub const ACCENT: Color32 = Color32::from_rgb(0x8f, 0xb8, 0xff);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0x0b, 0x10, 0x20);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x8a, 0x80);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0x1f, 0x2c, 0x4d);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x8f, 0xd6, 0xa0);
    pub const GLASS: Color32 = Color32::from_rgb(0x12, 0x1a, 0x2e);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0x12, 0x1a, 0x2e);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0x8f, 0xb8, 0xff);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0x1f, 0x17, 0x08);
}

/// Sand colours: a warm light theme.
pub mod sand {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0xf1, 0xe9, 0xdc);
    pub const PANEL: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xee);
    pub const PANEL_2: Color32 = Color32::from_rgb(0xf5, 0xed, 0xe0);
    pub const BORDER: Color32 = Color32::from_rgb(0xdd, 0xd0, 0xbb);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x7d, 0x6a, 0x52);
    pub const TEXT: Color32 = Color32::from_rgb(0x2b, 0x21, 0x17);
    pub const MUTED: Color32 = Color32::from_rgb(0x62, 0x53, 0x3f);
    pub const ACCENT: Color32 = Color32::from_rgb(0x8a, 0x3b, 0x12);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xee);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xa6, 0x1b, 0x1b);
    pub const GLASS: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xee);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xee);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0x8a, 0x3b, 0x12);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0x8a, 0x53, 0x00);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0xff, 0xf8, 0xe6);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0xea, 0xdf, 0xcb);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x2a, 0x62, 0x2a);
}

/// Ocean colours: a cool light theme.
pub mod ocean {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0xe6, 0xee, 0xf3);
    pub const PANEL: Color32 = Color32::from_rgb(0xf7, 0xfb, 0xfd);
    pub const PANEL_2: Color32 = Color32::from_rgb(0xed, 0xf4, 0xf8);
    pub const BORDER: Color32 = Color32::from_rgb(0xc9, 0xd9, 0xe3);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x55, 0x77, 0x89);
    pub const TEXT: Color32 = Color32::from_rgb(0x0f, 0x23, 0x30);
    pub const MUTED: Color32 = Color32::from_rgb(0x45, 0x60, 0x72);
    pub const ACCENT: Color32 = Color32::from_rgb(0x0b, 0x4f, 0x6c);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0xf7, 0xfb, 0xfd);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xb4, 0x23, 0x18);
    pub const GLASS: Color32 = Color32::from_rgb(0xf7, 0xfb, 0xfd);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0xf7, 0xfb, 0xfd);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0x0b, 0x4f, 0x6c);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0x8a, 0x53, 0x00);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0xff, 0xf8, 0xe6);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0xd6, 0xe7, 0xf0);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x1b, 0x63, 0x40);
}

/// High-contrast colours: white and yellow on black.
pub mod contrast {
    use super::Color32;

    pub const BG: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const PANEL: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
    pub const PANEL_2: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const BORDER: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);
    pub const TEXT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const MUTED: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd6);
    pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0xd6, 0x0a);
    pub const ACCENT_INK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const LIVE: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const LIVE_INK: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x9b, 0x9b);
    pub const FOCUS_FILL: Color32 = Color32::from_rgb(0x2e, 0x2a, 0x00);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x7d, 0xff, 0x9b);
    pub const GLASS: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
    pub const GLASS_STRONG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
    pub const PIN_FRIEND: Color32 = Color32::from_rgb(0xf4, 0xc2, 0x1b);
    pub const PIN_SELF: Color32 = Color32::from_rgb(0xff, 0xd6, 0x0a);
    pub const SCRIM: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const INK: Color32 = Color32::from_rgb(0x1c, 0x24, 0x1f);
    pub const ON_SCRIM: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const BRAND_START: Color32 = Color32::from_rgb(0x1f, 0x46, 0x36);
    pub const BRAND_MID: Color32 = Color32::from_rgb(0x18, 0x38, 0x2a);
    pub const BRAND_END: Color32 = Color32::from_rgb(0x11, 0x2a, 0x1f);
    pub const BRAND_INK: Color32 = Color32::from_rgb(0xe9, 0xec, 0xe6);
    pub const STATUS_WARNING: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
    pub const STATUS_WARNING_INK: Color32 = Color32::from_rgb(0x1f, 0x17, 0x08);
}

/// Spacing: space-1 to space-6, in points.
pub mod space {
    pub const SPACE_1: f32 = 4.0;
    pub const SPACE_2: f32 = 8.0;
    pub const SPACE_3: f32 = 12.0;
    pub const SPACE_4: f32 = 16.0;
    pub const SPACE_5: f32 = 24.0;
    pub const SPACE_6: f32 = 32.0;
}

/// Corner radii for egui's u8 radius. Percentages have no u8 form and are left out.
pub mod radius {
    pub const NONE: u8 = 0;
    pub const SM: u8 = 8;
    pub const MD: u8 = 12;
    pub const LG: u8 = 14;
    /// 999px clamped to the u8 maximum.
    pub const PILL: u8 = 255;
    pub const SHEET: u8 = 14;
}

/// Type steps in points: caption, label, body, body-lg, title and display.
pub mod type_scale {
    pub const CAPTION: f32 = 12.0;
    pub const LABEL: f32 = 14.0;
    pub const BODY: f32 = 15.0;
    pub const BODY_LG: f32 = 17.0;
    pub const TITLE: f32 = 20.0;
    pub const DISPLAY: f32 = 26.0;
}

/// Motion durations in milliseconds.
pub mod motion {
    pub const FAST_MS: u64 = 120;
    pub const BASE_MS: u64 = 200;
    pub const SLOW_MS: u64 = 320;
}
