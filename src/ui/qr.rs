//! Small QR renderer for deep links shown inside egui.

use eframe::egui::{self, Color32};

pub(crate) fn draw_qr(ui: &mut egui::Ui, data: &str, size: f32) {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return;
    };
    let width = code.width();
    let colors = code.to_colors();
    // Four modules of white border on every side, as QR readers expect. Without it,
    // a camera often cannot find the code.
    const QUIET_ZONE: f32 = 4.0;
    let module = size / (width as f32 + 2.0 * QUIET_ZONE);
    let origin = QUIET_ZONE * module;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    for (index, color) in colors.iter().enumerate() {
        if *color == qrcode::Color::Dark {
            let x = rect.left() + origin + (index % width) as f32 * module;
            let y = rect.top() + origin + (index / width) as f32 * module;
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(module, module)),
                0.0,
                Color32::BLACK,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn qr_matrix_matches_width() {
        let code = qrcode::QrCode::new(b"pinpoint://kiosk?token=abc123").unwrap();
        let colors = code.to_colors();
        assert!(code.width() >= 21);
        assert_eq!(colors.len(), code.width() * code.width());
    }

    #[test]
    fn an_enrolment_uri_fits_a_qr_code() {
        let secret = crate::security::mfa::generate_secret();
        let uri = crate::security::mfa::otpauth_uri(
            &secret,
            "someone.with.a.long.address@example.com",
            "Pinpoint",
        );
        let code = qrcode::QrCode::new(uri.as_bytes()).expect("URI fits a QR code");
        assert!(
            code.width() >= 21,
            "a version-1 code is at least 21 modules"
        );
    }
}
