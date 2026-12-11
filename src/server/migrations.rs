//! Typed migration history for the modular Postgres schema.
//!
//! Each entry is an ordered (version, name, statements) triple applied once
//! and recorded in `pinpoint_schema_migrations`. All statements are
//! idempotent (`IF NOT EXISTS`), so old databases (created by the legacy
//! CREATE-block) converge by simply recording versions. New tables/columns
//! go here — never ad-hoc DDL elsewhere.
//!
//! Every service runs these as its own least-privilege role, and Postgres
//! checks table ownership for `CREATE INDEX` and `ALTER TABLE` before it looks
//! at `IF NOT EXISTS`. A role that does not own the table therefore fails even
//! when the index or column is already there. The runner below checks the
//! catalog first and skips what exists; what it cannot create it leaves for the
//! table owner's service (see `apply_migrations`). Index and column statements
//! must keep the exact shapes `owned_object` recognises, which a test enforces.

pub const MIGRATIONS: &[(u32, &str, &[&str])] = &[
    (
        1,
        "users",
        &["CREATE TABLE IF NOT EXISTS pinpoint_users (id BIGINT PRIMARY KEY, email TEXT UNIQUE NOT NULL, full_name TEXT NOT NULL, role TEXT NOT NULL, is_active BOOLEAN NOT NULL DEFAULT true, must_change_password BOOLEAN NOT NULL DEFAULT false, password_hash TEXT, totp_secret TEXT, mfa_enabled BOOLEAN NOT NULL DEFAULT false, mfa_last_step BIGINT NOT NULL DEFAULT 0)"],
    ),
    (
        2,
        "friendships",
        &["CREATE TABLE IF NOT EXISTS pinpoint_friendships (id BIGINT PRIMARY KEY, requester_id BIGINT NOT NULL, receiver_id BIGINT NOT NULL, requester_name TEXT, receiver_name TEXT, status TEXT NOT NULL, created_at TEXT, responded_at TEXT)"],
    ),
    (
        3,
        "shares",
        &["CREATE TABLE IF NOT EXISTS pinpoint_shares (id BIGINT PRIMARY KEY, friendship_id BIGINT NOT NULL, owner_id BIGINT NOT NULL, direction TEXT NOT NULL, precision_level TEXT NOT NULL, is_active BOOLEAN NOT NULL DEFAULT true, last_location_update_at TEXT, expires_at TEXT, label TEXT)"],
    ),
    (
        4,
        "locations",
        &["CREATE TABLE IF NOT EXISTS pinpoint_locations (user_id BIGINT PRIMARY KEY, user_name TEXT, latitude DOUBLE PRECISION NOT NULL, longitude DOUBLE PRECISION NOT NULL, precision_level TEXT, updated_at TEXT, accuracy DOUBLE PRECISION)"],
    ),
    (
        5,
        "checkins",
        &["CREATE TABLE IF NOT EXISTS pinpoint_checkins (id BIGINT PRIMARY KEY, user_id BIGINT NOT NULL, user_name TEXT, latitude DOUBLE PRECISION, longitude DOUBLE PRECISION, note TEXT, kind TEXT, created_at TEXT)"],
    ),
    (
        6,
        "emergencies",
        &["CREATE TABLE IF NOT EXISTS pinpoint_emergencies (id BIGINT PRIMARY KEY, user_id BIGINT NOT NULL, user_name TEXT, latitude DOUBLE PRECISION, longitude DOUBLE PRECISION, created_at TEXT, resolved BOOLEAN NOT NULL DEFAULT false)"],
    ),
    (
        7,
        "counters",
        &["CREATE TABLE IF NOT EXISTS pinpoint_counters (id INT PRIMARY KEY CHECK (id = 1), next_user_id BIGINT, next_friendship_id BIGINT, next_share_id BIGINT, next_checkin_id BIGINT, next_emergency_id BIGINT)"],
    ),
    (
        8,
        "state_rollback",
        &["CREATE TABLE IF NOT EXISTS pinpoint_state (id INT PRIMARY KEY CHECK (id = 1), data JSONB NOT NULL)"],
    ),
    (
        9,
        "counters_seed",
        &["INSERT INTO pinpoint_counters (id, next_user_id, next_friendship_id, next_share_id, next_checkin_id, next_emergency_id) VALUES (1, 1, 1, 1, 1, 1) ON CONFLICT (id) DO NOTHING"],
    ),
    (
        10,
        "mfa_columns",
        &[
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS totp_secret TEXT",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS mfa_enabled BOOLEAN NOT NULL DEFAULT false",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS mfa_last_step BIGINT NOT NULL DEFAULT 0",
        ],
    ),
    (
        11,
        "user_id_sequence",
        &[
            "CREATE SEQUENCE IF NOT EXISTS pinpoint_user_id_seq",
            "SELECT setval('pinpoint_user_id_seq', COALESCE((SELECT MAX(id) FROM pinpoint_users), 0) + 1, false)",
            r#"DO $$ BEGIN
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_users') THEN
                       EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE pinpoint_user_id_seq TO pinpoint_users';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_auth') THEN
                       EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE pinpoint_user_id_seq TO pinpoint_auth';
                   END IF;
               END $$"#,
        ],
    ),
    (
        12,
        "user_id_sequence_grant",
        &[r#"DO $$ BEGIN
                   IF to_regclass('pinpoint_user_id_seq') IS NULL THEN
                       EXECUTE 'CREATE SEQUENCE pinpoint_user_id_seq';
                       EXECUTE 'SELECT setval(''pinpoint_user_id_seq'', COALESCE((SELECT MAX(id) FROM pinpoint_users), 0) + 1, false)';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_users') THEN
                       EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE pinpoint_user_id_seq TO pinpoint_users';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_auth') THEN
                       EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE pinpoint_user_id_seq TO pinpoint_auth';
                   END IF;
               END $$"#],
    ),
    (
        13,
        "login_lockout",
        &[
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS failed_login_attempts INT NOT NULL DEFAULT 0",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS locked_until TEXT",
        ],
    ),
    (
        14,
        "auth_methods_and_sessions",
        &[
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS auth_method TEXT NOT NULL DEFAULT 'email'",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS public_key TEXT",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS recovery_code_hash TEXT",
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS identity_subject TEXT",
            "CREATE TABLE IF NOT EXISTS pinpoint_sessions (session_id TEXT PRIMARY KEY, user_id BIGINT NOT NULL, csrf_token TEXT NOT NULL, auth_method TEXT NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now(), last_activity TIMESTAMPTZ NOT NULL DEFAULT now(), mfa_pending BOOLEAN NOT NULL DEFAULT false)",
            "CREATE INDEX IF NOT EXISTS idx_sessions_user ON pinpoint_sessions(user_id)",
        ],
    ),
    (
        15,
        "observability",
        &[
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT now()",
            "CREATE SEQUENCE IF NOT EXISTS pinpoint_report_id_seq",
            "CREATE SEQUENCE IF NOT EXISTS pinpoint_audit_id_seq",
            "CREATE TABLE IF NOT EXISTS pinpoint_diagnostic_reports (id BIGINT PRIMARY KEY, user_id BIGINT, username TEXT, category TEXT NOT NULL, message TEXT NOT NULL, app_version TEXT NOT NULL DEFAULT '', platform TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'open', created_at TIMESTAMPTZ NOT NULL DEFAULT now())",
            "CREATE INDEX IF NOT EXISTS idx_diagnostic_reports_created ON pinpoint_diagnostic_reports(created_at DESC)",
            "CREATE INDEX IF NOT EXISTS idx_diagnostic_reports_status ON pinpoint_diagnostic_reports(status)",
            "CREATE TABLE IF NOT EXISTS pinpoint_admin_audit (id BIGINT PRIMARY KEY, actor_id BIGINT NOT NULL, actor_username TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL, detail TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now())",
            "CREATE INDEX IF NOT EXISTS idx_admin_audit_created ON pinpoint_admin_audit(created_at DESC)",
            "ALTER TABLE pinpoint_counters ADD COLUMN IF NOT EXISTS next_report_id BIGINT DEFAULT 1",
            "ALTER TABLE pinpoint_counters ADD COLUMN IF NOT EXISTS next_audit_id BIGINT DEFAULT 1",
        ],
    ),
    (
        16,
        "daily_trail_and_place_notes",
        &[
            "CREATE TABLE IF NOT EXISTS pinpoint_location_history (id BIGSERIAL PRIMARY KEY, user_id BIGINT NOT NULL, latitude DOUBLE PRECISION NOT NULL, longitude DOUBLE PRECISION NOT NULL, accuracy DOUBLE PRECISION, recorded_at TEXT NOT NULL)",
            "CREATE INDEX IF NOT EXISTS idx_location_history_user_time ON pinpoint_location_history(user_id, recorded_at DESC)",
            "CREATE TABLE IF NOT EXISTS pinpoint_place_notes (id BIGSERIAL PRIMARY KEY, user_id BIGINT NOT NULL, latitude DOUBLE PRECISION NOT NULL, longitude DOUBLE PRECISION NOT NULL, label TEXT NOT NULL DEFAULT '', message TEXT NOT NULL, photo TEXT, created_at TEXT NOT NULL)",
            "CREATE INDEX IF NOT EXISTS idx_place_notes_user_time ON pinpoint_place_notes(user_id, created_at DESC)",
        ],
    ),
    (
        17,
        "e2e_messages",
        &[
            "CREATE TABLE IF NOT EXISTS pinpoint_message_keys (user_id BIGINT PRIMARY KEY, bundle TEXT NOT NULL, updated_at TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS pinpoint_messages (id BIGSERIAL PRIMARY KEY, sender_id BIGINT NOT NULL, recipient_id BIGINT NOT NULL, ephemeral_public_key TEXT NOT NULL, salt_to TEXT NOT NULL, nonce_to TEXT NOT NULL, ciphertext_to TEXT NOT NULL, salt_from TEXT NOT NULL, nonce_from TEXT NOT NULL, ciphertext_from TEXT NOT NULL, signature TEXT NOT NULL, created_at TEXT NOT NULL, read_at TEXT, UNIQUE(signature))",
            "CREATE INDEX IF NOT EXISTS idx_messages_pair_time ON pinpoint_messages(sender_id, recipient_id, created_at DESC)",
            "CREATE INDEX IF NOT EXISTS idx_messages_recipient_unread ON pinpoint_messages(recipient_id, read_at)",
        ],
    ),
    (
        18,
        "oauth_identity_subject",
        &[
            "CREATE UNIQUE INDEX IF NOT EXISTS pinpoint_users_identity_subject_key ON pinpoint_users (identity_subject) WHERE identity_subject IS NOT NULL",
        ],
    ),
    (
        19,
        "usernames",
        &[
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS username TEXT NOT NULL DEFAULT ''",
            "CREATE UNIQUE INDEX IF NOT EXISTS pinpoint_users_username_key ON pinpoint_users (username) WHERE username <> ''",
        ],
    ),
    (
        20,
        "email_changes",
        &[
            "CREATE TABLE IF NOT EXISTS pinpoint_email_changes (user_id BIGINT PRIMARY KEY, new_email TEXT NOT NULL, code_digest TEXT NOT NULL, attempts INT NOT NULL DEFAULT 0, expires_at BIGINT NOT NULL, created_at BIGINT NOT NULL)",
        ],
    ),
    (
        21,
        "account_nonce",
        &[
            // A new account can reuse an id after a database reset. Clients
            // namespace their local encryption keys by this value instead.
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS account_nonce TEXT NOT NULL DEFAULT gen_random_uuid()::text",
            "CREATE UNIQUE INDEX IF NOT EXISTS pinpoint_users_account_nonce_key ON pinpoint_users (account_nonce) WHERE account_nonce <> ''",
        ],
    ),
    (
        22,
        "shared_rate_limits",
        &[
            // Login and registration counters must be shared by every auth
            // replica; a per-process counter doubles the effective limit.
            "CREATE TABLE IF NOT EXISTS pinpoint_rate_limits (bucket_key TEXT PRIMARY KEY, window_start BIGINT NOT NULL, count INT NOT NULL)",
            r#"DO $$ BEGIN
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_auth') THEN
                       EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON pinpoint_rate_limits TO pinpoint_auth';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_users') THEN
                       EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON pinpoint_rate_limits TO pinpoint_users';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_diag') THEN
                       EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON pinpoint_rate_limits TO pinpoint_diag';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_locations') THEN
                       EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON pinpoint_rate_limits TO pinpoint_locations';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_messages') THEN
                       EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON pinpoint_rate_limits TO pinpoint_messages';
                   END IF;
               END $$"#,
        ],
    ),
    (
        23,
        "share_cascade_on_unfriend",
        &[
            // A share belongs to its friendship: removing the friendship removes the share in
            // the same statement, whichever role runs it. Before this the share row could
            // outlive its friendship, and a reload served it again. The DO block changes the
            // constraint only when it is not already a cascade, so a role that does not own
            // the table skips it once the owner has run it.
            r#"DO $$ BEGIN
                   IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_share_friendship' AND confdeltype <> 'c') THEN
                       ALTER TABLE pinpoint_shares DROP CONSTRAINT fk_share_friendship;
                   END IF;
                   IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_share_friendship') THEN
                       ALTER TABLE pinpoint_shares ADD CONSTRAINT fk_share_friendship
                           FOREIGN KEY (friendship_id) REFERENCES pinpoint_friendships(id) ON DELETE CASCADE;
                   END IF;
               END $$"#,
        ],
    ),
    (
        24,
        "admin_reset_pending",
        &[
            // An administrator's temporary password is shown to the person until they
            // change it. The flag is set by the admin reset and cleared by the person's
            // own password change.
            "ALTER TABLE pinpoint_users ADD COLUMN IF NOT EXISTS admin_reset_pending BOOLEAN NOT NULL DEFAULT false",
        ],
    ),
    (
        25,
        "domain_versions",
        &[
            // One version per reloadable domain. A replica reads these before its data and
            // reloads only the domains that moved, instead of every table on each request
            // (audit M2). Writes from any service or from the admin tool bump them the same way.
            "CREATE TABLE IF NOT EXISTS pinpoint_domain_versions (domain TEXT PRIMARY KEY, version BIGINT NOT NULL DEFAULT 0)",
            // The function and each trigger are created only when missing, inside DO blocks, so a
            // role that does not own a table skips them and the table's owner finishes them. The
            // bump runs as the function's owner, so the service roles that write the data need no
            // access to the counters. It names the table through the trigger's own schema, so it
            // does not depend on the search path.
            r#"DO $$ BEGIN
                   -- Created only by the role that owns the version table. A SECURITY DEFINER
                   -- function owned by another role could not write the table, and every write
                   -- to the ten domain tables would then fail.
                   IF NOT EXISTS (SELECT 1 FROM pg_proc WHERE proname = 'pinpoint_bump_domain')
                      AND EXISTS (SELECT 1 FROM pg_class WHERE relname = 'pinpoint_domain_versions' AND pg_get_userbyid(relowner) = current_user) THEN
                       EXECUTE 'CREATE FUNCTION pinpoint_bump_domain() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $fn$ BEGIN EXECUTE format(''UPDATE %I.pinpoint_domain_versions SET version = version + 1 WHERE domain = %L'', TG_TABLE_SCHEMA, TG_ARGV[0]); RETURN NULL; END $fn$';
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_users') THEN
                       CREATE TRIGGER pinpoint_bump_users AFTER INSERT OR UPDATE OR DELETE ON pinpoint_users FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('users');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_friendships') THEN
                       CREATE TRIGGER pinpoint_bump_friendships AFTER INSERT OR UPDATE OR DELETE ON pinpoint_friendships FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('friendships');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_shares') THEN
                       CREATE TRIGGER pinpoint_bump_shares AFTER INSERT OR UPDATE OR DELETE ON pinpoint_shares FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('locations');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_locations') THEN
                       CREATE TRIGGER pinpoint_bump_locations AFTER INSERT OR UPDATE OR DELETE ON pinpoint_locations FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('locations');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_checkins') THEN
                       CREATE TRIGGER pinpoint_bump_checkins AFTER INSERT OR UPDATE OR DELETE ON pinpoint_checkins FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('locations');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_emergencies') THEN
                       CREATE TRIGGER pinpoint_bump_emergencies AFTER INSERT OR UPDATE OR DELETE ON pinpoint_emergencies FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('locations');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_diagnostic_reports') THEN
                       CREATE TRIGGER pinpoint_bump_diagnostic_reports AFTER INSERT OR UPDATE OR DELETE ON pinpoint_diagnostic_reports FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('diagnostics');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_admin_audit') THEN
                       CREATE TRIGGER pinpoint_bump_admin_audit AFTER INSERT OR UPDATE OR DELETE ON pinpoint_admin_audit FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('diagnostics');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_messages') THEN
                       CREATE TRIGGER pinpoint_bump_messages AFTER INSERT OR UPDATE OR DELETE ON pinpoint_messages FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('messages');
                   END IF;
               END $$"#,
            r#"DO $$ BEGIN
                   IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'pinpoint_bump_message_keys') THEN
                       CREATE TRIGGER pinpoint_bump_message_keys AFTER INSERT OR UPDATE OR DELETE ON pinpoint_message_keys FOR EACH STATEMENT EXECUTE FUNCTION pinpoint_bump_domain('messages');
                   END IF;
               END $$"#,
            // Every service role reads the versions to decide what to reload.
            r#"DO $$ BEGIN
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_auth') THEN
                       EXECUTE 'GRANT SELECT ON pinpoint_domain_versions TO pinpoint_auth';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_users') THEN
                       EXECUTE 'GRANT SELECT ON pinpoint_domain_versions TO pinpoint_users';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_diag') THEN
                       EXECUTE 'GRANT SELECT ON pinpoint_domain_versions TO pinpoint_diag';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_locations') THEN
                       EXECUTE 'GRANT SELECT ON pinpoint_domain_versions TO pinpoint_locations';
                   END IF;
                   IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pinpoint_messages') THEN
                       EXECUTE 'GRANT SELECT ON pinpoint_domain_versions TO pinpoint_messages';
                   END IF;
               END $$"#,
            // Seeded last, and only once all ten triggers exist. Without the rows a replica
            // reloads every domain, so a partly applied migration cannot leave stale data.
            r#"DO $$ BEGIN
                   IF (SELECT count(*) FROM pg_trigger WHERE tgname IN ('pinpoint_bump_users', 'pinpoint_bump_friendships', 'pinpoint_bump_shares', 'pinpoint_bump_locations', 'pinpoint_bump_checkins', 'pinpoint_bump_emergencies', 'pinpoint_bump_diagnostic_reports', 'pinpoint_bump_admin_audit', 'pinpoint_bump_messages', 'pinpoint_bump_message_keys')) = 10 THEN
                       INSERT INTO pinpoint_domain_versions (domain, version) VALUES ('users', 0), ('friendships', 0), ('locations', 0), ('diagnostics', 0), ('messages', 0) ON CONFLICT (domain) DO NOTHING;
                   END IF;
               END $$"#,
        ],
    ),
    (
        26,
        "m1_schemas_and_roles",
        &[
            // Pre-flight. Each role must exist: db/init/01-roles.sh creates them on a new volume.
            r#"DO $$ DECLARE r text; BEGIN FOREACH r IN ARRAY ARRAY['pinpoint_migrator','pinpoint_auth','pinpoint_users','pinpoint_locations','pinpoint_messages','pinpoint_diag','pinpoint_admin'] LOOP IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = r) THEN RAISE EXCEPTION 'M1 needs role % (create it in db/init/01-roles.sh)', r USING ERRCODE = 'P0001'; END IF; END LOOP; END $$"#,
            // Pre-flight. The migrator needs CREATE on the database unless the three schemas already exist.
            r#"DO $$ BEGIN IF NOT has_database_privilege(current_user, current_database(), 'CREATE') AND (SELECT count(*) FROM pg_namespace WHERE nspname IN ('auth','app','ops')) < 3 THEN RAISE EXCEPTION 'M1 needs CREATE on database % for %, or the auth, app and ops schemas created first', current_database(), current_user USING ERRCODE = 'P0001'; END IF; END $$"#,
            "CREATE SCHEMA IF NOT EXISTS auth AUTHORIZATION pinpoint_migrator",
            "CREATE SCHEMA IF NOT EXISTS app AUTHORIZATION pinpoint_migrator",
            "CREATE SCHEMA IF NOT EXISTS ops AUTHORIZATION pinpoint_migrator",
            "REVOKE ALL ON SCHEMA auth, app, ops FROM PUBLIC",
            "GRANT USAGE ON SCHEMA auth TO pinpoint_auth, pinpoint_locations, pinpoint_messages, pinpoint_diag, pinpoint_admin",
            "GRANT USAGE ON SCHEMA app TO pinpoint_auth, pinpoint_users, pinpoint_locations, pinpoint_messages, pinpoint_admin",
            "GRANT USAGE ON SCHEMA ops TO pinpoint_diag, pinpoint_admin",
            "GRANT ALL ON SCHEMA auth, app, ops TO pinpoint_migrator",
        ],
    ),
];

