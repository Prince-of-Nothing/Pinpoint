//! On-device GPS tracks: recording, statistics and the elevation profile.
//!
//! A track is a list of fixes the owner chose to record. It is stored as JSON
//! in the app data folder next to the bookmarks, is never synced, and leaves
//! the device only through an explicit GPX or KML export. Nothing here calls a
//! network service: distance uses the haversine formula, and the elevation
//! profile uses the altitude the platform reported with each fix.

use crate::platform::GpsFix;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Most points one track keeps. At one fix every five seconds that is about
/// 70 hours of recording.
pub const MAX_POINTS: usize = 50_000;
/// Most tracks the on-device store keeps.
pub const MAX_TRACKS: usize = 200;
/// Longest track name, in characters.
pub const MAX_NAME_CHARS: usize = 120;
/// Fixes less accurate than this are dropped (metres).
pub const MAX_ACCURACY_M: f64 = 50.0;
/// A fix closer than this to the last kept point is jitter (metres).
pub const MIN_STEP_M: f64 = 3.0;
/// A speed above this is a GPS glitch, not travel (m/s, about 324 km/h).
pub const MAX_PLAUSIBLE_SPEED_MPS: f64 = 90.0;
/// Below this speed a stretch does not count as moving time (m/s).
pub const MOVING_MIN_SPEED_MPS: f64 = 0.5;
/// Altitude changes smaller than this do not add to gain or loss (metres).
pub const ELEVATION_THRESHOLD_M: f64 = 3.0;
/// Most points the elevation profile draws. Longer tracks are thinned evenly.
pub const PROFILE_SAMPLES: usize = 400;
/// File name of the on-device track store, inside the app data folder.
pub const STORE_FILE: &str = "tracks.json";
/// A store file larger than this is refused rather than read into memory.
const MAX_STORE_BYTES: u64 = 256 * 1024 * 1024;
const EARTH_RADIUS_M: f64 = 6_371_008.8;
const MIN_ALTITUDE_M: f64 = -1_000.0;
const MAX_ALTITUDE_M: f64 = 20_000.0;

/// One recorded fix. Times are Unix milliseconds; a point imported from a file
/// without timestamps has `time_ms: None`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackPoint {
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<i64>,
}

/// A named, ordered list of points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub points: Vec<TrackPoint>,
}

/// Summary numbers for one track. Missing data is `None`, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrackStats {
    pub distance_m: f64,
    /// Time from the first to the last timed point; 0 without timestamps.
    pub duration_ms: i64,
    /// Time spent moving faster than [`MOVING_MIN_SPEED_MPS`].
    pub moving_ms: i64,
    /// Distance covered while moving, divided by moving time.
    pub average_moving_speed_mps: Option<f64>,
    pub max_speed_mps: Option<f64>,
    pub elevation_gain_m: Option<f64>,
    pub elevation_loss_m: Option<f64>,
    pub min_altitude_m: Option<f64>,
    pub max_altitude_m: Option<f64>,
}

/// One sample of the elevation profile: metres along the track, and altitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfilePoint {
    pub distance_m: f64,
    pub altitude_m: f64,
}

