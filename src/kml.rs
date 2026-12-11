//! KML 2.2 for on-device tracks: export a track as a line, and import the
//! lines in a file written by Pinpoint or another app.
//!
//! Export writes one `Placemark` with a `LineString`. Altitude is written only
//! when every point has one, so a mixed track never shows invented heights.
//! Import reads every `LineString` under a `Placemark`, with the placemark's
//! name. The same size, count and entity rules as [`crate::gpx`] apply.

use crate::gpx::{
    escape_xml, resolve_reference, TrackFileError, MAX_IMPORT_POINTS, MAX_IMPORT_TRACKS,
    MAX_TRACK_FILE_BYTES,
};
use crate::tracks::{self, Track, TrackPoint};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::fmt::Write as _;

/// Writes a track as a KML document with one line.
pub fn track_to_kml(track: &Track) -> String {
    let name = escape_xml(&track.name);
    let with_altitude =
        !track.points.is_empty() && track.points.iter().all(|p| p.altitude_m.is_some());
    let mut coordinates = String::new();
    for point in &track.points {
        let _ = write!(coordinates, "{:.7},{:.7}", point.longitude, point.latitude);
        if with_altitude {
            let altitude = point.altitude_m.unwrap_or(0.0);
            let _ = write!(coordinates, ",{altitude:.1}");
        }
        coordinates.push(' ');
    }
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n");
    let _ = writeln!(
        out,
        "  <Document>\n    <name>{name}</name>\n    <Placemark>"
    );
    let _ = writeln!(out, "      <name>{name}</name>\n      <LineString>");
    out.push_str("        <tessellate>1</tessellate>\n");
    if with_altitude {
        out.push_str("        <altitudeMode>absolute</altitudeMode>\n");
    }
    let _ = writeln!(
        out,
        "        <coordinates>{}</coordinates>",
        coordinates.trim_end()
    );
    out.push_str("      </LineString>\n    </Placemark>\n  </Document>\n</kml>\n");
    out
}

