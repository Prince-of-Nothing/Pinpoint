//! DOC-13: every bullet under `## [Unreleased]` in `CHANGELOG.md` starts with one of the type
//! flags the changelog defines, so the notes for the next release can be sorted by type.

use std::fs;
use std::path::Path;

/// The flags the changelog header lists, in its own words: feature, fix, security, docs,
/// infra and release.
const FLAGS: [&str; 6] = [
    "[FEATURE]",
    "[FIX]",
    "[SECURITY]",
    "[DOCS]",
    "[INFRA]",
    "[RELEASE]",
];

#[test]
fn every_unreleased_entry_starts_with_a_type_flag() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("CHANGELOG.md"))
        .expect("the changelog is readable");

    let mut in_unreleased = false;
    let mut entries = 0usize;
    let mut unflagged = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.starts_with("## ") {
            in_unreleased = line.starts_with("## [Unreleased]");
            continue;
        }
        if !in_unreleased {
            continue;
        }
        let Some(entry) = line.strip_prefix("- ") else {
            continue;
        };
        entries += 1;
        if !FLAGS.iter().any(|flag| entry.starts_with(flag)) {
            unflagged.push(format!("CHANGELOG.md:{}: {line}", number + 1));
        }
    }

    assert!(
        unflagged.is_empty(),
        "[Unreleased] entries without a type flag ({entries} entries checked):\n{}",
        unflagged.join("\n")
    );
}
