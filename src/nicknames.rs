//! Nicknames and initials avatars for friends. Everything here stays on this
//! device: a nickname is never sent to the server, never shown to the friend,
//! and never synced. It only changes how this person sees their own friends.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// File name of the nickname store, inside the app data folder.
pub const NICKNAMES_FILE: &str = "nicknames.json";
/// Longest nickname, in characters.
pub const MAX_NICKNAME_CHARS: usize = 24;

/// Trims a nickname, drops control characters and caps the length. `None` when
/// nothing is left, which removes the nickname.
pub fn clean_nickname(raw: &str) -> Option<String> {
    let kept: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NICKNAME_CHARS)
        .collect();
    let trimmed = kept.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Up to two initials from a name: `Ana Maria Pop` gives `AM`, `ana` gives `A`,
/// and an empty name gives `?`.
pub fn initials(name: &str) -> String {
    let letters: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    if letters.is_empty() {
        "?".to_string()
    } else {
        letters
    }
}

/// A stable hue in degrees for a friend's avatar, so the same friend always has
/// the same colour, and different friends usually differ.
pub fn avatar_hue(user_id: i64) -> f32 {
    let mixed = (user_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    (mixed % 360) as f32
}

/// Why a nickname could not be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NicknameError {
    /// This device has no writable app folder.
    Unavailable,
    /// The stored file exists but cannot be read. It is left as it is.
    Corrupt,
    /// Reading or writing the file failed.
    Io(String),
}

impl std::fmt::Display for NicknameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => write!(f, "This device has no folder to save nicknames in."),
            Self::Corrupt => write!(
                f,
                "The nicknames file cannot be read, so nothing was changed."
            ),
            Self::Io(detail) => write!(f, "Saving the nickname failed: {detail}"),
        }
    }
}

/// On-device store of nicknames, keyed by friend user id.
#[derive(Debug, Clone)]
pub struct NicknameStore {
    path: Option<PathBuf>,
}

impl NicknameStore {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            path: dir.map(|d| d.join(NICKNAMES_FILE)),
        }
    }

    /// The store under [`crate::platform::app_data_dir`].
    pub fn default_location() -> Self {
        Self::new(crate::platform::app_data_dir())
    }

    /// Every nickname. A missing file is an empty store.
    pub fn load(&self) -> Result<BTreeMap<i64, String>, NicknameError> {
        let Some(path) = &self.path else {
            return Err(NicknameError::Unavailable);
        };
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|_| NicknameError::Corrupt),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(NicknameError::Io(e.to_string())),
        }
    }

    /// The nickname for a friend, or `None`. An unreadable store gives `None`.
    pub fn get(&self, user_id: i64) -> Option<String> {
        self.load().ok().and_then(|map| map.get(&user_id).cloned())
    }

    /// Sets or, for a blank nickname, removes a friend's nickname.
    pub fn set(&self, user_id: i64, nickname: &str) -> Result<(), NicknameError> {
        let path = self.path.clone().ok_or(NicknameError::Unavailable)?;
        let mut map = self.load()?;
        match clean_nickname(nickname) {
            Some(clean) => {
                map.insert(user_id, clean);
            }
            None => {
                map.remove(&user_id);
            }
        }
        write_atomic(&path, &map)
    }
}

fn write_atomic(path: &Path, map: &BTreeMap<i64, String>) -> Result<(), NicknameError> {
    let io = |e: std::io::Error| NicknameError::Io(e.to_string());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    let json = serde_json::to_string(map).map_err(|e| NicknameError::Io(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nicknames_are_trimmed_capped_and_blank_means_none() {
        assert_eq!(clean_nickname("  Ana\u{7}  ").as_deref(), Some("Ana"));
        assert_eq!(clean_nickname("   "), None);
        let long = "n".repeat(100);
        assert_eq!(
            clean_nickname(&long).unwrap().chars().count(),
            MAX_NICKNAME_CHARS
        );
    }

    #[test]
    fn initials_take_up_to_two_words() {
        assert_eq!(initials("Ana Maria Pop"), "AM");
        assert_eq!(initials("ana"), "A");
        assert_eq!(initials("ștefan cel mare"), "ȘC");
        assert_eq!(initials("   "), "?");
        assert_eq!(initials(""), "?");
    }

    #[test]
    fn avatar_hue_is_stable_and_in_range() {
        for id in [-5, 0, 1, 2, 42, i64::MAX] {
            let hue = avatar_hue(id);
            assert!((0.0..360.0).contains(&hue), "hue {hue} for {id}");
            assert_eq!(hue, avatar_hue(id), "the same friend keeps the same colour");
        }
        assert_ne!(
            avatar_hue(1),
            avatar_hue(2),
            "neighbouring friends usually differ"
        );
    }

    #[test]
    fn store_saves_reads_and_removes_nicknames() {
        let dir = tempfile::tempdir().unwrap();
        let store = NicknameStore::new(Some(dir.path().to_path_buf()));
        assert_eq!(store.get(7), None);
        store.set(7, "  Ana  ").unwrap();
        assert_eq!(store.get(7).as_deref(), Some("Ana"));
        store.set(8, "Bogdan").unwrap();
        store.set(7, "   ").unwrap();
        assert_eq!(store.get(7), None, "a blank nickname removes it");
        assert_eq!(store.get(8).as_deref(), Some("Bogdan"));
    }

    #[test]
    fn a_corrupt_store_is_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(NICKNAMES_FILE);
        std::fs::write(&path, "{not json").unwrap();
        let store = NicknameStore::new(Some(dir.path().to_path_buf()));
        assert_eq!(store.set(1, "Ana"), Err(NicknameError::Corrupt));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not json");
    }

    #[test]
    fn no_folder_means_nothing_can_be_saved() {
        let store = NicknameStore::new(None);
        assert_eq!(store.set(1, "Ana"), Err(NicknameError::Unavailable));
        assert_eq!(store.get(1), None);
    }
}
