//! Live smoke against a running Pinpoint server, for the client's wire contract.
//!
//! Ignored by default so CI stays hermetic. Start the demo server, which listens on
//! 127.0.0.1:8080 in memory and seeds the demo accounts, then run the test:
//!
//! ```text
//! powershell -ExecutionPolicy Bypass -File scripts/demo.ps1 -NoBrowser
//! cargo test --test live_api -- --ignored
//! ```
//!
//! Set `PINPOINT_LIVE_API` to test another server (plain HTTP only on loopback, ADR-0006).
//! The account is the demo seed from `scripts/demo.ps1`, never a real user.

use pinpoint_desktop::api::ApiClient;

/// Where `scripts/demo.ps1` listens unless `-Port` says otherwise.
const DEFAULT_BASE: &str = "http://127.0.0.1:8080";

/// The demo seed's password, printed by `scripts/demo.ps1`.
const DEMO_PASSWORD: &str = "Demo-Pass!2026";
const DEMO_EMAIL: &str = "demo-alice@example.com";

#[tokio::test]
#[ignore = "requires the demo server from scripts/demo.ps1 on 127.0.0.1:8080"]
async fn demo_account_round_trip_against_the_rust_server() {
    let base = std::env::var("PINPOINT_LIVE_API").unwrap_or_else(|_| DEFAULT_BASE.to_string());
    let client = ApiClient::new(&base).expect("client");

    // 1. Login: envelope, Set-Cookie capture and CSRF token extraction.
    let user = client
        .login(DEMO_EMAIL, DEMO_PASSWORD)
        .await
        .expect("login against the real /api/v1/auth/login");
    assert_eq!(user.email, DEMO_EMAIL);
    assert!(client.session_active());

    // 2. Reads: the real response shapes must parse into our models. The seed makes Alice
    //    friends with Bob and Carol; it shares no locations, so the location list may be empty.
    let friendships = client.get_friendships().await.expect("friendships");
    assert!(!friendships.is_empty(), "demo seed creates a friendship");
    client
        .get_location_shares()
        .await
        .expect("location shares parse");
    client
        .get_friend_locations()
        .await
        .expect("friend locations parse");

    // 3. State-changing request: must pass the server's CSRF double-submit
    //    middleware with the captured token.
    client
        .publish_location(48.8566, 2.3522, 12.0)
        .await
        .expect("publish must pass requireAuth + CSRF checks");

    // 4. Logout: server-confirmed revocation clears local state...
    client.logout().await.expect("logout");
    assert!(!client.session_active());

    // 5. ...and the revoked session must no longer authenticate (fail closed).
    assert!(
        client.get_friendships().await.is_err(),
        "requests after logout must be rejected by the server"
    );
}
