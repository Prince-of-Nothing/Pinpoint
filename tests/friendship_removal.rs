//! Ending a friendship. The two people in it can end it, a stranger cannot, and an ended
//! friendship stops showing the other person's location at once. These run on the in-memory
//! store, so they are not skipped when no Postgres is configured (the Postgres version is in
//! `unfriend_postgres.rs`).

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

fn authed_req(method: &str, uri: &str, cookie: &str, csrf: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("Content-Type", "application/json")
        .header("Cookie", cookie)
        .header("X-CSRF-Token", csrf)
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// Registers an account and returns (cookie, csrf, username).
async fn register(app: &Router, email: &str, name: &str) -> (String, String, String) {
    let body = format!(r#"{{"email":"{email}","password":"FriendPass123!","full_name":"{name}"}}"#);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/register")
                .header("Content-Type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let cookie = resp
        .headers()
        .get("set-cookie")
        .expect("cookie")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let body = body_json(resp).await;
    (
        cookie,
        body["csrf_token"].as_str().unwrap().to_string(),
        body["user"]["username"].as_str().unwrap().to_string(),
    )
}

/// Sends a friend request and returns the friendship id.
async fn request_friendship(
    app: &Router,
    cookie: &str,
    csrf: &str,
    receiver_username: &str,
) -> i64 {
    let resp = app
        .clone()
        .oneshot(authed_req(
            "POST",
            "/api/v1/friendships/",
            cookie,
            csrf,
            &format!(r#"{{"receiver_username":"{receiver_username}"}}"#),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    body_json(resp).await["id"].as_i64().expect("friendship id")
}

async fn respond(app: &Router, cookie: &str, csrf: &str, id: i64, action: &str) -> StatusCode {
    app.clone()
        .oneshot(authed_req(
            "POST",
            &format!("/api/v1/friendships/{id}/respond"),
            cookie,
            csrf,
            &format!(r#"{{"action":"{action}"}}"#),
        ))
        .await
        .unwrap()
        .status()
}

async fn get_json(app: &Router, uri: &str, cookie: &str) -> Value {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(uri)
                .header("Cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

#[tokio::test]
async fn ending_a_friendship_hides_the_location_at_once() {
    let state = pinpoint_desktop::server::AppState::new();
    let app = pinpoint_desktop::server::router(state);
    let (alice_cookie, alice_csrf, _) = register(&app, "end-alice@example.invalid", "Alice").await;
    let (bob_cookie, bob_csrf, bob_username) =
        register(&app, "end-bob@example.invalid", "Bob").await;

    let id = request_friendship(&app, &alice_cookie, &alice_csrf, &bob_username).await;
    assert_eq!(
        respond(&app, &bob_cookie, &bob_csrf, id, "accept").await,
        StatusCode::OK
    );
    let resp = app
        .clone()
        .oneshot(authed_req(
            "POST",
            "/api/v1/locations/me",
            &bob_cookie,
            &bob_csrf,
            r#"{"latitude":47.0105,"longitude":28.8638,"accuracy":10.0}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = app
        .clone()
        .oneshot(authed_req(
            "POST",
            "/api/v1/locations/shares",
            &bob_cookie,
            &bob_csrf,
            &format!(
                r#"{{"friendship_id":{id},"direction":"to_friend","precision_level":"approximate"}}"#
            ),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let visible = get_json(&app, "/api/v1/locations/friends", &alice_cookie).await;
    assert_eq!(
        visible.as_array().map(Vec::len),
        Some(1),
        "precondition: Alice sees Bob while the friendship and share are live"
    );

    // Bob ends the friendship. Alice must stop seeing him at once, with no reload needed.
    let resp = app
        .clone()
        .oneshot(authed_req(
            "DELETE",
            &format!("/api/v1/friendships/{id}"),
            &bob_cookie,
            &bob_csrf,
            "",
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let visible = get_json(&app, "/api/v1/locations/friends", &alice_cookie).await;
    assert_eq!(
        visible,
        json!([]),
        "an ended friendship must hide the location"
    );
}

#[tokio::test]
async fn a_stranger_cannot_end_a_friendship() {
    let state = pinpoint_desktop::server::AppState::new();
    let app = pinpoint_desktop::server::router(state);
    let (alice_cookie, alice_csrf, _) =
        register(&app, "stranger-alice@example.invalid", "Alice").await;
    let (bob_cookie, bob_csrf, bob_username) =
        register(&app, "stranger-bob@example.invalid", "Bob").await;
    let (carol_cookie, carol_csrf, _) =
        register(&app, "stranger-carol@example.invalid", "Carol").await;

    let id = request_friendship(&app, &alice_cookie, &alice_csrf, &bob_username).await;
    assert_eq!(
        respond(&app, &bob_cookie, &bob_csrf, id, "accept").await,
        StatusCode::OK
    );

    // Carol is not in this friendship, so the row is not hers to delete.
    let resp = app
        .clone()
        .oneshot(authed_req(
            "DELETE",
            &format!("/api/v1/friendships/{id}"),
            &carol_cookie,
            &carol_csrf,
            "",
        ))
        .await
        .unwrap();
    // The server answers an unknown or foreign friendship with 400 and this code.
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        body_json(resp).await["error"]["code"],
        "FRIENDSHIP_NOT_FOUND"
    );

    // The friendship still stands: Alice still has Bob as a friend.
    let friends = get_json(&app, "/api/v1/friendships/", &alice_cookie).await;
    let still_there = friends.to_string().contains(&format!("\"id\":{id}"));
    assert!(
        still_there,
        "a stranger's delete must not remove the friendship"
    );
}

#[tokio::test]
async fn a_withdrawn_request_cannot_be_accepted() {
    let state = pinpoint_desktop::server::AppState::new();
    let app = pinpoint_desktop::server::router(state);
    let (alice_cookie, alice_csrf, _) =
        register(&app, "withdraw-alice@example.invalid", "Alice").await;
    let (bob_cookie, bob_csrf, bob_username) =
        register(&app, "withdraw-bob@example.invalid", "Bob").await;

    let id = request_friendship(&app, &alice_cookie, &alice_csrf, &bob_username).await;

    // Alice withdraws her own pending request.
    let resp = app
        .clone()
        .oneshot(authed_req(
            "DELETE",
            &format!("/api/v1/friendships/{id}"),
            &alice_cookie,
            &alice_csrf,
            "",
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Bob can no longer accept it: the row is gone.
    let status = respond(&app, &bob_cookie, &bob_csrf, id, "accept").await;
    assert!(
        status.is_client_error(),
        "a withdrawn request must not be accepted, got {status}"
    );
}
