//! Sign-in and session end. A failed sign-in gives the same answer whether or not the account
//! exists, and a session ends at once on logout. Logout-all ends every session for the account.

use axum::body::{to_bytes, Body};
use axum::extract::ConnectInfo;
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::server::{router, AppState};
use serde_json::{json, Value};
use std::net::SocketAddr;
use tower::ServiceExt;

const EMAIL: &str = "session-life@example.invalid";
const PASSWORD: &str = "Session-Life!2026";

/// A distinct client address per call, so each sign-in is its own client to the limiter.
fn from(index: u8) -> SocketAddr {
    format!("10.77.9.{index}:5000").parse().expect("address")
}

fn json_post(uri: &str, from: SocketAddr, body: Value) -> Request<Body> {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    request.extensions_mut().insert(ConnectInfo(from));
    request
}

fn authed(method: Method, uri: &str, cookie: &str, csrf: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .header("X-CSRF-Token", csrf)
        .body(Body::from("{}"))
        .expect("request")
}

fn with_cookie(uri: &str, cookie: &str) -> Request<Body> {
    Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .expect("request")
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

/// The `name=value` part of the first Set-Cookie header.
fn cookie_of(response: &axum::response::Response) -> String {
    response
        .headers()
        .get(header::SET_COOKIE)
        .expect("a session cookie")
        .to_str()
        .expect("ascii cookie")
        .split(';')
        .next()
        .expect("cookie pair")
        .to_string()
}

/// Signs in and returns (cookie, csrf token) for the new session.
async fn sign_in(app: &axum::Router, index: u8) -> (String, String) {
    let response = app
        .clone()
        .oneshot(json_post(
            "/api/v1/auth/login",
            from(index),
            json!({"email": EMAIL, "password": PASSWORD}),
        ))
        .await
        .expect("login answers");
    assert_eq!(response.status(), StatusCode::OK, "sign-in must succeed");
    let cookie = cookie_of(&response);
    let csrf = body_json(response).await["csrf_token"]
        .as_str()
        .expect("csrf token")
        .to_string();
    (cookie, csrf)
}

async fn status_of_me(app: &axum::Router, cookie: &str) -> StatusCode {
    app.clone()
        .oneshot(with_cookie("/api/v1/auth/me", cookie))
        .await
        .expect("me answers")
        .status()
}

async fn register(app: &axum::Router) {
    let response = app
        .clone()
        .oneshot(json_post(
            "/api/v1/auth/register",
            from(1),
            json!({"email": EMAIL, "password": PASSWORD, "full_name": "Session Life"}),
        ))
        .await
        .expect("register answers");
    assert_eq!(response.status(), StatusCode::CREATED, "registration");
}

#[tokio::test]
async fn an_unknown_account_and_a_wrong_password_get_the_same_answer() {
    let app = router(AppState::new());
    register(&app).await;

    let wrong_password = app
        .clone()
        .oneshot(json_post(
            "/api/v1/auth/login",
            from(20),
            json!({"email": EMAIL, "password": "Not-The-Password!1"}),
        ))
        .await
        .expect("login answers");
    let wrong_status = wrong_password.status();
    let wrong_body = body_json(wrong_password).await;

    let unknown_account = app
        .clone()
        .oneshot(json_post(
            "/api/v1/auth/login",
            from(21),
            json!({"email": "nobody-here@example.invalid", "password": PASSWORD}),
        ))
        .await
        .expect("login answers");
    let unknown_status = unknown_account.status();
    let unknown_body = body_json(unknown_account).await;

    assert_eq!(
        wrong_status,
        StatusCode::UNAUTHORIZED,
        "a wrong password is refused"
    );
    assert_eq!(
        unknown_status, wrong_status,
        "an unknown account must not answer differently"
    );
    assert_eq!(
        unknown_body, wrong_body,
        "the body must not reveal whether the account exists"
    );
}

#[tokio::test]
async fn logout_ends_that_session_and_leaves_the_others() {
    let app = router(AppState::new());
    register(&app).await;
    let (first_cookie, first_csrf) = sign_in(&app, 30).await;
    let (second_cookie, _) = sign_in(&app, 31).await;

    assert_eq!(status_of_me(&app, &first_cookie).await, StatusCode::OK);

    let logout = app
        .clone()
        .oneshot(authed(
            Method::POST,
            "/api/v1/auth/logout",
            &first_cookie,
            &first_csrf,
        ))
        .await
        .expect("logout answers");
    assert_eq!(logout.status(), StatusCode::OK);

    assert_eq!(
        status_of_me(&app, &first_cookie).await,
        StatusCode::UNAUTHORIZED,
        "the logged-out session must stop working at once"
    );
    assert_eq!(
        status_of_me(&app, &second_cookie).await,
        StatusCode::OK,
        "another session of the same account must keep working"
    );
}

#[tokio::test]
async fn logout_all_ends_every_session_of_the_account() {
    let app = router(AppState::new());
    register(&app).await;
    let (first_cookie, _) = sign_in(&app, 40).await;
    let (second_cookie, second_csrf) = sign_in(&app, 41).await;

    let logout_all = app
        .clone()
        .oneshot(authed(
            Method::POST,
            "/api/v1/auth/logout-all",
            &second_cookie,
            &second_csrf,
        ))
        .await
        .expect("logout-all answers");
    assert_eq!(logout_all.status(), StatusCode::OK);

    assert_eq!(
        status_of_me(&app, &first_cookie).await,
        StatusCode::UNAUTHORIZED,
        "logout-all must end the other device's session too"
    );
    assert_eq!(
        status_of_me(&app, &second_cookie).await,
        StatusCode::UNAUTHORIZED,
        "logout-all must end the session that asked for it"
    );
}
