//! On-device place search over the SQLite FTS5 index that
//! `pinpoint-offline-index` builds from an OpenStreetMap extract (see
//! `docs/offline/mobile-offline-search.md`).
//!
//! The native client falls back to this index when the Pinpoint server cannot
//! be reached, so a place can still be found with no network. Indexes are read
//! from the installed packs folder, `packs/<region>/*-search.sqlite` (and
//! `packs/*-search.sqlite` for the legacy layout), and are always opened
//! read-only. The schema, the query tokenizer and the ranking live here, so the
//! builder and the client run the same SQL.

use rusqlite::{params, Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// File-name suffix of a search index.
pub const INDEX_SUFFIX: &str = "-search.sqlite";

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub normalized: String,
    pub aliases: String,
    pub kind: String,
    pub lat: f64,
    pub lon: f64,
    pub address: Option<String>,
    pub importance: f64,
}
pub fn normalize_name(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'ă' | 'Ă' | 'â' | 'Â' => 'a',
            'î' | 'Î' => 'i',
            'ș' | 'Ș' | 'ş' | 'Ş' => 's',
            'ț' | 'Ț' | 'ţ' | 'Ţ' => 't',
            'ё' | 'Ё' => 'е',
            other => other,
        };
        for lower in mapped.to_lowercase() {
            out.push(lower);
        }
    }
    out
}

/// Turns a free-form query into safe FTS5 prefix terms. Punctuation is a word
/// separator, never query syntax, so `"str. Ștefan"`, `"balti-oras"` and
/// `"balti'"` cannot produce an FTS syntax error.
pub fn search_terms(query: &str) -> Vec<String> {
    normalize_name(query)
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| format!("{token}*"))
        .collect()
}

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS places (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            normalized TEXT NOT NULL,
            aliases TEXT NOT NULL DEFAULT '',
            kind TEXT NOT NULL,
            lat REAL NOT NULL,
            lon REAL NOT NULL,
            address TEXT,
            importance REAL NOT NULL DEFAULT 0
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS places_fts USING fts5(
            name, normalized, aliases, address,
            content='places', content_rowid='id',
            tokenize='unicode61 remove_diacritics 2'
        );
        CREATE TRIGGER IF NOT EXISTS places_ai AFTER INSERT ON places BEGIN
            INSERT INTO places_fts(rowid, name, normalized, aliases, address)
            VALUES (new.id, new.name, new.normalized, new.aliases, new.address);
        END;
        CREATE TRIGGER IF NOT EXISTS places_ad AFTER DELETE ON places BEGIN
            INSERT INTO places_fts(places_fts, rowid, name, normalized, aliases, address)
            VALUES ('delete', old.id, old.name, old.normalized, old.aliases, old.address);
        END;",
    )
}

pub fn insert_places(conn: &mut Connection, places: &[Place]) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR REPLACE INTO places
             (id, name, normalized, aliases, kind, lat, lon, address, importance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for place in places {
            stmt.execute(params![
                place.id,
                place.name,
                place.normalized,
                place.aliases,
                place.kind,
                place.lat,
                place.lon,
                place.address,
                place.importance
            ])?;
        }
    }
    tx.commit()
}

pub fn search(conn: &Connection, query: &str, limit: usize) -> rusqlite::Result<Vec<Place>> {
    let match_query = search_terms(query).join(" ");
    if match_query.is_empty() {
        return Ok(Vec::new());
    }

    // BM25's `rank` is negative (lower is a better match). Importance shifts a
    // place by up to 10 rank points so a known city such as Bălți outranks a
    // bar or payment terminal that happens to share the same search term.
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.normalized, p.aliases, p.kind, p.lat, p.lon, p.address, p.importance
         FROM places_fts JOIN places p ON p.id = places_fts.rowid
         WHERE places_fts MATCH ?1
         ORDER BY (places_fts.rank - p.importance * 10.0)
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![match_query, limit as i64], |row| {
        Ok(Place {
            id: row.get(0)?,
            name: row.get(1)?,
            normalized: row.get(2)?,
            aliases: row.get(3)?,
            kind: row.get(4)?,
            lat: row.get(5)?,
            lon: row.get(6)?,
            address: row.get(7)?,
            importance: row.get(8)?,
        })
    })?;
    rows.collect()
}

/// Why an offline search could not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfflineSearchError {
    /// No search index is installed on this device.
    NoIndex,
    /// An index exists but cannot be opened or queried.
    Unreadable(String),
}

impl std::fmt::Display for OfflineSearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoIndex => write!(f, "No offline place index is installed on this device."),
            Self::Unreadable(detail) => {
                write!(f, "The offline place index cannot be read: {detail}")
            }
        }
    }
}

fn is_index(path: &Path) -> bool {
    path.is_file()
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(INDEX_SUFFIX))
}