/// Great-circle distance between two coordinates, in metres.
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (phi1, phi2) = (lat1.to_radians(), lat2.to_radians());
    let d_phi = (lat2 - lat1).to_radians();
    let d_lambda = (lon2 - lon1).to_radians();
    let a = (d_phi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (d_lambda / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().atan2((1.0 - a).sqrt())
}

fn segment_m(a: &TrackPoint, b: &TrackPoint) -> f64 {
    haversine_m(a.latitude, a.longitude, b.latitude, b.longitude)
}

/// Whether a coordinate pair is a real place on Earth.
pub fn valid_coordinate(latitude: f64, longitude: f64) -> bool {
    latitude.is_finite()
        && longitude.is_finite()
        && (-90.0..=90.0).contains(&latitude)
        && (-180.0..=180.0).contains(&longitude)
}

fn valid_altitude(altitude: f64) -> bool {
    altitude.is_finite() && (MIN_ALTITUDE_M..=MAX_ALTITUDE_M).contains(&altitude)
}

/// Summarises a track. A segment whose implied speed is above
/// [`MAX_PLAUSIBLE_SPEED_MPS`] is a glitch and adds neither distance nor time.
pub fn compute_stats(points: &[TrackPoint]) -> TrackStats {
    let mut stats = TrackStats::default();
    let mut moving_distance_m = 0.0;
    let mut max_speed: Option<f64> = None;
    for pair in points.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let d = segment_m(a, b);
        if let (Some(ta), Some(tb)) = (a.time_ms, b.time_ms) {
            if tb > ta {
                let dt_ms = tb - ta;
                let speed = d / (dt_ms as f64 / 1000.0);
                if speed > MAX_PLAUSIBLE_SPEED_MPS {
                    continue;
                }
                max_speed = Some(max_speed.map_or(speed, |m| m.max(speed)));
                if speed >= MOVING_MIN_SPEED_MPS {
                    stats.moving_ms += dt_ms;
                    moving_distance_m += d;
                }
            }
        }
        stats.distance_m += d;
    }
    stats.max_speed_mps = max_speed;
    let times: Vec<i64> = points.iter().filter_map(|p| p.time_ms).collect();
    if let (Some(&first), Some(&last)) = (times.iter().min(), times.iter().max()) {
        stats.duration_ms = last - first;
    }
    if stats.moving_ms > 0 {
        stats.average_moving_speed_mps =
            Some(moving_distance_m / (stats.moving_ms as f64 / 1000.0));
    }
    if let Some((gain, loss)) = elevation_gain_loss(points) {
        stats.elevation_gain_m = Some(gain);
        stats.elevation_loss_m = Some(loss);
    }
    let altitudes: Vec<f64> = points.iter().filter_map(|p| p.altitude_m).collect();
    stats.min_altitude_m = altitudes.iter().copied().reduce(f64::min);
    stats.max_altitude_m = altitudes.iter().copied().reduce(f64::max);
    stats
}

/// Total climb and descent, in metres. A change counts only once the altitude
/// has moved [`ELEVATION_THRESHOLD_M`] from the last counted level, so GPS
/// noise on a flat road adds nothing. `None` when no point has an altitude.
pub fn elevation_gain_loss(points: &[TrackPoint]) -> Option<(f64, f64)> {
    let mut altitudes = points.iter().filter_map(|p| p.altitude_m);
    let mut reference = altitudes.next()?;
    let (mut gain, mut loss) = (0.0, 0.0);
    for altitude in altitudes {
        let change = altitude - reference;
        if change >= ELEVATION_THRESHOLD_M {
            gain += change;
            reference = altitude;
        } else if change <= -ELEVATION_THRESHOLD_M {
            loss -= change;
            reference = altitude;
        }
    }
    Some((gain, loss))
}

/// Altitude against distance along the track, thinned to at most `max_samples`
/// evenly spaced points (the last point is always kept). Points without an
/// altitude are left out.
pub fn elevation_profile(points: &[TrackPoint], max_samples: usize) -> Vec<ProfilePoint> {
    let mut all = Vec::new();
    let mut distance_m = 0.0;
    for (i, point) in points.iter().enumerate() {
        if i > 0 {
            distance_m += segment_m(&points[i - 1], point);
        }
        if let Some(altitude_m) = point.altitude_m {
            all.push(ProfilePoint {
                distance_m,
                altitude_m,
            });
        }
    }
    if max_samples == 0 || all.len() <= max_samples {
        return all;
    }
    let stride = all.len().div_ceil(max_samples);
    let last = all.len() - 1;
    let mut thinned: Vec<ProfilePoint> = all.iter().step_by(stride).copied().collect();
    if last % stride != 0 {
        thinned.push(all[last]);
    }
    thinned
}

/// `812 m` below a kilometre, then `12.35 km`.
pub fn format_distance(meters: f64) -> String {
    if !meters.is_finite() || meters < 0.0 {
        return "-".to_string();
    }
    if meters < 1000.0 {
        format!("{meters:.0} m")
    } else {
        format!("{:.2} km", meters / 1000.0)
    }
}

/// `42 s`, `7 min 05 s` or `2 h 03 min`.
pub fn format_duration_ms(ms: i64) -> String {
    let total_s = ms.max(0) / 1000;
    let (hours, minutes, seconds) = (total_s / 3600, (total_s % 3600) / 60, total_s % 60);
    if hours > 0 {
        format!("{hours} h {minutes:02} min")
    } else if minutes > 0 {
        format!("{minutes} min {seconds:02} s")
    } else {
        format!("{seconds} s")
    }
}

