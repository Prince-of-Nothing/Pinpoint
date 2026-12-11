//! Email-change state: the pending code and the Postgres write of a verified
//! address. Owned by Auth, which also persists `email`.
//!
//! Times are unix seconds. Without a database none of these writes succeed,
//! so the flow refuses instead of confirming a code it cannot keep.

use super::AppState;
use crate::server::usernames::SaveError;

/// A code waiting to be confirmed.
#[derive(Debug, Clone)]
pub struct PendingEmailChange {
    pub new_email: String,
    pub code_digest: String,
    pub attempts: i32,
    pub expires_at: i64,
    pub created_at: i64,
}

impl AppState {
    /// Stores the pending change, replacing any earlier one for the user.
    /// `false` without a database or when the write fails.
    pub async fn sql_begin_email_change(
        &self,
        user_id: i64,
        new_email: &str,
        code_digest: &str,
        expires_at: i64,
        created_at: i64,
    ) -> bool {
        let Some(pool) = &self.pg else {
            return false;
        };
        sqlx::query(
            "INSERT INTO pinpoint_email_changes (user_id, new_email, code_digest, attempts, expires_at, created_at) \
             VALUES ($1, $2, $3, 0, $4, $5) \
             ON CONFLICT (user_id) DO UPDATE SET new_email = EXCLUDED.new_email, \
             code_digest = EXCLUDED.code_digest, attempts = 0, \
             expires_at = EXCLUDED.expires_at, created_at = EXCLUDED.created_at",
        )
        .bind(user_id)
        .bind(new_email)
        .bind(code_digest)
        .bind(expires_at)
        .bind(created_at)
        .execute(pool)
        .await
        .is_ok()
    }

    /// The change waiting for `user_id`, if any.
    pub async fn sql_pending_email_change(&self, user_id: i64) -> Option<PendingEmailChange> {
        let pool = self.pg.as_ref()?;
        let row: Option<(String, String, i32, i64, i64)> = sqlx::query_as(
            "SELECT new_email, code_digest, attempts, expires_at, created_at \
             FROM pinpoint_email_changes WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .ok()?;
        row.map(
            |(new_email, code_digest, attempts, expires_at, created_at)| PendingEmailChange {
                new_email,
                code_digest,
                attempts,
                expires_at,
                created_at,
            },
        )
    }

    /// Counts one wrong code, so a code cannot be guessed without limit.
    pub async fn sql_record_wrong_email_code(&self, user_id: i64) {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query(
                "UPDATE pinpoint_email_changes SET attempts = attempts + 1 WHERE user_id = $1",
            )
            .bind(user_id)
            .execute(pool)
            .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
    }

    /// Removes the pending change once its address is in use.
    pub async fn sql_clear_email_change(&self, user_id: i64) {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query("DELETE FROM pinpoint_email_changes WHERE user_id = $1")
                .bind(user_id)
                .execute(pool)
                .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
    }

    /// The change waiting for `user_id`, as stored. The handler decides whether its code is
    /// still live.
    pub async fn waiting_email_change(&self, user_id: i64) -> Option<PendingEmailChange> {
        self.sql_pending_email_change(user_id).await
    }

    /// The account asked to cancel its waiting change. The row stays, so the wait before the
    /// next code still counts from this request.
    pub async fn cancel_email_change(&self, user_id: i64) {
        self.sql_expire_email_change(user_id).await;
    }

    /// Ends the code waiting for `user_id` (expired, cancelled, failed or refused) but keeps
    /// the row. Its `created_at` still runs the wait before the next code, so ending a code
    /// early cannot be used to send codes faster.
    pub async fn sql_expire_email_change(&self, user_id: i64) {
        if let Some(pool) = &self.pg {
            if let Err(error) =
                sqlx::query("UPDATE pinpoint_email_changes SET expires_at = 0 WHERE user_id = $1")
                    .bind(user_id)
                    .execute(pool)
                    .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
    }

    /// Writes a verified address. `Taken` when another account holds it (the
    /// unique index also decides a race between replicas).
    pub async fn sql_set_email(&self, user_id: i64, email: &str) -> Result<(), SaveError> {
        let Some(pool) = &self.pg else {
            return Err(SaveError::Unavailable);
        };
        match sqlx::query("UPDATE pinpoint_users SET email = $2 WHERE id = $1")
            .bind(user_id)
            .bind(email)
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
}
