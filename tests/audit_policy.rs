//! The accepted `cargo audit` advisories live in two places: `audit.toml` (read by a local
//! `cargo audit`) and the `ignore:` input of the `rustsec/audit-check` step in CI. If they
//! drift apart, a local run and CI disagree about what is accepted. This test keeps them
//! identical and well formed.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{relative} is readable: {error}"))
}

/// Every `RUSTSEC-YYYY-NNNN` identifier in `text`, in any position.
fn advisory_ids(text: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("RUSTSEC-") {
        let candidate = &rest[at..];
        let len = "RUSTSEC-".len() + 4 + 1 + 4;
        let id = &candidate[..len.min(candidate.len())];
        let well_formed = id.len() == len
            && id["RUSTSEC-".len().."RUSTSEC-".len() + 4]
                .chars()
                .all(|c| c.is_ascii_digit())
            && id.as_bytes()["RUSTSEC-".len() + 4] == b'-'
            && id["RUSTSEC-".len() + 5..]
                .chars()
                .all(|c| c.is_ascii_digit());
        if well_formed {
            ids.insert(id.to_string());
        }
        rest = &candidate["RUSTSEC-".len()..];
    }
    ids
}

/// The advisories listed under `[advisories] ignore = [ ... ]` in `audit.toml`.
fn audit_toml_ignores() -> BTreeSet<String> {
    let text = read("audit.toml");
    let start = text
        .find("ignore = [")
        .expect("audit.toml has an [advisories] ignore list");
    let block = &text[start..];
    let end = block.find(']').expect("the ignore list is closed");
    advisory_ids(&block[..end])
}

/// The advisories passed to `rustsec/audit-check` as `ignore:` in `.github/workflows/ci.yml`.
fn ci_ignores() -> BTreeSet<String> {
    let text = read(".github/workflows/ci.yml");
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("ignore: RUSTSEC-"))
        .expect("ci.yml passes an ignore list to the audit step");
    advisory_ids(line)
}

#[test]
fn audit_toml_and_ci_accept_the_same_advisories() {
    let local = audit_toml_ignores();
    let ci = ci_ignores();
    assert!(!local.is_empty(), "audit.toml accepts no advisories at all");
    assert_eq!(
        local, ci,
        "audit.toml and the CI audit step accept different advisories; update both"
    );
}

/// The entry line of `id` in the `ignore` list. Header comments also name advisories,
/// so only a line that starts with the quoted id counts.
fn entry_line<'a>(text: &'a str, id: &str) -> &'a str {
    let quoted = format!("\"{id}\"");
    text.lines()
        .find(|line| line.trim_start().starts_with(&quoted))
        .unwrap_or_else(|| panic!("{id} has an entry line in audit.toml"))
}

#[test]
fn every_accepted_advisory_has_a_reason_on_its_line() {
    let text = read("audit.toml");
    for id in audit_toml_ignores() {
        let line = entry_line(&text, &id);
        assert!(
            line.contains('#'),
            "{id} is accepted without a reason; add a comment on its line"
        );
    }
}

/// The date in a `review by YYYY-MM-DD` note on an entry line.
fn review_date(line: &str) -> Option<chrono::NaiveDate> {
    let rest = line.split_once("review by ")?.1;
    chrono::NaiveDate::parse_from_str(rest.get(..10)?, "%Y-%m-%d").ok()
}

#[test]
fn every_accepted_advisory_has_a_review_date_that_has_not_passed() {
    // Each accepted advisory is looked at again by its date. Once a date passes this
    // test fails, so CI forces a fresh look (and a new date) rather than letting an old
    // acceptance stand.
    let text = read("audit.toml");
    let today = chrono::Utc::now().date_naive();
    for id in audit_toml_ignores() {
        let line = entry_line(&text, &id);
        let due = review_date(line)
            .unwrap_or_else(|| panic!("{id} has no `review by YYYY-MM-DD` note on its line"));
        assert!(
            due >= today,
            "{id} was due for review on {due}: re-check the advisory and move its date"
        );
    }
}

#[test]
fn review_dates_parse_and_are_read_from_the_entry_line_only() {
    assert_eq!(
        review_date(r#"  "RUSTSEC-2026-0543", # review by 2027-03-10; chrono"#),
        chrono::NaiveDate::from_ymd_opt(2027, 3, 10)
    );
    assert_eq!(
        review_date(r#"  "RUSTSEC-2026-0543", # no date here"#),
        None
    );
    assert_eq!(
        review_date(r#"  "RUSTSEC-2026-0543", # review by soon"#),
        None
    );
}