/// Totals over a set of saved tracks, for the "your trips" line.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrackTotals {
    pub tracks: usize,
    pub distance_m: f64,
    pub duration_ms: i64,
    /// Sum of climbs, or `None` when no track has altitude.
    pub climb_m: Option<f64>,
    /// The longest track by distance: a personal best to show.
    pub longest_m: f64,
}

/// Adds up the stats of saved tracks. The climb total only exists when at least
/// one track reported altitude, so an unknown climb is never shown as zero.
pub fn totals(stats: &[TrackStats]) -> TrackTotals {
    let mut totals = TrackTotals::default();
    for stat in stats {
        totals.tracks += 1;
        totals.distance_m += stat.distance_m;
        totals.duration_ms += stat.duration_ms;
        totals.longest_m = totals.longest_m.max(stat.distance_m);
        if let Some(gain) = stat.elevation_gain_m {
            totals.climb_m = Some(totals.climb_m.unwrap_or(0.0) + gain);
        }
    }
    totals
}

/// `3 tracks · 14.20 km · 2 h 10 min · climb 320 m · longest 9.10 km`. The climb
/// part is left out when no track had altitude.
pub fn format_totals(totals: &TrackTotals) -> String {
    let noun = if totals.tracks == 1 {
        "track"
    } else {
        "tracks"
    };
    let mut parts = vec![
        format!("{} {noun}", totals.tracks),
        format_distance(totals.distance_m),
        format_duration_ms(totals.duration_ms),
    ];
    if let Some(climb) = totals.climb_m {
        parts.push(format!("climb {climb:.0} m"));
    }
    parts.push(format!("longest {}", format_distance(totals.longest_m)));
    parts.join(" · ")
}

