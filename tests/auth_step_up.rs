//! The account's sign-in factors cannot be changed by a stolen session cookie alone (audit
//! H1), and guesses at the current password are limited per account (audit M4).
//!
//! These drive the real in-process router, so the session cookie and CSRF middleware run too.

use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::server::{router, AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

const EMAIL: &str = "step-up@example.invalid";
const PASSWORD: &str = "StepUp-Pass!2026";
const NEW_PASSWORD: &str = "StepUp-Pass!2027";

/// The cookie and CSRF token a browser holds after registering.
struct Session {
    cookie: String,
    csrf: String,
}

async fn send(
    app: &axum::Router,
    method: Method,
    uri: &str,
    session: &Session,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &session.cookie)
        .header("X-CSRF-Token", &session.csrf)
        .body(Body::from(body.to_string()))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("router answers");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("body is readable");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn register(app: &axum::Router) -> Session {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"email": EMAIL, "password": PASSWORD, "full_name": "Step Up"}).to_string(),
        ))
        .expect("register request");
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("register answers");
    assert_eq!(response.status(), StatusCode::CREATED, "registration");
    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.contains("pinpoint_session=") || pair.starts_with("session_id="))
        .expect("registration sets a session cookie")
        .to_string();
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("registration body is JSON");
    Session {
        cookie,
        csrf: body["csrf_token"].as_str().expect("csrf token").to_string(),
    }
}

/// Enrol a new authenticator and confirm it with a current code, so MFA is on. Returns the secret.
async fn enable_mfa(app: &axum::Router, session: &Session) -> String {
    let (status, enrollment) = send(
        app,
        Method::POST,
        "/api/v1/auth/mfa/enroll",
        session,
        json!({ "current_password": PASSWORD }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "enrolment");
    let secret = enrollment["secret"].as_str().expect("secret").to_string();
    let now = chrono::Utc::now().timestamp() as u64;
    let code = pinpoint_desktop::security::mfa::totp(&secret, now).expect("code");
    let (status, _) = send(
        app,
        Method::POST,
        "/api/v1/auth/mfa/verify",
        session,
        json!({ "code": code }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "verification turns MFA on");
    secret
}

async fn mfa_enabled(app: &axum::Router, session: &Session) -> bool {
    let request = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/auth/mfa/status")
        .header(header::COOKIE, &session.cookie)
        .body(Body::empty())
        .expect("status request");
    let response = app.clone().oneshot(request).await.expect("status answers");
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("status body is JSON");
    body["mfa_enabled"].as_bool().expect("mfa_enabled flag")
}

#[tokio::test]
async fn a_session_cannot_replace_an_enabled_second_factor() {
    let app = router(AppState::new());
    let session = register(&app).await;
    let secret = enable_mfa(&app, &session).await;
    assert!(mfa_enabled(&app, &session).await);

    // The cookie alone asks for a new authenticator. The answer is a refusal, and the second
    // factor stays on: the enrolment that would have switched it off never runs.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/mfa/enroll",
        &session,
        json!({}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "enrolment while MFA is on: {body}"
    );
    assert_eq!(body["error"]["code"], "MFA_ENABLED");
    assert!(
        mfa_enabled(&app, &session).await,
        "a refused enrolment must leave MFA on"
    );

    // The authenticator that was enrolled still turns MFA off with a current code, so the
    // refusal did not lock the owner out.
    let now = chrono::Utc::now().timestamp() as u64;
    let code = pinpoint_desktop::security::mfa::totp(&secret, now + 30).expect("code");
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/mfa/disable",
        &session,
        json!({ "code": code }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "the owner can still turn MFA off with a code"
    );
}

#[tokio::test]
async fn setting_up_a_second_factor_needs_the_current_password() {
    let app = router(AppState::new());
    let session = register(&app).await;
    let enroll = "/api/v1/auth/mfa/enroll";

    // No password, or a wrong one, is refused and starts no second factor.
    let (status, body) = send(&app, Method::POST, enroll, &session, json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "no password: {body}");
    assert_eq!(body["error"]["code"], "INVALID_CREDENTIALS");
    let (status, _) = send(
        &app,
        Method::POST,
        enroll,
        &session,
        json!({ "current_password": "not-the-password" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "wrong password");
    assert!(!mfa_enabled(&app, &session).await);

    // The right password starts enrolment.
    let (status, body) = send(
        &app,
        Method::POST,
        enroll,
        &session,
        json!({ "current_password": PASSWORD }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "right password: {body}");
    assert!(body["secret"].is_string());
}

#[tokio::test]
async fn guesses_at_the_current_password_are_limited_per_account() {
    let app = router(AppState::new());
    let session = register(&app).await;

    // Ten wrong current passwords are each answered as wrong, and the eleventh is refused
    // before the password is checked.
    for attempt in 1..=10 {
        let (status, body) = send(
            &app,
            Method::POST,
            "/api/v1/auth/password/change",
            &session,
            json!({
                "current_password": format!("wrong-guess-{attempt}"),
                "new_password": NEW_PASSWORD,
                "confirm_password": NEW_PASSWORD,
            }),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "guess {attempt}: {body}");
    }
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/password/change",
        &session,
        json!({
            "current_password": PASSWORD,
            "new_password": NEW_PASSWORD,
            "confirm_password": NEW_PASSWORD,
        }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::TOO_MANY_REQUESTS,
        "the eleventh guess is refused even with the right password: {body}"
    );
}
