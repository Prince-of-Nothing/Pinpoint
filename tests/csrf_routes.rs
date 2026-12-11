//! SEC-02: a state-changing `/api/` route refuses a request that carries the session cookie
//! but not the CSRF token.
//!
//! The test walks every POST, PUT, PATCH and DELETE route in the server's source (the reader is
//! in `tests/support/routes.rs`). It sends each one with a valid session and no token, and
//! expects `403 CSRF_FAILED`. A new write route is covered without an edit to this file.
//! The routes that start a session are the exception: the browser calls them before it has a
//! token. The exception list below mirrors `establishes_session` in `src/server/mod.rs`.

#[path = "support/routes.rs"]
mod routes;

use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::models::User;
use pinpoint_desktop::security::password::{hash_password, DEFAULT_ITERS};
use pinpoint_desktop::server::{router, AppState};
use serde_json::Value;
use tower::ServiceExt;

const EMAIL: &str = "csrf-routes@example.com";

/// A fresh password per run, so no credential literal lives in the source.
fn fresh_password() -> String {
    format!("Pw-{:016x}!Aa1", rand::random::<u64>())
}

fn account(id: i64, email: &str, password: &str) -> User {
    User {
        id,
        username: String::new(),
        account_nonce: String::new(),
        email: email.to_string(),
        full_name: "CSRF routes test".to_string(),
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

/// Routes that start a session from credentials, a recovery code or a provider callback. They
/// take no CSRF token, so they are skipped here. Mirrors `establishes_session` in `src/server/mod.rs`.
fn starts_a_session(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/auth/login"
            | "/api/v1/auth/register"
            | "/api/v1/auth/anonymous"
            | "/api/v1/auth/anonymous/recover"
    ) || (path.starts_with("/api/v1/auth/oauth/") && path.ends_with("/callback"))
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

/// The session the browser holds: its cookie and the CSRF token that goes with it.
struct Session {
    cookie: String,
    csrf: String,
}

async fn sign_in(app: &axum::Router, email: &str, password: &str) -> Session {
    let body = format!(r#"{{"email":"{email}","password":"{password}"}}"#);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .expect("login request"),
        )
        .await
        .expect("login answers");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "sign-in for the test account"
    );
    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.contains("pinpoint_session=") || pair.starts_with("session_id="))
        .expect("the sign-in sets a session cookie")
        .to_string();
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("login body");
    let json: Value = serde_json::from_slice(&bytes).expect("login body is JSON");
    Session {
        cookie,
        csrf: json["csrf_token"]
            .as_str()
            .expect("the sign-in returns a CSRF token")
            .to_string(),
    }
}

/// Send one request with the session cookie. The CSRF header is sent only when `token` is given.
async fn send(
    app: &axum::Router,
    method: Method,
    path: &str,
    session: &Session,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, &session.cookie);
    if let Some(token) = token {
        request = request.header("X-CSRF-Token", token);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("router answers");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("body is readable");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn every_state_changing_api_route_refuses_a_write_without_the_csrf_token() {
    let password = fresh_password();
    let state = AppState::new();
    {
        let mut store = state.store.lock().expect("store lock");
        store.users = vec![account(1, EMAIL, &password)];
        store.next_user_id = 2;
    }
    let app = router(state);
    let session = sign_in(&app, EMAIL, &password).await;

    // The session must be accepted, or a refusal below would prove nothing.
    let (status, _) = send(&app, Method::GET, "/api/v1/auth/me", &session, None).await;
    assert_eq!(status, StatusCode::OK, "the test session is not accepted");

    let mut checked = 0usize;
    let mut problems = Vec::new();
    for (path, method) in routes::server_routes() {
        if !path.starts_with("/api/") || method == "get" {
            continue;
        }
        if starts_a_session(&path) {
            continue;
        }
        let http_method = Method::from_bytes(method.to_uppercase().as_bytes())
            .expect("the route table names a real HTTP method");
        let uri = concrete_path(&path);
        let (status, body) = send(&app, http_method, &uri, &session, None).await;
        checked += 1;
        let code = body["error"]["code"].as_str().unwrap_or("");
        if status != StatusCode::FORBIDDEN || code != "CSRF_FAILED" {
            problems.push(format!(
                "{} {} -> {} {:?}",
                method.to_uppercase(),
                path,
                status.as_u16(),
                code
            ));
        }
    }

    assert!(
        checked >= 20,
        "expected the write routes of the API, checked {checked}"
    );
    assert!(
        problems.is_empty(),
        "state-changing routes that accepted a write without the CSRF token:\n{}",
        problems.join("\n")
    );
}

#[tokio::test]
async fn the_same_write_with_the_token_is_not_refused_for_the_token() {
    // The check cares about the token alone: the same route with the right token must get past
    // the CSRF check. Logout is a write that changes nothing else in this test.
    let password = fresh_password();
    let state = AppState::new();
    {
        let mut store = state.store.lock().expect("store lock");
        store.users = vec![account(1, EMAIL, &password)];
        store.next_user_id = 2;
    }
    let app = router(state);
    let session = sign_in(&app, EMAIL, &password).await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/logout",
        &session,
        Some(&session.csrf),
    )
    .await;
    assert_ne!(
        body["error"]["code"].as_str(),
        Some("CSRF_FAILED"),
        "a write with the right token must not fail the CSRF check (status {status})"
    );
}
