//! The F-Droid store text in `fastlane/metadata/android/en-US` stays within
//! F-Droid's limits, and its changelog matches the version this build reports.
//! See `packaging/DISTRIBUTION.md`.

use std::path::{Path, PathBuf};

const LOCALE_DIR: &str = "fastlane/metadata/android/en-US";
const MAX_TITLE_CHARS: usize = 30;
const MAX_SHORT_DESCRIPTION_CHARS: usize = 80;
const MAX_FULL_DESCRIPTION_CHARS: usize = 4000;
const MAX_CHANGELOG_CHARS: usize = 500;
const ICON_PIXELS: u32 = 512;

fn locale_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(LOCALE_DIR)
        .join(name)
}

fn read(name: &str) -> String {
    let path = locale_path(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The version code Gradle derives from `Cargo.toml` (see
/// `android/app/build.gradle.kts`): major * 10000 + minor * 100 + patch.
fn version_code() -> u32 {
    let mut parts = env!("CARGO_PKG_VERSION")
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    major * 10_000 + minor * 100 + patch
}

#[test]
fn title_is_one_short_line() {
    let title = read("title.txt");
    let title = title.trim_end_matches('\n');
    assert!(!title.is_empty(), "title is empty");
    assert!(!title.contains('\n'), "title has more than one line");
    assert!(
        title.chars().count() <= MAX_TITLE_CHARS,
        "title is {} characters, F-Droid allows {MAX_TITLE_CHARS}",
        title.chars().count()
    );
}

#[test]
fn short_description_is_one_line_within_the_limit() {
    let text = read("short_description.txt");
    let text = text.trim_end_matches('\n');
    assert!(!text.is_empty(), "short description is empty");
    assert!(
        !text.contains('\n'),
        "short description has more than one line"
    );
    assert!(
        text.chars().count() <= MAX_SHORT_DESCRIPTION_CHARS,
        "short description is {} characters, F-Droid allows {MAX_SHORT_DESCRIPTION_CHARS}",
        text.chars().count()
    );
}

#[test]
fn full_description_is_present_and_within_the_limit() {
    let text = read("full_description.txt");
    assert!(!text.trim().is_empty(), "full description is empty");
    assert!(
        text.chars().count() <= MAX_FULL_DESCRIPTION_CHARS,
        "full description is {} characters, F-Droid allows {MAX_FULL_DESCRIPTION_CHARS}",
        text.chars().count()
    );
}

#[test]
fn changelog_exists_for_the_current_version_code_and_fits() {
    let name = format!("changelogs/{}.txt", version_code());
    let text = read(&name);
    assert!(!text.trim().is_empty(), "{name} is empty");
    assert!(
        text.chars().count() <= MAX_CHANGELOG_CHARS,
        "{name} is {} characters, F-Droid allows {MAX_CHANGELOG_CHARS}",
        text.chars().count()
    );
}

#[test]
fn icon_is_a_512_pixel_png() {
    let path = locale_path("images/icon.png");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    // PNG signature, then the IHDR chunk: width and height are big-endian u32s
    // at offsets 16 and 20.
    assert!(bytes.len() >= 24, "icon is too short to be a PNG");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "icon is not a PNG");
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    assert_eq!((width, height), (ICON_PIXELS, ICON_PIXELS));
}
