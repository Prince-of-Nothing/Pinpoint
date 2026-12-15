//! Check-ins and emergency alerts against a real Postgres, with two server replicas on one
//! database. Each is saved when it is made: a refusal is reported, a deleted check-in stays
//! deleted, and replicas writing at once never take each other's ids. Needs
//! `PINPOINT_TEST_PG_ADMIN_URL`; without it the test prints a skip line and passes.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use pinpoint_desktop::server::{router, AppState, ServiceKind};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use url::Url;

struct Session {
    cookie: String,
    csrf: String,
}

async fn send(
    app: &Router,
    session: Option<&Session>,
    method: &str,
    uri: &str,
    body: &str,
) -> (StatusCode, Option<String>, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("Content-Type", "application/json");
    if let Some(session) = session {
        request = request
            .header("Cookie", &session.cookie)
            .header("X-CSRF-Token", &session.csrf);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(str::to_string);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, cookie, body)
}

const HERE: &str = r#"{"latitude":47.01,"longitude":28.86}"#;

async fn check_in(app: &Router, who: &Session) -> i64 {
    let (status, _, body) = send(app, Some(who), "POST", "/api/v1/locations/check-ins", HERE).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().expect("check-in id")
}

async fn count(db: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
        .fetch_one(db)
        .await
        .expect("count rows")
}

#[tokio::test]
async fn check_ins_and_alerts_are_saved_when_they_are_made() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!("pp_incid_{}_{}", std::process::id(), nanos % 1_000_000_000);
    let admin = PgPool::connect(&admin_url).await.expect("admin connection");
    sqlx::query(&format!("CREATE DATABASE \"{database}\""))
        .execute(&admin)
        .await
        .expect("create the throwaway database");
    let mut test_url = Url::parse(&admin_url).expect("admin URL parses");
    test_url.set_path(&format!("/{database}"));
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("connection to the throwaway database");
    pinpoint_desktop::server::migrations::apply_migrations(&db).await;

    let first = AppState::over_pool_for(ServiceKind::All, db.clone());
    let second = AppState::over_pool_for(ServiceKind::All, db.clone());
    let a = router(first.clone());
    let b = router(second.clone());

    let (status, cookie, body) = send(
        &a,
        None,
        "POST",
        "/api/v1/auth/register",
        r#"{"email":"incidents@example.invalid","password":"FriendPass123!","full_name":"Ira"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let who = Session {
        cookie: cookie.expect("session cookie"),
        csrf: body["csrf_token"].as_str().expect("csrf").to_string(),
    };

    // Two replicas writing at once.
    let mut writers = tokio::task::JoinSet::new();
    for i in 0..12 {
        let app = if i % 2 == 0 { a.clone() } else { b.clone() };
        let who = Session {
            cookie: who.cookie.clone(),
            csrf: who.csrf.clone(),
        };
        writers.spawn(async move { check_in(&app, &who).await });
    }
    let mut ids = Vec::new();
    while let Some(id) = writers.join_next().await {
        ids.push(id.expect("writer"));
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 12, "no id was given out twice");
    assert_eq!(count(&db, "pinpoint_checkins").await, 12);

    // The second replica holds all twelve. One is deleted on the first; the second's next
    // save must not put it back.
    second.refresh_from_db().await;
    let (status, _, _) = send(
        &a,
        Some(&who),
        "DELETE",
        &format!("/api/v1/locations/check-ins/{}", ids[0]),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    second.persist().await;
    assert_eq!(count(&db, "pinpoint_checkins").await, 11, "stays deleted");

    // An alert raised on one replica and resolved on the other.
    let (status, _, alert) =
        send(&a, Some(&who), "POST", "/api/v1/locations/emergency", HERE).await;
    assert_eq!(status, StatusCode::CREATED, "{alert}");
    let uri = format!("/api/v1/locations/emergency/{}", alert["id"]);
    let (status, _, body) = send(&b, Some(&who), "PATCH", &uri, r#"{"resolved":true}"#).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, _, list) = send(&a, Some(&who), "GET", "/api/v1/locations/emergency", "").await;
    assert_eq!(list[0]["resolved"], true, "{list}");

    // A database that refuses the delete: the check-in must not be reported gone.
    sqlx::raw_sql(
        "CREATE FUNCTION refuse_delete() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'refused'; END $$; \
         CREATE TRIGGER refuse_delete BEFORE DELETE ON pinpoint_checkins \
         FOR EACH ROW EXECUTE FUNCTION refuse_delete();",
    )
    .execute(&db)
    .await
    .expect("make deletes fail");
    let uri_one = format!("/api/v1/locations/check-ins/{}", ids[1]);
    let (status, _, body) = send(&a, Some(&who), "DELETE", &uri_one, "").await;
    assert!(
        !status.is_success(),
        "a refused delete reported as done: {body}"
    );
    let (_, _, list) = send(&a, Some(&who), "GET", "/api/v1/locations/check-ins", "").await;
    assert_eq!(list.as_array().map(Vec::len), Some(11), "still listed");
    sqlx::query("DROP TRIGGER refuse_delete ON pinpoint_checkins")
        .execute(&db)
        .await
        .expect("let deletes work again");

    // An upgraded database: the sequence starts above the rows already there.
    sqlx::query("INSERT INTO pinpoint_checkins (id, user_id) VALUES (500, 1)")
        .execute(&db)
        .await
        .expect("an older row");
    sqlx::query("DELETE FROM pinpoint_schema_migrations WHERE version = 27")
        .execute(&db)
        .await
        .expect("forget migration 27");
    pinpoint_desktop::server::migrations::apply_migrations(&db).await;
    assert_eq!(check_in(&a, &who).await, 501);

    // A database that refuses the alert: the person must not be told it went out.
    sqlx::query(
        "ALTER TABLE pinpoint_emergencies ADD CONSTRAINT refuse_all CHECK (false) NOT VALID",
    )
    .execute(&db)
    .await
    .expect("make the table refuse new rows");
    let (status, _, body) = send(&a, Some(&who), "POST", "/api/v1/locations/emergency", HERE).await;
    assert!(
        !status.is_success(),
        "a lost alert reported as sent: {body}"
    );
    let (status, _, body) = send(&a, Some(&who), "PATCH", &uri, r#"{"resolved":false}"#).await;
    assert!(
        !status.is_success(),
        "a lost change reported as saved: {body}"
    );

    drop((a, b, first, second));
    db.close().await;
    sqlx::query(&format!(
        "DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"
    ))
    .execute(&admin)
    .await
    .expect("drop the throwaway database");
    admin.close().await;
}
