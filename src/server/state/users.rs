//! Users domain: `pinpoint_users` load / persist / direct-SQL mutations.
//!
//! Owner: Auth (`ServiceKind::owns_users`). The users service never
//! persists user rows here — it uses `sql_*` single-row helpers so it
//! cannot clobber credentials written by Auth.

use super::{AppState, Store};
use crate::models::User;

/// Random value for an account created without a database. With Postgres the
/// column default in migration 21 supplies it instead.
fn new_account_nonce() -> String {
    format!("{:032x}", rand::random::<u128>())
}

/// What saving a password change found. Only `Saved` changed anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordSaved {
    /// The new hash is in PostgreSQL and in this replica's memory.
    Saved,
    /// The account no longer holds the hash the request verified.
    Stale,
    /// The account does not exist.
    Missing,
    /// The database write failed; nothing changed.
    Unavailable,
}

/// Replace a stored password hash only if the stored hash and must-change flag still
/// match what the caller verified. Returns false and changes nothing otherwise.
fn swap_password_hash(
    stored_hash: &mut Option<String>,
    must_change: &mut bool,
    verified: (Option<&str>, bool),
    new_hash: String,
) -> bool {
    if stored_hash.as_deref() != verified.0 || *must_change != verified.1 {
        return false;
    }
    *stored_hash = Some(new_hash);
    *must_change = false;
    true
}

/// The columns of `pinpoint_users` that a save writes, for one account. The baseline is the
/// copy this replica last loaded or saved. A later save writes only the columns that differ
/// from it, so a stale copy of an untouched column never overwrites a newer value another
/// replica saved (audit M1).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UserRow {
    email: String,
    full_name: String,
    role: String,
    is_active: bool,
    must_change_password: bool,
    password_hash: Option<String>,
    totp_secret: Option<String>,
    mfa_enabled: bool,
    mfa_last_step: i64,
    failed_login_attempts: i32,
    locked_until: Option<String>,
    auth_method: String,
    public_key: Option<String>,
    identity_subject: Option<String>,
}

impl UserRow {
    pub(crate) fn from_user(u: &User) -> Self {
        Self {
            email: u.email.clone(),
            full_name: u.full_name.clone(),
            role: u.role.clone(),
            is_active: u.is_active,
            must_change_password: u.must_change_password,
            password_hash: u.password_hash.clone(),
            totp_secret: u.totp_secret.clone(),
            mfa_enabled: u.mfa_enabled,
            mfa_last_step: u.mfa_last_step as i64,
            failed_login_attempts: u.failed_login_attempts as i32,
            locked_until: u.locked_until.clone(),
            auth_method: u.auth_method.clone(),
            public_key: u.public_key.clone(),
            identity_subject: u.identity_subject.clone(),
        }
    }
}

/// The names of the columns whose value differs between the baseline and the copy to save.
/// Column names are fixed strings, so they are safe to place in SQL.
pub(crate) fn changed_columns(baseline: &UserRow, now: &UserRow) -> Vec<&'static str> {
    let mut changed = Vec::new();
    if baseline.email != now.email {
        changed.push("email");
    }
    if baseline.full_name != now.full_name {
        changed.push("full_name");
    }
    if baseline.role != now.role {
        changed.push("role");
    }
    if baseline.is_active != now.is_active {
        changed.push("is_active");
    }
    if baseline.must_change_password != now.must_change_password {
        changed.push("must_change_password");
    }
    if baseline.password_hash != now.password_hash {
        changed.push("password_hash");
    }
    if baseline.totp_secret != now.totp_secret {
        changed.push("totp_secret");
    }
    if baseline.mfa_enabled != now.mfa_enabled {
        changed.push("mfa_enabled");
    }
    if baseline.mfa_last_step != now.mfa_last_step {
        changed.push("mfa_last_step");
    }
    if baseline.failed_login_attempts != now.failed_login_attempts {
        changed.push("failed_login_attempts");
    }
    if baseline.locked_until != now.locked_until {
        changed.push("locked_until");
    }
    if baseline.auth_method != now.auth_method {
        changed.push("auth_method");
    }
    if baseline.public_key != now.public_key {
        changed.push("public_key");
    }
    if baseline.identity_subject != now.identity_subject {
        changed.push("identity_subject");
    }
    changed
}

/// Write only `changed` columns of one account, with their values from `row`.
async fn write_changed_columns(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: i64,
    row: &UserRow,
    changed: &[&'static str],
) -> Result<(), sqlx::Error> {
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE pinpoint_users SET ");
    for (index, column) in changed.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*column).push(" = ");
        match *column {
            "email" => {
                query.push_bind(row.email.clone());
            }
            "full_name" => {
                query.push_bind(row.full_name.clone());
            }
            "role" => {
                query.push_bind(row.role.clone());
            }
            "is_active" => {
                query.push_bind(row.is_active);
            }
            "must_change_password" => {
                query.push_bind(row.must_change_password);
            }
            "password_hash" => {
                query.push_bind(row.password_hash.clone());
            }
            "totp_secret" => {
                query.push_bind(row.totp_secret.clone());
            }
            "mfa_enabled" => {
                query.push_bind(row.mfa_enabled);
            }
            "mfa_last_step" => {
                query.push_bind(row.mfa_last_step);
            }
            "failed_login_attempts" => {
                query.push_bind(row.failed_login_attempts);
            }
            "locked_until" => {
                query.push_bind(row.locked_until.clone());
            }
            "auth_method" => {
                query.push_bind(row.auth_method.clone());
            }
            "public_key" => {
                query.push_bind(row.public_key.clone());
            }
            "identity_subject" => {
                query.push_bind(row.identity_subject.clone());
            }
            // Unreachable: `changed_columns` yields only the names above.
            _ => {
                return Err(sqlx::Error::Protocol(format!(
                    "unknown user column {column}"
                )))
            }
        }
    }
    query.push(" WHERE id = ").push_bind(id);
    query.build().execute(&mut **tx).await?;
    Ok(())
}

