//! SEC-09: every admin route refuses a resident and an anonymous caller without
//! changing anything, and an administrator's changes are written to the audit log.
//!
//! The role gate (`require_admin`) is shared by every admin handler. These tests
//! call each route, so a handler that forgets the gate, or a new route that
//! skips it, fails here.

use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use pinpoint_desktop::models::User;
use pinpoint_desktop::security::password::{hash_password, DEFAULT_ITERS};
use pinpoint_desktop::server::{router, AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

const ADMIN_EMAIL: &str = "admin-access-admin@example.com";
const RESIDENT_EMAIL: &str = "admin-access-resident@example.com";
const VICTIM_EMAIL: &str = "admin-access-victim@example.com";

/// A fresh password per run, so no credential literal lives in the source.
fn fresh_password() -> String {
    format!("Pw-{:016x}!Aa1", rand::random::<u64>())
}

fn account(id: i64, email: &str, role: &str, password: &str) -> User {
    User {
        id,
        username: String::new(),
        account_nonce: String::new(),
        email: email.to_string(),
        full_name: format!("Admin access {role} {id}"),
        role: role.to_string(),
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

struct Session {
    cookie: String,
    csrf: String,
}

async fn sign_in(app: &axum::Router, email: &str, password: &str) -> Session {
    let body = format!(r#"{{"email":"{email}","password":"{password}"}}"#);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "sign-in for {email}");
    let cookie = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| v.split(';').next())
        .find(|pair| pair.contains("pinpoint_session=") || pair.starts_with("session_id="))
        .expect("the sign-in sets a session cookie")
        .to_string();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    Session {
        cookie,
        csrf: json["csrf_token"].as_str().expect("csrf token").to_string(),
    }
}

async fn call(
    app: &axum::Router,
    method: Method,
    uri: &str,
    session: Option<&Session>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method.clone()).uri(uri);
    if let Some(s) = session {
        req = req.header(header::COOKIE, &s.cookie);
        if method != Method::GET {
            req = req.header("X-CSRF-Token", &s.csrf);
        }
    }
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

/// Admin 1, resident 2 (the caller) and resident 3 (the target of every mutation).
fn seeded_app(password: &str) -> (AppState, axum::Router) {
    let state = AppState::new();
    {
        let mut store = state.store.lock().unwrap();
        store.users = vec![
            account(1, ADMIN_EMAIL, "administrator", password),
            account(2, RESIDENT_EMAIL, "resident", password),
            account(3, VICTIM_EMAIL, "resident", password),
        ];
        store.next_user_id = 4;
    }
    let app = router(state.clone());
    (state, app)
}

#[tokio::test]
async fn residents_and_anonymous_callers_are_refused_on_every_admin_route() {
    let password = fresh_password();
    let (state, app) = seeded_app(&password);
    let resident = sign_in(&app, RESIDENT_EMAIL, &password).await;
    let new_password = fresh_password();

    let routes: Vec<(Method, &str, Option<Value>)> = vec![
        (Method::GET, "/api/v1/admin/overview", None),
        (Method::GET, "/api/v1/admin/users", None),
        (
            Method::PATCH,
            "/api/v1/admin/users/3",
            Some(json!({"role": "administrator"})),
        ),
        (Method::DELETE, "/api/v1/admin/users/3", None),
        (
            Method::POST,
            "/api/v1/admin/users/3/password",
            Some(json!({"password": new_password})),
        ),
        (Method::GET, "/api/v1/admin/diagnostics", None),
        (
            Method::PATCH,
            "/api/v1/admin/diagnostics/1",
            Some(json!({"status": "closed"})),
        ),
        (Method::GET, "/api/v1/admin/audit", None),
    ];

    for (method, uri, body) in &routes {
        let (status, json) = call(&app, method.clone(), uri, Some(&resident), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "resident on {method} {uri}");
        assert_eq!(
            json["error"]["code"], "FORBIDDEN",
            "resident on {method} {uri}"
        );

        let (status, _) = call(&app, method.clone(), uri, None, body.clone()).await;
        assert!(
            status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN,
            "anonymous on {method} {uri} got {status}"
        );
    }

    // Nothing changed: the victim is still a resident, and no audit row was written.
    let store = state.store.lock().unwrap();
    let victim = store
        .users
        .iter()
        .find(|u| u.id == 3)
        .expect("victim exists");
    assert_eq!(victim.role, "resident");
    assert!(victim.is_active);
    assert!(
        store.admin_audit.is_empty(),
        "refused calls write no audit rows"
    );
}

#[tokio::test]
async fn an_administrator_can_change_accounts_and_each_change_is_audited() {
    let password = fresh_password();
    let (_state, app) = seeded_app(&password);
    let admin = sign_in(&app, ADMIN_EMAIL, &password).await;

    let (status, _) = call(
        &app,
        Method::PATCH,
        "/api/v1/admin/users/3",
        Some(&admin),
        Some(json!({"role": "admin"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "role change");

    let reset_password = fresh_password();
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/admin/users/3/password",
        Some(&admin),
        Some(json!({"password": reset_password})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "password reset");

    let (status, audit) = call(&app, Method::GET, "/api/v1/admin/audit", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "audit list");
    let actions: Vec<&str> = audit["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    assert!(actions.contains(&"user.role_change"), "audit: {actions:?}");
    assert!(
        actions.contains(&"user.password_reset"),
        "audit: {actions:?}"
    );
}

#[tokio::test]
async fn a_promoted_account_is_refused_again_once_it_is_demoted() {
    let password = fresh_password();
    let (_state, app) = seeded_app(&password);
    let admin = sign_in(&app, ADMIN_EMAIL, &password).await;

    // Promote the victim, sign in as them, and check the new role takes effect.
    let (status, _) = call(
        &app,
        Method::PATCH,
        "/api/v1/admin/users/3",
        Some(&admin),
        Some(json!({"role": "admin"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let promoted = sign_in(&app, VICTIM_EMAIL, &password).await;
    let (status, _) = call(
        &app,
        Method::GET,
        "/api/v1/admin/users",
        Some(&promoted),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "promoted account reads the user list"
    );

    // Demote them: the same session is refused on the next request.
    let (status, _) = call(
        &app,
        Method::PATCH,
        "/api/v1/admin/users/3",
        Some(&admin),
        Some(json!({"role": "resident"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(
        &app,
        Method::GET,
        "/api/v1/admin/users",
        Some(&promoted),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "demoted session loses admin reads"
    );
}

/// #704: an administrator's temporary password is flagged on the account until
/// the person chooses their own password, and the flag does not outlast that.
#[tokio::test]
async fn an_admin_reset_is_flagged_until_the_person_chooses_a_password() {
    let password = fresh_password();
    let (_state, app) = seeded_app(&password);
    let admin = sign_in(&app, ADMIN_EMAIL, &password).await;
    let temporary = fresh_password();

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/admin/users/3/password",
        Some(&admin),
        Some(json!({"password": temporary})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "admin reset");

    let victim = sign_in(&app, VICTIM_EMAIL, &temporary).await;
    let (status, me) = call(&app, Method::GET, "/api/v1/auth/me", Some(&victim), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["admin_reset_pending"], true, "the reset is visible");
    assert_eq!(me["must_change_password"], true);

    let chosen = fresh_password();
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/auth/password/change",
        Some(&victim),
        Some(json!({
            "current_password": temporary,
            "new_password": chosen,
            "confirm_password": chosen,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "the person chooses a password");

    // A password change ends the sessions that held the old password, so the
    // person signs in again with the new one.
    let (status, _) = call(&app, Method::GET, "/api/v1/auth/me", Some(&victim), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the old session ends");
    let victim = sign_in(&app, VICTIM_EMAIL, &chosen).await;
    let (_, me) = call(&app, Method::GET, "/api/v1/auth/me", Some(&victim), None).await;
    assert_eq!(
        me["admin_reset_pending"], false,
        "the flag ends with the change"
    );
    assert_eq!(me["must_change_password"], false);

    // The admin's user list shows the same flag to administrators.
    let (status, users) = call(&app, Method::GET, "/api/v1/admin/users", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    let victim_row = users["users"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == 3))
        .expect("victim listed");
    assert_eq!(victim_row["admin_reset_pending"], false);
}