/// Reads every line with at least two points from a KML document. Track ids
/// are made from `now_ms`.
pub fn parse_kml_tracks(input: &str, now_ms: i64) -> Result<Vec<Track>, TrackFileError> {
    if input.len() > MAX_TRACK_FILE_BYTES {
        return Err(TrackFileError::TooLarge);
    }
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(false);

    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut placemark_name: Option<String> = None;
    let mut found: Vec<Track> = Vec::new();
    let mut total_points = 0usize;

    loop {
        let event = reader
            .read_event()
            .map_err(|e| TrackFileError::Malformed(e.to_string()))?;
        match event {
            Event::Start(e) => {
                open(&e, &mut path, &mut placemark_name)?;
                text.clear();
            }
            Event::Empty(e) => {
                open(&e, &mut path, &mut placemark_name)?;
                text.clear();
                close(
                    &mut path,
                    &mut text,
                    &mut placemark_name,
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
                close(
                    &mut path,
                    &mut text,
                    &mut placemark_name,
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

fn open(
    e: &BytesStart,
    path: &mut Vec<String>,
    placemark_name: &mut Option<String>,
) -> Result<(), TrackFileError> {
    let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
    if path.is_empty() && name != "kml" {
        return Err(TrackFileError::Malformed(
            "the root element is not kml".to_string(),
        ));
    }
    if name == "Placemark" {
        *placemark_name = None;
    }
    path.push(name);
    Ok(())
}

fn close(
    path: &mut Vec<String>,
    text: &mut String,
    placemark_name: &mut Option<String>,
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
        ("name", Some("Placemark")) => {
            *placemark_name = tracks::clean_name(&value);
        }
        ("coordinates", Some("LineString")) => {
            let points = parse_coordinates(&value)?;
            *total_points += points.len();
            if *total_points > MAX_IMPORT_POINTS {
                return Err(TrackFileError::TooMany);
            }
            if points.len() >= 2 {
                if found.len() >= MAX_IMPORT_TRACKS || points.len() > tracks::MAX_POINTS {
                    return Err(TrackFileError::TooMany);
                }
                let name = placemark_name
                    .clone()
                    .unwrap_or_else(|| tracks::default_track_name(now_ms));
                found.push(Track {
                    id: tracks::new_track_id(now_ms),
                    name,
                    points,
                });
            }
        }
        _ => {}
    }
    Ok(())
}

/// Parses a KML `coordinates` value: `lon,lat[,alt]` tuples separated by
/// whitespace. A tuple with a bad number or an out-of-range coordinate fails
/// the whole list.
fn parse_coordinates(raw: &str) -> Result<Vec<TrackPoint>, TrackFileError> {
    let mut points = Vec::new();
    for tuple in raw.split_whitespace() {
        let parts: Vec<&str> = tuple.split(',').collect();
        if parts.len() < 2 || parts.len() > 3 {
            return Err(TrackFileError::InvalidPoint);
        }
        let number = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        let (Some(lon), Some(lat)) = (number(parts[0]), number(parts[1])) else {
            return Err(TrackFileError::InvalidPoint);
        };
        if !tracks::valid_coordinate(lat, lon) {
            return Err(TrackFileError::InvalidPoint);
        }
        let altitude_m = parts
            .get(2)
            .copied()
            .and_then(number)
            .filter(|a| (-1_000.0..=20_000.0).contains(a));
        points.push(TrackPoint {
            latitude: lat,
            longitude: lon,
            altitude_m,
            time_ms: None,
        });
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, points: Vec<TrackPoint>) -> Track {
        Track {
            id: "trk-k".to_string(),
            name: name.to_string(),
            points,
        }
    }

    #[test]
    fn export_writes_lon_lat_and_altitude_when_complete() {
        let track = line(
            "Ridge <A>",
            vec![
                TrackPoint {
                    latitude: 47.5,
                    longitude: 28.25,
                    altitude_m: Some(120.0),
                    time_ms: None,
                },
                TrackPoint {
                    latitude: 47.6,
                    longitude: 28.35,
                    altitude_m: Some(131.5),
                    time_ms: None,
                },
            ],
        );
        let kml = track_to_kml(&track);
        assert!(kml.contains("<name>Ridge &lt;A&gt;</name>"));
        assert!(kml.contains("<altitudeMode>absolute</altitudeMode>"));
        assert!(kml.contains("28.2500000,47.5000000,120.0 28.3500000,47.6000000,131.5"));
    }

    #[test]
    fn export_drops_altitude_for_a_partly_measured_track() {
        let track = line(
            "Mixed",
            vec![
                TrackPoint {
                    latitude: 47.5,
                    longitude: 28.25,
                    altitude_m: Some(120.0),
                    time_ms: None,
                },
                TrackPoint {
                    latitude: 47.6,
                    longitude: 28.35,
                    altitude_m: None,
                    time_ms: None,
                },
            ],
        );
        let kml = track_to_kml(&track);
        assert!(!kml.contains("altitudeMode"));
        assert!(
            kml.contains("<coordinates>28.2500000,47.5000000 28.3500000,47.6000000</coordinates>")
        );
    }

    #[test]
    fn export_then_import_round_trips_the_line() {
        let track = line(
            "Loop & back",
            vec![
                TrackPoint {
                    latitude: 47.5,
                    longitude: 28.25,
                    altitude_m: Some(120.0),
                    time_ms: None,
                },
                TrackPoint {
                    latitude: 47.6,
                    longitude: 28.35,
                    altitude_m: Some(131.5),
                    time_ms: None,
                },
            ],
        );
        let back = parse_kml_tracks(&track_to_kml(&track), 7).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].name, "Loop & back");
        assert_eq!(back[0].points.len(), 2);
        assert!((back[0].points[1].latitude - 47.6).abs() < 1e-9);
        assert_eq!(back[0].points[1].altitude_m, Some(131.5));
    }

    #[test]
    fn reads_lines_from_another_app() {
        let input = r#"<?xml version="1.0" encoding="UTF-8"?>
<kml xmlns="http://www.opengis.net/kml/2.2">
  <Document>
    <name>Imported</name>
    <Placemark>
      <name>Morning walk</name>
      <Point><coordinates>28.0,47.0</coordinates></Point>
    </Placemark>
    <Placemark>
      <name>Park loop</name>
      <MultiGeometry>
        <LineString><coordinates>
          28.10,47.10,95
          28.11,47.11
        </coordinates></LineString>
      </MultiGeometry>
    </Placemark>
    <Placemark>
      <LineString><coordinates>28.2,47.2 28.21,47.21</coordinates></LineString>
    </Placemark>
  </Document>
</kml>"#;
        let read = parse_kml_tracks(input, 0).unwrap();
        assert_eq!(read.len(), 2, "the point placemark is not a track");
        assert_eq!(read[0].name, "Park loop");
        assert_eq!(read[0].points[0].altitude_m, Some(95.0));
        assert_eq!(read[0].points[1].altitude_m, None);
        assert_eq!(read[1].name, tracks::default_track_name(0));
    }

    #[test]
    fn bad_coordinates_and_documents_are_refused() {
        let bad = r#"<kml><Placemark><LineString><coordinates>28,95 28,46</coordinates></LineString></Placemark></kml>"#;
        assert_eq!(parse_kml_tracks(bad, 0), Err(TrackFileError::InvalidPoint));
        let junk = r#"<kml><Placemark><LineString><coordinates>28,north 28,46</coordinates></LineString></Placemark></kml>"#;
        assert_eq!(parse_kml_tracks(junk, 0), Err(TrackFileError::InvalidPoint));
        assert!(matches!(
            parse_kml_tracks("<gpx/>", 0),
            Err(TrackFileError::Malformed(_))
        ));
        assert_eq!(
            parse_kml_tracks("<kml><Document/></kml>", 0),
            Err(TrackFileError::NoTracks)
        );
    }
}
