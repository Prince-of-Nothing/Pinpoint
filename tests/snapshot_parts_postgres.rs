//! A refused write in one part of the snapshot does not lose the other parts, against a
//! real Postgres.
//!
//! Each part of the snapshot used to share one transaction. A refused statement aborted
//! that transaction, so every later part failed too, and the commit's own failure was
//! ignored: nothing from the snapshot reached the database. The users are written before
//! the check-ins, so a check-in that breaks a foreign key used to take the new user with it.
//! Each part now runs in its own savepoint.
//!
//! Needs `PINPOINT_TEST_PG_ADMIN_URL`, a superuser URL such as
//! `postgres://postgres:...@localhost:5432/postgres`. Without it the test prints a skip
//! line and passes. It creates a throwaway database and drops it at the end.

use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::models::{CheckIn, User};
use pinpoint_desktop::server::{AppState, ServiceKind};
use serde_json::json;
use sqlx::PgPool;
use url::Url;

const FOREIGN_KEYS_SQL: &str = include_str!("../db/init/03-fks.sql");

#[tokio::test]
async fn a_refused_check_in_does_not_lose_the_users_saved_with_it() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!("pp_parts_{}_{}", std::process::id(), nanos % 1_000_000_000);

    let admin = PgPool::connect(&admin_url).await.expect("admin connection");
    sqlx::query(&format!("CREATE DATABASE \"{database}\""))
        .execute(&admin)
        .await
        .expect("create the throwaway database");

    let mut test_url = Url::parse(&admin_url).expect("admin URL parses");
    test_url.set_path(&format!("/{database}"));
    let migrator = PgPool::connect(test_url.as_str())
        .await
        .expect("migrator connection to the throwaway database");
    pinpoint_desktop::server::migrations::apply_migrations(&migrator).await;
    migrator.close().await;
    // The foreign keys make a check-in for a missing user a refused write, which is the
    // failure this test needs in the middle of a snapshot.
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("superuser connection to the throwaway database");
    sqlx::raw_sql(FOREIGN_KEYS_SQL)
        .execute(&db)
        .await
        .expect("apply the foreign keys");

    let state = AppState::over_pool_for(ServiceKind::All, db.clone());
    let user: User = serde_json::from_value(json!({
        "id": 4242,
        "email": "parts@example.invalid",
        "full_name": "Saved Beside A Refusal",
        "role": "resident",
        "is_active": true,
        "must_change_password": false,
    }))
    .expect("a user from its JSON");
    // A check-in for a user that does not exist: the foreign key refuses it.
    let orphan: CheckIn = serde_json::from_value(json!({
        "id": 7,
        "user_id": 999_999,
        "user_name": "Nobody",
        "latitude": 47.0,
        "longitude": 28.8,
        "kind": "manual",
        "created_at": "2026-12-08T00:00:00Z",
    }))
    .expect("a check-in from its JSON");
    {
        let mut store = state.store.lock().expect("store lock");
        store.users.push(user);
        store.check_ins.push(orphan);
    }

    state.persist().await;

    let saved_user: i64 = sqlx::query_scalar("SELECT count(*) FROM pinpoint_users WHERE id = 4242")
        .fetch_one(&db)
        .await
        .expect("count the saved user");
    assert_eq!(
        saved_user, 1,
        "the user is saved even though a check-in in a later part is refused"
    );
    let saved_check_in: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pinpoint_checkins WHERE id = 7")
            .fetch_one(&db)
            .await
            .expect("count the refused check-in");
    assert_eq!(saved_check_in, 0, "the refused check-in is not written");
    assert!(
        state
            .last_persist_at
            .lock()
            .expect("persist time lock")
            .is_some(),
        "the snapshot transaction committed"
    );

    drop(state);
    db.close().await;
    sqlx::query(&format!(
        "DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"
    ))
    .execute(&admin)
    .await
    .expect("drop the throwaway database");
    admin.close().await;
}
