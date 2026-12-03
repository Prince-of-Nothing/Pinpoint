//! The request guards every HTTP service applies: a panicking handler becomes a JSON 500,
//! a slow one a JSON 408 and an oversized body a 413, and the service keeps answering
//! afterwards.

use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use pinpoint_desktop::server::{guard, RequestLimits};
use serde_json::Value;
use tower::ServiceExt;

fn limits() -> RequestLimits {
    RequestLimits {
        max_body_bytes: 64,
        deadline: Duration::from_millis(150),
    }
}

async fn panics() -> &'static str {
    panic!("handler bug")
}

fn app() -> Router {
    guard(
        Router::new()
            .route("/ok", get(|| async { "fine" }))
            .route("/panic", get(panics))
            .route(
                "/slow",
                get(|| async {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    "too late"
                }),
            )
            .route("/echo", post(|body: String| async move { body })),
        limits(),
    )
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.expect("router answers");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body is readable")
        .to_vec();
    (status, bytes)
}

fn get_request(uri: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request")
}

fn error_code(body: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body).expect("error body is JSON");
    json["error"]["code"]
        .as_str()
        .expect("error.code is a string")
        .to_string()
}

#[tokio::test]
async fn an_ordinary_route_still_answers() {
    let (status, body) = send(&app(), get_request("/ok")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"fine");
}

#[tokio::test]
async fn a_panicking_handler_gets_a_json_500_and_the_service_keeps_answering() {
    let app = app();
    let (status, body) = send(&app, get_request("/panic")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(error_code(&body), "internal_error");
    // The panic must not leave the router unusable.
    let (status, body) = send(&app, get_request("/ok")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"fine");
}

#[tokio::test]
async fn a_slow_handler_is_answered_408_at_the_deadline() {
    let started = Instant::now();
    let (status, body) = send(&app(), get_request("/slow")).await;
    assert_eq!(status, StatusCode::REQUEST_TIMEOUT);
    assert_eq!(error_code(&body), "request_timeout");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the handler was waited for instead of cut off"
    );
}

#[tokio::test]
async fn an_oversized_body_is_refused_with_413() {
    let request = Request::builder()
        .method("POST")
        .uri("/echo")
        .body(Body::from("x".repeat(1_000)))
        .expect("request");
    let (status, _) = send(&app(), request).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_body_within_the_limit_is_read() {
    let request = Request::builder()
        .method("POST")
        .uri("/echo")
        .body(Body::from("small"))
        .expect("request");
    let (status, body) = send(&app(), request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"small");
}

#[tokio::test]
async fn the_shutdown_signal_waits_for_a_real_stop_request() {
    // Without a Ctrl-C or SIGTERM the future must stay pending; a future that resolved
    // at once would stop every service the moment it started serving.
    let waited = tokio::time::timeout(
        Duration::from_millis(50),
        pinpoint_desktop::server::shutdown_signal(),
    )
    .await;
    assert!(
        waited.is_err(),
        "shutdown_signal resolved without a stop request"
    );
}

#[test]
fn the_default_limits_are_one_mebibyte_and_thirty_seconds() {
    let defaults = RequestLimits::default();
    assert_eq!(defaults.max_body_bytes, 1024 * 1024);
    assert_eq!(defaults.deadline, Duration::from_secs(30));
}
