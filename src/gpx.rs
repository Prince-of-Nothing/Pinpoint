//! GPX 1.1 for on-device tracks: export every track, and import the tracks in
//! a file written by Pinpoint or another app.
//!
//! Export writes one `<trk>` per track, with `<ele>` and `<time>` where the
//! track has them. Import reads each `<trk>` and its `<trkpt>` points. It skips
//! waypoints and routes; this module is also the one place a GPX parser lives,
//! so bookmark import can reuse [`escape_xml`] and [`TrackFileError`].
//!
//! Imported files are untrusted. Size and point counts are capped, every
//! coordinate is checked, and entities are resolved only for the five
//! predefined ones: a DTD entity declaration is never expanded, so a crafted
//! file cannot blow up memory or read anything from disk.

use crate::tracks::{self, Track, TrackPoint};
use chrono::{DateTime, SecondsFormat, Utc};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::fmt::Write as _;

/// Text larger than this is refused before parsing starts.
pub const MAX_TRACK_FILE_BYTES: usize = 32 * 1024 * 1024;
/// Most points one import may bring in, across all of its tracks.
pub const MAX_IMPORT_POINTS: usize = 100_000;
/// Most tracks one import may bring in.
pub const MAX_IMPORT_TRACKS: usize = 50;

/// Why a track file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackFileError {
    /// Larger than [`MAX_TRACK_FILE_BYTES`].
    TooLarge,
    /// Not well-formed XML, or not the expected root element.
    Malformed(String),
    /// A point with a missing, non-numeric or out-of-range coordinate.
    InvalidPoint,
    /// More points or tracks than an import may hold.
    TooMany,
    /// The file holds no track with at least two points.
    NoTracks,
}

impl std::fmt::Display for TrackFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => write!(f, "That file is larger than 32 MB."),
            Self::Malformed(detail) => write!(f, "That file is not a valid track file: {detail}"),
            Self::InvalidPoint => write!(f, "A point in the file has no valid coordinates."),
            Self::TooMany => write!(
                f,
                "The file holds more tracks or points than one import may."
            ),
            Self::NoTracks => write!(
                f,
                "No track with at least two points was found in the file."
            ),
        }
    }
}

/// Escapes text for an XML element or a double-quoted attribute.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// RFC 3339 time with millisecond precision, in UTC.
pub fn rfc3339_utc(time_ms: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp_millis(time_ms)
        .map(|t| t.to_rfc3339_opts(SecondsFormat::Millis, true))
}

/// Writes a track as a GPX 1.1 document.
pub fn track_to_gpx(track: &Track) -> String {
    let name = escape_xml(&track.name);
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(
        "<gpx version=\"1.1\" creator=\"Pinpoint\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n",
    );
    let _ = writeln!(out, "  <metadata>\n    <name>{name}</name>\n  </metadata>");
    let _ = writeln!(out, "  <trk>\n    <name>{name}</name>\n    <trkseg>");
    for point in &track.points {
        let _ = write!(
            out,
            "      <trkpt lat=\"{:.7}\" lon=\"{:.7}\">",
            point.latitude, point.longitude
        );
        if let Some(altitude) = point.altitude_m {
            let _ = write!(out, "<ele>{altitude:.1}</ele>");
        }
        if let Some(time) = point.time_ms.and_then(rfc3339_utc) {
            let _ = write!(out, "<time>{time}</time>");
        }
        out.push_str("</trkpt>\n");
    }
    out.push_str("    </trkseg>\n  </trk>\n</gpx>\n");
    out
}

