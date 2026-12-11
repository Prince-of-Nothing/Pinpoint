//! `GET /metrics` on the combined router: off without a token, refused without the right
//! bearer token, and counts only when the token matches. The body must carry no account
//! names or emails.

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::response::Response;
use pinpoint_desktop::models::User;
use pinpoint_desktop::server::{router, AppState};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn resident(id: i64, email: &str, name: &str) -> User {
    User {
        id,
        username: String::new(),
        account_nonce: String::new(),
        email: email.to_string(),
        full_name: name.to_string(),
        role: "resident".to_string(),
        is_active: true,
        must_change_password: false,
        password_hash: None,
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

/// A state with two accounts, and the endpoint enabled only when `token` is given.
fn state_with(token: Option<&str>) -> AppState {
    let mut state = AppState::new();
    state.metrics_token = token.map(str::to_string);
    state.store.lock().unwrap().users = vec![
        resident(1, "alice-private@example.com", "Alice Private"),
        resident(2, "bob-private@example.com", "Bob Private"),
    ];
    state
}

async fn scrape(state: AppState, authorization: Option<&str>) -> Response {
    let mut request = Request::builder().uri("/metrics");
    if let Some(value) = authorization {
        request = request.header(header::AUTHORIZATION, value);
    }
    router(state)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn text(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn the_endpoint_is_absent_when_no_token_is_configured() {
    let response = scrape(state_with(None), Some(&format!("Bearer {TOKEN}"))).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_request_without_the_right_token_is_refused_with_a_bearer_challenge() {
    let cases = [
        None,
        Some("Bearer".to_string()),
        Some("Bearer wrong-token-of-the-same-form-0123".to_string()),
        Some(format!("Bearer {TOKEN}x")),
        Some(format!("Basic {TOKEN}")),
        Some(TOKEN.to_string()),
    ];
    for authorization in cases {
        let response = scrape(state_with(Some(TOKEN)), authorization.as_deref()).await;
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{authorization:?} was not refused"
        );
        assert_eq!(
            response.headers().get(header::WWW_AUTHENTICATE).unwrap(),
            "Bearer"
        );
    }
}

#[tokio::test]
async fn the_right_token_gets_counts_and_no_personal_data() {
    let response = scrape(state_with(Some(TOKEN)), Some(&format!("Bearer {TOKEN}"))).await;
    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(content_type.starts_with("text/plain"), "{content_type}");
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store",
        "a metrics answer must not be cached"
    );

    let body = text(response).await;
    for line in [
        "pinpoint_up 1",
        "pinpoint_users_total 2",
        "pinpoint_users_active_total 2",
        &format!(
            "pinpoint_build_info{{version=\"{}\"}} 1",
            env!("CARGO_PKG_VERSION")
        ),
    ] {
        assert!(
            body.lines().any(|l| l == line),
            "missing {line:?} in:\n{body}"
        );
    }
    for personal in ["@", "alice", "Alice", "bob", "Bob", "example.com"] {
        assert!(
            !body.contains(personal),
            "metrics leak {personal:?}:\n{body}"
        );
    }
}

#[tokio::test]
async fn the_bearer_scheme_is_accepted_in_any_letter_case() {
    let response = scrape(state_with(Some(TOKEN)), Some(&format!("bearer {TOKEN}"))).await;
    assert_eq!(response.status(), StatusCode::OK);
}
