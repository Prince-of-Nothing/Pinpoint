//! Trips and check-ins screen
use super::spot_pick::Form;
use super::theme;
use super::{PendingAction, PinpointAppUI};
use eframe::egui::{self};

/// A check-in's kind in plain words, not the stored value.
fn kind_label(kind: &str) -> &str {
    match kind {
        "manual" => "Check-in",
        "scheduled" => "Scheduled",
        "trip" => "Trip",
        other => other,
    }
}

impl PinpointAppUI {
    pub fn draw_trips_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("trips_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_trips_body(ui, ctx));
    }

    fn draw_trips_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Trips & check-ins");
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "New check-in");
            theme::labelled_field(ui, "Latitude", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.trips.lat)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .desired_width(110.0),
                )
            });
            theme::labelled_field(ui, "Longitude", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.trips.lon)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .desired_width(110.0),
                )
            });
            self.draw_position_helpers(ui, Form::Trips);
            theme::labelled_field(ui, "Note", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.trips.note)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .char_limit(2000)
                        .desired_width(220.0),
                )
            });
            ui.horizontal_wrapped(|ui| {
                for kind in ["manual", "scheduled", "trip"] {
                    ui.selectable_value(&mut self.trips.kind, kind.to_string(), kind_label(kind));
                }
            });
            if theme::primary_button(ui, "Check in").clicked() {
                if let (Ok(lat), Ok(lon)) = (
                    self.trips.lat.trim().parse::<f64>(),
                    self.trips.lon.trim().parse::<f64>(),
                ) {
                    self.spawn_action(
                        PendingAction::CreateCheckIn {
                            lat,
                            lon,
                            note: self.trips.note.clone(),
                            kind: self.trips.kind.clone(),
                        },
                        ctx,
                    );
                } else {
                    self.app
                        .set_error(Some("Enter valid latitude/longitude".to_string()));
                }
            }
        });
        ui.add_space(8.0);
        self.draw_track_card(ui);
        ui.add_space(8.0);
        self.draw_saved_tracks(ui);
        ui.add_space(8.0);
        self.draw_track_import(ui);
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Recent check-ins");
            let data = self.app.data();
            let d = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if d.check_ins.is_empty() {
                ui.label("No check-ins yet.");
            }
            for c in &d.check_ins {
                ui.label(format!(
                    "[{}] {} ({:.4}, {:.4}) — {} @ {}",
                    kind_label(&c.kind),
                    c.user_name,
                    c.latitude,
                    c.longitude,
                    c.note,
                    c.created_at
                ));
            }
        });
    }
}
