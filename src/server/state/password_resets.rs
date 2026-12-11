//! Password-reset codes in `auth.password_reset_codes` (migration M2, version 27): one live
//! code per account and purpose, kept as a keyed digest, with its attempts and its lifetime.
//! Times are unix seconds here and are converted in SQL. Without a database nothing is
//! stored, so the reset is refused, the same as the email change.

use super::AppState;

/// The purpose of a reset code: the key of `auth.code_purpose` (1 = `password_reset`).
pub(crate) const PURPOSE_PASSWORD_RESET: i16 = 1;

/// A reset code that is stored and not yet used.
#[derive(Debug, Clone)]
pub(crate) struct PendingPasswordReset {
    pub code_digest: String,
    pub attempts: i16,
    pub created_at: i64,
    pub expires_at: i64,
}

impl AppState {
    /// The HMAC key for reset codes; `None` when the server has no `DATA_ENCRYPTION_KEY`.
    pub(crate) fn password_reset_key(&self) -> Option<[u8; 32]> {
        self.password_reset_key
    }

    /// Stores the code for `account_id`, replacing an earlier one. `false` when there is no
    /// database or the write fails; then no code is sent.
    pub(crate) async fn sql_begin_password_reset(
        &self,
        account_id: i64,
        code_digest: &str,
        created_at: i64,
        expires_at: i64,
    ) -> bool {
        let Some(pool) = &self.pg else {
            return false;
        };
        sqlx::query(
            "INSERT INTO auth.password_reset_codes \
             (account_id, purpose_code, code_digest, attempts, created_at, expires_at) \
             VALUES ($1, $2, $3, 0, to_timestamp($4), to_timestamp($5)) \
             ON CONFLICT (account_id, purpose_code) DO UPDATE SET \
             code_digest = EXCLUDED.code_digest, attempts = 0, \
             created_at = EXCLUDED.created_at, expires_at = EXCLUDED.expires_at",
        )
        .bind(account_id)
        .bind(PURPOSE_PASSWORD_RESET)
        .bind(code_digest)
        .bind(created_at as f64)
        .bind(expires_at as f64)
        .execute(pool)
        .await
        .is_ok()
    }

    /// The code stored for `account_id`, if any.
    pub(crate) async fn waiting_password_reset(&self, account_id: i64) -> Option<PendingPasswordReset> {
        let pool = self.pg.as_ref()?;
        let row: Option<(String, i16, i64, i64)> = sqlx::query_as(
            "SELECT code_digest, attempts, \
             EXTRACT(EPOCH FROM created_at)::bigint, EXTRACT(EPOCH FROM expires_at)::bigint \
             FROM auth.password_reset_codes WHERE account_id = $1 AND purpose_code = $2",
        )
        .bind(account_id)
        .bind(PURPOSE_PASSWORD_RESET)
        .fetch_optional(pool)
        .await
        .ok()?;
        row.map(|(code_digest, attempts, created_at, expires_at)| PendingPasswordReset {
            code_digest,
            attempts,
            created_at,
            expires_at,
        })
    }

    /// Counts one wrong code, so a code cannot be guessed without limit.
    pub(crate) async fn record_wrong_password_reset_code(&self, account_id: i64) {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query(
                "UPDATE auth.password_reset_codes SET attempts = attempts + 1 \
                 WHERE account_id = $1 AND purpose_code = $2",
            )
            .bind(account_id)
            .bind(PURPOSE_PASSWORD_RESET)
            .execute(pool)
            .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
    }

    /// Removes the code once a reset has used it.
    pub(crate) async fn clear_password_reset(&self, account_id: i64) {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query(
                "DELETE FROM auth.password_reset_codes WHERE account_id = $1 AND purpose_code = $2",
            )
            .bind(account_id)
            .bind(PURPOSE_PASSWORD_RESET)
            .execute(pool)
            .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
    }

    /// Clears the sign-in lockout after a reset, so the new password can be used at once.
    /// `false` when the database write fails; the memory copy is cleared either way.
    pub(crate) async fn clear_login_lockout(&self, account_id: i64) -> bool {
        {
            let mut store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(user) = store.users.iter_mut().find(|u| u.id == account_id) {
                user.failed_login_attempts = 0;
                user.locked_until = None;
            }
        }
        let Some(pool) = &self.pg else {
            return true;
        };
        sqlx::query(
            "UPDATE pinpoint_users SET failed_login_attempts = 0, locked_until = NULL WHERE id = $1",
        )
        .bind(account_id)
        .execute(pool)
        .await
        .is_ok()
    }
}