/// Trims a user or file supplied name, drops control characters and caps the
/// length. `None` when nothing usable is left.
pub fn clean_name(raw: &str) -> Option<String> {
    let kept: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let trimmed = kept.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// `Track 2026-12-02 14:03`, in UTC.
pub fn default_track_name(now_ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(now_ms)
        .map(|t| format!("Track {}", t.format("%Y-%m-%d %H:%M")))
        .unwrap_or_else(|| "Track".to_string())
}

/// A new track id: the start time plus random bits, so two tracks saved in the
/// same millisecond still differ.
pub fn new_track_id(now_ms: i64) -> String {
    format!("trk-{now_ms}-{:08x}", rand::random::<u32>())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecorderState {
    #[default]
    Idle,
    Recording,
    Paused,
}

/// What happened to one fix offered to the recorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixOutcome {
    /// Added as the next point.
    Kept,
    /// The recorder is idle or paused, so the fix was not wanted.
    Ignored,
    /// Not a usable fix: inaccurate, not on Earth, a clock that went back, or
    /// a jump faster than [`MAX_PLAUSIBLE_SPEED_MPS`].
    Rejected,
    /// Too close to the last point to add anything.
    Jitter,
    /// The track is at its point limit. Save or discard it.
    Full,
}

/// Turns a stream of fixes into a track. It keeps only fixes that are accurate,
/// plausible and not jitter, and it never records while paused or idle.
#[derive(Debug)]
pub struct TrackRecorder {
    state: RecorderState,
    name: String,
    points: Vec<TrackPoint>,
    point_limit: usize,
}

impl Default for TrackRecorder {
    fn default() -> Self {
        Self::with_point_limit(MAX_POINTS)
    }
}

impl TrackRecorder {
    pub fn with_point_limit(point_limit: usize) -> Self {
        Self {
            state: RecorderState::Idle,
            name: String::new(),
            points: Vec::new(),
            point_limit: point_limit.max(2),
        }
    }

    pub fn state(&self) -> RecorderState {
        self.state
    }

    /// Recording or paused: a track is open.
    pub fn is_active(&self) -> bool {
        self.state != RecorderState::Idle
    }

    pub fn is_recording(&self) -> bool {
        self.state == RecorderState::Recording
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn points(&self) -> &[TrackPoint] {
        &self.points
    }

    pub fn stats(&self) -> TrackStats {
        compute_stats(&self.points)
    }

    /// Opens a new track. `false` when one is already open.
    pub fn start(&mut self, name: &str, now_ms: i64) -> bool {
        if self.is_active() {
            return false;
        }
        self.name = clean_name(name).unwrap_or_else(|| default_track_name(now_ms));
        self.points.clear();
        self.state = RecorderState::Recording;
        true
    }

    pub fn pause(&mut self) -> bool {
        if self.state == RecorderState::Recording {
            self.state = RecorderState::Paused;
            return true;
        }
        false
    }

    pub fn resume(&mut self) -> bool {
        if self.state == RecorderState::Paused {
            self.state = RecorderState::Recording;
            return true;
        }
        false
    }

    /// Offers one fix at `now_ms`. Only the recording state keeps it.
    pub fn push_fix(&mut self, fix: GpsFix, now_ms: i64) -> FixOutcome {
        if self.state != RecorderState::Recording {
            return FixOutcome::Ignored;
        }
        let accurate =
            fix.accuracy_m.is_finite() && fix.accuracy_m > 0.0 && fix.accuracy_m <= MAX_ACCURACY_M;
        if !accurate || !valid_coordinate(fix.latitude, fix.longitude) {
            return FixOutcome::Rejected;
        }
        let candidate = TrackPoint {
            latitude: fix.latitude,
            longitude: fix.longitude,
            altitude_m: fix.altitude_m.filter(|a| valid_altitude(*a)),
            time_ms: Some(now_ms),
        };
        if let Some(last) = self.points.last() {
            let step = segment_m(last, &candidate);
            if step < MIN_STEP_M {
                return FixOutcome::Jitter;
            }
            let last_ms = last.time_ms.unwrap_or(now_ms);
            if now_ms <= last_ms {
                return FixOutcome::Rejected;
            }
            let speed = step / ((now_ms - last_ms) as f64 / 1000.0);
            if speed > MAX_PLAUSIBLE_SPEED_MPS {
                return FixOutcome::Rejected;
            }
        }
        if self.points.len() >= self.point_limit {
            return FixOutcome::Full;
        }
        self.points.push(candidate);
        FixOutcome::Kept
    }

    /// The open track as it stands, ready to save. The recorder keeps going,
    /// so a save that fails loses nothing. `None` when no track is open.
    pub fn snapshot(&self, now_ms: i64) -> Option<Track> {
        if !self.is_active() {
            return None;
        }
        let name = if self.name.is_empty() {
            default_track_name(now_ms)
        } else {
            self.name.clone()
        };
        Some(Track {
            id: new_track_id(now_ms),
            name,
            points: self.points.clone(),
        })
    }

    /// Closes the track and returns it, ready to save. The recorder is idle
    /// afterwards. `None` when nothing was open.
    pub fn finish(&mut self, now_ms: i64) -> Option<Track> {
        let track = self.snapshot(now_ms)?;
        self.discard();
        Some(track)
    }

    /// Drops the open track without keeping anything.
    pub fn discard(&mut self) {
        self.state = RecorderState::Idle;
        self.name.clear();
        self.points.clear();
    }
}

/// Why a track could not be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// This device has no writable app folder.
    Unavailable,
    /// A track needs at least two points to describe a route.
    TooShort,
    /// The store already holds [`MAX_TRACKS`] tracks.
    StoreFull,
    /// The stored file cannot be read. It is left as it is, not overwritten.
    Corrupt,
    /// Reading or writing the file failed.
    Io(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => write!(f, "This device has no folder to save tracks in."),
            Self::TooShort => write!(f, "A track needs at least two points to save."),
            Self::StoreFull => write!(
                f,
                "You already have {MAX_TRACKS} saved tracks. Delete one to save another."
            ),
            Self::Corrupt => write!(
                f,
                "The saved tracks file cannot be read, so nothing was changed."
            ),
            Self::Io(message) => write!(f, "Saving tracks failed: {message}"),
        }
    }
}

/// On-device JSON store of saved tracks, in the app data folder.
#[derive(Debug, Clone)]
pub struct TrackStore {
    path: Option<PathBuf>,
}

