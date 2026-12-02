//! Track recording on the Trips screen. The owner starts a track, Pinpoint
//! takes a GPS fix every five seconds while the app is open, and the owner
//! saves or discards it. Tracks stay on this device until they are deleted or
//! exported.

use super::theme;
use super::PinpointAppUI;
use crate::gpx::{self, TrackFileError};
use crate::kml;
use crate::platform::{self, LocationPermission};
use crate::tracks::{self, FixOutcome, ProfilePoint, RecorderState, Track, TrackStore};
use eframe::egui::{self, Align2, FontId, RichText, Sense, Shape, Stroke, Vec2};
use std::time::{Duration, Instant};

/// How often an open track asks the platform for a fix.
const FIX_EVERY: Duration = Duration::from_secs(5);
/// Height of the elevation profile, in points.
const PROFILE_HEIGHT: f32 = 120.0;

/// A choice from the saved-tracks list, applied after the list is drawn.
enum SavedAction {
    Show(String),
    Delete(String),
    CancelDelete,
    Export { id: String, kml: bool },
}

/// Most characters an import paste may hold (about 4 MB of text).
const MAX_IMPORT_CHARS: usize = 4_000_000;

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The first timed point, used to order saved tracks newest first.
fn started_ms(track: &Track) -> i64 {
    track.points.iter().find_map(|p| p.time_ms).unwrap_or(0)
}

fn speed_text(speed_mps: Option<f64>) -> String {
    speed_mps.map_or_else(|| "-".to_string(), |s| format!("{:.1} km/h", s * 3.6))
}

impl PinpointAppUI {
    /// Called every frame. While a track is recording, it takes a fix at most
    /// every [`FIX_EVERY`] and keeps the repaint timer running.
    pub(crate) fn tick_track_recording(&mut self, ctx: &egui::Context) {
        if !self.track_recorder.is_recording() {
            return;
        }
        let now = Instant::now();
        let due = self
            .track_last_fix
            .is_none_or(|last| now.duration_since(last) >= FIX_EVERY);
        if due {
            self.track_last_fix = Some(now);
            if let Some(fix) = platform::default_gps_provider().current_fix() {
                if self.track_recorder.push_fix(fix, now_ms()) == FixOutcome::Full {
                    self.track_recorder.pause();
                    self.app.set_notice(Some(
                        "This track is full, so recording paused. Save it to keep it.".to_string(),
                    ));
                }
            }
        }
        ctx.request_repaint_after(FIX_EVERY);
    }

