//! A password change survives a store reload, against a real Postgres.
//!
//! The self-service change used to swap the hash only in the replica's memory. The
//! store reloads from PostgreSQL every few seconds, so the old hash came back and the
//! new password stopped working. This test runs the write the handler now makes, as the
//! `pinpoint_auth` role, and reads the row back as the superuser.
//!
//! Needs `PINPOINT_TEST_PG_ADMIN_URL`, a superuser URL such as
//! `postgres://postgres:...@localhost:5432/postgres`. Without it the test prints a
//! skip line and passes. It creates a throwaway database and drops it at the end.

use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::server::{AppState, ServiceKind};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use url::Url;

const GRANTS_SQL: &str = include_str!("../db/02-grants.sql");
const FOREIGN_KEYS_SQL: &str = include_str!("../db/init/03-fks.sql");

const ROLES: [&str; 5] = [
    "pinpoint_auth",
    "pinpoint_users",
    "pinpoint_locations",
    "pinpoint_messages",
    "pinpoint_diag",
];

const SEED_SQL: &str = r#"
INSERT INTO pinpoint_users (id, email, full_name, role, username, password_hash, must_change_password) VALUES
  (1, 'change@example.invalid', 'Change Me', 'resident', 'change', 'old-hash', false);
"#;

#[tokio::test]
async fn a_saved_password_change_is_read_back_after_a_reload() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!("pp_pwchg_{}_{}", std::process::id(), nanos % 1_000_000_000);

    let admin = PgPool::connect(&admin_url).await.expect("admin connection");
    for role in ROLES {
        sqlx::query(&format!(
            "DO $$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = '{role}') \
             THEN CREATE ROLE {role} NOLOGIN; END IF; END $$"
        ))
        .execute(&admin)
        .await
        .expect("create the grant role when it is missing");
    }
    sqlx::query(&format!("CREATE DATABASE \"{database}\""))
        .execute(&admin)
        .await
        .expect("create the throwaway database");

    let mut test_url = Url::parse(&admin_url).expect("admin URL parses");
    test_url.set_path(&format!("/{database}"));
    std::env::set_var("DATABASE_URL", test_url.as_str());
    std::env::set_var("DATA_ENCRYPTION_KEY", format!("{}=", "A".repeat(43)));

    let migrator = PgPool::connect(test_url.as_str())
        .await
        .expect("migrator connection to the throwaway database");
    pinpoint_desktop::server::migrations::apply_migrations(&migrator).await;
    migrator.close().await;
    drop(AppState::from_env_for(ServiceKind::All).await);
    let db = PgPool::connect(test_url.as_str())
        .await
        .expect("superuser connection to the throwaway database");
    sqlx::raw_sql(FOREIGN_KEYS_SQL)
        .execute(&db)
        .await
        .expect("apply the foreign keys");
    sqlx::raw_sql(GRANTS_SQL)
        .execute(&db)
        .await
        .expect("apply the grants");
    sqlx::raw_sql(SEED_SQL)
        .execute(&db)
        .await
        .expect("seed the account");

    let auth_pool = PgPoolOptions::new()
        .max_connections(2)
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                sqlx::query("SET ROLE pinpoint_auth").execute(conn).await?;
                Ok(())
            })
        })
        .connect(test_url.as_str())
        .await
        .expect("connection as the auth role");
    let auth = AppState::over_pool_for(ServiceKind::Auth, auth_pool.clone());

    // The change lands when the stored hash is the one the request verified.
    let saved = auth
        .sql_set_password_hash(1, Some("old-hash"), "new-hash")
        .await
        .expect("the write as the auth role");
    assert!(saved, "a change against the verified hash must be saved");

    // A second change still holding the old hash has lost the race and changes nothing.
    let stale = auth
        .sql_set_password_hash(1, Some("old-hash"), "stale-hash")
        .await
        .expect("the stale write runs");
    assert!(
        !stale,
        "a change against a hash that is gone must be refused"
    );

    // A reload reads the database, so the saved hash is what the next sign-in sees.
    let stored: Option<String> =
        sqlx::query_scalar("SELECT password_hash FROM pinpoint_users WHERE id = 1")
            .fetch_one(&db)
            .await
            .expect("read the row back");
    assert_eq!(stored.as_deref(), Some("new-hash"));

    // The auth service also saves what it changes on its own copy of the users, such as the
    // count of failed sign-ins that drives the lockout. That write keeps the user id counter
    // ahead of every saved id, which needs UPDATE on the sequence. Without it the whole save
    // was refused and the count never reached the database.
    auth.refresh_from_db().await;
    {
        let mut store = auth.store.lock().expect("store lock");
        let user = store
            .users
            .iter_mut()
            .find(|user| user.id == 1)
            .expect("the seeded account is loaded");
        user.failed_login_attempts = 3;
    }
    auth.persist().await;
    let failed: i32 =
        sqlx::query_scalar("SELECT failed_login_attempts FROM pinpoint_users WHERE id = 1")
            .fetch_one(&db)
            .await
            .expect("read the failed sign-in count back");
    assert_eq!(
        failed, 3,
        "the auth role must be able to save its changes to users"
    );

    auth_pool.close().await;
    db.close().await;
    sqlx::query(&format!(
        "DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"
    ))
    .execute(&admin)
    .await
    .expect("drop the throwaway database");
    admin.close().await;
}
