//! Route sharing (ADR 0033): off until the owner turns it on for one friend, only on an
//! exact share, and gone when they stop it, unfriend or delete the account.

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::Value;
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

type Person = (String, String, String);

async fn send(
    app: &Router,
    who: &Person,
    method: &str,
    uri: &str,
    body: &str,
) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(authed_req(method, uri, &who.0, &who.1, body))
        .await
        .unwrap();
    let status = resp.status();
    (status, body_json(resp).await)
}

async fn befriend(app: &Router, a: &Person, b: &Person) -> i64 {
    let id = request_friendship(app, &a.0, &a.1, &b.2).await;
    assert_eq!(respond(app, &b.0, &b.1, id, "accept").await, StatusCode::OK);
    id
}

/// Alice shares with a friend; returns the share's id.
async fn share(app: &Router, alice: &Person, friendship: i64, extra: &str) -> i64 {
    let (status, body) = send(
        app,
        alice,
        "POST",
        "/api/v1/locations/shares",
        &format!(r#"{{"friendship_id":{friendship},"direction":"to_friend"{extra}}}"#),
    )
    .await;
    assert!(status.is_success(), "{body}");
    body["id"].as_i64().expect("share id")
}

async fn patch(app: &Router, alice: &Person, share: i64, body: &str) -> StatusCode {
    let uri = format!("/api/v1/locations/shares/{share}");
    send(app, alice, "PATCH", &uri, body).await.0
}

const TRIP: &str = r#"{"destination_name":"Station","destination_lat":47.02,"destination_lon":28.85,
    "path":[[47.01,28.86],[47.02,28.85]],"duration_s":900}"#;

async fn start(app: &Router, who: &Person) -> Value {
    let (status, body) = send(app, who, "PUT", "/api/v1/locations/route", TRIP).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// The destinations of the routes `viewer` is shown.
async fn seen(app: &Router, viewer: &Person) -> Vec<String> {
    get_json(app, "/api/v1/locations/routes", &viewer.0)
        .await
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["destination_name"].as_str().unwrap().to_string())
        .collect()
}

async fn setup() -> (Router, Person, Person, i64) {
    let app = pinpoint_desktop::server::router(pinpoint_desktop::server::AppState::new());
    let alice = register(&app, "route-alice@example.invalid", "Alice").await;
    let bob = register(&app, "route-bob@example.invalid", "Bob").await;
    let friendship = befriend(&app, &alice, &bob).await;
    (app, alice, bob, friendship)
}