impl TrackStore {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            path: dir.map(|d| d.join(STORE_FILE)),
        }
    }

    /// The store under [`crate::platform::app_data_dir`].
    pub fn default_location() -> Self {
        Self::new(crate::platform::app_data_dir())
    }

    /// Every saved track. A missing file is an empty store.
    pub fn load(&self) -> Result<Vec<Track>, StoreError> {
        let Some(path) = &self.path else {
            return Err(StoreError::Unavailable);
        };
        let size = match std::fs::metadata(path) {
            Ok(meta) => meta.len(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(StoreError::Io(e.to_string())),
        };
        if size > MAX_STORE_BYTES {
            return Err(StoreError::Corrupt);
        }
        let text = std::fs::read_to_string(path).map_err(|e| StoreError::Io(e.to_string()))?;
        serde_json::from_str(&text).map_err(|_| StoreError::Corrupt)
    }

    /// Saved tracks, or none when the store cannot be read.
    pub fn list(&self) -> Vec<Track> {
        self.load().unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<Track> {
        self.list().into_iter().find(|t| t.id == id)
    }

    /// Adds a track, or replaces the one with the same id.
    pub fn save(&self, mut track: Track) -> Result<(), StoreError> {
        let path = self.path.clone().ok_or(StoreError::Unavailable)?;
        if track.points.len() < 2 {
            return Err(StoreError::TooShort);
        }
        track.name = clean_name(&track.name).unwrap_or_else(|| "Track".to_string());
        let mut all = self.load()?;
        match all.iter().position(|t| t.id == track.id) {
            Some(index) => all[index] = track,
            None => {
                if all.len() >= MAX_TRACKS {
                    return Err(StoreError::StoreFull);
                }
                all.push(track);
            }
        }
        write_atomic(&path, &all)
    }

    /// Removes a track. `false` when no track had that id.
    pub fn delete(&self, id: &str) -> Result<bool, StoreError> {
        let path = self.path.clone().ok_or(StoreError::Unavailable)?;
        let mut all = self.load()?;
        let before = all.len();
        all.retain(|t| t.id != id);
        if all.len() == before {
            return Ok(false);
        }
        write_atomic(&path, &all)?;
        Ok(true)
    }
}

/// Writes to a temporary file and renames it over the store, so a crash
/// mid-write leaves the previous file intact.
fn write_atomic(path: &Path, tracks: &[Track]) -> Result<(), StoreError> {
    let io = |e: std::io::Error| StoreError::Io(e.to_string());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    let json = serde_json::to_string(tracks).map_err(|e| StoreError::Io(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(latitude: f64, longitude: f64, accuracy_m: f64) -> GpsFix {
        GpsFix {
            latitude,
            longitude,
            accuracy_m,
            altitude_m: None,
        }
    }

    fn point(lon: f64, time_ms: i64, altitude_m: Option<f64>) -> TrackPoint {
        TrackPoint {
            latitude: 47.0,
            longitude: lon,
            altitude_m,
            time_ms: Some(time_ms),
        }
    }

    /// Points 11 m apart along the equator-ish parallel, one per second.
    fn walk(count: usize) -> Vec<TrackPoint> {
        (0..count)
            .map(|i| TrackPoint {
                latitude: 0.0,
                longitude: i as f64 * 0.0001,
                altitude_m: None,
                time_ms: Some(i as i64 * 1000),
            })
            .collect()
    }

    #[test]
    fn haversine_matches_one_degree_of_latitude() {
        let d = haversine_m(0.0, 0.0, 1.0, 0.0);
        assert!((d - 111_195.08).abs() < 1.0, "got {d}");
        assert_eq!(haversine_m(47.0, 28.0, 47.0, 28.0), 0.0);
    }

    #[test]
    fn stats_sum_distance_and_moving_time() {
        let points = walk(5);
        let stats = compute_stats(&points);
        // Four segments of about 11.12 m each.
        assert!((stats.distance_m - 4.0 * 11.12).abs() < 0.1, "{stats:?}");
        assert_eq!(stats.duration_ms, 4_000);
        assert_eq!(stats.moving_ms, 4_000);
        let avg = stats.average_moving_speed_mps.unwrap();
        assert!((avg - 11.12).abs() < 0.1, "avg {avg}");
        assert!((stats.max_speed_mps.unwrap() - 11.12).abs() < 0.1);
        assert_eq!(stats.elevation_gain_m, None);
        assert_eq!(stats.min_altitude_m, None);
    }

    #[test]
    fn stationary_track_has_no_moving_time_or_average() {
        let points: Vec<TrackPoint> = (0..4).map(|i| point(28.0, i * 60_000, None)).collect();
        let stats = compute_stats(&points);
        assert_eq!(stats.distance_m, 0.0);
        assert_eq!(stats.moving_ms, 0);
        assert_eq!(stats.average_moving_speed_mps, None);
        assert_eq!(stats.duration_ms, 180_000);
    }

    #[test]
    fn glitch_jump_adds_neither_distance_nor_speed() {
        let mut points = walk(3);
        // A jump of about 1 000 km inside one second is a glitch.
        points.push(TrackPoint {
            latitude: 9.0,
            longitude: 0.0,
            altitude_m: None,
            time_ms: Some(3_000),
        });
        let stats = compute_stats(&points);
        assert!(stats.distance_m < 30.0, "glitch counted: {stats:?}");
        assert!(stats.max_speed_mps.unwrap() < MAX_PLAUSIBLE_SPEED_MPS);
    }

    #[test]
    fn elevation_ignores_noise_below_the_threshold() {
        let levels = [100.0, 101.0, 102.0, 104.0, 103.0, 100.0, 99.0];
        let points: Vec<TrackPoint> = levels
            .iter()
            .enumerate()
            .map(|(i, a)| point(28.0, i as i64 * 1000, Some(*a)))
            .collect();
        let (gain, loss) = elevation_gain_loss(&points).unwrap();
        assert!((gain - 4.0).abs() < 1e-9, "gain {gain}");
        assert!((loss - 4.0).abs() < 1e-9, "loss {loss}");
        let stats = compute_stats(&points);
        assert_eq!(stats.min_altitude_m, Some(99.0));
        assert_eq!(stats.max_altitude_m, Some(104.0));
    }

    #[test]
    fn elevation_profile_thins_and_keeps_the_end() {
        let points: Vec<TrackPoint> = (0..1000)
            .map(|i| TrackPoint {
                latitude: 0.0,
                longitude: i as f64 * 0.0001,
                altitude_m: Some(i as f64),
                time_ms: Some(i as i64 * 1000),
            })
            .collect();
        let profile = elevation_profile(&points, 100);
        assert!(profile.len() <= 101, "{}", profile.len());
        assert_eq!(profile.first().unwrap().distance_m, 0.0);
        let last = profile.last().unwrap();
        assert_eq!(last.altitude_m, 999.0);
        let total = compute_stats(&points).distance_m;
        assert!((last.distance_m - total).abs() < 1e-6);
        assert!(profile
            .windows(2)
            .all(|w| w[1].distance_m >= w[0].distance_m));
    }

    #[test]
    fn profile_is_empty_without_altitude() {
        assert!(elevation_profile(&walk(4), PROFILE_SAMPLES).is_empty());
    }

    #[test]
    fn recorder_keeps_fixes_while_recording_only() {
        let mut rec = TrackRecorder::default();
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 5.0), 0), FixOutcome::Ignored);
        assert!(rec.start("  Morning run  ", 1_000));
        assert!(!rec.start("again", 1_000), "second start must refuse");
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 5.0), 1_000), FixOutcome::Kept);
        assert_eq!(rec.push_fix(fix(0.0, 0.0001, 5.0), 6_000), FixOutcome::Kept);
        assert!(rec.pause());
        assert_eq!(
            rec.push_fix(fix(0.0, 0.0002, 5.0), 7_000),
            FixOutcome::Ignored
        );
        assert!(rec.resume());
        assert_eq!(
            rec.push_fix(fix(0.0, 0.0002, 5.0), 11_000),
            FixOutcome::Kept
        );
        let track = rec.finish(12_000).unwrap();
        assert_eq!(track.name, "Morning run");
        assert_eq!(track.points.len(), 3);
        assert!(track.id.starts_with("trk-12000-"));
        assert_eq!(rec.state(), RecorderState::Idle);
        assert!(rec.finish(13_000).is_none());
    }

    #[test]
    fn recorder_rejects_bad_fixes() {
        let mut rec = TrackRecorder::default();
        rec.start("", 0);
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 80.0), 0), FixOutcome::Rejected);
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 0.0), 0), FixOutcome::Rejected);
        assert_eq!(
            rec.push_fix(fix(f64::NAN, 0.0, 5.0), 0),
            FixOutcome::Rejected
        );
        assert_eq!(rec.push_fix(fix(120.0, 0.0, 5.0), 0), FixOutcome::Rejected);
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 5.0), 10_000), FixOutcome::Kept);
        // Same spot: jitter, not a new point.
        assert_eq!(rec.push_fix(fix(0.0, 0.0, 5.0), 11_000), FixOutcome::Jitter);
        // A clock that went back is refused.
        assert_eq!(
            rec.push_fix(fix(0.0, 0.001, 5.0), 9_000),
            FixOutcome::Rejected
        );
        // About 1 000 km in one second is a glitch.
        assert_eq!(
            rec.push_fix(fix(9.0, 0.0, 5.0), 11_000),
            FixOutcome::Rejected
        );
        assert_eq!(rec.points().len(), 1);
        let track = rec.finish(12_000).unwrap();
        // The default name comes from the start time, which was 0 here.
        assert_eq!(track.name, default_track_name(0));
    }

    #[test]
    fn recorder_stops_at_its_point_limit() {
        let mut rec = TrackRecorder::with_point_limit(3);
        rec.start("limit", 0);
        for i in 0..3 {
            let outcome = rec.push_fix(fix(0.0, i as f64 * 0.0001, 5.0), i * 5_000);
            assert_eq!(outcome, FixOutcome::Kept);
        }
        assert_eq!(
            rec.push_fix(fix(0.0, 0.0004, 5.0), 15_000),
            FixOutcome::Full
        );
        assert_eq!(rec.points().len(), 3);
    }

    #[test]
    fn discard_and_pause_need_an_open_track() {
        let mut rec = TrackRecorder::default();
        assert!(!rec.pause());
        assert!(!rec.resume());
        rec.start("x", 0);
        rec.discard();
        assert_eq!(rec.state(), RecorderState::Idle);
        assert!(rec.finish(0).is_none());
    }

    #[test]
    fn names_are_trimmed_and_capped() {
        assert_eq!(clean_name("  Hike\u{7}  ").as_deref(), Some("Hike"));
        assert_eq!(clean_name("   "), None);
        let long = "a".repeat(500);
        assert_eq!(clean_name(&long).unwrap().chars().count(), MAX_NAME_CHARS);
        assert_eq!(default_track_name(0), "Track 1970-01-01 00:00");
    }

    #[test]
    fn formats_distance_and_duration() {
        assert_eq!(format_distance(812.4), "812 m");
        assert_eq!(format_distance(12_360.0), "12.36 km");
        assert_eq!(format_distance(f64::NAN), "-");
        assert_eq!(format_duration_ms(42_000), "42 s");
        assert_eq!(format_duration_ms(425_000), "7 min 05 s");
        assert_eq!(format_duration_ms(7_380_000), "2 h 03 min");
        assert_eq!(format_duration_ms(-5), "0 s");
    }

    #[test]
    fn track_round_trips_through_json_without_optional_noise() {
        let track = Track {
            id: "trk-1".to_string(),
            name: "Ride".to_string(),
            points: vec![
                point(28.0, 1_000, Some(120.5)),
                TrackPoint {
                    latitude: 47.0,
                    longitude: 28.1,
                    altitude_m: None,
                    time_ms: None,
                },
            ],
        };
        let json = serde_json::to_string(&track).unwrap();
        assert!(!json.contains("null"), "{json}");
        let back: Track = serde_json::from_str(&json).unwrap();
        assert_eq!(back, track);
    }

    #[test]
    fn store_saves_lists_replaces_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let store = TrackStore::new(Some(dir.path().to_path_buf()));
        assert!(store.list().is_empty());
        let mut track = Track {
            id: "trk-a".to_string(),
            name: "  ".to_string(),
            points: walk(3),
        };
        store.save(track.clone()).unwrap();
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.list()[0].name, "Track", "blank name gets a fallback");

        track.name = "Renamed".to_string();
        store.save(track.clone()).unwrap();
        assert_eq!(store.list().len(), 1, "same id replaces, not duplicates");
        assert_eq!(store.get("trk-a").unwrap().name, "Renamed");

        assert_eq!(store.delete("trk-a"), Ok(true));
        assert_eq!(store.delete("trk-a"), Ok(false));
        assert!(store.list().is_empty());
    }

    #[test]
    fn store_refuses_short_tracks_and_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let store = TrackStore::new(Some(dir.path().to_path_buf()));
        let short = Track {
            id: "trk-s".to_string(),
            name: "short".to_string(),
            points: walk(1),
        };
        assert_eq!(store.save(short), Err(StoreError::TooShort));
        let none = TrackStore::new(None);
        let track = Track {
            id: "trk-n".to_string(),
            name: "n".to_string(),
            points: walk(2),
        };
        assert_eq!(none.save(track), Err(StoreError::Unavailable));
        assert!(none.list().is_empty());
    }

    #[test]
    fn corrupt_store_is_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(STORE_FILE);
        std::fs::write(&path, "{not json").unwrap();
        let store = TrackStore::new(Some(dir.path().to_path_buf()));
        let track = Track {
            id: "trk-c".to_string(),
            name: "c".to_string(),
            points: walk(2),
        };
        assert_eq!(store.save(track), Err(StoreError::Corrupt));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not json");
    }
}

