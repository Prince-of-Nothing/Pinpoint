//! Account deletion against a real Postgres, run as the `pinpoint_users` role.
//!
//! Needs `PINPOINT_TEST_PG_ADMIN_URL`, a superuser URL such as
//! `postgres://postgres:...@localhost:5432/postgres`. Without it the test prints a
//! skip line and passes. It creates a throwaway database, runs the real migrations,
//! `db/init/03-fks.sql` and `db/02-grants.sql`, seeds two other accounts beside the
//! erased one, and erases the account through a pool whose connections run
//! `SET ROLE pinpoint_users`. Privileges are therefore checked as the users role,
//! which is the role the self-service and admin deletion endpoints run as.
//!
//! The coverage half scans the schema for every column that names an account. A table
//! added later without an erasure step fails here instead of keeping that account's data.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use pinpoint_desktop::server::{AppState, ServiceKind};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use url::Url;

const GRANTS_SQL: &str = include_str!("../db/02-grants.sql");
const FOREIGN_KEYS_SQL: &str = include_str!("../db/init/03-fks.sql");

/// Roles the grants file names. They are cluster-wide, so they are created only when
/// missing and never dropped. The database the test uses is dropped at the end.
const ROLES: [&str; 5] = [
    "pinpoint_auth",
    "pinpoint_users",
    "pinpoint_locations",
    "pinpoint_messages",
    "pinpoint_diag",
];

/// Tables that hold a reference to an account, with the columns that carry its id.
/// `pinpoint_admin_audit` is the one exception that keeps the id: the audit trail is
/// append-only for the users role, so its rows are not erased (see `db/02-grants.sql`).
const ACCOUNT_TABLES: &[(&str, &[&str])] = &[
    ("pinpoint_friendships", &["requester_id", "receiver_id"]),
    ("pinpoint_shares", &["owner_id"]),
    ("pinpoint_locations", &["user_id"]),
    ("pinpoint_checkins", &["user_id"]),
    ("pinpoint_emergencies", &["user_id"]),
    ("pinpoint_location_history", &["user_id"]),
    ("pinpoint_place_notes", &["user_id"]),
    ("pinpoint_routes", &["user_id"]),
    ("pinpoint_message_keys", &["user_id"]),
    ("pinpoint_messages", &["sender_id", "recipient_id"]),
    ("pinpoint_diagnostic_reports", &["user_id"]),
    ("pinpoint_sessions", &["user_id"]),
    ("pinpoint_email_changes", &["user_id"]),
    ("pinpoint_admin_audit", &["actor_id"]),
];

/// Every column that names an account by id.
const ID_COLUMNS: &[&str] = &[
    "user_id",
    "owner_id",
    "requester_id",
    "receiver_id",
    "sender_id",
    "recipient_id",
    "actor_id",
];

/// Columns that carry a person's name or contact details.
const PERSONAL_COLUMNS: &[&str] = &[
    "user_name",
    "username",
    "actor_username",
    "requester_name",
    "receiver_name",
    "email",
    "new_email",
    "full_name",
];

/// `$1` matches the account in any of the given columns.
fn account_filter(columns: &[&str]) -> String {
    columns
        .iter()
        .map(|column| format!("{column} = $1"))
        .collect::<Vec<_>>()
        .join(" OR ")
}

async fn count_for_account(db: &PgPool, table: &str, columns: &[&str], id: i64) -> i64 {
    sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {table} WHERE {}",
        account_filter(columns)
    ))
    .bind(id)
    .fetch_one(db)
    .await
    .unwrap_or_else(|error| panic!("count rows in {table}: {error}"))
}

/// Two accounts that stay, and rows that belong to them. Account 1 is erased.
const SEED_SQL: &str = r#"
INSERT INTO pinpoint_users (id, email, full_name, role, username) VALUES
  (1, 'erase@example.invalid', 'Erase Me', 'resident', 'erase'),
  (2, 'friend@example.invalid', 'Friend Two', 'resident', 'friend'),
  (3, 'other@example.invalid', 'Other Three', 'resident', 'other');
INSERT INTO pinpoint_friendships (id, requester_id, receiver_id, requester_name, receiver_name, status, created_at, responded_at) VALUES
  (1, 1, 2, 'Erase Me', 'Friend Two', 'accepted', '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'),
  (2, 2, 3, 'Friend Two', 'Other Three', 'accepted', '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z');
INSERT INTO pinpoint_shares (id, friendship_id, owner_id, direction, precision_level, is_active, label) VALUES
  (1, 1, 1, 'to_friend', 'exact', true, 'mine'),
  (2, 1, 2, 'to_friend', 'exact', true, 'a friend shares with the erased account'),
  (3, 2, 2, 'to_friend', 'exact', true, 'between two others');
INSERT INTO pinpoint_locations (user_id, user_name, latitude, longitude, precision_level, updated_at, accuracy) VALUES
  (1, 'Erase Me', 47.15, 21.88, 'exact', '2026-01-03T00:00:00Z', 5.0),
  (2, 'Friend Two', 47.16, 21.89, 'exact', '2026-01-03T00:00:00Z', 5.0);