impl AppState {
    pub(super) async fn load_users(&self, store: &mut Store) -> bool {
        let Some(pool) = &self.pg else {
            return false;
        };
        let sql = if self.owner.may_load_user_secrets() {
            "SELECT id, email, full_name, role, is_active, must_change_password, password_hash, totp_secret, mfa_enabled, mfa_last_step, failed_login_attempts, locked_until, auth_method, public_key, recovery_code_hash, identity_subject FROM pinpoint_users ORDER BY id"
        } else {
            // Services that never check passwords or MFA load NULL for the credential columns.
            "SELECT id, email, full_name, role, is_active, must_change_password, NULL::text AS password_hash, NULL::text AS totp_secret, mfa_enabled, mfa_last_step, failed_login_attempts, locked_until, auth_method, public_key, NULL::text AS recovery_code_hash, NULL::text AS identity_subject FROM pinpoint_users ORDER BY id"
        };
        let rows: Vec<(
            i64,
            String,
            String,
            String,
            bool,
            bool,
            Option<String>,
            Option<String>,
            bool,
            i64,
            i32,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = match sqlx::query_as(sql).fetch_all(pool).await {
            Ok(rows) => rows,
            Err(error) => {
                // A failed read keeps the last good store. An empty table is a valid state
                // (every account erased), and the other domains must still reload from it.
                tracing::warn!("could not load users; keeping the last good store: {error}");
                return false;
            }
        };
        // Chosen usernames live in their own column and load in a separate query,
        // so a database without migration 19 (or without the column grant) still
        // loads every account. Those accounts keep their generated names.
        let chosen: std::collections::HashMap<i64, String> = sqlx::query_as::<_, (i64, String)>(
            "SELECT id, username FROM pinpoint_users WHERE username <> ''",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect();
        // The nonce column arrived in migration 21. Load it separately so a
        // database that has not applied it yet still loads every account.
        let nonces: std::collections::HashMap<i64, String> =
            sqlx::query_as::<_, (i64, String)>("SELECT id, account_nonce FROM pinpoint_users")
                .fetch_all(pool)
                .await
                .unwrap_or_default()
                .into_iter()
                .collect();
        // The admin-reset flag arrived in migration 24. Load it separately so a
        // database that has not applied it yet still loads every account.
        let admin_resets: std::collections::HashMap<i64, bool> =
            sqlx::query_as::<_, (i64, bool)>("SELECT id, admin_reset_pending FROM pinpoint_users")
                .fetch_all(pool)
                .await
                .unwrap_or_default()
                .into_iter()
                .collect();
        let deleted = self
            .deleted_users
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (
            id,
            email,
            full_name,
            role,
            is_active,
            must_change_password,
            password_hash,
            totp_secret,
            mfa_enabled,
            mfa_last_step,
            failed_login_attempts,
            locked_until,
            auth_method,
            public_key,
            recovery_code_hash,
            identity_subject,
        ) in rows
        {
            if deleted.contains(&id) {
                continue;
            }
            store.next_user_id = store.next_user_id.max(id + 1);
            store.users.push(User {
                id,
                username: chosen.get(&id).cloned().unwrap_or_default(),
                account_nonce: nonces.get(&id).cloned().unwrap_or_default(),
                email,
                full_name,
                role,
                is_active,
                must_change_password,
                admin_reset_pending: admin_resets.get(&id).copied().unwrap_or(false),
                password_hash,
                totp_secret,
                mfa_enabled,
                mfa_last_step: mfa_last_step.max(0) as u64,
                failed_login_attempts: failed_login_attempts.max(0) as u32,
                locked_until,
                auth_method,
                public_key,
                recovery_code_hash,
                identity_subject,
            });
        }
        // The baseline for the next save is what this replica has just loaded (audit M1).
        *self
            .persisted_users
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = store
            .users
            .iter()
            .map(|u| (u.id, UserRow::from_user(u)))
            .collect();
        true
    }

    /// Reads the immutable nonce the database assigned to a new account.
    /// Without a database, generates one for the caller to store in memory.
    pub async fn account_nonce_for(&self, id: i64) -> String {
        let Some(pool) = &self.pg else {
            return new_account_nonce();
        };
        sqlx::query_scalar::<_, String>("SELECT account_nonce FROM pinpoint_users WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Saves the users this replica changed. Returns the baseline each saved row becomes once the
    /// transaction commits. An account the baseline already knows is saved column by column, and
    /// only the columns that differ are written (audit M1). An account the baseline does not
    /// know yet is written whole, as before.
    pub(super) async fn persist_users(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        store: &Store,
    ) -> Result<Vec<(i64, UserRow)>, sqlx::Error> {
        if !self.owner.owns_users() {
            return Ok(Vec::new());
        }
        let baseline = self
            .persisted_users
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let mut written = Vec::with_capacity(store.users.len());
        for u in &store.users {
            let row = UserRow::from_user(u);
            match baseline.get(&u.id) {
                Some(known) => {
                    let changed = changed_columns(known, &row);
                    if !changed.is_empty() {
                        write_changed_columns(tx, u.id, &row, &changed).await?;
                    }
                }
                None => {
                    sqlx::query("INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, totp_secret, mfa_enabled, mfa_last_step, failed_login_attempts, locked_until, auth_method, public_key, recovery_code_hash, identity_subject, account_nonce) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17) ON CONFLICT (id) DO UPDATE SET email = EXCLUDED.email, full_name = EXCLUDED.full_name, role = EXCLUDED.role, is_active = EXCLUDED.is_active, must_change_password = EXCLUDED.must_change_password, password_hash = EXCLUDED.password_hash, totp_secret = EXCLUDED.totp_secret, mfa_enabled = EXCLUDED.mfa_enabled, mfa_last_step = EXCLUDED.mfa_last_step, failed_login_attempts = EXCLUDED.failed_login_attempts, locked_until = EXCLUDED.locked_until, auth_method = EXCLUDED.auth_method, public_key = EXCLUDED.public_key, identity_subject = EXCLUDED.identity_subject")
                .bind(u.id).bind(&u.email).bind(&u.full_name).bind(&u.role).bind(u.is_active).bind(u.must_change_password).bind(&u.password_hash).bind(&u.totp_secret).bind(u.mfa_enabled).bind(u.mfa_last_step as i64).bind(u.failed_login_attempts as i32).bind(&u.locked_until).bind(&u.auth_method).bind(&u.public_key).bind(&u.recovery_code_hash).bind(&u.identity_subject).bind(&u.account_nonce)
                .execute(&mut **tx)
                .await?;
                }
            }
            written.push((u.id, row));
        }
        // NOTE: no delete-missing for users. Two services write this table
        // (Auth upserts here, Users inserts via direct SQL); a stale Auth
        // snapshot must never erase a user the Users service just created.
        // Deletions are explicit (`sql_delete_user` + handler retain) only.
        // Keep the sequence ahead of every id this tick wrote, so the next
        // `sql_insert_user` (NEXTVAL) can never collide with a persisted id.
        // The sequence only exists after migration 11/12. Guard the lookup so
        // a database that skipped those migrations still persists every other
        // table in this transaction instead of aborting on a missing relation.
        sqlx::query(
            r#"DO $$ BEGIN
                   IF to_regclass('pinpoint_user_id_seq') IS NOT NULL THEN
                       EXECUTE 'SELECT setval(''pinpoint_user_id_seq'', GREATEST((SELECT COALESCE(MAX(id), 0) + 1 FROM pinpoint_users), (SELECT last_value FROM pinpoint_user_id_seq) + 1), false)';
                   END IF;
               END $$"#,
        )
        .execute(&mut **tx)
        .await?;
        Ok(written)
    }

    /// Direct user insert for the users service (Auth owns `pinpoint_users`
    /// for persist upserts, so the users service must upsert single rows —
    /// never delete+rewrite — to avoid clobbering credentials written by Auth).
    /// Ids come from the `pinpoint_user_id_seq` sequence (migration v11):
    /// concurrent replicas can never pick the same id, unlike the old
    /// `MAX(id)+1` race. Uses the in-memory counter only when no database is
    /// configured; a configured database that cannot persist the row returns an
    /// error so the caller never acknowledges a memory-only account.
    pub async fn sql_insert_user(
        &self,
        email: &str,
        full_name: &str,
        role: &str,
        password_hash: Option<&str>,
        must_change_password: bool,
    ) -> Result<i64, String> {
        if let Some(pool) = &self.pg {
            let row: Option<(i64,)> = sqlx::query_as(
                "INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, auth_method, public_key, recovery_code_hash, identity_subject) VALUES (NEXTVAL('pinpoint_user_id_seq'), $1, $2, $3, true, $4, $5, 'email', NULL, NULL, NULL) RETURNING id",
            )
            .bind(email)
            .bind(full_name)
            .bind(role)
            .bind(must_change_password)
            .bind(password_hash)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            if let Some((id,)) = row {
                return Ok(id);
            }
            // Migration 11/12 can be skipped when the service roles do not
            // exist, leaving no sequence. Persist the row anyway with the next
            // free id so the account never lives only in memory.
            let row: Option<(i64,)> = sqlx::query_as(
                "INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, auth_method, public_key, recovery_code_hash, identity_subject) VALUES ((SELECT COALESCE(MAX(id), 0) + 1 FROM pinpoint_users), $1, $2, $3, true, $4, $5, 'email', NULL, NULL, NULL) RETURNING id",
            )
            .bind(email)
            .bind(full_name)
            .bind(role)
            .bind(must_change_password)
            .bind(password_hash)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            if let Some((id,)) = row {
                return Ok(id);
            }
            return Err("user insert failed".to_string());
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = store.next_user_id;
        store.next_user_id += 1;
        Ok(id)
    }

    /// Registration wrapper: self-created accounts never start flagged for a
    /// password change, but still fail closed when Postgres is configured and
    /// the row cannot be written.
    pub async fn sql_insert_user_strict(
        &self,
        email: &str,
        full_name: &str,
        role: &str,
        password_hash: Option<&str>,
    ) -> Result<i64, String> {
        self.sql_insert_user(email, full_name, role, password_hash, false)
            .await
    }

    /// OAuth account insert: no password, `identity_subject` bound to the
    /// provider subject. Fails closed when a configured database cannot write
    /// the row, so an OAuth session never points at a memory-only account.
    pub async fn sql_insert_oauth_user(
        &self,
        email: &str,
        full_name: &str,
        auth_method: &str,
        identity_subject: &str,
    ) -> Result<i64, String> {
        if let Some(pool) = &self.pg {
            let row: Option<(i64,)> = sqlx::query_as(
                "INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, auth_method, public_key, recovery_code_hash, identity_subject) VALUES (NEXTVAL('pinpoint_user_id_seq'), $1, $2, 'resident', true, false, NULL, $3, NULL, NULL, $4) RETURNING id",
            )
            .bind(email)
            .bind(full_name)
            .bind(auth_method)
            .bind(identity_subject)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            if let Some((id,)) = row {
                return Ok(id);
            }
            let row: Option<(i64,)> = sqlx::query_as(
                "INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, auth_method, public_key, recovery_code_hash, identity_subject) VALUES ((SELECT COALESCE(MAX(id), 0) + 1 FROM pinpoint_users), $1, $2, 'resident', true, false, NULL, $3, NULL, NULL, $4) RETURNING id",
            )
            .bind(email)
            .bind(full_name)
            .bind(auth_method)
            .bind(identity_subject)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            if let Some((id,)) = row {
                return Ok(id);
            }
            return Err("oauth user insert failed".to_string());
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = store.next_user_id;
        store.next_user_id += 1;
        Ok(id)
    }

    /// Inserts an anonymous account and returns its id. The row must exist
    /// before a session is created for it, so a session never points at an
    /// account Postgres does not hold. Without a database the in-memory counter
    /// allocates the id.
    pub async fn sql_insert_anonymous_user(
        &self,
        full_name: &str,
        public_key: Option<&str>,
        recovery_code_hash: &str,
    ) -> Result<i64, String> {
        let Some(pool) = &self.pg else {
            let mut store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let id = store.next_user_id;
            store.next_user_id += 1;
            return Ok(id);
        };
        let row: Option<(i64,)> = sqlx::query_as(
            "WITH next AS (SELECT NEXTVAL('pinpoint_user_id_seq') AS id) \
             INSERT INTO pinpoint_users (id, email, full_name, role, is_active, must_change_password, password_hash, auth_method, public_key, recovery_code_hash, identity_subject) \
             SELECT id, 'anon-' || id || '@device.pinpoint.invalid', $1, 'resident', true, false, NULL, 'anonymous', $2, $3, NULL FROM next RETURNING id",
        )
        .bind(full_name)
        .bind(public_key)
        .bind(recovery_code_hash)
        .fetch_optional(pool)
        .await
        .map_err(|e| format!("anonymous user insert failed: {e}"))?;
        row.map(|(id,)| id)
            .ok_or_else(|| "anonymous user insert failed".to_string())
    }

    /// Replaces an anonymous account's recovery code only while the old one is
    /// still current. `Ok(false)` means the old code was already used. Without a
    /// database this succeeds, because the in-memory store is the record.
    pub async fn sql_rotate_recovery_code(
        &self,
        id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> Result<bool, String> {
        let Some(pool) = &self.pg else {
            return Ok(true);
        };
        sqlx::query(
            "UPDATE pinpoint_users SET recovery_code_hash = $3 WHERE id = $1 AND recovery_code_hash = $2",
        )
        .bind(id)
        .bind(old_hash)
        .bind(new_hash)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() == 1)
        .map_err(|e| format!("recovery code update failed: {e}"))
    }

    /// Stores a username the user chose. `Taken` when another account holds it
    /// (the unique index also decides races between replicas). `Unavailable`
    /// when a configured database cannot write it. Without a database the
    /// in-memory store is the record, so this succeeds.
    pub async fn sql_set_username(
        &self,
        id: i64,
        username: &str,
    ) -> Result<(), crate::server::usernames::SaveError> {
        use crate::server::usernames::SaveError;
        let Some(pool) = &self.pg else {
            return Ok(());
        };
        match sqlx::query("UPDATE pinpoint_users SET username=$2 WHERE id=$1")
            .bind(id)
            .bind(username)
            .execute(pool)
            .await
        {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505") => {
                Err(SaveError::Taken)
            }
            Err(_) => Err(SaveError::Unavailable),
        }
    }

    /// Gives a new account its random handle and stores it. The unique index on
    /// the username column settles races between replicas, and a candidate that
    /// is already taken in memory is skipped. Returns "" when no handle could be
    /// stored; the account then keeps the name derived from its id, as before.
    pub async fn new_account_handle(&self, id: i64) -> String {
        let taken: std::collections::HashSet<String> = {
            let store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            store
                .users
                .iter()
                .map(|u| crate::server::usernames::effective(u).to_ascii_lowercase())
                .collect()
        };
        for _ in 0..8 {
            let candidate = crate::server::usernames::new_handle();
            if taken.contains(&candidate) {
                continue;
            }
            match self.sql_set_username(id, &candidate).await {
                Ok(()) => return candidate,
                Err(crate::server::usernames::SaveError::Taken) => continue,
                Err(crate::server::usernames::SaveError::Unavailable) => break,
            }
        }
        tracing::warn!(
            account = id,
            "no random handle could be stored; the account keeps its generated name"
        );
        String::new()
    }

    /// Save an admin's profile, role, activity and rotation changes in one statement,
    /// so they land together or not at all. `None` leaves a field as it is. Returns
    /// `false` when the row could not be written. In-memory mode has no row to write,
    /// so it reports success.
    pub async fn sql_update_user(
        &self,
        id: i64,
        full_name: Option<&str>,
        role: Option<&str>,
        is_active: Option<bool>,
        must_change_password: Option<bool>,
    ) -> bool {
        let Some(pool) = &self.pg else { return true };
        sqlx::query(
            "UPDATE pinpoint_users SET \
                full_name = COALESCE($2, full_name), \
                role = COALESCE($3, role), \
                is_active = COALESCE($4, is_active), \
                must_change_password = COALESCE($5, must_change_password) \
             WHERE id = $1",
        )
        .bind(id)
        .bind(full_name)
        .bind(role)
        .bind(is_active)
        .bind(must_change_password)
        .execute(pool)
        .await
        .map(|_| true)
        .unwrap_or_else(|error| {
            tracing::error!(%error, "could not save an account update in PostgreSQL");
            false
        })
    }

    /// Whether an account may keep using a session: its cached row when this
    /// replica has one, otherwise Postgres (an account created moments ago by
    /// another service is not in this replica's periodic snapshot yet). An
    /// unknown or unreadable account fails closed.
    pub async fn account_is_active(&self, id: i64) -> bool {
        let cached = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .find_user_by_id(id)
            .map(|u| u.is_active);
        match cached {
            Some(active) => active,
            None => self.sql_user_is_active(id).await.unwrap_or(false),
        }
    }

    /// Whether the account is active, read from Postgres. `None` without a
    /// database, when there is no such row, or when the read fails.
    async fn sql_user_is_active(&self, id: i64) -> Option<bool> {
        let pool = self.pg.as_ref()?;
        sqlx::query_scalar::<_, bool>("SELECT is_active FROM pinpoint_users WHERE id=$1")
            .bind(id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
    }

    /// TOTP state of one user as Postgres holds it: `(secret, enabled, last_step)`.
    /// `None` without a database, or when the row cannot be read.
    pub async fn sql_load_mfa(&self, id: i64) -> Option<(Option<String>, bool, u64)> {
        let pool = self.pg.as_ref()?;
        let row: Option<(Option<String>, bool, i64)> = sqlx::query_as(
            "SELECT totp_secret, mfa_enabled, mfa_last_step FROM pinpoint_users WHERE id=$1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()?;
        row.map(|(secret, enabled, step)| (secret, enabled, step.max(0) as u64))
    }

    /// Stores a fresh enrolment secret, not yet enabled. Returns false when a
    /// configured database cannot write it.
    pub async fn sql_set_totp_secret(&self, id: i64, secret: &str) -> bool {
        let Some(pool) = &self.pg else {
            return true;
        };
        sqlx::query(
            "UPDATE pinpoint_users SET totp_secret=$2, mfa_enabled=false, mfa_last_step=0 WHERE id=$1",
        )
        .bind(id)
        .bind(secret)
        .execute(pool)
        .await
        .is_ok()
    }

    /// Accepts a TOTP step once. Returns true only when this call moved
    /// `mfa_last_step` forward, so a code cannot be replayed on another replica.
    /// `enable` also turns MFA on (enrolment). Without a database this is true.
    pub async fn sql_accept_totp_step(&self, id: i64, step: u64, enable: bool) -> bool {
        let Some(pool) = &self.pg else {
            return true;
        };
        sqlx::query(
            "UPDATE pinpoint_users SET mfa_last_step=$2, mfa_enabled=(mfa_enabled OR $3) \
             WHERE id=$1 AND mfa_last_step < $2 AND totp_secret IS NOT NULL",
        )
        .bind(id)
        .bind(step as i64)
        .bind(enable)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() == 1)
        .unwrap_or(false)
    }

    /// Removes the TOTP secret and turns MFA off. Returns false when a configured
    /// database cannot write it.
    pub async fn sql_clear_totp(&self, id: i64) -> bool {
        let Some(pool) = &self.pg else {
            return true;
        };
        sqlx::query(
            "UPDATE pinpoint_users SET totp_secret=NULL, mfa_enabled=false, mfa_last_step=0 WHERE id=$1",
        )
        .bind(id)
        .execute(pool)
        .await
        .is_ok()
    }

    /// Admin-issued temporary password: replace the hash, force a rotation at
    /// next sign-in, clear lockout, and optionally clear MFA. Returns false
    /// when a configured database cannot write the row.
    pub async fn sql_reset_user_auth(&self, id: i64, password_hash: &str, reset_mfa: bool) -> bool {
        let Some(pool) = &self.pg else {
            return true;
        };
        sqlx::query(
            "UPDATE pinpoint_users SET password_hash=$2, must_change_password=true, admin_reset_pending=true, failed_login_attempts=0, locked_until=NULL, totp_secret=CASE WHEN $3 THEN NULL ELSE totp_secret END, mfa_enabled=CASE WHEN $3 THEN false ELSE mfa_enabled END, mfa_last_step=CASE WHEN $3 THEN 0 ELSE mfa_last_step END WHERE id=$1",
        )
        .bind(id)
        .bind(password_hash)
        .bind(reset_mfa)
        .execute(pool)
        .await
        .is_ok()
    }

    /// Save a self-service or forced password change: PostgreSQL first (a compare-and-set
    /// on the hash the request verified), then this replica's memory. See `PasswordSaved`.
    pub async fn change_password_hash(
        &self,
        id: i64,
        verified: (Option<&str>, bool),
        new_hash: String,
    ) -> PasswordSaved {
        let (verified_hash, verified_must_change) = verified;
        let present = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .users
            .iter()
            .any(|u| u.id == id);
        if !present {
            return PasswordSaved::Missing;
        }
        match self
            .sql_set_password_hash(id, verified_hash, &new_hash)
            .await
        {
            Ok(true) => {}
            Ok(false) => return PasswordSaved::Stale,
            Err(error) => {
                tracing::error!(%error, "sign-in change could not be saved");
                return PasswordSaved::Unavailable;
            }
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(user) = store.users.iter_mut().find(|u| u.id == id) else {
            return PasswordSaved::Missing;
        };
        if swap_password_hash(
            &mut user.password_hash,
            &mut user.must_change_password,
            (verified_hash, verified_must_change),
            new_hash,
        ) {
            // The person chose their own password, so the admin-reset notice ends.
            user.admin_reset_pending = false;
            PasswordSaved::Saved
        } else {
            PasswordSaved::Stale
        }
    }

    /// Self-service or forced password change. The row is written only while it still
    /// holds the hash the request verified (`verified`, `None` when there was none), so
    /// two changes racing each other cannot both land. `Ok(false)` means the row has
    /// moved on; `Err` means the write failed and nothing changed. In-memory mode has no
    /// row to write, so it reports success.
    pub async fn sql_set_password_hash(
        &self,
        id: i64,
        verified: Option<&str>,
        new_hash: &str,
    ) -> Result<bool, sqlx::Error> {
        let Some(pool) = &self.pg else {
            return Ok(true);
        };
        let result = sqlx::query(
            "UPDATE pinpoint_users SET password_hash=$3, must_change_password=false, admin_reset_pending=false              WHERE id=$1 AND password_hash IS NOT DISTINCT FROM $2",
        )
        .bind(id)
        .bind(verified)
        .bind(new_hash)
        .execute(pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    /// Direct user delete; no-op in in-memory mode (store handles it).
    ///
    /// Delete the account row and every row that references it, in one transaction.
    /// The account row is locked first, so a child row that another service is
    /// inserting cannot appear after the cleanup has looked. Each statement runs in
    /// a savepoint: a restricted role or an append-only table must never abort the
    /// rest of the cleanup. Failures are logged by domain only (never credentials or
    /// coordinates). If the user row still cannot be removed, its personal fields are
    /// scrubbed and the account is disabled instead.
    pub async fn sql_delete_user(&self, id: i64) {
        // Tombstone first: a persist that snapshotted the store just before
        // this call must not upsert the account back afterwards.
        self.deleted_users
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id);
        let Some(pool) = &self.pg else { return };
        let mut tx = match pool.begin().await {
            Ok(tx) => tx,
            Err(error) => {
                tracing::warn!("delete user {id}: could not start the cleanup: {error}");
                return;
            }
        };
        // Lock the account row before any child row goes. A child insert from another
        // service (a location publish, a share) takes a key-share lock on this row
        // through its foreign key, so it waits here and then fails once the row is gone.
        if let Err(error) = sqlx::query("SELECT id FROM pinpoint_users WHERE id=$1 FOR UPDATE")
            .bind(id)
            .execute(&mut *tx)
            .await
        {
            tracing::warn!("delete user {id}: could not lock the account row: {error}");
            return;
        }
        let statements = [
            // Shares owned by the user, or attached to a friendship involving
            // the user, must go before the friendship/user rows.
            ("shares", "DELETE FROM pinpoint_shares WHERE owner_id=$1 OR friendship_id IN (SELECT id FROM pinpoint_friendships WHERE requester_id=$1 OR receiver_id=$1)"),
            ("friendships", "DELETE FROM pinpoint_friendships WHERE requester_id=$1 OR receiver_id=$1"),
            ("locations", "DELETE FROM pinpoint_locations WHERE user_id=$1"),
            ("check-ins", "DELETE FROM pinpoint_checkins WHERE user_id=$1"),
            ("emergencies", "DELETE FROM pinpoint_emergencies WHERE user_id=$1"),
            ("location-history", "DELETE FROM pinpoint_location_history WHERE user_id=$1"),
            ("place-notes", "DELETE FROM pinpoint_place_notes WHERE user_id=$1"),
            ("routes", "DELETE FROM pinpoint_routes WHERE user_id=$1"),
            ("messages", "DELETE FROM pinpoint_messages WHERE sender_id=$1 OR recipient_id=$1"),
            ("message-keys", "DELETE FROM pinpoint_message_keys WHERE user_id=$1"),
            ("diagnostic-reports", "DELETE FROM pinpoint_diagnostic_reports WHERE user_id=$1"),
            ("sessions", "DELETE FROM pinpoint_sessions WHERE user_id=$1"),
            ("email-changes", "DELETE FROM pinpoint_email_changes WHERE user_id=$1"),
            ("admin-audit", "DELETE FROM pinpoint_admin_audit WHERE actor_id=$1"),
            // The JSONB rollback snapshot can predate normalized deletes; drop
            // it so a restart cannot restore the erased account.
            ("rollback-snapshot", "DELETE FROM pinpoint_state WHERE id=1"),
            ("user", "DELETE FROM pinpoint_users WHERE id=$1"),
        ];
        for (domain, statement) in statements {
            match in_savepoint(&mut tx, sqlx::query(statement).bind(id)).await {
                Ok(rows) if rows > 0 => {
                    tracing::info!("delete user {id}: {domain} rows={rows}");
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!("delete user {id}: {domain} cleanup failed: {error}");
                    // Least-privilege roles may hold UPDATE but not DELETE.
                    let fallback = match domain {
                        "sessions" => Some(
                            "UPDATE pinpoint_sessions SET last_activity = to_timestamp(0) WHERE user_id=$1",
                        ),
                        "diagnostic-reports" => Some(
                            "UPDATE pinpoint_diagnostic_reports SET user_id=NULL, username=NULL WHERE user_id=$1",
                        ),
                        "admin-audit" => Some(
                            "UPDATE pinpoint_admin_audit SET actor_id=0, actor_username='deleted', detail=NULL WHERE actor_id=$1",
                        ),
                        "user" => Some(
                            "UPDATE pinpoint_users SET email=concat('deleted-', id, '@erased.invalid'), full_name='Deleted user', username='', role='resident', is_active=false, must_change_password=false, password_hash=NULL, totp_secret=NULL, mfa_enabled=false, mfa_last_step=0, failed_login_attempts=0, locked_until=NULL, auth_method='deleted', public_key=NULL, recovery_code_hash=NULL, identity_subject=NULL WHERE id=$1",
                        ),
                        _ => None,
                    };
                    if let Some(fallback) = fallback {
                        match in_savepoint(&mut tx, sqlx::query(fallback).bind(id)).await {
                            Ok(rows) => {
                                tracing::info!("delete user {id}: {domain} fallback rows={rows}")
                            }
                            Err(error) => {
                                tracing::warn!(
                                    "delete user {id}: {domain} fallback failed: {error}"
                                )
                            }
                        }
                    }
                }
            }
        }
        // Shared rate-limit counters for the account. The keys are digests, so the rows
        // are found by key rather than by a join.
        let [write_key, message_key, mfa_key, sign_in_key] = self.account_rate_keys(id);
        let limits = sqlx::query(
            "DELETE FROM pinpoint_rate_limits WHERE bucket_key = $1 OR bucket_key = $2 OR bucket_key = $3 OR bucket_key = $4",
        )
        .bind(write_key)
        .bind(message_key)
        .bind(mfa_key)
        .bind(sign_in_key);
        match in_savepoint(&mut tx, limits).await {
            Ok(rows) if rows > 0 => tracing::info!("delete user {id}: rate-limits rows={rows}"),
            Ok(_) => {}
            Err(error) => tracing::warn!("delete user {id}: rate-limits cleanup failed: {error}"),
        }
        match sqlx::query_as::<_, (i64,)>("SELECT id FROM pinpoint_users WHERE id=$1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(_)) => tracing::warn!("delete user {id}: user row retained after scrub"),
            Ok(None) => {}
            Err(error) => tracing::warn!("delete user {id}: verification failed: {error}"),
        }
        if let Err(error) = tx.commit().await {
            tracing::warn!("delete user {id}: the cleanup did not commit: {error}");
        }
    }

    /// Erase an account everywhere: the in-memory rows ([`Store::erase_users`]),
    /// every session, and the Postgres rows ([`AppState::sql_delete_user`]).
    /// Admin removal and self-service deletion both end here, so an erased
    /// account leaves the same things behind however it was deleted.
    ///
    /// Returns the account's public handle for the admin audit trail (never its
    /// email or legal name), or `None` when no such account exists.
    pub async fn erase_account(&self, id: i64) -> Option<String> {
        let handle = {
            let mut store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let handle = crate::server::usernames::effective(store.find_user_by_id(id)?);
            store.erase_users(&std::collections::HashSet::from([id]));
            handle
        };
        self.delete_user_sessions(id).await;
        self.sql_delete_user(id).await;
        Some(handle)
    }
}

/// Run one statement in a savepoint. A failure undoes that statement only, so the rest
/// of the account cleanup still runs and the outer transaction stays usable.
async fn in_savepoint(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    query: sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments>,
) -> Result<u64, sqlx::Error> {
    use sqlx::Acquire as _;
    let mut step = tx.begin().await?;
    match query.execute(&mut *step).await {
        Ok(result) => {
            step.commit().await?;
            Ok(result.rows_affected())
        }
        Err(error) => {
            let _ = step.rollback().await;
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: i64, username: &str) -> User {
        User {
            id,
            username: username.into(),
            account_nonce: String::new(),
            email: format!("user{id}@example.invalid"),
            full_name: format!("User {id}"),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".into(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
            admin_reset_pending: false,
        }
    }

    #[test]
    fn erasing_an_account_revokes_its_sessions_and_tombstones_the_id() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            state
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .users = vec![user(1, ""), user(2, "river-fox")];
            let (gone, _) = state.create_session(2, "email", false).await;
            let (kept, _) = state.create_session(1, "email", false).await;

            let handle = state.erase_account(2).await;

            assert_eq!(
                handle.as_deref(),
                Some("river-fox"),
                "the audit trail gets the handle, never the email or name"
            );
            assert!(state.get_session(&gone).await.is_none());
            assert!(
                state.get_session(&kept).await.is_some(),
                "other accounts keep their sessions"
            );
            assert!(state
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .find_user_by_id(2)
                .is_none());
            assert!(
                state
                    .deleted_users
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains(&2),
                "a stale snapshot must not write the account back"
            );
        });
    }

    #[test]
    fn erasing_an_account_that_does_not_exist_changes_nothing() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            state
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .users = vec![user(1, "")];
            let (sid, _) = state.create_session(1, "email", false).await;

            assert_eq!(state.erase_account(99).await, None);

            assert!(state.get_session(&sid).await.is_some());
            assert!(state
                .deleted_users
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_empty());
        });
    }

    #[test]
    fn an_unknown_account_is_not_active() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            {
                let mut store = state
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                store.users = vec![user(1, "")];
                let mut off = user(2, "");
                off.is_active = false;
                store.users.push(off);
            }
            assert!(state.account_is_active(1).await);
            assert!(!state.account_is_active(2).await, "deactivated");
            assert!(
                !state.account_is_active(3).await,
                "an account no replica knows fails closed"
            );
        });
    }

