//! Emergency screen
use super::spot_pick::Form;
use super::theme;
use super::{PendingAction, PinpointAppUI};
use eframe::egui::{self, RichText};

impl PinpointAppUI {
    pub fn draw_emergency_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("emergency_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_emergency_body(ui, ctx));
    }

    fn draw_emergency_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Emergency");
        ui.add_space(4.0);
        theme::caption(
            ui,
            "Only friends with an active share from you can see an alert.",
        );
        ui.add_space(10.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Send alert");
            ui.colored_label(
                theme::danger_col(),
                RichText::new(
                    "Sends an alert and your location to the friends you share with. \
                     Paused shares stay paused.",
                )
                .size(crate::ui::tokens::type_scale::LABEL),
            );
            theme::caption(
                ui,
                "Pinpoint is not an emergency service. In an emergency, call your local emergency number.",
            );
            ui.add_space(4.0);
            // Each label stays with its own field when a narrow screen wraps them.
            ui.horizontal_wrapped(|ui| {
                for (label, value, hint) in [
                    ("Latitude", &mut self.emergency.lat, "e.g. 41.89"),
                    ("Longitude", &mut self.emergency.lon, "e.g. -87.63"),
                ] {
                    ui.allocate_ui(egui::vec2(220.0, 44.0), |ui| {
                        ui.horizontal(|ui| {
                            theme::labelled_field(ui, label, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(value)
                                        .margin(crate::ui::theme::FIELD_MARGIN)
                                        .hint_text(hint)
                                        .desired_width(110.0),
                                )
                            });
                        });
                    });
                }
            });
            self.draw_position_helpers(ui, Form::Emergency);
            ui.add_space(8.0);
            // The first tap only asks for confirmation. An alert goes to the
            // friends you share with and publishes your location, so it must not
            // fire on a single accidental tap.
            let confirm_id = egui::Id::new("emergency_confirming");
            let confirming = ui.data(|d| d.get_temp::<bool>(confirm_id).unwrap_or(false));
            if !confirming {
                if theme::button(ui, "Send emergency alert", theme::ButtonVariant::Danger).clicked()
                {
                    ui.data_mut(|d| d.insert_temp(confirm_id, true));
                }
            } else {
                ui.label(
                    RichText::new(
                        "Send it now? This sends your location to the friends you share with. Paused shares stay paused.",
                    )
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .color(theme::danger_col()),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if theme::button(ui, "Send emergency alert", theme::ButtonVariant::Danger)
                        .clicked()
                    {
                        ui.data_mut(|d| d.insert_temp(confirm_id, false));
                        if let (Ok(lat), Ok(lon)) = (
                            self.emergency.lat.trim().parse::<f64>(),
                            self.emergency.lon.trim().parse::<f64>(),
                        ) {
                            self.spawn_action(PendingAction::TriggerEmergency { lat, lon }, ctx);
                        } else {
                            self.app
                                .set_error(Some("Enter valid latitude/longitude".to_string()));
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        ui.data_mut(|d| d.insert_temp(confirm_id, false));
                    }
                });
            }
        });
        ui.add_space(10.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Alerts");
            let data = self.app.data();
            let d = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if d.emergencies.is_empty() {
                theme::caption(ui, "No alerts.");
            }
            for e in &d.emergencies {
                ui.label(format!(
                    "{} ({:.4}, {:.4}) · {} · resolved: {}",
                    e.user_name, e.latitude, e.longitude, e.created_at, e.resolved
                ));
            }
        });
    }
}