/// Serialises migration runs across every service and replica. Without it,
/// ten processes booting together race to create the same index and the losers
/// fail on a catalog unique violation. A transaction-scoped advisory lock is
/// released on commit or rollback; the services' own `persist` locks use the
/// small integers 1 to 8, so this key cannot collide with them.
const MIGRATION_LOCK_KEY: i64 = 0x5049_4E4D_4947_5231;

/// SQLSTATE for "must be owner of table" and "permission denied".
const INSUFFICIENT_PRIVILEGE: &str = "42501";

/// An object a migration statement would create, for statements that
/// Postgres only lets the table owner run.
#[derive(Debug, PartialEq, Eq)]
enum OwnedObject<'a> {
    Index(&'a str),
    Column { table: &'a str, column: &'a str },
}

/// Recognise `CREATE [UNIQUE] INDEX IF NOT EXISTS <name> ON ...` and
/// `ALTER TABLE <table> ADD COLUMN IF NOT EXISTS <column> ...`.
fn owned_object(statement: &str) -> Option<OwnedObject<'_>> {
    let words: Vec<&str> = statement.split_whitespace().collect();
    let at = |start: usize, expected: &[&str]| {
        words.get(start..start + expected.len()).is_some_and(|got| {
            got.iter()
                .zip(expected)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        })
    };
    if at(0, &["CREATE"]) {
        let index = if at(1, &["UNIQUE"]) { 2 } else { 1 };
        if at(index, &["INDEX", "IF", "NOT", "EXISTS"]) {
            return words.get(index + 4).map(|name| OwnedObject::Index(name));
        }
    }
    if at(0, &["ALTER", "TABLE"]) && at(3, &["ADD", "COLUMN", "IF", "NOT", "EXISTS"]) {
        return Some(OwnedObject::Column {
            table: words.get(2)?,
            column: words.get(8)?,
        });
    }
    None
}