    #[test]
    fn password_swap_only_happens_when_the_verified_state_still_holds() {
        let mut hash = Some("old".to_string());
        let mut must_change = false;
        assert!(swap_password_hash(
            &mut hash,
            &mut must_change,
            (Some("old"), false),
            "new".to_string()
        ));
        assert_eq!(hash.as_deref(), Some("new"));
        assert!(!must_change);

        // Another request replaced the hash while this one was hashing: refuse.
        let mut hash = Some("other".to_string());
        assert!(!swap_password_hash(
            &mut hash,
            &mut must_change,
            (Some("old"), false),
            "new".to_string()
        ));
        assert_eq!(hash.as_deref(), Some("other"));

        // A must-change flag set after verification also blocks the swap.
        let mut hash = Some("old".to_string());
        let mut must_change = true;
        assert!(!swap_password_hash(
            &mut hash,
            &mut must_change,
            (Some("old"), false),
            "new".to_string()
        ));
        assert!(must_change);
        assert_eq!(hash.as_deref(), Some("old"));
    }

    fn row() -> UserRow {
        UserRow {
            email: "saver@example.invalid".into(),
            full_name: "Saver".into(),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: Some("hash-1".into()),
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".into(),
            public_key: None,
            identity_subject: None,
        }
    }

    #[test]
    fn an_unchanged_row_writes_nothing() {
        assert!(changed_columns(&row(), &row()).is_empty());
    }

    #[test]
    fn only_the_columns_that_differ_are_written() {
        let mut now = row();
        now.is_active = false;
        assert_eq!(changed_columns(&row(), &now), vec!["is_active"]);
    }

    /// Audit M1: replica A holds an older copy of the password. Replica B changed the password
    /// in the database meanwhile. When A deactivates the account, A must not write the old hash
    /// back, because it never changed that column.
    #[test]
    fn a_stale_copy_cannot_write_back_a_password_it_did_not_change() {
        let baseline = row();
        let mut a_now = row();
        a_now.is_active = false;
        let changed = changed_columns(&baseline, &a_now);
        assert_eq!(changed, vec!["is_active"]);
        assert!(!changed.contains(&"password_hash"));
    }

    #[test]
    fn a_new_password_is_written_when_this_replica_set_it() {
        let mut now = row();
        now.password_hash = Some("hash-2".into());
        assert_eq!(changed_columns(&row(), &now), vec!["password_hash"]);
    }
}
