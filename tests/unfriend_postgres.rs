//! Unfriending against a real Postgres. Needs `PINPOINT_TEST_PG_ADMIN_URL`, a superuser URL
//! such as `postgres://postgres:...@localhost:5432/postgres`; without it the test prints a
//! skip line and passes. It creates a throwaway database, runs the server state against it,
//! and drops the database at the end.
//!
//! What it covers: a friendship row deleted on its own takes its share with it (the
//! foreign key cascades), so a reload never serves that share again. Unfriending through
//! `sql_delete_friendship` removes the friendship and its shares in one transaction.

use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::server::{AppState, ServiceKind};
use sqlx::PgPool;
use url::Url;

#[tokio::test]
async fn an_unfriended_share_is_not_served_after_a_reload() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!(
        "pp_unfriend_{}_{}",
        std::process::id(),
        nanos % 1_000_000_000
    );

    let admin = PgPool::connect(&admin_url).await.expect("admin connection");
    sqlx::query(&format!("CREATE DATABASE \"{database}\""))
        .execute(&admin)
        .await
        .expect("create the throwaway database");

    let mut test_url = Url::parse(&admin_url).expect("admin URL parses");
    test_url.set_path(&format!("/{database}"));
    // The schema is the migrator's job, and services refuse to start on an old schema.
    // This test is the superuser, so it plays the migrator and applies the schema first.
    let migrator = PgPool::connect(test_url.as_str())
        .await
        .expect("migrator connection to the throwaway database");
    pinpoint_desktop::server::migrations::apply_migrations(&migrator).await;
    migrator.close().await;
    // Set before the state is built: `from_env_for` reads these and checks the schema.
    std::env::set_var("DATABASE_URL", test_url.as_str());
    // 32 zero bytes in base64. A throwaway key for a throwaway database.
    std::env::set_var("DATA_ENCRYPTION_KEY", format!("{}=", "A".repeat(43)));

    let state = AppState::from_env_for(ServiceKind::All).await;
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("connection to the throwaway database");

    // A share whose friendship is missing. A database that predates the foreign key can
    // hold one, so the insert bypasses the check. A second startup must remove it.
    let mut orphan_tx = db.begin().await.expect("begin orphan insert");
    sqlx::query("SET LOCAL session_replication_role = replica")
        .execute(&mut *orphan_tx)
        .await
        .expect("bypass foreign-key checks for the orphan insert");
    sqlx::query(
        "INSERT INTO pinpoint_shares (id, friendship_id, owner_id, direction, precision_level, is_active)          VALUES (30, 88, 2, 'to_friend', 'exact', true)",
    )
    .execute(&mut *orphan_tx)
    .await
    .expect("insert orphaned share");
    orphan_tx.commit().await.expect("commit orphaned share");
    drop(state);
    let state = AppState::from_env_for(ServiceKind::All).await;
    let orphans: i64 = sqlx::query_scalar("SELECT count(*) FROM pinpoint_shares WHERE id = 30")
        .fetch_one(&db)
        .await
        .expect("count orphaned share");
    assert_eq!(
        orphans, 0,
        "startup removes shares whose friendship is gone"
    );

    // A friendship between users 2 and 3, and one share that belongs to it.
    sqlx::query(
        "INSERT INTO pinpoint_friendships (id, requester_id, receiver_id, requester_name, receiver_name, status) \
         VALUES (1, 2, 3, 'Alice', 'Bob', 'accepted')",
    )
    .execute(&db)
    .await
    .expect("insert friendship");
    sqlx::query(
        "INSERT INTO pinpoint_shares (id, friendship_id, owner_id, direction, precision_level, is_active) \
         VALUES (10, 1, 2, 'to_friend', 'exact', true)",
    )
    .execute(&db)
    .await
    .expect("insert share");

    state.refresh_from_db().await;
    let loaded: Vec<i64> = state
        .store
        .lock()
        .expect("store lock")
        .shares
        .iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(loaded, vec![10], "the share is loaded with its friendship");

    // A raw delete of the friendship row alone: the foreign key removes its share too.
    sqlx::query("DELETE FROM pinpoint_friendships WHERE id = 1")
        .execute(&db)
        .await
        .expect("delete friendship row");
    let left_behind: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pinpoint_shares WHERE friendship_id = 1")
            .fetch_one(&db)
            .await
            .expect("count shares of the removed friendship");
    assert_eq!(
        left_behind, 0,
        "the database removes a share with its friendship"
    );
    state.refresh_from_db().await;
    let after: Vec<i64> = state
        .store
        .lock()
        .expect("store lock")
        .shares
        .iter()
        .map(|s| s.id)
        .collect();
    assert!(
        after.is_empty(),
        "an orphaned share must not be served after a reload, found {after:?}"
    );

    // Unfriending through the server removes the friendship and its shares together.
    sqlx::query("INSERT INTO pinpoint_friendships (id, requester_id, receiver_id, status) VALUES (2, 4, 5, 'accepted')")
        .execute(&db)
        .await
        .expect("insert second friendship");
    sqlx::query(
        "INSERT INTO pinpoint_shares (id, friendship_id, owner_id, direction, precision_level, is_active) \
         VALUES (20, 2, 4, 'to_friend', 'exact', true)",
    )
    .execute(&db)
    .await
    .expect("insert second share");
    state
        .sql_delete_friendship(2)
        .await
        .expect("unfriend in one transaction");
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pinpoint_shares WHERE friendship_id = 2")
            .fetch_one(&db)
            .await
            .expect("count shares");
    assert_eq!(
        remaining, 0,
        "the owner-level role removes the share rows too"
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