INSERT INTO pinpoint_checkins (id, user_id, user_name, latitude, longitude, note, kind, created_at) VALUES
  (1, 1, 'Erase Me', 47.15, 21.88, 'home', 'visit', '2026-01-03T00:00:00Z');
INSERT INTO pinpoint_emergencies (id, user_id, user_name, latitude, longitude, created_at, resolved) VALUES
  (1, 1, 'Erase Me', 47.15, 21.88, '2026-01-03T00:00:00Z', false);
INSERT INTO pinpoint_location_history (user_id, latitude, longitude, accuracy, recorded_at) VALUES
  (1, 47.15, 21.88, 5.0, '2026-01-03T00:00:00Z'),
  (2, 47.16, 21.89, 5.0, '2026-01-03T00:00:00Z');
INSERT INTO pinpoint_place_notes (user_id, latitude, longitude, label, message, photo, created_at) VALUES
  (1, 47.15, 21.88, 'Cafe', 'a private note', NULL, '2026-01-03T00:00:00Z');
INSERT INTO pinpoint_message_keys (user_id, bundle, updated_at) VALUES
  (1, '{}', '2026-01-03T00:00:00Z'),
  (3, '{}', '2026-01-03T00:00:00Z');
INSERT INTO pinpoint_messages (sender_id, recipient_id, ephemeral_public_key, salt_to, nonce_to, ciphertext_to, salt_from, nonce_from, ciphertext_from, signature, created_at, read_at) VALUES
  (1, 2, 'k', 's', 'n', 'c', 's', 'n', 'c', 'sig-1', '2026-01-03T00:00:00Z', NULL),
  (2, 1, 'k', 's', 'n', 'c', 's', 'n', 'c', 'sig-2', '2026-01-03T00:00:00Z', NULL),
  (2, 3, 'k', 's', 'n', 'c', 's', 'n', 'c', 'sig-3', '2026-01-03T00:00:00Z', NULL);
INSERT INTO pinpoint_diagnostic_reports (id, user_id, username, category, message, status) VALUES
  (1, 1, 'erase', 'bug', 'the map is blank', 'open'),
  (2, 3, 'other', 'bug', 'the list is slow', 'open');
INSERT INTO pinpoint_sessions (session_id, user_id, csrf_token, auth_method) VALUES
  ('sess-erase', 1, 'csrf-1', 'password'),
  ('sess-other', 3, 'csrf-3', 'password');
INSERT INTO pinpoint_admin_audit (id, actor_id, actor_username, action, target, detail) VALUES
  (1, 1, 'erase', 'user.update', 'user:2', NULL),
  (2, 3, 'other', 'user.delete', 'user:9', '@nine deleted');
INSERT INTO pinpoint_routes (user_id, route, expires_at) VALUES
  (1, '{}', '2026-01-03T00:00:00Z'),
  (2, '{}', '2026-01-03T00:00:00Z');
INSERT INTO pinpoint_email_changes (user_id, new_email, code_digest, attempts, expires_at, created_at) VALUES
  (1, 'new@example.invalid', 'digest', 0, 1900000000, 1800000000);
"#;