/// Reads every track with at least two points from a GPX document. Track ids
/// are made from `now_ms`. A track with no `<name>` is named from its start.
pub fn parse_gpx_tracks(input: &str, now_ms: i64) -> Result<Vec<Track>, TrackFileError> {
    if input.len() > MAX_TRACK_FILE_BYTES {
        return Err(TrackFileError::TooLarge);
    }
    let mut reader = Reader::from_str(input);
    // Whitespace is trimmed per element when it closes, not per text event:
    // an entity such as `&amp;` splits one value into several events.
    reader.config_mut().trim_text(false);

    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut current: Option<Track> = None;
    let mut point: Option<TrackPoint> = None;
    let mut found: Vec<Track> = Vec::new();
    let mut total_points = 0usize;

    loop {
        let event = reader
            .read_event()
            .map_err(|e| TrackFileError::Malformed(e.to_string()))?;
        match event {
            Event::Start(e) => {
                open_element(&e, &mut path, &mut current, &mut point)?;
                text.clear();
            }
            Event::Empty(e) => {
                open_element(&e, &mut path, &mut current, &mut point)?;
                text.clear();
                close_element(
                    &mut path,
                    &mut text,
                    &mut current,
                    &mut point,
                    &mut found,
                    &mut total_points,
                    now_ms,
                )?;
            }
            Event::Text(t) => {
                let raw = t
                    .decode()
                    .map_err(|e| TrackFileError::Malformed(e.to_string()))?;
                let value = quick_xml::escape::unescape(&raw)
                    .map_err(|e| TrackFileError::Malformed(e.to_string()))?;
                text.push_str(&value);
            }
            Event::GeneralRef(r) => text.push(resolve_reference(&r)?),
            Event::CData(c) => {
                let raw = c
                    .decode()
                    .map_err(|e| TrackFileError::Malformed(e.to_string()))?;
                text.push_str(&raw);
            }
            Event::End(_) => {
                close_element(
                    &mut path,
                    &mut text,
                    &mut current,
                    &mut point,
                    &mut found,
                    &mut total_points,
                    now_ms,
                )?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !path.is_empty() {
        return Err(TrackFileError::Malformed(
            "unexpected end of file".to_string(),
        ));
    }
    if found.is_empty() {
        return Err(TrackFileError::NoTracks);
    }
    Ok(found)
}

/// Resolves one `&name;` or `&#n;` reference found in element text. The five
/// predefined entities and numeric character references are the only ones
/// accepted; a declared or unknown entity is refused.
pub(crate) fn resolve_reference(
    reference: &quick_xml::events::BytesRef,
) -> Result<char, TrackFileError> {
    let malformed = |e: &dyn std::fmt::Display| TrackFileError::Malformed(e.to_string());
    if let Some(ch) = reference.resolve_char_ref().map_err(|e| malformed(&e))? {
        return Ok(ch);
    }
    let name = reference.decode().map_err(|e| malformed(&e))?;
    match name.as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        other => Err(TrackFileError::Malformed(format!(
            "unknown entity &{other};"
        ))),
    }
}

fn local_name(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

fn attribute(e: &BytesStart, key: &str) -> Result<Option<String>, TrackFileError> {
    for attr in e.attributes() {
        let attr = attr.map_err(|err| TrackFileError::Malformed(err.to_string()))?;
        if attr.key.local_name().as_ref() == key.as_bytes() {
            let value = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|err| TrackFileError::Malformed(err.to_string()))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

fn open_element(
    e: &BytesStart,
    path: &mut Vec<String>,
    current: &mut Option<Track>,
    point: &mut Option<TrackPoint>,
) -> Result<(), TrackFileError> {
    let name = local_name(e.local_name().as_ref());
    if path.is_empty() && name != "gpx" {
        return Err(TrackFileError::Malformed(
            "the root element is not gpx".to_string(),
        ));
    }
    if name == "trk" && path.len() == 1 {
        *current = Some(Track {
            id: String::new(),
            name: String::new(),
            points: Vec::new(),
        });
    } else if name == "trkpt" && in_track_segment(path) {
        let lat = attribute(e, "lat")?;
        let lon = attribute(e, "lon")?;
        let (Some(lat), Some(lon)) = (parse_coordinate(lat), parse_coordinate(lon)) else {
            return Err(TrackFileError::InvalidPoint);
        };
        if !tracks::valid_coordinate(lat, lon) {
            return Err(TrackFileError::InvalidPoint);
        }
        *point = Some(TrackPoint {
            latitude: lat,
            longitude: lon,
            altitude_m: None,
            time_ms: None,
        });
    }
    path.push(name);
    Ok(())
}

fn in_track_segment(path: &[String]) -> bool {
    path.len() == 3 && path[1] == "trk" && path[2] == "trkseg"
}

fn parse_coordinate(raw: Option<String>) -> Option<f64> {
    raw?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

#[allow(clippy::too_many_arguments)]
fn close_element(
    path: &mut Vec<String>,
    text: &mut String,
    current: &mut Option<Track>,
    point: &mut Option<TrackPoint>,
    found: &mut Vec<Track>,
    total_points: &mut usize,
    now_ms: i64,
) -> Result<(), TrackFileError> {
    let Some(name) = path.pop() else {
        return Ok(());
    };
    let value = text.trim().to_string();
    text.clear();
    let parent = path.last().map(String::as_str);
    match (name.as_str(), parent) {
        ("name", Some("trk")) => {
            if let Some(track) = current.as_mut() {
                track.name = tracks::clean_name(&value).unwrap_or_default();
            }
        }
        ("ele", Some("trkpt")) => {
            if let Some(p) = point.as_mut() {
                p.altitude_m = value
                    .parse::<f64>()
                    .ok()
                    .filter(|a| a.is_finite() && (-1_000.0..=20_000.0).contains(a));
            }
        }
        ("time", Some("trkpt")) => {
            if let Some(p) = point.as_mut() {
                p.time_ms = DateTime::parse_from_rfc3339(&value)
                    .ok()
                    .map(|t| t.timestamp_millis());
            }
        }
        ("trkpt", Some("trkseg")) => {
            if let (Some(p), Some(track)) = (point.take(), current.as_mut()) {
                *total_points += 1;
                if *total_points > MAX_IMPORT_POINTS || track.points.len() >= tracks::MAX_POINTS {
                    return Err(TrackFileError::TooMany);
                }
                track.points.push(p);
            }
        }
        ("trk", Some("gpx")) => {
            if let Some(mut track) = current.take() {
                if track.points.len() >= 2 {
                    if found.len() >= MAX_IMPORT_TRACKS {
                        return Err(TrackFileError::TooMany);
                    }
                    track.id = tracks::new_track_id(now_ms);
                    if track.name.is_empty() {
                        let start = track
                            .points
                            .iter()
                            .find_map(|p| p.time_ms)
                            .unwrap_or(now_ms);
                        track.name = tracks::default_track_name(start);
                    }
                    found.push(track);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track() -> Track {
        Track {
            id: "trk-1".to_string(),
            name: "Hike & \"lake\" <loop>".to_string(),
            points: vec![
                TrackPoint {
                    latitude: 47.0105,
                    longitude: 28.8638,
                    altitude_m: Some(96.4),
                    time_ms: Some(1_764_676_800_000),
                },
                TrackPoint {
                    latitude: 47.0110,
                    longitude: 28.8641,
                    altitude_m: None,
                    time_ms: Some(1_764_676_805_500),
                },
            ],
        }
    }

    #[test]
    fn export_then_import_keeps_points_altitude_times_and_names() {
        let track = sample_track();
        let gpx = track_to_gpx(&track);
        assert!(gpx.contains("<name>Hike &amp; &quot;lake&quot; &lt;loop&gt;</name>"));
        let back = parse_gpx_tracks(&gpx, 0).unwrap();
        assert_eq!(back.len(), 1);
        let back = &back[0];
        assert_eq!(back.name, track.name);
        assert_eq!(back.points.len(), 2);
        assert!((back.points[0].latitude - 47.0105).abs() < 1e-9);
        assert_eq!(back.points[0].altitude_m, Some(96.4));
        assert_eq!(back.points[0].time_ms, Some(1_764_676_800_000));
        assert_eq!(back.points[1].altitude_m, None);
        assert_eq!(back.points[1].time_ms, Some(1_764_676_805_500));
        assert!(!back.id.is_empty());
    }

    #[test]
    fn reads_a_track_from_another_app() {
        let input = r#"<?xml version="1.0"?>
<gpx xmlns="http://www.topografix.com/GPX/1/1" xmlns:x="urn:other" version="1.1">
  <metadata><name>ignored</name></metadata>
  <wpt lat="47.0" lon="28.0"><name>not a track</name></wpt>
  <trk>
    <name>Mount &amp; Lake</name>
    <trkseg>
      <trkpt lat=" 47.01 " lon="28.86"><ele> 110.5 </ele></trkpt>
      <trkpt lat="47.02" lon="28.87"/>
      <trkpt lat="47.03" lon="28.88"><ele>120</ele><time>2026-12-02T10:00:00Z</time></trkpt>
    </trkseg>
    <trkseg>
      <trkpt lat="47.04" lon="28.89"></trkpt>
    </trkseg>
  </trk>
  <trk>
    <trkseg><trkpt lat="1" lon="2"/></trkseg>
  </trk>
  <trk>
    <name>Second</name>
    <trkseg><trkpt lat="1" lon="2"/><trkpt lat="1.001" lon="2"/></trkseg>
  </trk>
</gpx>"#;
        let tracks_read = parse_gpx_tracks(input, 1_000).unwrap();
        assert_eq!(tracks_read.len(), 2, "the one-point track is skipped");
        let first = &tracks_read[0];
        assert_eq!(first.name, "Mount & Lake");
        assert_eq!(first.points.len(), 4, "segments are joined in order");
        assert_eq!(first.points[0].altitude_m, Some(110.5));
        assert_eq!(first.points[1].altitude_m, None);
        assert_eq!(first.points[2].time_ms, Some(1_796_205_600_000));
        assert_eq!(tracks_read[1].name, "Second");
        assert_ne!(tracks_read[0].id, tracks_read[1].id);
    }

    #[test]
    fn unnamed_track_takes_a_name_from_its_start() {
        let input = r#"<gpx><trk><trkseg>
            <trkpt lat="47" lon="28"><time>2026-12-02T10:00:00Z</time></trkpt>
            <trkpt lat="47.001" lon="28"/>
        </trkseg></trk></gpx>"#;
        let read = parse_gpx_tracks(input, 0).unwrap();
        assert_eq!(read[0].name, tracks::default_track_name(1_796_205_600_000));
    }

    #[test]
    fn invalid_coordinates_are_refused() {
        let bad_lat = r#"<gpx><trk><trkseg><trkpt lat="91" lon="28"/><trkpt lat="1" lon="2"/></trkseg></trk></gpx>"#;
        assert_eq!(
            parse_gpx_tracks(bad_lat, 0),
            Err(TrackFileError::InvalidPoint)
        );
        let missing = r#"<gpx><trk><trkseg><trkpt lon="28"/></trkseg></trk></gpx>"#;
        assert_eq!(
            parse_gpx_tracks(missing, 0),
            Err(TrackFileError::InvalidPoint)
        );
        let text = r#"<gpx><trk><trkseg><trkpt lat="north" lon="28"/></trkseg></trk></gpx>"#;
        assert_eq!(parse_gpx_tracks(text, 0), Err(TrackFileError::InvalidPoint));
    }

    #[test]
    fn malformed_or_foreign_documents_are_refused() {
        assert!(matches!(
            parse_gpx_tracks("<gpx><trk><trkseg>", 0),
            Err(TrackFileError::Malformed(_))
        ));
        assert!(matches!(
            parse_gpx_tracks("<kml><Document/></kml>", 0),
            Err(TrackFileError::Malformed(_))
        ));
        assert!(matches!(
            parse_gpx_tracks("not xml at all <", 0),
            Err(TrackFileError::Malformed(_))
        ));
        assert_eq!(
            parse_gpx_tracks("<gpx version=\"1.1\"/>", 0),
            Err(TrackFileError::NoTracks)
        );
    }

    #[test]
    fn entities_outside_the_predefined_five_are_not_expanded() {
        let input = r#"<?xml version="1.0"?>
<!DOCTYPE gpx [ <!ENTITY boom "boom boom boom"> ]>
<gpx><trk><name>&boom;</name><trkseg><trkpt lat="1" lon="2"/><trkpt lat="1" lon="3"/></trkseg></trk></gpx>"#;
        assert!(matches!(
            parse_gpx_tracks(input, 0),
            Err(TrackFileError::Malformed(_))
        ));
    }

    #[test]
    fn oversized_input_is_refused_before_parsing() {
        let big = "x".repeat(MAX_TRACK_FILE_BYTES + 1);
        assert_eq!(parse_gpx_tracks(&big, 0), Err(TrackFileError::TooLarge));
    }

    #[test]
    fn escape_xml_covers_the_five_characters() {
        assert_eq!(
            escape_xml("<a href='x'>&\"</a>"),
            "&lt;a href=&apos;x&apos;&gt;&amp;&quot;&lt;/a&gt;"
        );
    }
}
