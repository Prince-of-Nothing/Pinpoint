//! The password reset by emailed code, as far as an in-memory server can show. A request is
//! refused without mail, and a malformed address is refused before anything else. A confirm
//! for an address with no account gives the same answer as any other unknown address, so the
//! reply does not show which addresses have accounts. The stored code, its expiry, the lock
//! after wrong codes and the mail itself need PostgreSQL and SMTP, so they are covered by the
//! unit tests in `src/server/password_reset_handlers.rs` and by the PostgreSQL tests.

use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::server::{router, AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn post(app: &axum::Router, path: &str, body: Value) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

const REQUEST: &str = "/api/v1/auth/password/reset/request";
const CONFIRM: &str = "/api/v1/auth/password/reset/confirm";

#[tokio::test]
async fn a_reset_request_is_refused_without_mail_and_says_so() {
    let app = router(AppState::new());
    let (status, body) = post(&app, REQUEST, json!({ "email": "owner@example.org" })).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "EMAIL_UNAVAILABLE");
}

#[tokio::test]
async fn a_reset_request_refuses_a_malformed_address_first() {
    let app = router(AppState::new());
    let (status, body) = post(&app, REQUEST, json!({ "email": "not-an-address" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_FAILED");
}

#[tokio::test]
async fn a_reset_confirm_checks_the_two_passwords_before_the_code() {
    let app = router(AppState::new());
    let (status, body) = post(
        &app,
        CONFIRM,
        json!({
            "email": "owner@example.org",
            "code": "123456",
            "new_password": "New-pass-1!",
            "confirm_password": "Other-pass-2!",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_FAILED");
}

#[tokio::test]
async fn a_reset_confirm_for_an_unknown_address_gives_the_code_refusal() {
    let app = router(AppState::new());
    let (status, body) = post(
        &app,
        CONFIRM,
        json!({
            "email": "nobody@example.org",
            "code": "123456",
            "new_password": "New-pass-1!",
            "confirm_password": "New-pass-1!",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "RESET_CODE_INVALID");
}
