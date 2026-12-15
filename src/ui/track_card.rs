//! Track recording on the Trips screen. The owner starts a track, Pinpoint
//! takes a GPS fix every five seconds while the app is open, and the owner
//! saves or discards it. Tracks stay on this device until they are deleted or
//! exported.

use super::spot_pick::no_location_source;
use super::theme;
use super::PinpointAppUI;
use crate::gpx::{self, TrackFileError};
use crate::kml;
use crate::platform::{self, LocationPermission};
use crate::tracks::{self, FixOutcome, ProfilePoint, RecorderState, Track, TrackStats, TrackStore};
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

/// A saved track with the numbers the list shows, worked out once per load.
pub(crate) struct SavedTrack {
    pub(crate) track: Track,
    pub(crate) stats: TrackStats,
    pub(crate) started_ms: i64,
}

/// Summaries the Trips screen keeps between frames, so a frame does not re-read
/// the store or walk a 50 000-point track again.
#[derive(Default)]
pub(crate) struct TrackCache {
    /// The saved tracks, or why they could not be read. `None` until loaded.
    pub(crate) saved: Option<Result<Vec<SavedTrack>, String>>,
    /// The selected track's id, profile and length in metres.
    profile: Option<(String, Vec<ProfilePoint>, f64)>,
    /// The open track's point count, stats and profile.
    live: Option<(usize, TrackStats, Vec<ProfilePoint>)>,
}