/// The schemas the migrator creates and owns in M1. Only the test guard uses it.
#[cfg(test)]
const MIGRATOR_SCHEMAS: [&str; 3] = ["auth", "app", "ops"];

/// Test guard: statements that touch only the migrator's own schemas, which it may run.
/// `public` is refused. The migrator does not own it, and Postgres ignores a GRANT or REVOKE
/// on it without an error, so the change would silently not happen.
#[cfg(test)]
fn migrator_owned_schema(statement: &str) -> bool {
    let s = statement.trim_start();
    // Allowed: the schema is created with the migrator as owner, and nothing else is created.
    if let Some(rest) = s.strip_prefix("CREATE SCHEMA IF NOT EXISTS ") {
        let mut words = rest.split_whitespace();
        return words
            .next()
            .is_some_and(|name| MIGRATOR_SCHEMAS.contains(&name))
            && words.next() == Some("AUTHORIZATION")
            && words.next() == Some("pinpoint_migrator")
            && words.next().is_none();
    }
    // Allowed: a GRANT or REVOKE whose ON SCHEMA list names only the migrator's schemas.
    // Granting to PUBLIC is refused. Revoking from PUBLIC is allowed, since that is the point.
    if !(s.starts_with("GRANT ") || s.starts_with("REVOKE ")) {
        return false;
    }
    if s.starts_with("GRANT ") && s.contains(" TO PUBLIC") {
        return false;
    }
    let Some((_, after)) = s.split_once(" ON SCHEMA ") else {
        return false;
    };
    let Some(end) = [" TO ", " FROM "]
        .iter()
        .filter_map(|marker| after.find(marker))
        .min()
    else {
        return false;
    };
    let names = &after[..end];
    !names.trim().is_empty()
        && names
            .split(',')
            .map(str::trim)
            .all(|name| MIGRATOR_SCHEMAS.contains(&name))
}

