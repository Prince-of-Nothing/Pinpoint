//! Saved places screen
use super::spot_pick::Form;
use super::theme;
use super::PinpointAppUI;
use eframe::egui::{self, RichText};

/// Parse and range-check the coordinates typed for a saved place. Returns the
/// `(lat, lon)` pair, or the message the screen shows.
pub(crate) fn parse_bookmark_location(lat: &str, lon: &str) -> Result<(f64, f64), String> {
    let (Ok(lat), Ok(lon)) = (lat.trim().parse::<f64>(), lon.trim().parse::<f64>()) else {
        return Err("Enter valid latitude/longitude".to_string());
    };
    let check = crate::security::validation::validate_location(lat, lon, None);
    if check.is_valid() {
        return Ok((lat, lon));
    }
    Err(check
        .errors
        .first()
        .cloned()
        .unwrap_or_else(|| "Enter valid latitude/longitude".to_string()))
}

impl PinpointAppUI {
    pub fn draw_bookmarks_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("bookmarks_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_bookmarks_body(ui, ctx));
    }

    fn draw_bookmarks_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Saved places (on-device only)");
        ui.add_space(8.0);
        let store = crate::bookmarks::BookmarkStore::default_location();
        let list = store.list();
        self.app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .bookmarks_count = list.len();
        theme::full_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{} saved", list.len()));
                if !list.is_empty() && ui.button("Copy GeoJSON").clicked() {
                    ctx.copy_text(store.to_geojson());
                    self.app
                        .set_notice(Some("Copied bookmarks GeoJSON to clipboard.".to_string()));
                }
            });
            for b in &list {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} ({:.4}, {:.4})",
                        b.name, b.latitude, b.longitude
                    ));
                    if ui.button("Remove").clicked() {
                        store.remove(&b.id);
                        self.app.refresh_bookmarks();
                    }
                    if ui.button("Map").clicked() {
                        self.focus_map_at(b.latitude, b.longitude);
                    }
                    if ui.button("Share").clicked() {
                        self.share_text(
                            ctx,
                            &format!(
                                "geo:{:.5},{:.5}?q={}",
                                b.latitude,
                                b.longitude,
                                crate::ui::map::encode_component(&b.name)
                            ),
                        );
                    }
                });
            }
            if list.is_empty() {
                ui.label("Nothing saved yet — add a place below.");
            }
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Add place");
            theme::labelled_field(ui, "Name", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.bookmarks.name)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .desired_width(200.0),
                )
            });
            theme::labelled_field(ui, "Latitude", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.bookmarks.lat)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .desired_width(120.0),
                )
            });
            theme::labelled_field(ui, "Longitude", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.bookmarks.lon)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .desired_width(120.0),
                )
            });
            self.draw_position_helpers(ui, Form::Saved);
            ui.add_space(4.0);
            if theme::primary_button(ui, "Save").clicked() {
                match parse_bookmark_location(&self.bookmarks.lat, &self.bookmarks.lon) {
                    Ok((lat, lon)) => {
                        let name = if self.bookmarks.name.trim().is_empty() {
                            "Saved place".to_string()
                        } else {
                            self.bookmarks.name.clone()
                        };
                        store.add(&name, lat, lon);
                        self.app.refresh_bookmarks();
                        self.bookmarks.name.clear();
                        self.bookmarks.lat.clear();
                        self.bookmarks.lon.clear();
                        self.app
                            .set_notice(Some("Place saved on-device.".to_string()));
                    }
                    Err(message) => self.app.set_error(Some(message)),
                }
                let _ = ctx;
            }
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Import GeoJSON");
            ui.label(
                RichText::new(
                    "Paste a FeatureCollection exported from Pinpoint (Saved, then Copy GeoJSON).",
                )
                .size(crate::ui::tokens::type_scale::CAPTION)
                .color(theme::muted_col()),
            );
            theme::labelled_field(ui, "GeoJSON to import", |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.bookmarks.import_text)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .hint_text("{\"type\":\"FeatureCollection\",...}")
                        .desired_rows(6)
                        .desired_width(ui.available_width()),
                )
            });
            if ui.button("Import GeoJSON").clicked() {
                match store.import_geojson(&self.bookmarks.import_text) {
                    Ok(summary) => {
                        self.app.refresh_bookmarks();
                        let message = format!(
                            "Imported {} places ({} duplicates, {} invalid, {} over limit).",
                            summary.imported,
                            summary.duplicates,
                            summary.invalid,
                            summary.over_limit
                        );
                        if summary.imported > 0 {
                            self.bookmarks.import_text.clear();
                            self.app.set_notice(Some(message));
                        } else {
                            self.app
                                .set_error(Some(format!("{message} No new places were imported.")));
                        }
                    }
                    Err(error) => self.app.set_error(Some(error)),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::parse_bookmark_location;

    #[test]
    fn a_valid_pair_is_parsed_and_trimmed() {
        assert_eq!(
            parse_bookmark_location(" 47.01 ", "28.86\t"),
            Ok((47.01, 28.86))
        );
    }

    #[test]
    fn an_out_of_range_latitude_is_refused() {
        let error = parse_bookmark_location("200", "200").expect_err("latitude");
        assert!(error.contains("Latitude"), "{error}");
    }

    #[test]
    fn an_out_of_range_longitude_is_refused() {
        let error = parse_bookmark_location("47.01", "-200").expect_err("longitude");
        assert!(error.contains("Longitude"), "{error}");
    }

    #[test]
    fn non_numeric_input_is_refused_with_the_form_message() {
        assert_eq!(
            parse_bookmark_location("north", "28.86"),
            Err("Enter valid latitude/longitude".to_string())
        );
        assert_eq!(
            parse_bookmark_location("47.01", ""),
            Err("Enter valid latitude/longitude".to_string())
        );
    }
}
