//! The API reference (`docs/reference/openapi.json`) must list exactly the routes the server
//! registers, method by method. A route added without a reference entry, or a reference entry
//! for a route that no longer exists, fails this test.
//!
//! Axum does not expose its route table, so the test reads the `.route("...", get(..))`
//! calls from the server and service sources. A route defined in a way this reader does not
//! follow would be missed; keep route definitions in that form.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The HTTP methods the reference documents. `OPTIONS` is the CORS preflight answer for the
/// offline pack files and is not part of the documented API.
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
fn route_methods(source: &str) -> Vec<(String, String)> {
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
        || map_api
        || path.starts_with("/offline/packs/")
}

fn server_routes() -> BTreeSet<(String, String)> {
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

fn reference_routes() -> (BTreeSet<(String, String)>, Vec<String>) {
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/openapi.json"),
    )
    .expect("the API reference is readable");
    let spec: serde_json::Value = serde_json::from_str(&text).expect("the API reference is JSON");
    let mut routes = BTreeSet::new();
    let mut operation_ids = Vec::new();
    let paths = spec["paths"].as_object().expect("the reference has paths");
    for (path, methods) in paths {
        for (method, operation) in methods.as_object().expect("path item is an object") {
            routes.insert((path.clone(), method.clone()));
            operation_ids.push(
                operation["operationId"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
    }
    (routes, operation_ids)
}

#[test]
fn the_reference_lists_every_route_the_server_registers() {
    let server = server_routes();
    let (reference, _) = reference_routes();
    assert!(
        server.len() > 60,
        "expected the server's routes, found {}",
        server.len()
    );

    let missing: Vec<String> = server
        .difference(&reference)
        .map(|(path, method)| format!("{} {}", method.to_uppercase(), path))
        .collect();
    let stale: Vec<String> = reference
        .difference(&server)
        .map(|(path, method)| format!("{} {}", method.to_uppercase(), path))
        .collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "docs/reference/openapi.json is out of step with the server.\nmissing from the reference: {missing:?}\nin the reference but not the server: {stale:?}"
    );
}

#[test]
fn every_operation_has_a_unique_id() {
    let (_, operation_ids) = reference_routes();
    let unique: BTreeSet<&String> = operation_ids.iter().collect();
    assert_eq!(
        unique.len(),
        operation_ids.len(),
        "operationId values must be unique"
    );
}

#[test]
fn route_reader_follows_multi_line_calls_and_parameters() {
    let source = r#"
        Router::new().route(
            "/api/v1/things/:id",
            get(read_thing).patch(update_thing).delete(remove_thing),
        )
        .route("/api/v1/other", post(make))
    "#;
    assert_eq!(
        route_methods(source),
        vec![
            ("/api/v1/things/{id}".to_string(), "get".to_string()),
            ("/api/v1/things/{id}".to_string(), "patch".to_string()),
            ("/api/v1/things/{id}".to_string(), "delete".to_string()),
            ("/api/v1/other".to_string(), "post".to_string()),
        ]
    );
}
