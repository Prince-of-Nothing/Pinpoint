//! deny.toml and audit.toml must ignore the same advisories, so cargo-deny and cargo-audit
//! agree on what is accepted risk. Only the `ignore` lists are compared: the comments in
//! audit.toml mention withdrawn advisories that are not ignored.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn read(relative: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

/// The RUSTSEC ids inside the `ignore = [ ... ]` list of a policy file.
fn ignored_ids(policy: &str) -> BTreeSet<String> {
    let start = policy
        .find("ignore = [")
        .expect("the file has an ignore list");
    let body = &policy[start..];
    let end = body.find(']').expect("the ignore list is closed");
    body[..end]
        .split("RUSTSEC-")
        .skip(1)
        .map(|rest| {
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-')
                .collect();
            format!("RUSTSEC-{}", id.trim_end_matches('-'))
        })
        .collect()
}

#[test]
fn cargo_deny_and_cargo_audit_ignore_the_same_advisories() {
    let audit = ignored_ids(&read("audit.toml"));
    let deny = ignored_ids(&read("deny.toml"));
    assert!(!audit.is_empty(), "audit.toml lists accepted advisories");
    assert_eq!(
        deny, audit,
        "deny.toml and audit.toml must ignore the same advisories"
    );
}