#[cfg(test)]
mod totals_tests {
    use super::*;

    fn stat(distance_m: f64, duration_ms: i64, climb: Option<f64>) -> TrackStats {
        TrackStats {
            distance_m,
            duration_ms,
            elevation_gain_m: climb,
            ..TrackStats::default()
        }
    }

    #[test]
    fn no_tracks_total_to_nothing() {
        let totals = totals(&[]);
        assert_eq!(totals, TrackTotals::default());
        assert_eq!(format_totals(&totals), "0 tracks · 0 m · 0 s · longest 0 m");
    }

    #[test]
    fn totals_add_distance_time_and_climb_and_find_the_longest() {
        let totals = totals(&[
            stat(5_000.0, 1_800_000, Some(120.0)),
            stat(12_000.0, 3_600_000, Some(300.0)),
            stat(900.0, 300_000, None),
        ]);
        assert_eq!(totals.tracks, 3);
        assert!((totals.distance_m - 17_900.0).abs() < 1e-9);
        assert_eq!(totals.duration_ms, 5_700_000);
        assert_eq!(totals.climb_m, Some(420.0));
        assert_eq!(totals.longest_m, 12_000.0);
    }

    #[test]
    fn an_unknown_climb_is_not_shown_as_zero() {
        let totals = totals(&[stat(2_000.0, 600_000, None)]);
        assert_eq!(totals.climb_m, None);
        let text = format_totals(&totals);
        assert!(!text.contains("climb"), "{text}");
        assert_eq!(text, "1 track · 2.00 km · 10 min 00 s · longest 2.00 km");
    }

