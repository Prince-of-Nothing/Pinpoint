//! A refused write in one part of the snapshot does not lose the other parts, against a
//! real Postgres.
//!
//! Each part of the snapshot used to share one transaction. A refused statement aborted
//! that transaction, so every later part failed too, and the commit's own failure was
//! ignored: nothing from the snapshot reached the database. The users are written before
//! the id counters, so a refused counter write used to take the new user with it. Each
//! part now runs in its own savepoint.
//!
//! Needs `PINPOINT_TEST_PG_ADMIN_URL`, a superuser URL such as
//! `postgres://postgres:...@localhost:5432/postgres`. Without it the test prints a skip
//! line and passes. It creates a throwaway database and drops it at the end.

use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::models::User;
use pinpoint_desktop::server::{AppState, ServiceKind};
use serde_json::json;
use sqlx::PgPool;
use url::Url;

#[tokio::test]
async fn a_refused_part_does_not_lose_the_users_saved_with_it() {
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
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("superuser connection to the throwaway database");
    // A constraint no update can meet makes the counters, written after the users, a
    // refused write.
    sqlx::query("ALTER TABLE pinpoint_counters ADD CONSTRAINT refuse_all CHECK (false) NOT VALID")
        .execute(&db)
        .await
        .expect("make the counters refuse writes");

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
    {
        let mut store = state.store.lock().expect("store lock");
        store.users.push(user);
        store.next_share_id = 9;
    }

    state.persist().await;

    let saved_user: i64 = sqlx::query_scalar("SELECT count(*) FROM pinpoint_users WHERE id = 4242")
        .fetch_one(&db)
        .await
        .expect("count the saved user");
    assert_eq!(
        saved_user, 1,
        "the user is saved even though the counters written after it are refused"
    );
    let next_share: i64 = sqlx::query_scalar("SELECT next_share_id FROM pinpoint_counters")
        .fetch_one(&db)
        .await
        .expect("read the counter");
    assert_eq!(next_share, 1, "the refused counters are not written");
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
