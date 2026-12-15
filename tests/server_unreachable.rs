//! Signing in with no server running must say so in plain words.

use pinpoint_desktop::app::PinpointApp;
use pinpoint_desktop::backend::build_default_backend;

#[tokio::test]
async fn sign_in_with_no_server_says_it_cannot_be_reached() {
    // Bind then drop, so the port is closed and the connection is refused.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free loopback port")
        .port();
    let backend = build_default_backend(format!("http://127.0.0.1:{port}")).expect("loopback URL");
    let app = PinpointApp::new(backend, None);

    let result = app
        .login("someone@example.com".into(), "Demo-Pass!2026".into(), None)
        .await;

    assert!(result.is_err());
    assert_eq!(
        app.error_message().as_deref(),
        Some("Cannot reach the Pinpoint server. Start it, then try again.")
    );
}
