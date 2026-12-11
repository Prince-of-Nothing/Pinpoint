//! Runs the real migrations against a real Postgres, as two least-privilege
//! roles, to cover table ownership. These tests need a superuser connection and
//! are skipped unless `PINPOINT_TEST_PG_ADMIN_URL` is set, for example
//! `postgres://postgres:...@localhost:5432/postgres`. Each test creates a
//! throwaway database and two roles with random names, then drops them.

use std::str::FromStr;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::PgPool;

use super::{apply_migrations, pending_migrations, MIGRATIONS};

/// A throwaway database with two service-like roles, `a` and `b`.
struct Fixture {
    admin: PgPool,
    admin_options: PgConnectOptions,
    database: String,
    roles: [String; 2],
}

impl Fixture {
    async fn create() -> Option<Self> {
        let url = std::env::var("PINPOINT_TEST_PG_ADMIN_URL").ok()?;
        let admin_options = PgConnectOptions::from_str(&url).expect("valid admin URL");
        let admin = PgPoolOptions::new()
            .max_connections(2)
            .connect_with(admin_options.clone())
            .await
            .expect("admin connection");
        // Tests in this binary run in parallel. Two fixtures started in the same clock tick
        // would share a role name, so the tag carries a process-wide counter as well.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tag = format!(
            "{}_{}_{}",
            std::process::id(),
            nanos % 1_000_000_000,
            sequence
        );
        let fixture = Self {
            admin,
            admin_options,
            database: format!("pp_mig_{tag}"),
            roles: [format!("pp_mig_a_{tag}"), format!("pp_mig_b_{tag}")],
        };
        // The roles cannot log in: the tests reach them with SET ROLE from the
        // superuser connection (see `as_role`), so no password is ever created.
        for role in &fixture.roles {
            fixture
                .admin_sql(&format!(
                    "CREATE ROLE {role} NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE"
                ))
                .await;
        }
        fixture
            .admin_sql(&format!("CREATE DATABASE {}", fixture.database))
            .await;
        let in_db = fixture.admin_in_database().await;
        for role in &fixture.roles {
            sqlx::query(&format!("GRANT CREATE ON SCHEMA public TO {role}"))
                .execute(&in_db)
                .await
                .expect("grant create on schema");
        }
        // Stand-in for db/02-grants.sql: each role may use what the other
        // creates, but owns only what it created itself.
        for (owner, other) in [
            (&fixture.roles[0], &fixture.roles[1]),
            (&fixture.roles[1], &fixture.roles[0]),
        ] {
            for kind in ["TABLES", "SEQUENCES"] {
                sqlx::query(&format!(
                    "ALTER DEFAULT PRIVILEGES FOR ROLE {owner} IN SCHEMA public GRANT ALL ON {kind} TO {other}"
                ))
                .execute(&in_db)
                .await
                .expect("default privileges");
            }
        }
        in_db.close().await;
        Some(fixture)
    }

    async fn admin_sql(&self, sql: &str) {
        sqlx::query(sql)
            .execute(&self.admin)
            .await
            .unwrap_or_else(|e| panic!("admin statement failed: {e}"));
    }

    async fn admin_in_database(&self) -> PgPool {
        PgPoolOptions::new()
            .max_connections(2)
            .connect_with(self.admin_options.clone().database(&self.database))
            .await
            .expect("admin connection to the test database")
    }

    /// A pool whose every connection runs as the fixture role `index`. It
    /// connects as the superuser and switches with `SET ROLE`, so privileges are
    /// checked as that role without a password existing anywhere.
    async fn as_role(&self, index: usize) -> PgPool {
        let role = self.roles[index].clone();
        PgPoolOptions::new()
            .max_connections(4)
            .after_connect(move |conn, _meta| {
                let sql = format!("SET ROLE {role}");
                Box::pin(async move {
                    sqlx::query(&sql).execute(conn).await?;
                    Ok(())
                })
            })
            .connect_with(self.admin_options.clone().database(&self.database))
            .await
            .expect("service role connection")
    }

    async fn recorded(&self, pool: &PgPool) -> Vec<u32> {
        let rows: Vec<(i32,)> =
            sqlx::query_as("SELECT version FROM pinpoint_schema_migrations ORDER BY version")
                .fetch_all(pool)
                .await
                .expect("read recorded versions");
        rows.into_iter().map(|(v,)| v as u32).collect()
    }

    async fn drop_all(self) {
        let _ = sqlx::query(&format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            self.database
        ))
        .execute(&self.admin)
        .await;
        for role in &self.roles {
            let _ = sqlx::query(&format!("DROP ROLE IF EXISTS {role}"))
                .execute(&self.admin)
                .await;
        }
    }
}

