//! CORE-14: request-path code must not gain panic sites.
//!
//! A panic in a handler drops the request, and a panic while a lock is held
//! used to poison it for every later request. This test counts the `.unwrap()`,
//! `.expect(` and `panic!(` calls in production code under `src/server`,
//! `src/security` and `src/patterns`, skipping `#[cfg(test)]` blocks. A file may
//! not exceed its allowance. The allowance must also come down as sites are
//! removed, so the count only moves one way.
//!
//! Run with `--nocapture` to print the current counts.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const ROOTS: [&str; 3] = ["src/server", "src/security", "src/patterns"];

/// Allowed panic sites per production file, relative to the crate root. Each
/// remaining site is reviewed: it cannot fire on input a client controls, or it
/// is a constant that is checked by tests.
const ALLOWED: &[(&str, usize)] = &[
    // HMAC accepts a key of any length, and argon2 hashes with fixed parameters.
    ("src/security/password.rs", 3),
    // HMAC key setup, infallible for any key length.
    ("src/security/signing.rs", 1),
    // Cookie values built from server-made session ids (to be made fallible).
    ("src/server/oauth_handlers.rs", 2),
    // Startup fail-fast on bad encryption configuration, and a fixed-length key check.
    ("src/server/state/mod.rs", 5),
    // HMAC key setup, infallible for any key length.
    ("src/server/state/rate_limit.rs", 1),
    // Fixture and test helpers that the test-block skip does not yet recognise.
    ("src/server/web_handlers.rs", 4),
];

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The production lines of a file: everything outside `#[cfg(test)]` items.
fn production_lines(source: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut pending_test_item = false;
    let mut skip_depth: Option<i64> = None;
    for line in source.lines() {
        let opens = line.matches('{').count() as i64;
        let closes = line.matches('}').count() as i64;
        if let Some(depth) = skip_depth {
            let depth = depth + opens - closes;
            skip_depth = (depth > 0).then_some(depth);
            continue;
        }
        if matches!(line.trim(), "#[cfg(test)]" | "#[test]" | "#[tokio::test]") {
            pending_test_item = true;
            continue;
        }
        if pending_test_item {
            if line.trim_end().ends_with(';') {
                // A test-only `use` or `const` with no block to skip.
                pending_test_item = false;
                continue;
            }
            if opens > 0 {
                pending_test_item = false;
                let depth = opens - closes;
                skip_depth = (depth > 0).then_some(depth);
                continue;
            }
            continue;
        }
        out.push(line);
    }
    out
}

fn panic_sites(line: &str) -> usize {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") {
        return 0;
    }
    trimmed.matches(".unwrap()").count()
        + trimmed.matches(".expect(").count()
        + trimmed.matches("panic!(").count()
}

fn counts() -> BTreeMap<String, usize> {
    let mut files = Vec::new();
    for root in ROOTS {
        collect_rust_files(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(root).as_path(),
            &mut files,
        );
    }
    let mut out = BTreeMap::new();
    for file in files {
        if file
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with("tests.rs"))
        {
            continue;
        }
        let source = fs::read_to_string(&file).expect("read source");
        let count: usize = production_lines(&source)
            .iter()
            .map(|l| panic_sites(l))
            .sum();
        let relative = file
            .strip_prefix(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if count > 0 {
            out.insert(relative, count);
        }
    }
    out
}

#[test]
fn request_path_panic_sites_only_go_down() {
    let actual = counts();
    for (file, count) in &actual {
        eprintln!("{count:>4}  {file}");
    }
    let allowed: BTreeMap<&str, usize> = ALLOWED.iter().copied().collect();

    let mut problems = Vec::new();
    for (file, count) in &actual {
        match allowed.get(file.as_str()) {
            None => problems.push(format!("{file} has {count} panic sites and no allowance")),
            Some(limit) if count > limit => {
                problems.push(format!("{file} has {count} panic sites, allowed {limit}"))
            }
            _ => {}
        }
    }
    for (file, limit) in &allowed {
        let now = actual.get(*file).copied().unwrap_or(0);
        if now < *limit {
            problems.push(format!(
                "{file} is down to {now} panic sites; lower its allowance from {limit}"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "panic ratchet:\n{}",
        problems.join("\n")
    );
}
