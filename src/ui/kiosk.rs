//! Kiosk / check-in screen for Pinpoint (portable webapp logic for egui).

use super::theme;
use super::{PendingAction, PinpointAppUI};
use eframe::egui::{self, RichText};

impl PinpointAppUI {
    pub fn draw_kiosk_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("kiosk_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_kiosk_body(ui, ctx));
    }

    fn draw_kiosk_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Kiosk & Share Check-In");
        ui.add_space(4.0);
        theme::caption(ui, "Check in from a shared kiosk link");
        ui.add_space(10.0);

        theme::card(ui, |ui| {
            ui.label(
                RichText::new("Share Link / Check-In Token")
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                theme::labelled_field(ui, "Share token or check-in code", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.kiosk.token_input)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .desired_width(280.0_f32.min(ui.available_width())),
                    )
                });
                if theme::primary_button(ui, "Resolve Token").clicked() {
                    let token = self.kiosk.token_input.trim().to_string();
                    if !token.is_empty() {
                        self.spawn_action(PendingAction::KioskResolveToken { token }, ctx);
                    } else {
                        self.app.set_error(Some("Enter a token to resolve.".into()));
                    }
                }
            });
        });

        let qr_token = self.kiosk.token_input.trim().to_string();
        if !qr_token.is_empty() {
            ui.add_space(8.0);
            theme::card(ui, |ui| {
                ui.label(
                    RichText::new("Scan to open this kiosk")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .strong(),
                );
                let link = format!("pinpoint://kiosk?token={qr_token}");
                super::qr::draw_qr(ui, &link, 180.0);
                ui.label(RichText::new(link).size(crate::ui::tokens::type_scale::CAPTION));
                if ui.button("Share link").clicked() {
                    self.share_text(ctx, &format!("pinpoint://kiosk?token={qr_token}"));
                }
            });
        }

        ui.add_space(12.0);

        let resolved = self
            .app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .kiosk_resolved
            .clone();

        if let Some(resolved) = resolved {
            theme::card(ui, |ui| {
                theme::card_title(ui, "Resolved Share Link");
                ui.add_space(4.0);
                ui.label(format!("Token: {}", resolved.token));
                if let Some(label) = &resolved.label {
                    ui.label(format!("Label: {label}"));
                }
                if let Some(exp) = &resolved.expires_at {
                    ui.label(format!("Expires: {exp}"));
                }
                if resolved.consent_required {
                    ui.add_space(4.0);
                    ui.checkbox(
                        &mut self.kiosk.consent_accepted,
                        "I consent to viewing location & submitting check-ins for this share link",
                    );
                } else {
                    self.kiosk.consent_accepted = true;
                }

                if !resolved.consent_required || self.kiosk.consent_accepted {
                    ui.add_space(8.0);
                    if let Some(loc) = &resolved.location {
                        ui.label(RichText::new("Shared Location:").strong());
                        ui.label(format!("User: {}", loc.user_name));
                        ui.label(format!(
                            "Coordinates: {:.5}, {:.5}",
                            loc.latitude, loc.longitude
                        ));
                        ui.label(format!("Precision: {}", loc.precision_level));
                        ui.label(format!("Updated: {}", loc.updated_at));
                        if ui.button("Show on Map").clicked() {
                            self.focus_map_at(loc.latitude, loc.longitude);
                        }
                    } else {
                        ui.label("No active location payload associated with this token.");
                    }
                }
            });

            ui.add_space(12.0);

            if !resolved.consent_required || self.kiosk.consent_accepted {
                theme::card(ui, |ui| {
                    theme::card_title(ui, "Submit Kiosk Check-In");
                    ui.add_space(4.0);
                    theme::labelled_field(ui, "Check-in note (optional)", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.kiosk.note_input)
                                .margin(crate::ui::theme::FIELD_MARGIN)
                                .hint_text("e.g. Arrived at station")
                                .char_limit(2000)
                                .desired_width(320.0),
                        )
                    });
                    ui.add_space(8.0);
                    if theme::primary_button(ui, "Submit Check-In").clicked() {
                        let token = resolved.token.clone();
                        let note = (!self.kiosk.note_input.trim().is_empty())
                            .then(|| self.kiosk.note_input.trim().to_string());
                        let req = crate::webapp::kiosk::KioskCheckInRequest {
                            token,
                            note,
                            latitude: None,
                            longitude: None,
                        };
                        self.spawn_action(PendingAction::KioskSubmitCheckIn { request: req }, ctx);
                    }
                });
            }
        }
    }
}