/// Whether the object is already in the catalog. The catalog is readable by
/// every role, so this works for roles that do not own the table.
async fn object_exists(conn: &mut sqlx::PgConnection, object: &OwnedObject<'_>) -> bool {
    let found = match object {
        OwnedObject::Index(name) => {
            sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL")
                .bind(*name)
                .fetch_one(&mut *conn)
                .await
        }
        OwnedObject::Column { table, column } => {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid = to_regclass($1) AND attname = $2 AND NOT attisdropped)",
            )
            .bind(*table)
            .bind(*column)
            .fetch_one(&mut *conn)
            .await
        }
    };
    found.unwrap_or(false)
}

fn is_insufficient_privilege(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == INSUFFICIENT_PRIVILEGE)
}

enum Outcome {
    /// Every statement ran or was already satisfied, and the version is recorded.
    Recorded,
    /// Another service recorded it while this one waited for the lock.
    AlreadyRecorded,
    /// Some statements need table ownership this role lacks. What could be done
    /// is kept; the version stays unrecorded so the owner's service finishes it.
    Incomplete,
    Failed,
    /// The pool gave no connection; the later migrations would fail the same way.
    Unavailable,
}

async fn apply_one(pool: &sqlx::PgPool, version: u32, name: &str, statements: &[&str]) -> Outcome {
    use sqlx::Acquire;

    let Ok(mut tx) = pool.begin().await else {
        return Outcome::Unavailable;
    };
    if sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *tx)
        .await
        .is_err()
    {
        let _ = tx.rollback().await;
        return Outcome::Failed;
    }
    let recorded = sqlx::query_scalar::<_, i32>(
        "SELECT version FROM pinpoint_schema_migrations WHERE version = $1",
    )
    .bind(version as i32)
    .fetch_optional(&mut *tx)
    .await;
    if matches!(recorded, Ok(Some(_))) {
        let _ = tx.rollback().await;
        return Outcome::AlreadyRecorded;
    }

    let mut blocked = 0usize;
    for statement in statements {
        if let Some(object) = owned_object(statement) {
            if object_exists(&mut tx, &object).await {
                continue;
            }
        }
        // A savepoint per statement: a refused statement must not abort the
        // rest of the migration.
        let Ok(mut step) = tx.begin().await else {
            let _ = tx.rollback().await;
            return Outcome::Failed;
        };
        match sqlx::query(statement).execute(&mut *step).await {
            Ok(_) => {
                if step.commit().await.is_err() {
                    let _ = tx.rollback().await;
                    return Outcome::Failed;
                }
            }
            Err(error) if is_insufficient_privilege(&error) => {
                tracing::warn!(
                    "migration {version} ({name}): this role may not run `{statement}`: {error}"
                );
                let _ = step.rollback().await;
                blocked += 1;
            }
            Err(error) => {
                tracing::warn!("migration {version} ({name}) failed at `{statement}`: {error}");
                drop(step);
                let _ = tx.rollback().await;
                return Outcome::Failed;
            }
        }
    }

    if blocked > 0 {
        tracing::warn!(
            "migration {version} ({name}) is incomplete: {blocked} statement(s) need privileges this role lacks, usually ownership of a table or sequence. The service whose role owns it finishes the migration on its next boot."
        );
        let _ = tx.commit().await;
        return Outcome::Incomplete;
    }
    let recorded = sqlx::query(
        "INSERT INTO pinpoint_schema_migrations (version, name) VALUES ($1, $2) ON CONFLICT (version) DO NOTHING",
    )
    .bind(version as i32)
    .bind(name)
    .execute(&mut *tx)
    .await;
    if let Err(error) = recorded {
        tracing::warn!("migration {version} ({name}) could not be recorded: {error}");
        let _ = tx.rollback().await;
        return Outcome::Failed;
    }
    if tx.commit().await.is_ok() {
        Outcome::Recorded
    } else {
        Outcome::Failed
    }
}