    #[test]
    fn the_line_names_the_climb_when_known() {
        let text = format_totals(&totals(&[stat(12_000.0, 3_600_000, Some(300.0))]));
        assert_eq!(
            text,
            "1 track · 12.00 km · 1 h 00 min · climb 300 m · longest 12.00 km"
        );
    }
}

/// Distance milestones, in kilometres, for the trips line.
pub const MILESTONES_KM: [f64; 8] = [10.0, 50.0, 100.0, 250.0, 500.0, 1_000.0, 5_000.0, 10_000.0];

/// `Next milestone: 250 km, 70 km to go.` for the distance travelled, or a note
/// when every milestone has been passed.
pub fn milestone_line(total_m: f64) -> String {
    let total_km = total_m.max(0.0) / 1000.0;
    match MILESTONES_KM.iter().find(|km| **km > total_km) {
        Some(next) => format!(
            "Next milestone: {next:.0} km, {:.0} km to go.",
            next - total_km
        ),
        None => "Past every milestone. Keep going.".to_string(),
    }
}

#[cfg(test)]
mod milestone_tests {
    use super::*;

    #[test]
    fn names_the_next_milestone_and_the_distance_to_it() {
        assert_eq!(milestone_line(0.0), "Next milestone: 10 km, 10 km to go.");
        assert_eq!(
            milestone_line(180_000.0),
            "Next milestone: 250 km, 70 km to go."
        );
        assert_eq!(
            milestone_line(10_000.0),
            "Next milestone: 50 km, 40 km to go.",
            "exactly on 10 km has passed it"
        );
    }

    #[test]
    fn past_every_milestone_says_so() {
        assert_eq!(
            milestone_line(10_000_001.0),
            "Past every milestone. Keep going."
        );
        assert_eq!(
            milestone_line(-5.0),
            "Next milestone: 10 km, 10 km to go.",
            "negative totals count as none"
        );
    }
}
