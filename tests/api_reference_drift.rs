//! The API reference (`docs/reference/openapi.json`) must list exactly the routes the server
//! registers, method by method. A route added without a reference entry, or a reference entry
//! for a route that no longer exists, fails this test.
//!
//! The server's routes come from the shared source reader in `tests/support/routes.rs`.

#[path = "support/routes.rs"]
mod routes;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use routes::{route_methods, server_routes};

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