fn all_versions() -> Vec<u32> {
    MIGRATIONS.iter().map(|(v, _, _)| *v).collect()
}

/// The owner's stack: every table exists, they belong to different roles, and
/// migrations 10 onwards were never recorded because they failed with "must be
/// owner of table". A role that owns only some of the tables must still finish.
#[tokio::test]
async fn a_role_that_does_not_own_the_tables_still_records_every_migration() {
    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let a = fx.as_role(0).await;
    assert_eq!(apply_migrations(&a).await, all_versions());

    let db = fx.admin_in_database().await;
    for table in [
        "pinpoint_users",
        "pinpoint_location_history",
        "pinpoint_place_notes",
        "pinpoint_message_keys",
        "pinpoint_messages",
        "pinpoint_counters",
    ] {
        sqlx::query(&format!("ALTER TABLE {table} OWNER TO {}", fx.roles[1]))
            .execute(&db)
            .await
            .unwrap();
    }
    // A new owner takes the privileges the old owner held implicitly, so the
    // grants run again, as db/02-grants.sql does after a change of owner.
    for role in &fx.roles {
        sqlx::query(&format!(
            "GRANT ALL ON ALL TABLES IN SCHEMA public TO {role}"
        ))
        .execute(&db)
        .await
        .unwrap();
    }
    sqlx::query("DELETE FROM pinpoint_schema_migrations WHERE version >= 10")
        .execute(&db)
        .await
        .unwrap();

    let newly = apply_migrations(&a).await;
    assert_eq!(newly, (10..=MIGRATIONS.len() as u32).collect::<Vec<_>>());
    assert_eq!(fx.recorded(&db).await, all_versions());

    a.close().await;
    db.close().await;
    fx.drop_all().await;
}

/// An object that is missing and belongs to another role cannot be created
/// here. The migration is left unrecorded, nothing else is blocked, and the
/// owner's service completes it on its next boot.
#[tokio::test]
async fn a_missing_object_is_left_for_the_role_that_owns_the_table() {
    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let a = fx.as_role(0).await;
    let b = fx.as_role(1).await;
    assert_eq!(apply_migrations(&a).await, all_versions());

    let db = fx.admin_in_database().await;
    sqlx::query(&format!(
        "ALTER TABLE pinpoint_location_history OWNER TO {}",
        fx.roles[1]
    ))
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("DROP INDEX idx_location_history_user_time")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM pinpoint_schema_migrations WHERE version >= 16")
        .execute(&db)
        .await
        .unwrap();

    // Role a does not own the trail table: 16 stays open, 17 onwards still apply.
    let first = apply_migrations(&a).await;
    assert!(
        !first.contains(&16),
        "16 needs the owner of the trail table"
    );
    assert!(first.contains(&17) && first.contains(&(MIGRATIONS.len() as u32)));
    let index_exists = |db: PgPool| async move {
        sqlx::query_scalar::<_, bool>(
            "SELECT to_regclass('idx_location_history_user_time') IS NOT NULL",
        )
        .fetch_one(&db)
        .await
        .unwrap()
    };
    assert!(!index_exists(db.clone()).await);

    // Role b owns it, so its boot creates the index and records 16.
    assert_eq!(apply_migrations(&b).await, vec![16]);
    assert!(index_exists(db.clone()).await);
    assert_eq!(fx.recorded(&db).await, all_versions());

    a.close().await;
    b.close().await;
    db.close().await;
    fx.drop_all().await;
}

/// Every service boots at once. Each migration is recorded by exactly one of
/// them, and two more boots finish whatever the first pass had to leave to a
/// table owner.
#[tokio::test]
async fn services_that_boot_together_record_each_migration_once() {
    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let a = fx.as_role(0).await;
    let b = fx.as_role(1).await;
    let (r1, r2, r3, r4) = tokio::join!(
        apply_migrations(&a),
        apply_migrations(&b),
        apply_migrations(&a),
        apply_migrations(&b),
    );
    let mut recorded_now: Vec<u32> = [r1, r2, r3, r4].concat();
    recorded_now.sort_unstable();
    let mut unique = recorded_now.clone();
    unique.dedup();
    assert_eq!(recorded_now, unique, "a version was recorded by two boots");

    apply_migrations(&a).await;
    apply_migrations(&b).await;
    let db = fx.admin_in_database().await;
    assert_eq!(fx.recorded(&db).await, all_versions());

    a.close().await;
    b.close().await;
    db.close().await;
    fx.drop_all().await;
}

