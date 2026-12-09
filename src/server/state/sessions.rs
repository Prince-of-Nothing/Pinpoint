//! Server-side sessions: opaque `session_id` + CSRF token.
//!
//! Stored in-memory for the single-binary demo and in `pinpoint_sessions`
//! (migration 14) when Postgres is configured, so the split auth/users/
//! locations services and replicas share the same session row.

use super::AppState;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct StoredSession {
    /// SHA-256 of the cookie value — a stolen DB dump cannot be replayed.
    pub session_id: String,
    pub user_id: i64,
    pub csrf_token: String,
    pub auth_method: String,
    pub mfa_pending: bool,
    pub created_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
}

fn random_hex() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Session ids are bearer secrets: only their hash is persisted or kept in
/// memory. Lookup hashes the cookie value first.
fn hash_session_id(raw: &str) -> String {
    let digest = Sha256::digest(raw.as_bytes());
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Idle timeout for an opaque session (sliding). `PINPOINT_SESSION_IDLE_MINUTES`
/// overrides it; the 2 h default keeps people signed in across a day's use, and
/// the docs show how to tighten it (30 min) for a public host.
const DEFAULT_IDLE_MINUTES: i64 = 120;

/// Longest idle timeout a deployment may set: one year.
const MAX_IDLE_MINUTES: i64 = 525_600;

/// Absolute session ceiling in days when `PINPOINT_SESSION_MAX_DAYS` is unset.
const DEFAULT_MAX_DAYS: i64 = 30;

/// Longest absolute ceiling a deployment may set: ten years.
const MAX_MAX_DAYS: i64 = 3_650;

/// Read `PINPOINT_SESSION_IDLE_MINUTES`. Unset or blank keeps the default. Any other
/// value must be a whole number of minutes in range, so a typo cannot quietly leave a
/// longer timeout in force. `validate_security_env` runs this check before the server starts.
pub(super) fn parse_idle_minutes(value: Option<&str>) -> Result<i64, String> {
    parse_bounded(
        value,
        "PINPOINT_SESSION_IDLE_MINUTES",
        "minutes",
        DEFAULT_IDLE_MINUTES,
        MAX_IDLE_MINUTES,
    )
}

/// Read `PINPOINT_SESSION_MAX_DAYS`, under the same rules as the idle timeout.
pub(super) fn parse_max_days(value: Option<&str>) -> Result<i64, String> {
    parse_bounded(
        value,
        "PINPOINT_SESSION_MAX_DAYS",
        "days",
        DEFAULT_MAX_DAYS,
        MAX_MAX_DAYS,
    )
}

fn parse_bounded(
    value: Option<&str>,
    name: &str,
    unit: &str,
    default: i64,
    max: i64,
) -> Result<i64, String> {
    let Some(raw) = value.map(str::trim).filter(|raw| !raw.is_empty()) else {
        return Ok(default);
    };
    match raw.parse::<i64>() {
        Ok(number) if (1..=max).contains(&number) => Ok(number),
        _ => Err(format!(
            "{name} must be a whole number of {unit} from 1 to {max}, got {raw:?}. Unset it to use the default of {default}."
        )),
    }
}

fn session_ttl() -> ChronoDuration {
    let value = std::env::var("PINPOINT_SESSION_IDLE_MINUTES").ok();
    // The server refuses to start on a bad value, so the default only applies to a
    // process that never read the setting.
    ChronoDuration::minutes(parse_idle_minutes(value.as_deref()).unwrap_or(DEFAULT_IDLE_MINUTES))
}

#[cfg(test)]
mod idle_timeout_tests {
    use super::{parse_idle_minutes, parse_max_days, DEFAULT_IDLE_MINUTES, DEFAULT_MAX_DAYS};

    #[test]
    fn the_default_idle_timeout_is_two_hours() {
        assert_eq!(DEFAULT_IDLE_MINUTES, 120);
        assert_eq!(parse_idle_minutes(None), Ok(120));
        assert_eq!(parse_idle_minutes(Some("   ")), Ok(120), "blank is unset");
    }

    #[test]
    fn a_configured_value_overrides_the_default() {
        assert_eq!(parse_idle_minutes(Some(" 30 ")), Ok(30));
    }

    #[test]
    fn a_bad_idle_value_is_refused_and_never_replaced_by_the_default() {
        for bad in [
            "0",
            "-5",
            "soon",
            "30m",
            "1.5",
            "525601",
            "99999999999999999999",
        ] {
            let error = parse_idle_minutes(Some(bad)).expect_err(bad);
            assert!(error.contains("PINPOINT_SESSION_IDLE_MINUTES"), "{error}");
        }
    }

    #[test]
    fn the_absolute_ceiling_follows_the_same_rules() {
        assert_eq!(DEFAULT_MAX_DAYS, 30);
        assert_eq!(parse_max_days(None), Ok(30));
        assert_eq!(parse_max_days(Some("7")), Ok(7));
        assert!(parse_max_days(Some("0")).is_err());
        assert!(parse_max_days(Some("3651")).is_err());
        assert!(parse_max_days(Some("a month")).is_err());
    }
}

/// Absolute ceiling for a session, independent of activity.
/// `PINPOINT_SESSION_MAX_DAYS` overrides it; defaults to 30 days.
fn session_max_lifetime() -> ChronoDuration {
    let value = std::env::var("PINPOINT_SESSION_MAX_DAYS").ok();
    ChronoDuration::days(parse_max_days(value.as_deref()).unwrap_or(DEFAULT_MAX_DAYS))
}

/// Idle timeout in seconds, for the auth response's `expires_in` hint.
pub fn session_idle_seconds() -> i64 {
    session_ttl().num_seconds()
}

/// Reads a timestamp that came back from PostgreSQL as text. Postgres writes
/// `2026-11-28 19:10:19.914464+00`, which is not RFC 3339, so the second format
/// handles it. A value that cannot be read counts as expired (fail closed):
/// falling back to "now" would let a stored session never idle out.
fn parse_ts(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .or_else(|_| DateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f%#z"))
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
}

#[cfg(test)]
mod timestamp_tests {
    use super::parse_ts;

    #[test]
    fn postgres_text_timestamps_keep_their_original_time() {
        let parsed = parse_ts("2020-01-02 03:04:05.000001+00");
        assert_eq!(parsed.to_rfc3339(), "2020-01-02T03:04:05.000001+00:00");
    }

    #[test]
    fn rfc3339_timestamps_still_parse() {
        let parsed = parse_ts("2020-01-02T03:04:05Z");
        assert_eq!(parsed.to_rfc3339(), "2020-01-02T03:04:05+00:00");
    }

    #[test]
    fn unreadable_timestamps_count_as_expired() {
        assert_eq!(
            parse_ts("not a time"),
            chrono::DateTime::<chrono::Utc>::UNIX_EPOCH
        );
    }
}

impl StoredSession {
    fn is_expired(&self) -> bool {
        let now = Utc::now();
        now - self.last_activity > session_ttl() || now - self.created_at > session_max_lifetime()
    }
}

impl AppState {
    /// Create a session and return `(session_id, csrf_token)`.
    pub async fn create_session(
        &self,
        user_id: i64,
        auth_method: &str,
        mfa_pending: bool,
    ) -> (String, String) {
        let raw_session_id = random_hex();
        let csrf_token = random_hex();
        let now = Utc::now();
        let session = StoredSession {
            session_id: hash_session_id(&raw_session_id),
            user_id,
            csrf_token: csrf_token.clone(),
            auth_method: auth_method.to_string(),
            mfa_pending,
            created_at: now,
            last_activity: now,
        };
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query(
                "INSERT INTO pinpoint_sessions (session_id, user_id, csrf_token, auth_method, mfa_pending) VALUES ($1,$2,$3,$4,$5)",
            )
            .bind(&session.session_id)
            .bind(session.user_id)
            .bind(&session.csrf_token)
            .bind(&session.auth_method)
            .bind(session.mfa_pending)
            .execute(pool)
            .await {
            tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
        }
            // Expired rows are dead credentials. Delete them here so "until
            // expiry" is a real deletion and not only a rejected lookup.
            let cutoff = (Utc::now() - session_ttl()).to_rfc3339();
            let _ =
                sqlx::query("DELETE FROM pinpoint_sessions WHERE last_activity < $1::timestamptz")
                    .bind(cutoff)
                    .execute(pool)
                    .await;
        }
        // Opportunistic cleanup so revoked/abandoned sessions don't pile up.
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|_, s| !s.is_expired());
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(session.session_id.clone(), session);
        (raw_session_id, csrf_token)
    }

    /// Whether a stored session, given by its stored (hashed) id, is still usable: the row
    /// exists, it has not idled out or passed its maximum age, and its account is active.
    /// Open event streams call this, so a revoked, expired or deactivated session stops
    /// receiving signals. A database error counts as not live (fail closed).
    pub async fn stored_session_is_live(&self, stored_id: &str) -> bool {
        let session = if let Some(pool) = &self.pg {
            match sqlx::query_as::<_, (String, i64, String, String, bool, String, String)>(
                "SELECT session_id, user_id, csrf_token, auth_method, mfa_pending, created_at::text, last_activity::text FROM pinpoint_sessions WHERE session_id=$1",
            )
            .bind(stored_id)
            .fetch_optional(pool)
            .await
            {
                Ok(Some((session_id, user_id, csrf_token, auth_method, mfa_pending, created, last))) => {
                    StoredSession {
                        session_id,
                        user_id,
                        csrf_token,
                        auth_method,
                        mfa_pending,
                        created_at: parse_ts(&created),
                        last_activity: parse_ts(&last),
                    }
                }
                _ => return false,
            }
        } else {
            match self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(stored_id)
            {
                Some(session) => session.clone(),
                None => return false,
            }
        };
        if session.is_expired() {
            self.delete_session(&session.session_id).await;
            return false;
        }
        self.account_is_active(session.user_id).await
    }

    pub async fn get_session(&self, raw_session_id: &str) -> Option<StoredSession> {
        let session_id = hash_session_id(raw_session_id);
        if let Some(pool) = &self.pg {
            // PostgreSQL is the authority across replicas: this read confirms
            // the row still exists after a remote revocation and refreshes the
            // activity/created timestamps used for expiry.
            match sqlx::query_as::<_, (String, i64, String, String, bool, String, String)>(
                "SELECT session_id, user_id, csrf_token, auth_method, mfa_pending, created_at::text, last_activity::text FROM pinpoint_sessions WHERE session_id=$1",
            )
            .bind(&session_id)
            .fetch_optional(pool)
            .await
            {
                Ok(Some((
                    session_id,
                    user_id,
                    csrf_token,
                    auth_method,
                    mfa_pending,
                    created,
                    last,
                ))) => {
                    let s = StoredSession {
                        session_id,
                        user_id,
                        csrf_token,
                        auth_method,
                        mfa_pending,
                        created_at: parse_ts(&created),
                        last_activity: parse_ts(&last),
                    };
                    if s.is_expired() {
                        self.delete_session(&s.session_id).await;
                        return None;
                    }
                    self.sessions
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(s.session_id.clone(), s.clone());
                    return Some(s);
                }
                Ok(None) => {
                    // Revoked or pruned: drop the local copy as well.
                    self.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&session_id);
                    return None;
                }
                Err(_) => {
                    // Database blip: fall back to the last validated copy
                    // rather than signing every user out.
                }
            }
        }
        let cached = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&session_id)
            .cloned();
        if let Some(s) = cached {
            if s.is_expired() {
                self.delete_session(&session_id).await;
                return None;
            }
            return Some(s);
        }
        None
    }

    /// Active (non-expired) sessions for one user, newest activity first.
    pub async fn list_sessions(&self, user_id: i64) -> Vec<StoredSession> {
        let mut out: Vec<StoredSession> = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter(|s| s.user_id == user_id && !s.is_expired())
            .cloned()
            .collect();
        if let Some(pool) = &self.pg {
            let rows: Vec<(String, i64, String, String, bool, String, String)> = sqlx::query_as(
                "SELECT session_id, user_id, csrf_token, auth_method, mfa_pending, created_at::text, last_activity::text FROM pinpoint_sessions WHERE user_id=$1",
            )
            .bind(user_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();
            for (session_id, user_id, csrf_token, auth_method, mfa_pending, created, last) in rows {
                let s = StoredSession {
                    session_id,
                    user_id,
                    csrf_token,
                    auth_method,
                    mfa_pending,
                    created_at: parse_ts(&created),
                    last_activity: parse_ts(&last),
                };
                if s.is_expired() {
                    self.delete_session(&s.session_id).await;
                    continue;
                }
                if !out.iter().any(|e| e.session_id == s.session_id) {
                    out.push(s);
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.last_activity));
        out
    }

    /// Revoke one session. With PostgreSQL the row is what validation reads, so the
    /// row goes first and memory follows only once it is gone. Returns `false`, and
    /// leaves memory as it was, when the row could not be removed: the session is
    /// still live and the caller must say so.
    pub async fn delete_session(&self, session_id: &str) -> bool {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query("DELETE FROM pinpoint_sessions WHERE session_id=$1")
                .bind(session_id)
                .execute(pool)
                .await
            {
                tracing::error!(%error, "could not revoke a session in PostgreSQL");
                return false;
            }
        }
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(session_id);
        true
    }

    /// Revoke every session of one account, database first, as `delete_session`.
    pub async fn delete_user_sessions(&self, user_id: i64) -> bool {
        if let Some(pool) = &self.pg {
            if let Err(error) = sqlx::query("DELETE FROM pinpoint_sessions WHERE user_id=$1")
                .bind(user_id)
                .execute(pool)
                .await
            {
                tracing::error!(%error, "could not revoke an account's sessions in PostgreSQL");
                return false;
            }
        }
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|_, s| s.user_id != user_id);
        true
    }

    /// Sliding activity refresh (memory every request, DB every 5 min).
    pub async fn touch_session(&self, session_id: &str) {
        let mut now = None;
        {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(s) = sessions.get_mut(session_id) {
                let current = Utc::now();
                if current - s.last_activity >= ChronoDuration::minutes(5) {
                    s.last_activity = current;
                    now = Some(current);
                }
            }
        }
        if now.is_some() {
            if let Some(pool) = &self.pg {
                if let Err(error) = sqlx::query(
                    "UPDATE pinpoint_sessions SET last_activity=now() WHERE session_id=$1",
                )
                .bind(session_id)
                .execute(pool)
                .await
                {
                    tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_round_trip_in_memory() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            let (sid, csrf) = state.create_session(7, "email", false).await;
            assert!(!sid.is_empty() && !csrf.is_empty());
            let s = state.get_session(&sid).await.expect("session exists");
            assert_eq!(s.user_id, 7);
            assert_eq!(s.csrf_token, csrf);
            assert!(!s.mfa_pending);
            assert_ne!(
                s.session_id, sid,
                "the stored id must be a hash, not the cookie value"
            );

            state.delete_session(&s.session_id).await;
            assert!(state.get_session(&sid).await.is_none());
        });
    }

    #[test]
    fn create_session_future_is_send() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            tokio::spawn(async move {
                let _ = state.create_session(1, "email", false).await;
            })
            .await
            .unwrap();
        });
    }

    #[test]
    fn session_absolute_lifetime_expires_even_when_active() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            let (sid, _) = state.create_session(1, "email", false).await;
            {
                let mut sessions = state
                    .sessions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let session = sessions.get_mut(&hash_session_id(&sid)).unwrap();
                session.created_at =
                    Utc::now() - session_max_lifetime() - ChronoDuration::minutes(1);
                session.last_activity = Utc::now();
            }
            assert!(
                state.get_session(&sid).await.is_none(),
                "the absolute ceiling must win over fresh activity"
            );
        });
    }

    #[test]
    fn create_session_prunes_expired_rows() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            let (stale, _) = state.create_session(1, "email", false).await;
            {
                let mut sessions = state
                    .sessions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let session = sessions.get_mut(&hash_session_id(&stale)).unwrap();
                session.last_activity = Utc::now() - session_ttl() - ChronoDuration::minutes(1);
            }
            let _ = state.create_session(2, "email", false).await;
            let sessions = state
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            assert_eq!(sessions.len(), 1, "expired session rows must be pruned");
            assert!(!sessions.contains_key(&hash_session_id(&stale)));
        });
    }

    #[test]
    fn delete_user_sessions_revokes_all() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let state = AppState::new();
            let (a, _) = state.create_session(1, "email", false).await;
            let (b, _) = state.create_session(1, "anonymous", false).await;
            let (c, _) = state.create_session(2, "email", false).await;
            state.delete_user_sessions(1).await;
            assert!(state.get_session(&a).await.is_none());
            assert!(state.get_session(&b).await.is_none());
            assert!(state.get_session(&c).await.is_some());
        });
    }
}
