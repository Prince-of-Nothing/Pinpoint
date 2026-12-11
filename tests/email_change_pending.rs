//! The waiting email code can be read back and cancelled. A reload restores the step, and
//! Cancel ends it on the server.
//!
//! Without a database nothing waits, so these checks cover the wire contract: who may read
//! or cancel, what the page sees, and that a request without a session is refused. The
//! timing rules (an expired code, the wait before the next one, the lock after wrong codes)
//! need Postgres and are covered by the unit tests in `src/server/email_handlers.rs`.

use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::models::User;
use pinpoint_desktop::security::password::{hash_password, DEFAULT_ITERS};
use pinpoint_desktop::server::{router, AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

const EMAIL: &str = "email-change-pending@example.com";

/// A fresh password per run, so no credential literal lives in the source.
fn fresh_password() -> String {
    format!("Pw-{:016x}!Aa1", rand::random::<u64>())
}

fn resident(password: &str) -> User {
    User {
        id: 1,
        username: String::new(),
        account_nonce: String::new(),
        email: EMAIL.to_string(),
        full_name: "Email change pending".to_string(),
        role: "resident".to_string(),
        is_active: true,
        must_change_password: false,
        password_hash: Some(hash_password(password, DEFAULT_ITERS)),
        totp_secret: None,
        mfa_enabled: false,
        mfa_last_step: 0,
        failed_login_attempts: 0,
        locked_until: None,
        auth_method: "email".to_string(),
        public_key: None,
        recovery_code_hash: None,
        identity_subject: None,
        admin_reset_pending: false,
    }
}

struct Session {
    cookie: String,
    csrf: String,
}

async fn sign_in(app: &axum::Router, password: &str) -> Session {
    let body = format!(r#"{{"email":"{EMAIL}","password":"{password}"}}"#);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "sign-in");
    let cookie = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| v.split(';').next())
        .find(|pair| pair.contains("pinpoint_session=") || pair.starts_with("session_id="))
        .expect("the sign-in sets a session cookie")
        .to_string();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    Session {
        cookie,
        csrf: json["csrf_token"].as_str().expect("csrf token").to_string(),
    }
}

async fn call(
    app: &axum::Router,
    method: Method,
    uri: &str,
    session: Option<&Session>,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method.clone()).uri(uri);
    if let Some(s) = session {
        req = req.header(header::COOKIE, &s.cookie);
        if method != Method::GET {
            req = req.header("X-CSRF-Token", &s.csrf);
        }
    }
    let resp = app
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn app_with_a_resident(password: &str) -> axum::Router {
    let state = AppState::new();
    {
        let mut store = state.store.lock().unwrap();
        store.users = vec![resident(password)];
        store.next_user_id = 2;
    }
    router(state)
}

#[tokio::test]
async fn nothing_waits_without_a_request_and_cancel_is_harmless() {
    let password = fresh_password();
    let app = app_with_a_resident(&password);
    let session = sign_in(&app, &password).await;

    let (status, body) = call(
        &app,
        Method::GET,
        "/api/v1/auth/email/change",
        Some(&session),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "pending": false }));

    let (status, body) = call(
        &app,
        Method::DELETE,
        "/api/v1/auth/email/change",
        Some(&session),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "cancelled" }));
}

#[tokio::test]
async fn the_waiting_code_is_refused_without_a_session() {
    let app = app_with_a_resident(&fresh_password());

    let (status, _) = call(&app, Method::GET, "/api/v1/auth/email/change", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "read needs a session");

    let (status, _) = call(&app, Method::DELETE, "/api/v1/auth/email/change", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "cancel needs a session");
}