/// Every search index under `packs_root`, in path order. Only two levels are
/// read: `packs/<region>/<name>-search.sqlite` and `packs/<name>-search.sqlite`.
pub fn find_indexes(packs_root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(packs_root) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(inner) = std::fs::read_dir(&path) {
                found.extend(
                    inner
                        .flatten()
                        .map(|file| file.path())
                        .filter(|p| is_index(p)),
                );
            }
        } else if is_index(&path) {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// Searches every index under `packs_root` and returns at most `limit` places.
/// Each index ranks its own matches; with more than one region installed, the
/// results are listed region by region.
pub fn search_packs(
    packs_root: &Path,
    query: &str,
    limit: usize,
) -> Result<Vec<Place>, OfflineSearchError> {
    let indexes = find_indexes(packs_root);
    if indexes.is_empty() {
        return Err(OfflineSearchError::NoIndex);
    }
    let mut hits = Vec::new();
    for path in indexes {
        let unreadable =
            |e: rusqlite::Error| OfflineSearchError::Unreadable(format!("{}: {e}", path.display()));
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(unreadable)?;
        hits.extend(search(&conn, query, limit).map_err(unreadable)?);
    }
    hits.truncate(limit);
    Ok(hits)
}

/// Searches the packs installed under the app data folder.
pub fn search_installed(query: &str, limit: usize) -> Result<Vec<Place>, OfflineSearchError> {
    let packs = crate::platform::app_data_dir()
        .ok_or(OfflineSearchError::NoIndex)?
        .join("packs");
    search_packs(&packs, query, limit)
}

/// Turns local hits into the shape the search screen already shows. The
/// distance is measured from the map centre when one is known.
pub fn to_search_places(
    places: &[Place],
    centre: Option<(f64, f64)>,
) -> Vec<crate::osm::SearchPlace> {
    places
        .iter()
        .map(|place| crate::osm::SearchPlace {
            display_name: place.name.clone(),
            short_name: place.name.clone(),
            latitude: place.lat,
            longitude: place.lon,
            category: place.kind.clone(),
            place_type: place.kind.clone(),
            distance_m: centre
                .map(|(lat, lon)| crate::tracks::haversine_m(lat, lon, place.lat, place.lon)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: i64, name: &str, lat: f64, lon: f64, importance: f64) -> Place {
        Place {
            id,
            name: name.to_string(),
            normalized: normalize_name(name),
            aliases: name.to_string(),
            kind: "city".to_string(),
            lat,
            lon,
            address: None,
            importance,
        }
    }

    fn write_index(path: &Path, places: &[Place]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut conn = Connection::open(path).unwrap();
        init_schema(&conn).unwrap();
        insert_places(&mut conn, places).unwrap();
    }

    #[test]
    fn finds_places_in_an_installed_region_index() {
        let dir = tempfile::tempdir().unwrap();
        write_index(
            &dir.path().join("moldova").join("moldova-search.sqlite"),
            &[
                place(1, "Bălți", 47.76, 27.93, 0.9),
                place(2, "Кишинёв", 47.01, 28.86, 0.9),
            ],
        );
        let by_latin = search_packs(dir.path(), "balti", 8).unwrap();
        assert_eq!(by_latin.len(), 1);
        assert_eq!(by_latin[0].name, "Bălți");
        let by_cyrillic = search_packs(dir.path(), "Кишинёв", 8).unwrap();
        assert_eq!(by_cyrillic[0].name, "Кишинёв");
        assert!(search_packs(dir.path(), "balti", 0).unwrap().is_empty());
    }

    #[test]
    fn only_index_files_in_region_folders_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_index(&root.join("moldova").join("moldova-search.sqlite"), &[]);
        write_index(&root.join("legacy-search.sqlite"), &[]);
        std::fs::write(root.join("moldova").join("notes.txt"), "not an index").unwrap();
        write_index(&root.join("a").join("b").join("deep-search.sqlite"), &[]);
        let found: Vec<String> = find_indexes(root)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(found, vec!["legacy-search.sqlite", "moldova-search.sqlite"]);
    }

    #[test]
    fn no_installed_index_is_reported_as_such() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            search_packs(dir.path(), "balti", 8),
            Err(OfflineSearchError::NoIndex)
        );
        assert_eq!(
            search_packs(&dir.path().join("missing"), "balti", 8),
            Err(OfflineSearchError::NoIndex)
        );
    }

    #[test]
    fn a_corrupt_index_is_reported_not_panicked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("moldova").join("moldova-search.sqlite");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "this is not an sqlite database, just text").unwrap();
        assert!(matches!(
            search_packs(dir.path(), "balti", 8),
            Err(OfflineSearchError::Unreadable(_))
        ));
    }

    #[test]
    fn distance_is_measured_from_the_map_centre_when_known() {
        let places = [place(1, "Bălți", 47.76, 27.93, 0.9)];
        let with_centre = to_search_places(&places, Some((47.0, 28.0)));
        let distance = with_centre[0].distance_m.unwrap();
        // 0.76 degrees north and 0.07 degrees east at about 47 degrees latitude.
        assert!((distance - 84_672.0).abs() < 50.0, "distance {distance}");
        assert_eq!(with_centre[0].display_name, "Bălți");
        assert_eq!(with_centre[0].category, "city");
        assert_eq!(to_search_places(&places, None)[0].distance_m, None);
    }
}
