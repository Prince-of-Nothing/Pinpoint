//! Audit M3: a wrong password no longer locks an account for everyone. Failures count per
//! account and client address, with a looser ceiling per account, and a correct sign-in is
//! never counted.
//!
//! Each test has its own account and its own client addresses. The limiter keys on the account
//! id, and every fresh state gives its first account id 1, so a shared database would otherwise
//! let one test's failures count against another test's account.

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::server::{router, AppState};
use serde_json::json;
use std::net::SocketAddr;
use tower::ServiceExt;

const PASSWORD: &str = "SignIn-Limits!2026";

/// A distinct client address per index, so each one is its own client to the limiter. The
/// tests use separate index ranges, so no two of them share an address.
fn peer(index: u32) -> SocketAddr {
    format!("10.42.{}.{}:5000", index / 250, index % 250 + 1)
        .parse()
        .expect("address")
}

fn json_request(uri: &str, from: SocketAddr, body: serde_json::Value) -> Request<Body> {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    request.extensions_mut().insert(ConnectInfo(from));
    request
}

async fn register(app: &axum::Router, email: &str) {
    let response = app
        .clone()
        .oneshot(json_request(
            "/api/v1/auth/register",
            peer(0),
            json!({"email": email, "password": PASSWORD, "full_name": "Limits"}),
        ))
        .await
        .expect("register answers");
    assert_eq!(response.status(), StatusCode::CREATED, "registration");
}

async fn sign_in(app: &axum::Router, email: &str, from: SocketAddr, password: &str) -> StatusCode {
    app.clone()
        .oneshot(json_request(
            "/api/v1/auth/login",
            from,
            json!({"email": email, "password": password}),
        ))
        .await
        .expect("login answers")
        .status()
}

#[tokio::test]
async fn five_wrong_passwords_refuse_only_the_address_that_sent_them() {
    const EMAIL: &str = "sign-in-limits-owner@example.invalid";
    let app = router(AppState::new());
    register(&app, EMAIL).await;

    for _ in 0..5 {
        assert_eq!(
            sign_in(&app, EMAIL, peer(1), "guess").await,
            StatusCode::UNAUTHORIZED
        );
    }
    // The address that failed is refused, even with the right password.
    assert_eq!(
        sign_in(&app, EMAIL, peer(1), PASSWORD).await,
        StatusCode::TOO_MANY_REQUESTS,
        "the failing address waits"
    );
    // The owner, from another address, still signs in.
    assert_eq!(
        sign_in(&app, EMAIL, peer(2), PASSWORD).await,
        StatusCode::OK,
        "a wrong password elsewhere must not lock the owner out"
    );
}

#[tokio::test]
async fn a_guess_spread_over_many_addresses_hits_the_account_ceiling() {
    const EMAIL: &str = "sign-in-limits-spread@example.invalid";
    let app = router(AppState::new());
    register(&app, EMAIL).await;

    // One failure from each of fifty addresses: no address reaches its own limit, but the
    // account ceiling does. The block starts at 1000, clear of the other tests' addresses.
    for index in 0..50 {
        assert_eq!(
            sign_in(&app, EMAIL, peer(1000 + index), "guess").await,
            StatusCode::UNAUTHORIZED,
            "failure {index}"
        );
    }
    assert_eq!(
        sign_in(&app, EMAIL, peer(1900), PASSWORD).await,
        StatusCode::TOO_MANY_REQUESTS,
        "the account ceiling refuses even a new address with the right password"
    );
}

#[tokio::test]
async fn correct_sign_ins_are_never_counted() {
    const EMAIL: &str = "sign-in-limits-correct@example.invalid";
    let app = router(AppState::new());
    register(&app, EMAIL).await;

    // Far more correct sign-ins from one address than any failure limit allows: none is refused.
    // The address block starts at 2000, clear of the other tests.
    for attempt in 0..12 {
        assert_eq!(
            sign_in(&app, EMAIL, peer(2000), PASSWORD).await,
            StatusCode::OK,
            "correct sign-in {attempt}"
        );
    }
}