    pub(crate) fn draw_track_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            theme::card_title(ui, "Record a track");
            theme::caption(
                ui,
                "Pinpoint takes a GPS fix every 5 seconds while it is open, and keeps only \
                 fixes accurate to 50 m or better. Tracks stay on this device.",
            );
            ui.add_space(6.0);
            match self.track_recorder.state() {
                RecorderState::Idle => self.draw_track_start(ui),
                RecorderState::Recording | RecorderState::Paused => self.draw_track_live(ui),
            }
        });
    }

    fn draw_track_start(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.track_name)
                .hint_text("Track name (optional)")
                .char_limit(tracks::MAX_NAME_CHARS)
                .desired_width(240.0),
        );
        if theme::primary_button(ui, "Start recording").clicked() {
            self.start_track_recording();
        }
    }

    fn start_track_recording(&mut self) {
        if platform::ensure_location_permission() != LocationPermission::Granted {
            self.app.set_notice(Some(
                "Allow location access in system settings, then start recording again.".to_string(),
            ));
            return;
        }
        let name = self.track_name.clone();
        if self.track_recorder.start(&name, now_ms()) {
            self.track_name.clear();
            self.track_last_fix = None;
            self.track_confirm_discard = false;
            self.app.set_notice(Some(
                "Recording started. Keep Pinpoint open so fixes keep coming.".to_string(),
            ));
        }
    }

    fn draw_track_live(&mut self, ui: &mut egui::Ui) {
        let recording = self.track_recorder.is_recording();
        let stats = self.track_recorder.stats();
        let points = self.track_recorder.points().len();
        let state = if recording { "Recording" } else { "Paused" };
        ui.label(RichText::new(format!("{state}: {}", self.track_recorder.name())).strong());
        ui.label(format!(
            "{} · {} · {points} points",
            tracks::format_distance(stats.distance_m),
            tracks::format_duration_ms(stats.duration_ms),
        ));
        ui.label(format!(
            "Moving {} · average {} · top {}",
            tracks::format_duration_ms(stats.moving_ms),
            speed_text(stats.average_moving_speed_mps),
            speed_text(stats.max_speed_mps),
        ));
        match (stats.elevation_gain_m, stats.elevation_loss_m) {
            (Some(gain), Some(loss)) => {
                ui.label(format!("Climb {gain:.0} m · descent {loss:.0} m"));
            }
            _ => {
                theme::caption(
                    ui,
                    "This device has not reported altitude, so there is no climb yet.",
                );
            }
        }
        let profile =
            tracks::elevation_profile(self.track_recorder.points(), tracks::PROFILE_SAMPLES);
        draw_elevation_profile(ui, &profile, stats.distance_m);
        ui.horizontal(|ui| {
            if recording {
                if ui.button("Pause").clicked() {
                    self.track_recorder.pause();
                }
            } else if ui.button("Resume").clicked() {
                self.track_recorder.resume();
            }
            if theme::primary_button(ui, "Save and stop").clicked() {
                self.save_open_track();
            }
            if self.track_confirm_discard {
                if ui.button("Confirm discard").clicked() {
                    self.track_recorder.discard();
                    self.track_confirm_discard = false;
                }
                if ui.button("Keep track").clicked() {
                    self.track_confirm_discard = false;
                }
            } else if ui.button("Discard").clicked() {
                self.track_confirm_discard = true;
            }
        });
    }

    fn save_open_track(&mut self) {
        let Some(track) = self.track_recorder.snapshot(now_ms()) else {
            return;
        };
        let points = track.points.len();
        match TrackStore::default_location().save(track) {
            Ok(()) => {
                self.track_recorder.discard();
                self.track_confirm_discard = false;
                self.track_saved = None;
                self.app
                    .set_notice(Some(format!("Saved a track with {points} points.")));
            }
            // The open track is still there, so the owner can keep recording
            // and try again.
            Err(error) => self.app.set_error(Some(error.to_string())),
        }
    }

    /// Saved tracks, newest first, with the elevation profile of the one the
    /// owner opened. The list is read from disk once and refreshed after each
    /// change, not on every frame.
    pub(crate) fn draw_saved_tracks(&mut self, ui: &mut egui::Ui) {
        if self.track_saved.is_none() {
            self.track_saved = Some(
                TrackStore::default_location()
                    .load()
                    .map_err(|error| error.to_string()),
            );
        }
        let mut action: Option<SavedAction> = None;
        let confirm_delete = self.track_confirm_delete.clone();
        let selected = self.track_selected.clone();
        theme::card(ui, |ui| {
            theme::card_title(ui, "Saved tracks");
            match self.track_saved.as_ref() {
                None => {}
                Some(Err(message)) => {
                    ui.label(message.as_str());
                }
                Some(Ok(all)) if all.is_empty() => {
                    theme::caption(ui, "No saved tracks yet. Record one above, then save it.");
                }
                Some(Ok(all)) => {
                    let mut ordered: Vec<&Track> = all.iter().collect();
                    ordered.sort_by_key(|t| std::cmp::Reverse(started_ms(t)));
                    for track in &ordered {
                        let stats = tracks::compute_stats(&track.points);
                        ui.label(RichText::new(&track.name).strong());
                        theme::caption(
                            ui,
                            format!(
                                "{} · {} · {} points",
                                tracks::format_distance(stats.distance_m),
                                tracks::format_duration_ms(stats.duration_ms),
                                track.points.len(),
                            ),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Show profile").clicked() {
                                action = Some(SavedAction::Show(track.id.clone()));
                            }
                            if confirm_delete.as_deref() == Some(track.id.as_str()) {
                                if ui.button("Confirm delete").clicked() {
                                    action = Some(SavedAction::Delete(track.id.clone()));
                                }
                                if ui.button("Cancel").clicked() {
                                    action = Some(SavedAction::CancelDelete);
                                }
                            } else if ui.button("Delete").clicked() {
                                action = Some(SavedAction::Delete(track.id.clone()));
                            }
                            if ui.button("Export GPX").clicked() {
                                action = Some(SavedAction::Export {
                                    id: track.id.clone(),
                                    kml: false,
                                });
                            }
                            if ui.button("Export KML").clicked() {
                                action = Some(SavedAction::Export {
                                    id: track.id.clone(),
                                    kml: true,
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                    if let Some(open) = selected
                        .as_deref()
                        .and_then(|id| all.iter().find(|t| t.id == id))
                    {
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Elevation: {}", open.name)).strong());
                        let profile =
                            tracks::elevation_profile(&open.points, tracks::PROFILE_SAMPLES);
                        let total = tracks::compute_stats(&open.points).distance_m;
                        draw_elevation_profile(ui, &profile, total);
                        theme::caption(
                            ui,
                            "Altitude is what the device reported. GPS altitude is rough, so \
                             treat climb figures as estimates.",
                        );
                    }
                }
            }
        });
        match action {
            Some(SavedAction::Show(id)) => {
                self.track_confirm_delete = None;
                self.track_selected = Some(id);
            }
            Some(SavedAction::Delete(id)) => {
                if self.track_confirm_delete.as_deref() == Some(id.as_str()) {
                    self.delete_saved_track(&id);
                } else {
                    self.track_confirm_delete = Some(id);
                }
            }
            Some(SavedAction::CancelDelete) => self.track_confirm_delete = None,
            Some(SavedAction::Export { id, kml }) => self.export_saved_track(&id, kml),
            None => {}
        }
    }

    /// Paste a GPX or KML file to bring its tracks onto this device.
    pub(crate) fn draw_track_import(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.collapsing("Import a track", |ui| {
                theme::caption(
                    ui,
                    "Paste the text of a GPX or KML file, up to 4 MB. Its tracks are saved on this device.",
                );
                ui.add(
                    egui::TextEdit::multiline(&mut self.track_import_text)
                        .hint_text("<gpx ...> or <kml ...>")
                        .char_limit(MAX_IMPORT_CHARS)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
                if theme::primary_button(ui, "Import tracks").clicked() {
                    self.import_track_text();
                }
            });
        });
    }

    fn import_track_text(&mut self) {
        let text = self.track_import_text.clone();
        let now = now_ms();
        let parsed = if text.contains("<gpx") {
            gpx::parse_gpx_tracks(&text, now)
        } else if text.contains("<kml") {
            kml::parse_kml_tracks(&text, now)
        } else {
            Err(TrackFileError::Malformed(
                "it has no gpx or kml root element".to_string(),
            ))
        };
        let found = match parsed {
            Ok(found) => found,
            Err(error) => {
                self.app.set_error(Some(error.to_string()));
                return;
            }
        };
        let store = TrackStore::default_location();
        let mut saved = 0usize;
        let mut failure: Option<String> = None;
        for track in found {
            match store.save(track) {
                Ok(()) => saved += 1,
                Err(error) => {
                    failure = Some(error.to_string());
                    break;
                }
            }
        }
        self.track_saved = None;
        match failure {
            None => {
                self.track_import_text.clear();
                self.app
                    .set_notice(Some(format!("Imported {saved} track(s).")));
            }
            // The paste stays, so nothing has to be pasted again after the
            // owner frees up room.
            Some(message) => self
                .app
                .set_error(Some(format!("Imported {saved} before stopping. {message}"))),
        }
    }

    fn export_saved_track(&mut self, id: &str, kml_format: bool) {
        let Some(track) = TrackStore::default_location().get(id) else {
            self.track_saved = None;
            self.app
                .set_error(Some("That track is no longer saved.".to_string()));
            return;
        };
        let (body, extension) = if kml_format {
            (kml::track_to_kml(&track), "kml")
        } else {
            (gpx::track_to_gpx(&track), "gpx")
        };
        match write_export(&track, extension, &body) {
            Ok(path) => self
                .app
                .set_notice(Some(format!("Exported to {}", path.display()))),
            Err(message) => self.app.set_error(Some(message)),
        }
    }

    fn delete_saved_track(&mut self, id: &str) {
        self.track_confirm_delete = None;
        match TrackStore::default_location().delete(id) {
            Ok(removed) => {
                if self.track_selected.as_deref() == Some(id) {
                    self.track_selected = None;
                }
                self.track_saved = None;
                if removed {
                    self.app.set_notice(Some("Track deleted.".to_string()));
                }
            }
            Err(error) => self.app.set_error(Some(error.to_string())),
        }
    }
}

/// Writes an export under the app data folder's `exports/` directory, the same
/// folder route GPX files use. Returns the file's path.
fn write_export(track: &Track, extension: &str, body: &str) -> Result<std::path::PathBuf, String> {
    let dir = platform::app_data_dir()
        .ok_or_else(|| "This device has no folder to export to.".to_string())?
        .join("exports");
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create the export folder: {error}"))?;
    let path = dir.join(format!(
        "{}-{}.{extension}",
        file_slug(&track.name),
        track.id
    ));
    std::fs::write(&path, body).map_err(|error| format!("Could not write the export: {error}"))?;
    Ok(path)
}

/// A file-name part from a track name: ASCII letters and digits, the rest
/// dashes, at most 40 characters.
fn file_slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Draws altitude against distance in a filled panel. The line is scaled to
/// its own range, so a flat track still reads as flat, not as noise.
fn draw_elevation_profile(ui: &mut egui::Ui, profile: &[ProfilePoint], total_m: f64) {
    let width = ui.available_width().clamp(160.0, 640.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, PROFILE_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals().clone();
    painter.rect_filled(rect, egui::CornerRadius::same(8), visuals.extreme_bg_color);
    if profile.len() < 2 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No altitude data to draw yet.",
            FontId::proportional(13.0),
            visuals.weak_text_color(),
        );
        return;
    }
    let low = profile
        .iter()
        .map(|p| p.altitude_m)
        .fold(f64::INFINITY, f64::min);
    let high = profile
        .iter()
        .map(|p| p.altitude_m)
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (high - low).max(5.0);
    let length = profile.last().map_or(0.0, |p| p.distance_m).max(1.0);
    let inner = rect.shrink2(Vec2::new(12.0, 26.0));
    let line: Vec<egui::Pos2> = profile
        .iter()
        .map(|p| {
            let x = inner.left() + (p.distance_m / length) as f32 * inner.width();
            let y = inner.bottom() - ((p.altitude_m - low) / span) as f32 * inner.height();
            egui::pos2(x, y)
        })
        .collect();
    painter.add(Shape::line(
        line,
        Stroke::new(2.0_f32, visuals.hyperlink_color),
    ));
    let font = FontId::proportional(12.0);
    let weak = visuals.weak_text_color();
    painter.text(
        rect.left_top() + Vec2::new(12.0, 7.0),
        Align2::LEFT_TOP,
        format!("High {high:.0} m"),
        font.clone(),
        weak,
    );
    painter.text(
        rect.left_bottom() + Vec2::new(12.0, -7.0),
        Align2::LEFT_BOTTOM,
        format!("Low {low:.0} m"),
        font.clone(),
        weak,
    );
    painter.text(
        rect.right_bottom() + Vec2::new(-12.0, -7.0),
        Align2::RIGHT_BOTTOM,
        tracks::format_distance(total_m),
        font,
        weak,
    );
}
