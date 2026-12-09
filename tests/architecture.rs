//! Layering rules for the server, checked as text because the compiler cannot say
//! "this module may not call that method".
//!
//! The HTTP layer (`src/server/*.rs`) validates a request, asks `AppState` for an
//! operation and shapes the response. Storage (`src/server/state/`) is the only place
//! that knows Postgres exists. See ADR 0028.

use std::fs;
use std::path::{Path, PathBuf};

fn server_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("server")
}

/// Every `.rs` file under `dir`, in a stable order.
fn rust_sources_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).expect("directory is readable") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            out.extend(rust_sources_under(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Every module of the HTTP layer as `(file name, source)`: the server's own files, not
/// `state/` (the storage side) and not the schema migrations. A module split into a folder
/// (`auth_handlers/`) is one entry named `auth_handlers.rs`, with the sources of all its files,
/// so the per-module counts below still cover it.
fn http_layer() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(server_dir()).expect("src/server is readable") {
        let path = entry.expect("directory entry").path();
        let name = path
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .into_owned();
        if path.is_dir() {
            // `state/` is the storage side and `migrations/` the schema; neither is HTTP.
            if name == "state" || name == "migrations" {
                continue;
            }
            let mut source = String::new();
            for part in rust_sources_under(&path) {
                source.push_str(&fs::read_to_string(&part).expect("source is readable"));
                source.push('\n');
            }
            if !source.is_empty() {
                files.push((format!("{name}.rs"), source));
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && name != "migrations.rs" {
            let source = fs::read_to_string(&path).expect("source is readable");
            files.push((name, source));
        }
    }
    files.sort();
    assert!(
        files.len() > 10,
        "expected the server's handler modules, found {}",
        files.len()
    );
    files
}

/// Whether `source` reads a field called `pg` (the database pool) from some value.
fn reaches_for_the_pool(source: &str) -> bool {
    source.match_indices(".pg").any(|(at, field)| {
        !source[at + field.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
    })
}

#[test]
fn the_http_layer_holds_no_sql_and_never_reaches_for_the_pool() {
    for (name, source) in http_layer() {
        assert!(
            !source.contains("sqlx"),
            "{name} uses sqlx. Add an operation to AppState (src/server/state/) and call that."
        );
        assert!(
            !reaches_for_the_pool(&source),
            "{name} reaches for the database pool. Ask AppState for an operation instead."
        );
    }
}

#[test]
fn spotting_the_pool_ignores_longer_names() {
    assert!(reaches_for_the_pool("if let Some(pool) = &state.pg {"));
    assert!(reaches_for_the_pool("state.pg.is_some()"));
    assert!(!reaches_for_the_pool("let page = state.pgsize;"));
    assert!(!reaches_for_the_pool("let x = config.pg_url;"));
}

/// How many times `source` calls an `AppState` method named `sql_...`, which is the
/// hand-sequenced "change the store, then write through" pattern.
fn write_through_calls(source: &str) -> usize {
    let mut calls = 0;
    let mut rest = source;
    while let Some(at) = rest.find(".sql_") {
        let after = &rest[at + ".sql_".len()..];
        let name_len = after
            .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(after.len());
        if after[name_len..].starts_with('(') {
            calls += 1;
        }
        rest = &after[name_len..];
    }
    calls
}

/// Handlers that still change the store and then write through by hand: the call sites
/// that remain from before ADR 0028. A count may fall; it must not rise, and a handler
/// module that is not listed may not start. New code adds an `AppState` operation that
/// does the write itself, the way `erase_account`, `save_note` and `delete_note` do.
const HAND_SEQUENCED_WRITE_THROUGH: &[(&str, usize)] = &[
    ("admin_handlers.rs", 1),
    ("auth_handlers.rs", 10),
    ("email_handlers.rs", 10),
    ("locations_handlers.rs", 4),
    ("oauth_handlers.rs", 1),
    ("users_handlers.rs", 5),
];

#[test]
fn hand_sequenced_write_through_calls_do_not_grow() {
    for (name, source) in http_layer() {
        let allowed = HAND_SEQUENCED_WRITE_THROUGH
            .iter()
            .find(|(file, _)| *file == name)
            .map_or(0, |(_, count)| *count);
        let found = write_through_calls(&source);
        assert!(
            found <= allowed,
            "{name} makes {found} hand-sequenced sql_* calls, {allowed} are allowed. \
             Add an AppState operation that changes the store and writes through in one \
             call, and use that instead."
        );
    }
}

#[test]
fn the_write_through_allowance_is_not_stale() {
    // When a handler loses a call the allowance should fall with it, so the ratchet
    // keeps tightening instead of leaving room for the pattern to come back.
    for (file, allowed) in HAND_SEQUENCED_WRITE_THROUGH {
        let source = http_layer()
            .into_iter()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is listed but does not exist"))
            .1;
        let found = write_through_calls(&source);
        assert_eq!(
            found, *allowed,
            "{file} makes {found} hand-sequenced sql_* calls but the allowance says {allowed}. \
             Lower HAND_SEQUENCED_WRITE_THROUGH."
        );
    }
}

#[test]
fn counting_write_through_calls_ignores_prose_and_definitions() {
    let source = "\
        state.sql_upsert_share(&share).await;\n\
        // call state.sql_upsert_share in a comment\n\
        let n = state\n    .sql_insert_user(a, b)\n    .await;\n\
        fn sql_helper() {}\n\
        let ratio = rows.sql_total;\n";
    // The comment mentions the method without calling it; the definition and the field
    // have no leading dot or no parenthesis.
    assert_eq!(write_through_calls(source), 2);
}