/// Apply all pending migrations (idempotent, recorded in version table).
///
/// Each service runs this as its own role, so a role that does not own a table
/// cannot always run the DDL for it. Statements whose object already exists are
/// skipped without asking Postgres to check ownership; a statement that is
/// refused for lack of ownership is skipped and the migration is left
/// unrecorded, so the service whose role owns the table completes it. Nothing
/// here stops a service from starting.
pub async fn apply_migrations(pool: &sqlx::PgPool) -> Vec<u32> {
    let _ = sqlx::query(
        "CREATE TABLE IF NOT EXISTS pinpoint_schema_migrations (version INT PRIMARY KEY, name TEXT NOT NULL, applied_at TIMESTAMPTZ NOT NULL DEFAULT now())",
    )
    .execute(pool)
    .await;
    let applied: Vec<(i32,)> = sqlx::query_as("SELECT version FROM pinpoint_schema_migrations")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let done: std::collections::HashSet<i32> = applied.into_iter().map(|(v,)| v).collect();
    let mut newly = Vec::new();
    for (version, name, statements) in MIGRATIONS {
        if done.contains(&(*version as i32)) {
            continue;
        }
        match apply_one(pool, *version, name, statements).await {
            Outcome::Recorded => newly.push(*version),
            Outcome::Unavailable => return newly,
            Outcome::AlreadyRecorded | Outcome::Incomplete | Outcome::Failed => {}
        }
    }
    newly
}