#[tokio::test]
async fn erasing_an_account_as_the_users_role_leaves_no_row_that_names_it() {
    let Ok(admin_url) = std::env::var("PINPOINT_TEST_PG_ADMIN_URL") else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after 1970")
        .as_nanos();
    let database = format!("pp_acct_{}_{}", std::process::id(), nanos % 1_000_000_000);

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
    // Set before the state is built: `from_env_for` reads these and runs the migrations.
    std::env::set_var("DATABASE_URL", test_url.as_str());
    // 32 zero bytes in base64. A throwaway key for a throwaway database.
    std::env::set_var("DATA_ENCRYPTION_KEY", format!("{}=", "A".repeat(43)));

    // The migrator applies the schema, as pinpoint-migrate does in Docker. This test is
    // the superuser, so it plays the migrator. Services refuse to start on an old schema.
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
        .expect("seed the accounts");

    let users_pool = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                sqlx::query("SET ROLE pinpoint_users").execute(conn).await?;
                Ok(())
            })
        })
        .connect(test_url.as_str())
        .await
        .expect("connection as the users role");
    let users = AppState::over_pool_for(ServiceKind::Users, users_pool.clone());

    // Per-account rate-limit counters: the erased account's and an unrelated one's.
    let erased_keys = users.account_rate_keys(1);
    let other_keys = users.account_rate_keys(3);
    for key in erased_keys.iter().chain(other_keys.iter()) {
        sqlx::query(
            "INSERT INTO pinpoint_rate_limits (bucket_key, window_start, count) VALUES ($1, 1, 1)",
        )
        .bind(key.as_str())
        .execute(&db)
        .await
        .expect("seed a rate-limit counter");
    }

    // The seed must reach every table, or the check below proves nothing about it.
    for (table, columns) in ACCOUNT_TABLES {
        assert!(
            count_for_account(&db, table, columns, 1).await > 0,
            "the seed gives {table} a row for the erased account"
        );
    }
    // The JSONB snapshot that older single-process boots wrote, still holding the account.
    sqlx::query("INSERT INTO pinpoint_state (id, data) VALUES (1, $1)")
        .bind(serde_json::json!({
            "users": [{"id": 1, "email": "erase@example.invalid"}],
            "friendships": [{"id": 1, "requester_id": 1, "receiver_id": 2}]
        }))
        .execute(&db)
        .await
        .expect("seed the JSON snapshot");

    users.sql_delete_user(1).await;

    let mut leftovers = Vec::new();
    for (table, columns) in ACCOUNT_TABLES {
        if *table == "pinpoint_admin_audit" {
            continue;
        }
        let left = count_for_account(&db, table, columns, 1).await;
        if left != 0 {
            leftovers.push(format!("{table}: {left} row(s) still name the account"));
        }
    }
    let user_rows: i64 = sqlx::query_scalar("SELECT count(*) FROM pinpoint_users WHERE id = 1")
        .fetch_one(&db)
        .await
        .expect("count the account row");
    if user_rows != 0 {
        leftovers.push("pinpoint_users: the account row was scrubbed, not removed".to_string());
    }
    let erased_limits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pinpoint_rate_limits WHERE bucket_key = $1 OR bucket_key = $2",
    )
    .bind(erased_keys[0].as_str())
    .bind(erased_keys[1].as_str())
    .fetch_one(&db)
    .await
    .expect("count the erased account's counters");
    if erased_limits != 0 {
        leftovers.push(format!(
            "pinpoint_rate_limits: {erased_limits} counter(s) remain"
        ));
    }
    let snapshot_rows: i64 = sqlx::query_scalar("SELECT count(*) FROM pinpoint_state WHERE id = 1")
        .fetch_one(&db)
        .await
        .expect("count the snapshot row");
    if snapshot_rows != 0 {
        leftovers.push("pinpoint_state: the JSON snapshot still holds the account".to_string());
    }
    assert!(
        leftovers.is_empty(),
        "erasure left data behind:\n  {}",
        leftovers.join("\n  ")
    );

    // The audit trail keeps its row: the users role cannot delete from it, by design.
    assert_eq!(
        count_for_account(&db, "pinpoint_admin_audit", &["actor_id"], 1).await,
        1,
        "the append-only audit row stays"
    );

    // Accounts that were not erased keep everything that belongs to them.
    let kept: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM pinpoint_users WHERE id IN (2, 3)) \
         + (SELECT count(*) FROM pinpoint_messages WHERE sender_id = 2 AND recipient_id = 3) \
         + (SELECT count(*) FROM pinpoint_shares WHERE id = 3) \
         + (SELECT count(*) FROM pinpoint_friendships WHERE id = 2) \
         + (SELECT count(*) FROM pinpoint_locations WHERE user_id = 2) \
         + (SELECT count(*) FROM pinpoint_routes WHERE user_id = 2) \
         + (SELECT count(*) FROM pinpoint_diagnostic_reports WHERE id = 2) \
         + (SELECT count(*) FROM pinpoint_sessions WHERE session_id = 'sess-other') \
         + (SELECT count(*) FROM pinpoint_rate_limits WHERE bucket_key = $1 OR bucket_key = $2)",
    )
    .bind(other_keys[0].as_str())
    .bind(other_keys[1].as_str())
    .fetch_one(&db)
    .await
    .expect("count the kept rows");
    assert_eq!(
        kept,
        2 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 2,
        "rows of other accounts were touched"
    );

    // Coverage: every table that names an account is listed above, so a new one fails here.
    let id_tables: BTreeSet<String> = sqlx::query_scalar(
        "SELECT DISTINCT table_name::text FROM information_schema.columns \
         WHERE table_schema = 'public' AND column_name::text = ANY($1::text[])",
    )
    .bind(
        ID_COLUMNS
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<String>>(),
    )
    .fetch_all(&db)
    .await
    .expect("scan id columns")
    .into_iter()
    .collect();
    let listed: BTreeSet<String> = ACCOUNT_TABLES
        .iter()
        .map(|(table, _)| table.to_string())
        .collect();
    assert_eq!(
        id_tables, listed,
        "a table names an account but has no erasure step in this test (and in sql_delete_user)"
    );

    let personal_tables: BTreeSet<String> = sqlx::query_scalar(
        "SELECT DISTINCT table_name::text FROM information_schema.columns \
         WHERE table_schema = 'public' AND column_name::text = ANY($1::text[])",
    )
    .bind(
        PERSONAL_COLUMNS
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<String>>(),
    )
    .fetch_all(&db)
    .await
    .expect("scan personal columns")
    .into_iter()
    .collect();
    let mut covered = listed.clone();
    covered.insert("pinpoint_users".to_string());
    let uncovered: Vec<&String> = personal_tables.difference(&covered).collect();
    assert!(
        uncovered.is_empty(),
        "tables with personal columns and no erasure step: {uncovered:?}"
    );

    drop(users);
    users_pool.close().await;
    db.close().await;
    sqlx::query(&format!(
        "DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"
    ))
    .execute(&admin)
    .await
    .expect("drop the throwaway database");
    admin.close().await;
}