/// Two auth replicas share one counter, so splitting requests across them
/// cannot double the documented login allowance.
#[tokio::test]
async fn two_replicas_share_one_auth_rate_limit() {
    use crate::server::state::{AuthLimit, AuthRateLimiter};

    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let a = fx.as_role(0).await;
    let b = fx.as_role(1).await;
    assert_eq!(apply_migrations(&a).await, all_versions());

    let key = [7u8; 32];
    let replica_a = AuthRateLimiter::with_key(key);
    let replica_b = AuthRateLimiter::with_key(key);
    let limit = AuthLimit {
        max: 2,
        window_secs: 60,
    };
    let client = "203.0.113.7";
    assert!(replica_a
        .allow_shared(&a, "/api/v1/auth/login", client, limit)
        .await
        .is_none());
    assert!(replica_b
        .allow_shared(&b, "/api/v1/auth/login", client, limit)
        .await
        .is_none());
    let wait = replica_a
        .allow_shared(&a, "/api/v1/auth/login", client, limit)
        .await
        .expect("the third attempt is throttled across replicas");
    assert!((1..=60).contains(&wait), "retry hint was {wait}");
    // A different client is not affected.
    assert!(replica_b
        .allow_shared(&b, "/api/v1/auth/login", "203.0.113.8", limit)
        .await
        .is_none());

    a.close().await;
    b.close().await;
    fx.drop_all().await;
}

/// SQLSTATE for "permission denied" and "must be owner of table".
fn denied(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "42501")
}

/// The migrator (role a) owns the schema. A service role (role b) that only has
/// data rights cannot create or alter anything. This is the rule the separate
/// migrator role exists to enforce.
#[tokio::test]
async fn a_service_role_cannot_change_the_schema() {
    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let migrator = fx.as_role(0).await;
    assert_eq!(apply_migrations(&migrator).await, all_versions());

    // The service role keeps only data rights: no CREATE on the schema.
    let db = fx.admin_in_database().await;
    sqlx::query(&format!(
        "REVOKE CREATE ON SCHEMA public FROM {}",
        fx.roles[1]
    ))
    .execute(&db)
    .await
    .unwrap();
    let service = fx.as_role(1).await;

    // Data rights still work: reads and writes on a table the migrator made.
    sqlx::query("SELECT count(*) FROM pinpoint_users")
        .execute(&service)
        .await
        .expect("the service role can read its data");

    let create = sqlx::query("CREATE TABLE pp_service_made (id INT)")
        .execute(&service)
        .await
        .expect_err("a service role may not create tables");
    assert!(denied(&create), "{create}");

    let alter = sqlx::query("ALTER TABLE pinpoint_users ADD COLUMN pp_extra INT")
        .execute(&service)
        .await
        .expect_err("a service role may not alter a table it does not own");
    assert!(denied(&alter), "{alter}");

    let drop = sqlx::query("DROP TABLE pinpoint_users")
        .execute(&service)
        .await
        .expect_err("a service role may not drop a table it does not own");
    assert!(denied(&drop), "{drop}");

    // Nothing is missing, so the service has nothing to do at boot.
    assert!(pending_migrations(&service).await.is_empty());

    migrator.close().await;
    service.close().await;
    db.close().await;
    fx.drop_all().await;
}

/// A fresh database is missing every migration. The check reads the version table
/// without DDL, so a service can run it. After the migrator applies the schema
/// nothing is pending.
#[tokio::test]
async fn pending_migrations_are_empty_only_after_the_migrator_applies_everything() {
    let Some(fx) = Fixture::create().await else {
        eprintln!("skipped: PINPOINT_TEST_PG_ADMIN_URL is not set");
        return;
    };
    let migrator = fx.as_role(0).await;
    assert_eq!(pending_migrations(&migrator).await, all_versions());
    assert_eq!(apply_migrations(&migrator).await, all_versions());
    assert!(pending_migrations(&migrator).await.is_empty());
    migrator.close().await;
    fx.drop_all().await;
}