#[tokio::test]
async fn a_route_is_shown_only_after_the_switch_is_turned_on() {
    let (app, alice, bob, friendship) = setup().await;
    let id = share(&app, &alice, friendship, "").await;
    assert_eq!(start(&app, &alice).await["seen_by"], 0, "off by default");
    assert!(seen(&app, &bob).await.is_empty());
    assert_eq!(
        seen(&app, &alice).await,
        ["Station"],
        "the owner sees their own"
    );

    assert_eq!(
        patch(&app, &alice, id, r#"{"share_route":true}"#).await,
        StatusCode::OK
    );
    assert_eq!(seen(&app, &bob).await, ["Station"]);

    assert_eq!(
        patch(&app, &alice, id, r#"{"share_route":false}"#).await,
        StatusCode::OK
    );
    assert!(seen(&app, &bob).await.is_empty());
}

#[tokio::test]
async fn pausing_coarsening_or_stopping_hides_the_route() {
    let (app, alice, bob, friendship) = setup().await;
    let id = share(&app, &alice, friendship, r#","share_route":true"#).await;
    assert_eq!(start(&app, &alice).await["seen_by"], 1);

    patch(&app, &alice, id, r#"{"is_active":false}"#).await;
    assert!(seen(&app, &bob).await.is_empty(), "paused");
    patch(&app, &alice, id, r#"{"is_active":true}"#).await;
    assert!(seen(&app, &bob).await.is_empty(), "resuming keeps it off");
    patch(&app, &alice, id, r#"{"share_route":true}"#).await;
    assert_eq!(seen(&app, &bob).await, ["Station"]);

    patch(&app, &alice, id, r#"{"precision_level":"city_only"}"#).await;
    assert!(seen(&app, &bob).await.is_empty(), "city only");
    patch(&app, &alice, id, r#"{"precision_level":"exact"}"#).await;
    assert!(
        seen(&app, &bob).await.is_empty(),
        "exact again does not turn it back on"
    );

    patch(&app, &alice, id, r#"{"share_route":true}"#).await;
    let (status, _) = send(&app, &alice, "DELETE", "/api/v1/locations/route", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(seen(&app, &bob).await.is_empty(), "stopped");
    assert!(seen(&app, &alice).await.is_empty());
}

#[tokio::test]
async fn a_coarse_share_cannot_have_the_switch_on() {
    let (app, alice, _bob, friendship) = setup().await;
    let (status, _) = send(
        &app,
        &alice,
        "POST",
        "/api/v1/locations/shares",
        &format!(
            r#"{{"friendship_id":{friendship},"precision_level":"approximate","share_route":true}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let id = share(
        &app,
        &alice,
        friendship,
        r#","precision_level":"city_only""#,
    )
    .await;
    assert_eq!(
        patch(&app, &alice, id, r#"{"share_route":true}"#).await,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn strangers_and_former_friends_see_nothing() {
    let (app, alice, bob, friendship) = setup().await;
    share(&app, &alice, friendship, r#","share_route":true"#).await;
    start(&app, &alice).await;
    let carol = register(&app, "route-carol@example.invalid", "Carol").await;
    befriend(&app, &alice, &carol).await;
    assert!(
        seen(&app, &carol).await.is_empty(),
        "a friend without the switch"
    );
    let dan = register(&app, "route-dan@example.invalid", "Dan").await;
    assert!(seen(&app, &dan).await.is_empty(), "a stranger");

    let uri = format!("/api/v1/friendships/{friendship}");
    assert_eq!(
        send(&app, &alice, "DELETE", &uri, "").await.0,
        StatusCode::OK
    );
    assert!(seen(&app, &bob).await.is_empty());
    let again = befriend(&app, &alice, &bob).await;
    share(&app, &alice, again, "").await;
    assert!(seen(&app, &bob).await.is_empty(), "the switch is off again");
}

#[tokio::test]
async fn a_deleted_account_takes_its_route_with_it() {
    let (app, alice, bob, friendship) = setup().await;
    share(&app, &alice, friendship, r#","share_route":true"#).await;
    start(&app, &alice).await;
    let (status, body) = send(
        &app,
        &alice,
        "DELETE",
        "/api/v1/users/me",
        r#"{"confirm":"DELETE","current_password":"FriendPass123!"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(seen(&app, &bob).await.is_empty());
}

#[tokio::test]
async fn a_malformed_route_is_refused() {
    let (app, alice, _bob, _) = setup().await;
    for body in [
        r#"{}"#.to_string(),
        TRIP.replace("\"Station\"", "\"  \""),
        TRIP.replace("47.02,\"destination_lon\"", "91,\"destination_lon\""),
        TRIP.replace("[[47.01,28.86],[47.02,28.85]]", "[[47.01,28.86]]"),
        TRIP.replace("[47.02,28.85]]", "[47.02]]"),
        TRIP.replace("900", "0"),
        TRIP.replace("900", "90000"),
    ] {
        let (status, _) = send(&app, &alice, "PUT", "/api/v1/locations/route", &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    assert!(seen(&app, &alice).await.is_empty());
}

/// The desktop app's own client against a real server on the loopback interface.
#[tokio::test]
async fn the_desktop_client_shows_a_route_to_a_friend_and_stops() {
    use pinpoint_desktop::api::ApiClient;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = pinpoint_desktop::server::router(pinpoint_desktop::server::AppState::new());
    let server = tokio::spawn(async move {
        let service = router.into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(listener, service).await.unwrap();
    });

    let alice = ApiClient::new(base.clone()).expect("client");
    let bob = ApiClient::new(base).expect("client");
    let password = "FriendPass123!";
    for (client, email, name) in [
        (&alice, "client-alice@example.invalid", "Alice"),
        (&bob, "client-bob@example.invalid", "Bob"),
    ] {
        client.register(email, password, name).await.unwrap();
        client.login(email, password).await.unwrap();
    }
    let bobs_username = bob.me().await.unwrap().username;
    alice.send_friend_request(&bobs_username).await.unwrap();
    let friendship = bob.get_friendships().await.unwrap()[0].id;
    bob.respond_to_friendship(friendship, "accept")
        .await
        .unwrap();
    alice
        .create_share_with_expiry(friendship, "to_friend", "exact", None, None)
        .await
        .unwrap();
    let share = alice.get_location_shares().await.unwrap().remove(0);
    assert!(!share.share_route, "off by default");

    let path = [(47.01, 28.86), (47.02, 28.85)];
    alice.set_share_route(share.id, true).await.unwrap();
    assert!(alice.get_location_shares().await.unwrap()[0].share_route);
    let seen_by = alice
        .set_shared_route("Station", (47.02, 28.85), &path, 900)
        .await
        .unwrap();
    assert_eq!(seen_by, 1);

    let routes = bob.get_shared_routes().await.unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].destination_name, "Station");
    assert_eq!(routes[0].path, path);
    assert!(routes[0].arrival_in(&chrono::Utc).is_some());

    alice.clear_shared_route().await.unwrap();
    assert!(bob.get_shared_routes().await.unwrap().is_empty());
    server.abort();
}

#[tokio::test]
async fn resuming_a_paused_share_does_not_bring_the_route_back() {
    let (app, alice, bob, friendship) = setup().await;
    let id = share(&app, &alice, friendship, r#","share_route":true"#).await;
    start(&app, &alice).await;
    assert_eq!(seen(&app, &bob).await, ["Station"]);

    // Pause and Resume, as the Sharing list and the web app send them.
    for body in [r#"{"is_active":false}"#, r#"{"is_active":true}"#] {
        assert_eq!(patch(&app, &alice, id, body).await, StatusCode::OK);
    }
    assert!(seen(&app, &bob).await.is_empty());
    let shares = get_json(&app, "/api/v1/locations/shares", &alice.0).await;
    assert_eq!(shares[0]["share_route"], false, "{shares}");

    // Making the share again keeps the switch off too, unless asked for.
    patch(&app, &alice, id, r#"{"is_active":false}"#).await;
    share(&app, &alice, friendship, "").await;
    assert!(seen(&app, &bob).await.is_empty());
}