/// Most characters an import paste may hold (about 4 MB of text).
const MAX_IMPORT_CHARS: usize = 4_000_000;

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Pairs each track with the numbers the list shows. Stats are worked out here,
/// once per load, so the list does not walk every track on every frame.
fn summarise(loaded: Vec<Track>) -> Vec<SavedTrack> {
    loaded
        .into_iter()
        .map(|track| SavedTrack {
            stats: tracks::compute_stats(&track.points),
            started_ms: started_ms(&track),
            track,
        })
        .collect()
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
        if !self.tracks.recorder.is_recording() {
            return;
        }
        let now = Instant::now();
        let due = self
            .tracks
            .last_fix
            .is_none_or(|last| now.duration_since(last) >= FIX_EVERY);
        if due {
            self.tracks.last_fix = Some(now);
            if let Some(fix) = platform::default_gps_provider().current_fix() {
                if self.tracks.recorder.push_fix(fix, now_ms()) == FixOutcome::Full {
                    self.tracks.recorder.pause();
                    self.app.set_notice(Some(
                        "This track is full, so recording paused. Save it to keep it.".to_string(),
                    ));
                }
            }
        }
        ctx.request_repaint_after(FIX_EVERY);
    }

    pub(crate) fn draw_track_card(&mut self, ui: &mut egui::Ui) {
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Record a track");
            theme::caption(
                ui,
                "Pinpoint takes a GPS fix every 5 seconds while it is open, and keeps only \
                 fixes accurate to 50 m or better. Tracks stay on this device.",
            );
            ui.add_space(6.0);
            match self.tracks.recorder.state() {
                RecorderState::Idle => self.draw_track_start(ui),
                RecorderState::Recording | RecorderState::Paused => self.draw_track_live(ui),
            }
        });
    }

    fn draw_track_start(&mut self, ui: &mut egui::Ui) {
        if no_location_source() {
            ui.label(
                "This computer cannot find its position, so it cannot record a track. \
                 Record on your phone, then import the file below.",
            );
            return;
        }
        theme::labelled_field(ui, "Track name (optional)", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.tracks.name)
                    .margin(crate::ui::theme::FIELD_MARGIN)
                    .char_limit(tracks::MAX_NAME_CHARS)
                    .desired_width(240.0),
            )
        });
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
        let name = self.tracks.name.clone();
        if self.tracks.recorder.start(&name, now_ms()) {
            self.tracks.name.clear();
            self.tracks.last_fix = None;
            self.tracks.cache.live = None;
            self.tracks.confirm_discard = false;
            self.app.set_notice(Some(
                "Recording started. Keep Pinpoint open so fixes keep coming.".to_string(),
            ));
        }
    }

    fn draw_track_live(&mut self, ui: &mut egui::Ui) {
        let recording = self.tracks.recorder.is_recording();
        let (stats, profile) = self.live_summary();
        let points = self.tracks.recorder.points().len();
        let state = if recording { "Recording" } else { "Paused" };
        ui.label(RichText::new(format!("{state}: {}", self.tracks.recorder.name())).strong());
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
        draw_elevation_profile(ui, &profile, stats.distance_m);
        ui.horizontal(|ui| {
            if recording {
                if ui.button("Pause").clicked() {
                    self.tracks.recorder.pause();
                }
            } else if ui.button("Resume").clicked() {
                self.tracks.recorder.resume();
            }
            if theme::primary_button(ui, "Save and stop").clicked() {
                self.save_open_track();
            }
            if self.tracks.confirm_discard {
                if ui.button("Confirm discard").clicked() {
                    self.tracks.recorder.discard();
                    self.tracks.cache.live = None;
                    self.tracks.confirm_discard = false;
                }
                if ui.button("Keep track").clicked() {
                    self.tracks.confirm_discard = false;
                }
            } else if ui.button("Discard").clicked() {
                self.tracks.confirm_discard = true;
            }
        });
    }

    fn save_open_track(&mut self) {
        let Some(track) = self.tracks.recorder.snapshot(now_ms()) else {
            return;
        };
        let points = track.points.len();
        match TrackStore::default_location().save(track) {
            Ok(()) => {
                self.tracks.recorder.discard();
                self.tracks.cache.live = None;
                self.tracks.confirm_discard = false;
                self.tracks.cache.saved = None;
                self.app
                    .set_notice(Some(format!("Saved a track with {points} points.")));
            }
            // The open track is still there, so the owner can keep recording
            // and try again.
            Err(error) => self.app.set_error(Some(error.to_string())),
        }
    }

    /// Saved tracks, newest first, with the elevation profile of the one the
    /// owner opened. The list is read from disk and summarised once, then
    /// refreshed after each change, not on every frame.
    pub(crate) fn draw_saved_tracks(&mut self, ui: &mut egui::Ui) {
        if self.tracks.cache.saved.is_none() {
            self.load_saved_tracks();
        }
        let selected_view = self.selected_profile_view();
        let mut action: Option<SavedAction> = None;
        let confirm_delete = self.tracks.confirm_delete.clone();
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Saved tracks");
            match self.tracks.cache.saved.as_ref() {
                None => {}
                Some(Err(message)) => {
                    ui.label(message.as_str());
                }
                Some(Ok(all)) if all.is_empty() => {
                    theme::caption(ui, "No saved tracks yet. Record one above, then save it.");
                }
                Some(Ok(all)) => {
                    let stats: Vec<TrackStats> = all.iter().map(|saved| saved.stats).collect();
                    let totals = tracks::totals(&stats);
                    theme::caption(
                        ui,
                        format!("Your trips: {}", tracks::format_totals(&totals)),
                    );
                    theme::caption(ui, tracks::milestone_line(totals.distance_m));
                    let mut ordered: Vec<&SavedTrack> = all.iter().collect();
                    ordered.sort_by_key(|saved| std::cmp::Reverse(saved.started_ms));
                    for saved in &ordered {
                        let track = &saved.track;
                        let stats = saved.stats;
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
                }
            }
            if let Some((name, profile, total)) = &selected_view {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Elevation: {name}")).strong());
                draw_elevation_profile(ui, profile, *total);
                theme::caption(
                    ui,
                    "Altitude is what the device reported. GPS altitude is rough, so \
                     treat climb figures as estimates.",
                );
            }
        });
        match action {
            Some(SavedAction::Show(id)) => {
                self.tracks.confirm_delete = None;
                self.tracks.selected = Some(id);
            }
            Some(SavedAction::Delete(id)) => {
                if self.tracks.confirm_delete.as_deref() == Some(id.as_str()) {
                    self.delete_saved_track(&id);
                } else {
                    self.tracks.confirm_delete = Some(id);
                }
            }
            Some(SavedAction::CancelDelete) => self.tracks.confirm_delete = None,
            Some(SavedAction::Export { id, kml }) => self.export_saved_track(&id, kml),
            None => {}
        }
    }

    /// Reads the saved tracks and works out each one's summary once.
    fn load_saved_tracks(&mut self) {
        self.tracks.cache.saved = Some(
            TrackStore::default_location()
                .load()
                .map(summarise)
                .map_err(|error| error.to_string()),
        );
        self.tracks.cache.profile = None;
    }

    /// The selected track's name, elevation profile and length. The profile is
    /// worked out once per selection.
    fn selected_profile_view(&mut self) -> Option<(String, Vec<ProfilePoint>, f64)> {
        let id = self.tracks.selected.clone()?;
        let saved = self.tracks.cache.saved.as_ref()?.as_ref().ok()?;
        let entry = saved.iter().find(|saved| saved.track.id == id)?;
        let cached = self
            .tracks
            .cache
            .profile
            .as_ref()
            .is_some_and(|cache| cache.0 == id);
        if !cached {
            let profile = tracks::elevation_profile(&entry.track.points, tracks::PROFILE_SAMPLES);
            self.tracks.cache.profile = Some((id, profile, entry.stats.distance_m));
        }
        let (_, profile, total) = self.tracks.cache.profile.as_ref()?;
        Some((entry.track.name.clone(), profile.clone(), *total))
    }

    /// The open track's stats and profile. They are worked out again only when
    /// the point count changes, not on every frame.
    fn live_summary(&mut self) -> (TrackStats, Vec<ProfilePoint>) {
        let points = self.tracks.recorder.points().len();
        let cached = self
            .tracks
            .cache
            .live
            .as_ref()
            .is_some_and(|cache| cache.0 == points);
        if !cached {
            let stats = self.tracks.recorder.stats();
            let profile =
                tracks::elevation_profile(self.tracks.recorder.points(), tracks::PROFILE_SAMPLES);
            self.tracks.cache.live = Some((points, stats, profile));
        }
        match self.tracks.cache.live.as_ref() {
            Some((_, stats, profile)) => (*stats, profile.clone()),
            None => (TrackStats::default(), Vec::new()),
        }
    }

    /// Paste a GPX or KML file to bring its tracks onto this device.
    pub(crate) fn draw_track_import(&mut self, ui: &mut egui::Ui) {
        theme::full_card(ui, |ui| {
            ui.collapsing("Import a track", |ui| {
                theme::caption(
                    ui,
                    "Paste the text of a GPX or KML file, up to 4 MB. Its tracks are saved on this device.",
                );
                theme::labelled_field(ui, "GPX or KML to import", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.tracks.import_text).margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(MAX_IMPORT_CHARS)
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    )
                });
                if theme::primary_button(ui, "Import tracks").clicked() {
                    self.import_track_text();
                }
            });
        });
    }

    fn import_track_text(&mut self) {
        let text = self.tracks.import_text.clone();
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
        self.tracks.cache.saved = None;
        match failure {
            None => {
                self.tracks.import_text.clear();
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
            self.tracks.cache.saved = None;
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
        self.tracks.confirm_delete = None;
        match TrackStore::default_location().delete(id) {
            Ok(removed) => {
                if self.tracks.selected.as_deref() == Some(id) {
                    self.tracks.selected = None;
                }
                self.tracks.cache.saved = None;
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
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(crate::ui::tokens::radius::SM),
        visuals.extreme_bg_color,
    );
    if profile.len() < 2 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No altitude data to draw yet.",
            FontId::proportional(crate::ui::tokens::type_scale::LABEL),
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
    let font = FontId::proportional(crate::ui::tokens::type_scale::CAPTION);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracks::TrackPoint;

    /// A track of `count` points about 7.6 m apart at 47° N, one second apart.
    fn walk(id: &str, start_ms: i64, count: usize) -> Track {
        Track {
            id: id.to_string(),
            name: id.to_string(),
            points: (0..count)
                .map(|i| TrackPoint {
                    latitude: 47.0,
                    longitude: 28.0 + i as f64 * 0.0001,
                    altitude_m: None,
                    time_ms: Some(start_ms + i as i64 * 1000),
                })
                .collect(),
        }
    }

    #[test]
    fn summaries_carry_the_stats_and_the_start_time() {
        let saved = summarise(vec![walk("a", 5_000, 4), walk("b", 1_000, 2)]);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].track.id, "a");
        assert_eq!(saved[0].started_ms, 5_000);
        assert_eq!(saved[0].stats.duration_ms, 3_000);
        assert!(
            (saved[0].stats.distance_m - 22.75).abs() < 0.1,
            "{:?}",
            saved[0].stats
        );
        assert_eq!(saved[1].started_ms, 1_000);
    }

    #[test]
    fn a_track_without_timestamps_starts_at_zero() {
        let mut track = walk("c", 0, 2);
        for point in &mut track.points {
            point.time_ms = None;
        }
        let saved = summarise(vec![track]);
        assert_eq!(saved[0].started_ms, 0);
        assert_eq!(saved[0].stats.duration_ms, 0);
    }
}
