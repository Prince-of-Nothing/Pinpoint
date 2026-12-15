//! SEC-03: a signed-out caller reaches no private `/api/` route.
//!
//! The test walks every route in the server's source (the reader is in `tests/support/routes.rs`)
//! and sends each one with no session at all. Only the routes listed as public below may answer
//! with anything but `401` (or `422` for a body that does not parse). A new route is covered without an edit to this file: if it is meant to
//! be public it must be named here on purpose, which is the point.

#[path = "support/routes.rs"]
mod routes;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::server::{router, AppState};
use tower::ServiceExt;

/// Routes a signed-out caller may use: sign-in and sign-up, provider callbacks, status and the
/// public lookups. Everything else must answer `401`.
fn is_public(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/auth/login"
            | "/api/v1/auth/register"
            | "/api/v1/auth/anonymous"
            | "/api/v1/auth/anonymous/recover"
            | "/api/v1/auth/recover"
            // Signing out with no session only clears the cookie.
            | "/api/v1/auth/logout"
            // Read-only status and discovery for clients and load balancers (ADR-0016).
            | "/api/v1/auth/providers"
            | "/api/v1/services"
            | "/api/v1/sync-status"
            // Anyone may send a crash or problem report; only an admin may read one.
            | "/api/v1/diagnostics/report"
    ) || path.starts_with("/api/v1/auth/oauth/")
        || path.starts_with("/api/v1/public/")
}

/// Replace every `{name}` parameter with `1`, which every route in the table accepts.
fn concrete_path(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let close = rest[open..]
            .find('}')
            .map(|offset| open + offset)
            .expect("a route parameter is closed");
        out.push('1');
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

#[tokio::test]
async fn a_signed_out_caller_reaches_no_private_api_route() {
    let app = router(AppState::new());
    let mut checked = 0usize;
    let mut problems = Vec::new();
    for (path, method) in routes::server_routes() {
        if !path.starts_with("/api/") || is_public(&path) {
            continue;
        }
        let http_method = Method::from_bytes(method.to_uppercase().as_bytes())
            .expect("the route table names a real HTTP method");
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(http_method)
                    .uri(concrete_path(&path))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .expect("request"),
            )
            .await
            .expect("router answers");
        checked += 1;
        // 422 is a body that does not parse: it is refused before the handler, so nothing is read.
        let refused = matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::UNPROCESSABLE_ENTITY
        );
        if !refused {
            problems.push(format!(
                "{} {} -> {}",
                method.to_uppercase(),
                path,
                response.status().as_u16()
            ));
        }
    }
    assert!(checked > 40, "only {checked} routes were checked");
    assert!(
        problems.is_empty(),
        "private routes that answered a signed-out caller:\n{}",
        problems.join("\n")
    );
}