/// The versions the schema is missing: every migration that is not recorded,
/// or every migration when the version table does not exist yet. Read-only, so
/// a service can check the schema without any DDL rights.
pub async fn pending_migrations(pool: &sqlx::PgPool) -> Vec<u32> {
    let recorded: std::collections::HashSet<i32> =
        match sqlx::query_as::<_, (i32,)>("SELECT version FROM pinpoint_schema_migrations")
            .fetch_all(pool)
            .await
        {
            Ok(rows) => rows.into_iter().map(|(version,)| version).collect(),
            Err(_) => std::collections::HashSet::new(),
        };
    MIGRATIONS
        .iter()
        .map(|(version, _, _)| *version)
        .filter(|version| !recorded.contains(&(*version as i32)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{migrator_owned_schema, owned_object, OwnedObject, MIGRATIONS};

    #[test]
    fn observability_migration_is_ordered_and_complete() {
        let (version, _name, statements) = MIGRATIONS
            .iter()
            .find(|(_, name, _)| *name == "observability")
            .expect("migration 15 must exist");
        assert_eq!(*version, 15);
        let sql = statements.join("\n");
        for needle in [
            "pinpoint_diagnostic_reports",
            "pinpoint_admin_audit",
            "created_at",
            "next_report_id",
        ] {
            assert!(sql.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn migration_versions_are_unique_and_sequential() {
        for (index, (version, _, _)) in MIGRATIONS.iter().enumerate() {
            assert_eq!(
                *version as usize,
                index + 1,
                "migration versions must be 1..N"
            );
        }
    }

    #[test]
    fn owned_object_reads_index_and_column_statements() {
        assert_eq!(
            owned_object("CREATE INDEX IF NOT EXISTS idx_a ON t(x)"),
            Some(OwnedObject::Index("idx_a"))
        );
        assert_eq!(
            owned_object("create unique index if not exists idx_b ON t (x) WHERE x <> ''"),
            Some(OwnedObject::Index("idx_b"))
        );
        assert_eq!(
            owned_object("ALTER TABLE t ADD COLUMN IF NOT EXISTS c INT NOT NULL DEFAULT 0"),
            Some(OwnedObject::Column {
                table: "t",
                column: "c"
            })
        );
        assert_eq!(owned_object("CREATE TABLE IF NOT EXISTS t (id INT)"), None);
        assert_eq!(owned_object("CREATE INDEX idx_c ON t(x)"), None);
        assert_eq!(owned_object("ALTER TABLE t DROP COLUMN c"), None);
    }

    /// M1 may touch only the migrator's own schemas. Public and grants to PUBLIC are refused.
    #[test]
    fn migrator_owned_schema_allows_only_its_own_schemas() {
        for allowed in [
            "CREATE SCHEMA IF NOT EXISTS auth AUTHORIZATION pinpoint_migrator",
            "REVOKE ALL ON SCHEMA auth, app, ops FROM PUBLIC",
            "GRANT USAGE ON SCHEMA app TO pinpoint_auth, pinpoint_users",
            "GRANT ALL ON SCHEMA auth, app, ops TO pinpoint_migrator",
        ] {
            assert!(migrator_owned_schema(allowed), "{allowed}");
        }
        for refused in [
            "REVOKE ALL ON SCHEMA public FROM PUBLIC",
            "GRANT USAGE ON SCHEMA public TO pinpoint_auth",
            "GRANT USAGE ON SCHEMA auth, public TO pinpoint_auth",
            "GRANT USAGE ON SCHEMA auth TO PUBLIC",
            "CREATE SCHEMA IF NOT EXISTS public AUTHORIZATION pinpoint_migrator",
            "CREATE SCHEMA IF NOT EXISTS auth",
            "GRANT SELECT ON pinpoint_users TO pinpoint_auth",
        ] {
            assert!(!migrator_owned_schema(refused), "{refused}");
        }
    }

    /// A migration statement a table-less role cannot run must be one the
    /// runner can skip when the object exists. A new bare `ALTER TABLE` or an
    /// index without `IF NOT EXISTS` would fail on every boot of every service
    /// that does not own the table, which is how migrations 16 to 18 broke.
    #[test]
    fn every_migration_statement_is_safe_for_a_role_that_does_not_own_the_table() {
        const SAFE_PREFIXES: [&str; 5] = [
            "CREATE TABLE IF NOT EXISTS ",
            "CREATE SEQUENCE IF NOT EXISTS ",
            "INSERT INTO ",
            "SELECT setval(",
            "DO $$",
        ];
        for (version, _, statements) in MIGRATIONS {
            for statement in *statements {
                let statement = statement.trim_start();
                let guarded = owned_object(statement).is_some();
                let plain = SAFE_PREFIXES
                    .iter()
                    .any(|prefix| statement.starts_with(prefix));
                assert!(
                    guarded || plain || migrator_owned_schema(statement),
                    "migration {version} has a statement the runner cannot make ownership-safe: {statement}"
                );
            }
        }
    }

    /// The docs name the migration range and the crate version; a bump must
    /// update them in the same change.
    #[test]
    fn docs_name_the_latest_migration_and_version() {
        let latest = MIGRATIONS.last().expect("at least one migration").0;
        let range = format!("v1-{latest}");
        for (name, doc) in [
            ("AGENTS.md", include_str!("../../AGENTS.md")),
            (
                "docs/DEPLOYMENT.md",
                include_str!("../../docs/DEPLOYMENT.md"),
            ),
        ] {
            assert!(doc.contains(&range), "{name} must say {range}");
        }
        let plain = format!("migrations 1-{latest}");
        for (name, doc) in [
            ("README.md", include_str!("../../README.md")),
            (
                "docs/ARCHITECTURE.md",
                include_str!("../../docs/ARCHITECTURE.md"),
            ),
        ] {
            assert!(doc.contains(&plain), "{name} must say {plain}");
        }
        let version = env!("CARGO_PKG_VERSION");
        assert!(
            include_str!("../../AGENTS.md").contains(&format!("v{version}")),
            "AGENTS.md must name the crate version v{version}"
        );
    }
}

#[cfg(test)]
mod pg_tests;
