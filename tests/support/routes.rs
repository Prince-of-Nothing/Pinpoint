//! Reads the server's route table from its source. Axum does not expose the table, so the
//! tests read the `.route("path", get(..))` calls from the server and service sources. Two
//! tests use it: `api_reference_drift` checks that the reference lists every route, and
//! `csrf_routes` checks that the state-changing ones refuse a write without the CSRF token.
//!
//! A route defined in a way this reader does not follow would be missed. Keep route
//! definitions in the `.route("path", method(handler))` form.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The HTTP methods a route can be registered with. `OPTIONS` is the CORS preflight answer
/// for the offline pack files and is not listed.
const METHODS: &[&str] = &["get", "post", "put", "patch", "delete"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory is readable") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The `(path, method)` pairs of every `.route("path", method(handler), ...)` call in
/// `source`, with axum's `:name` parameters rewritten to the OpenAPI `{name}` form.
pub fn route_methods(source: &str) -> Vec<(String, String)> {
    const OPENER: &str = ".route(";
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(found_at) = source[at..].find(OPENER) {
        let open = at + found_at;
        let mut start = open + OPENER.len();
        let bytes = source.as_bytes();
        while start < bytes.len() && (bytes[start] as char).is_whitespace() {
            start += 1;
        }
        if bytes.get(start) != Some(&b'"') {
            at = start;
            continue;
        }
        let Some(close_quote) = source[start + 1..].find('"') else {
            break;
        };
        let raw_path = &source[start + 1..start + 1 + close_quote];
        // The call runs to the parenthesis that closes `.route(`.
        let mut depth = 1usize;
        let mut end = start;
        for (offset, byte) in bytes[open + OPENER.len()..].iter().enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + OPENER.len() + offset;
                        break;
                    }
                }
                _ => {}
            }
        }
        let body = &source[start..end];
        let path = openapi_path(raw_path);
        for method in METHODS {
            let call = format!("{method}(");
            // The method name must start a word: `get(` yes, `target(` no.
            let preceded = |candidate: &str| {
                candidate.match_indices(&call).any(|(i, _)| {
                    i == 0 || {
                        let before = candidate.as_bytes()[i - 1];
                        !(before.is_ascii_alphanumeric() || before == b'_')
                    }
                })
            };
            if preceded(body) {
                found.push((path.clone(), (*method).to_string()));
            }
        }
        at = end.max(start);
    }
    found
}

fn openapi_path(raw: &str) -> String {
    raw.split('/')
        .map(|segment| match segment.strip_prefix(':') {
            Some(name) => format!("{{{name}}}"),
            None => segment.to_string(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Routes that the reference covers: the API, the health probe, the map and the offline
/// pack endpoints. Pages, static assets and the service worker are not API.
fn documented(path: &str) -> bool {
    let map_api = path.starts_with("/map/") && !path.starts_with("/map/fixtures");
    path.starts_with("/api/v1/")
        || path == "/health"
        || path == "/metrics"
        || map_api
        || path.starts_with("/offline/packs/")
}

/// Every documented `(path, method)` the server registers, read from `src/server` and `src/bin`.
pub fn server_routes() -> BTreeSet<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root.join("server"), &mut files);
    rust_files(&root.join("bin"), &mut files);
    let mut routes = BTreeSet::new();
    for file in files {
        let source = fs::read_to_string(&file).expect("source is readable");
        for (path, method) in route_methods(&source) {
            if documented(&path) {
                routes.insert((path, method));
            }
        }
    }
    routes
}
