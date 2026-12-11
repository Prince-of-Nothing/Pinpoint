//! Per-client throttling for the unauthenticated public endpoints (auth and
//! diagnostic reports).
//!
//! The key is an HMAC of the client address with a per-process random key; the
//! raw address is never stored. `X-Forwarded-For` (first hop) or `X-Real-IP`
//! is trusted only because every deployment puts the service behind a proxy
//! that sets or overwrites it; a directly exposed client could spoof it.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use axum::http::HeaderMap;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use sqlx::PgPool;

/// Fixed window for one auth bucket.
#[derive(Debug, Clone, Copy)]
pub struct AuthLimit {
    pub max: u32,
    pub window_secs: u64,
}

/// Login is the most shared endpoint (households, campuses); account lockout
/// still stops a per-account brute force, so the IP backstop stays generous.
const LOGIN_LIMIT: AuthLimit = AuthLimit {
    max: 30,
    window_secs: 300,
};
const REGISTER_LIMIT: AuthLimit = AuthLimit {
    max: 10,
    window_secs: 3600,
};
const ANONYMOUS_LIMIT: AuthLimit = AuthLimit {
    max: 20,
    window_secs: 600,
};
/// Password reset by code: a request sends mail, so it is throttled per client. Each code also
/// has five attempts of its own.
const PASSWORD_RESET_LIMIT: AuthLimit = AuthLimit {
    max: 20,
    window_secs: 600,
};
/// Authenticated writes: high enough for normal use, low enough to blunt a
/// scripted spam loop. Per account, not per IP.
const WRITE_LIMIT: AuthLimit = AuthLimit {
    max: 120,
    window_secs: 60,
};
/// Exact username lookups are a discovery path, so an account can not
/// walk the whole handle space at network speed.
const USER_LOOKUP_LIMIT: AuthLimit = AuthLimit {
    max: 60,
    window_secs: 60,
};
/// Authenticator-code guesses per account, shared by `/auth/mfa/verify` and
/// `/auth/mfa/disable`. A 6-digit code has a million values, so a stolen session
/// cookie must not get unlimited tries. Ten attempts per 15 minutes leaves room
/// for normal typos and still makes a full guess sweep take months per account.
pub(crate) const MFA_CODE_LIMIT: AuthLimit = AuthLimit {
    max: 10,
    window_secs: 900,
};

/// Current-password guesses per account, for the password change and the email change. A
/// stolen session cookie must not get unlimited tries at the password it is changing. Ten
/// attempts per 15 minutes covers typos and still makes a guess sweep take months.
pub(crate) const PASSWORD_CHECK_LIMIT: AuthLimit = AuthLimit {
    max: 10,
    window_secs: 900,
};
const DIAGNOSTIC_LIMIT: AuthLimit = AuthLimit {
    max: 10,
    window_secs: 3600,
};
/// Map tiles: 20/s per client. Cached tiles are cheap, but an upstream miss
/// must not become a free scraping proxy.
const TILE_LIMIT: AuthLimit = AuthLimit {
    max: 1200,
    window_secs: 60,
};
/// Search/reverse mirror Nominatim's 1/s courtesy limit; route mirrors OSRM's 2/s.
const MAP_SEARCH_LIMIT: AuthLimit = AuthLimit {
    max: 60,
    window_secs: 60,
};
const MAP_ROUTE_LIMIT: AuthLimit = AuthLimit {
    max: 120,
    window_secs: 60,
};

/// Failed sign-ins from one client address against one account: five in 15 minutes. Only
/// failures count, so the owner's own correct sign-ins never use it (audit M3).
pub(crate) const SIGN_IN_CLIENT_LIMIT: AuthLimit = AuthLimit {
    max: 5,
    window_secs: 900,
};

/// The longer, progressive step for the same address: twenty failures in a day. A guesser
/// who waits out the short window still hits this one.
pub(crate) const SIGN_IN_CLIENT_DAY_LIMIT: AuthLimit = AuthLimit {
    max: 20,
    window_secs: 86_400,
};

/// Failed sign-ins against one account from any address: fifty in an hour. It is a looser
/// ceiling than the per-address limit, so one address cannot lock the owner out, and it still
/// stops a guess spread over many addresses.
pub(crate) const SIGN_IN_ACCOUNT_LIMIT: AuthLimit = AuthLimit {
    max: 50,
    window_secs: 3600,
};

/// Longest bucket, used to bound the cleanup window. The one-day sign-in window needs the
/// full day kept.
const MAX_WINDOW_SECS: u64 = 86_400;

/// Public endpoints that get a per-client throttle.
pub fn auth_limit(path: &str) -> Option<AuthLimit> {
    // OAuth starts and callbacks are unauthenticated; reuse the anonymous
    // throttle so the flow cannot be used as an unbounded token-exchange proxy.
    if path.starts_with("/api/v1/auth/oauth/") {
        return Some(ANONYMOUS_LIMIT);
    }
    match path {
        "/api/v1/auth/login" => Some(LOGIN_LIMIT),
        "/api/v1/auth/register" => Some(REGISTER_LIMIT),
        "/api/v1/auth/anonymous" | "/api/v1/auth/anonymous/recover" => Some(ANONYMOUS_LIMIT),
        "/api/v1/diagnostics/report" => Some(DIAGNOSTIC_LIMIT),
        "/api/v1/users/lookup" => Some(USER_LOOKUP_LIMIT),
        "/api/v1/auth/password/reset/request" | "/api/v1/auth/password/reset/confirm" => {
            Some(PASSWORD_RESET_LIMIT)
        }
        _ => None,
    }
}

/// Map proxy paths with a per-client throttle. The bucket is stable, so every
/// tile path shares one counter instead of one bucket per tile.
pub fn map_limit(path: &str) -> Option<(&'static str, AuthLimit)> {
    if path.starts_with("/map/tiles/") {
        Some(("tiles", TILE_LIMIT))
    } else if matches!(path, "/map/search" | "/map/reverse") {
        Some(("map-search", MAP_SEARCH_LIMIT))
    } else if path == "/map/route" {
        Some(("map-route", MAP_ROUTE_LIMIT))
    } else {
        None
    }
}

/// Rate-limit key for a request. The socket peer is used by default. The first
/// `X-Forwarded-For` hop (or `X-Real-IP`) is used only when `trust_proxy` is set,
/// because a client can send that header itself and pick its own bucket.
pub fn client_ip(headers: &HeaderMap, peer: Option<IpAddr>, trust_proxy: bool) -> Option<String> {
    if trust_proxy {
        if let Some(forwarded) = forwarded_ip(headers) {
            return Some(forwarded);
        }
    }
    peer.map(|ip| ip.to_string())
}

/// First `X-Forwarded-For` hop, or `X-Real-IP`, as a parsed IP address.
fn forwarded_ip(headers: &HeaderMap) -> Option<String> {
    let raw = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
        })?;
    raw.parse::<IpAddr>().ok().map(|ip| ip.to_string())
}

/// Sliding counters keyed by a keyed digest of the client address.
#[derive(Debug)]
pub struct AuthRateLimiter {
    key: [u8; 32],
    windows: Mutex<HashMap<String, (Instant, u32)>>,
    /// Warn once, not on every request, when the shared counter is unavailable.
    shared_error_logged: AtomicBool,
}

impl Default for AuthRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

/// Test-only switch: `PINPOINT_TEST_DISABLE_RATE_LIMITS=1` turns every throttle
/// off, so the smoke suite can make more requests than a real client may. It
/// works only in debug builds (`debug_assertions`): a release binary ignores the
/// variable, so it cannot lift the limits on a deployed server.
pub fn rate_limits_disabled() -> bool {
    static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DISABLED.get_or_init(|| {
        let requested = cfg!(debug_assertions)
            && std::env::var("PINPOINT_TEST_DISABLE_RATE_LIMITS").as_deref() == Ok("1");
        if requested {
            tracing::warn!(
                "rate limits are OFF (PINPOINT_TEST_DISABLE_RATE_LIMITS=1, debug build)"
            );
        }
        requested
    })
}

impl AuthRateLimiter {
    pub fn new() -> Self {
        Self::with_key(shared_key_from_env().unwrap_or_else(random_key))
    }

    /// Build a limiter with an explicit HMAC key. Every replica needs the same
    /// key for the shared Postgres counters to line up.
    pub fn with_key(key: [u8; 32]) -> Self {
        Self {
            key,
            windows: Mutex::new(HashMap::new()),
            shared_error_logged: AtomicBool::new(false),
        }
    }

    /// Record one attempt. Returns the seconds until the window resets when
    /// the attempt is over `limit`, or `None` when it fits. The bucket is the
    /// request path, so login and register do not consume each other.
    pub fn allow(&self, bucket: &str, client: &str, limit: AuthLimit) -> Option<u64> {
        if rate_limits_disabled() {
            return None;
        }
        let key = self.digest(bucket, client);
        let now = Instant::now();
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let stale = MAX_WINDOW_SECS.saturating_mul(2);
        windows.retain(|_, (start, _)| now.duration_since(*start).as_secs() < stale);
        let entry = windows.entry(key).or_insert((now, 0));
        let elapsed = now.duration_since(entry.0).as_secs();
        if elapsed >= limit.window_secs {
            *entry = (now, 0);
        }
        if entry.1 >= limit.max {
            return Some(limit.window_secs.saturating_sub(elapsed).max(1));
        }
        entry.1 += 1;
        None
    }

    /// Record one attempt in Postgres so every replica sees the same count.
    /// Falls back to the local window when the database is unavailable.
    pub async fn allow_shared(
        &self,
        pool: &PgPool,
        bucket: &str,
        client: &str,
        limit: AuthLimit,
    ) -> Option<u64> {
        if rate_limits_disabled() {
            return None;
        }
        let key = self.digest(bucket, client);
        let now = chrono::Utc::now().timestamp();
        let window = limit.window_secs as i64;
        let row: Result<(i64, i32), sqlx::Error> = sqlx::query_as(
            "INSERT INTO pinpoint_rate_limits (bucket_key, window_start, count) VALUES ($1, $2, 1) \
             ON CONFLICT (bucket_key) DO UPDATE SET \
               count = CASE WHEN pinpoint_rate_limits.window_start <= $2 - $3 THEN 1 ELSE pinpoint_rate_limits.count + 1 END, \
               window_start = CASE WHEN pinpoint_rate_limits.window_start <= $2 - $3 THEN $2 ELSE pinpoint_rate_limits.window_start END \
             RETURNING window_start, count",
        )
        .bind(&key)
        .bind(now)
        .bind(window)
        .fetch_one(pool)
        .await;
        let (start, count) = match row {
            Ok(row) => row,
            Err(error) => {
                if !self.shared_error_logged.swap(true, Ordering::Relaxed) {
                    tracing::warn!(%error, "shared auth rate limit unavailable; using the local counter");
                }
                return self.allow(bucket, client, limit);
            }
        };
        // One stale row per client and bucket is harmless, but sweep old
        // windows occasionally so the table does not grow forever.
        if rand::random::<u8>() == 0 {
            let cutoff = now - (MAX_WINDOW_SECS as i64 * 2);
            if let Err(error) =
                sqlx::query("DELETE FROM pinpoint_rate_limits WHERE window_start < $1")
                    .bind(cutoff)
                    .execute(pool)
                    .await
            {
                tracing::error!(%error, "a PostgreSQL write failed; the next reload may differ from memory");
            }
        }
        if count as u32 <= limit.max {
            None
        } else {
            Some((start + window - now).max(1) as u64)
        }
    }

    /// Cap authenticated unsafe requests per account. The HMAC key is
    /// unnecessary for an opaque account id, but it keeps one keying path.
    pub fn allow_write(&self, user_id: i64) -> Option<u64> {
        self.allow("write", &format!("user:{user_id}"), WRITE_LIMIT)
    }

    /// Shared-counter keys for one account's per-user limits: the write limit, the
    /// message-send limit (see `throttle_write` and the messages handler), the
    /// authenticator-code limit (see `MFA_CODE_LIMIT`) and the account-wide sign-in
    /// ceiling (see `SIGN_IN_ACCOUNT_LIMIT`). They are keyed digests, so only this
    /// limiter can name them; erasure deletes them.
    pub(crate) fn account_bucket_keys(&self, user_id: i64) -> [String; 4] {
        let client = format!("user:{user_id}");
        [
            self.digest("write", &client),
            self.digest("message_send", &client),
            self.digest("mfa-code", &client),
            self.digest("sign-in-account", &client),
        ]
    }

    /// The seconds to wait when `bucket` is already full for `client`, without counting an
    /// attempt. A failed check is recorded with [`Self::allow`] instead.
    pub fn refused(&self, bucket: &str, client: &str, limit: AuthLimit) -> Option<u64> {
        if rate_limits_disabled() {
            return None;
        }
        let key = self.digest(bucket, client);
        let windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let &(start, count) = windows.get(&key)?;
        let elapsed = Instant::now().duration_since(start).as_secs();
        if elapsed >= limit.window_secs || count < limit.max {
            return None;
        }
        Some(limit.window_secs.saturating_sub(elapsed).max(1))
    }

    /// The shared form of [`Self::refused`]: reads the Postgres counter without changing
    /// it. Falls back to the local window when the database is unavailable.
    pub async fn refused_shared(
        &self,
        pool: &PgPool,
        bucket: &str,
        client: &str,
        limit: AuthLimit,
    ) -> Option<u64> {
        if rate_limits_disabled() {
            return None;
        }
        let key = self.digest(bucket, client);
        let now = chrono::Utc::now().timestamp();
        let window = limit.window_secs as i64;
        let row: Result<Option<(i64, i32)>, sqlx::Error> = sqlx::query_as(
            "SELECT window_start, count FROM pinpoint_rate_limits WHERE bucket_key = $1",
        )
        .bind(&key)
        .fetch_optional(pool)
        .await;
        match row {
            Ok(Some((start, count))) if now - start < window && count as u32 >= limit.max => {
                Some((start + window - now).max(1) as u64)
            }
            Ok(_) => None,
            Err(error) => {
                if !self.shared_error_logged.swap(true, Ordering::Relaxed) {
                    tracing::warn!(%error, "shared auth rate limit unavailable; using the local counter");
                }
                self.refused(bucket, client, limit)
            }
        }
    }

    fn digest(&self, bucket: &str, client: &str) -> String {
        type HmacSha256 = Hmac<Sha256>;
        let mut mac = HmacSha256::new_from_slice(&self.key).expect("HMAC accepts any key length");
        mac.update(bucket.as_bytes());
        mac.update(b":");
        mac.update(client.as_bytes());
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// Per-account message sends. Shared like the other account and client limits.
pub(crate) const MESSAGE_SEND_LIMIT: AuthLimit = AuthLimit {
    max: 60,
    window_secs: 60,
};

impl super::AppState {
    /// Record one attempt against a bucket and return the seconds to wait when it
    /// is over `limit`. With Postgres the counter is shared, so replicas cannot
    /// each grant the full allowance; without it the local window applies. Every
    /// per-client and per-account limit goes through here, so none is per replica.
    pub async fn throttle_shared(
        &self,
        bucket: &str,
        client: &str,
        limit: AuthLimit,
    ) -> Option<u64> {
        match &self.pg {
            Some(pool) => {
                self.auth_rate
                    .allow_shared(pool, bucket, client, limit)
                    .await
            }
            None => self.auth_rate.allow(bucket, client, limit),
        }
    }

    /// Record one authenticated write for an account. Same counter key as the
    /// local `allow_write`, so the two paths agree on the window.
    pub async fn throttle_write(&self, user_id: i64) -> Option<u64> {
        self.throttle_shared("write", &format!("user:{user_id}"), WRITE_LIMIT)
            .await
    }

    /// Record one attempt against an auth bucket. See [`Self::throttle_shared`].
    pub async fn throttle_auth(&self, bucket: &str, client: &str, limit: AuthLimit) -> Option<u64> {
        self.throttle_shared(bucket, client, limit).await
    }

    /// Shared-counter keys for one account's per-user limits. Account deletion
    /// removes the rows under these keys; see [`AuthRateLimiter::account_bucket_keys`].
    pub fn account_rate_keys(&self, user_id: i64) -> [String; 4] {
        self.auth_rate.account_bucket_keys(user_id)
    }

    /// The seconds to wait before a sign-in to this account from this client may be checked,
    /// or `None` when it may. Three limits apply, and none counts a correct sign-in: failures
    /// from this address (short, then a day), and failures against the account from any
    /// address (looser). A refusal says nothing about whether the password was right (M3).
    pub async fn sign_in_wait(&self, user_id: i64, client: &str) -> Option<u64> {
        let account = format!("user:{user_id}");
        let client_key = format!("{account}|{client}");
        let checks = [
            ("sign-in-client", client_key.as_str(), SIGN_IN_CLIENT_LIMIT),
            (
                "sign-in-client-day",
                client_key.as_str(),
                SIGN_IN_CLIENT_DAY_LIMIT,
            ),
            ("sign-in-account", account.as_str(), SIGN_IN_ACCOUNT_LIMIT),
        ];
        for (bucket, key, limit) in checks {
            let wait = match &self.pg {
                Some(pool) => {
                    self.auth_rate
                        .refused_shared(pool, bucket, key, limit)
                        .await
                }
                None => self.auth_rate.refused(bucket, key, limit),
            };
            if wait.is_some() {
                return wait;
            }
        }
        None
    }

    /// Records one failed sign-in against this account from this client. The counters move
    /// only on a failure, so a refused or successful sign-in never adds to them.
    pub async fn record_sign_in_failure(&self, user_id: i64, client: &str) {
        let account = format!("user:{user_id}");
        let client_key = format!("{account}|{client}");
        self.throttle_shared("sign-in-client", &client_key, SIGN_IN_CLIENT_LIMIT)
            .await;
        self.throttle_shared("sign-in-client-day", &client_key, SIGN_IN_CLIENT_DAY_LIMIT)
            .await;
        self.throttle_shared("sign-in-account", &account, SIGN_IN_ACCOUNT_LIMIT)
            .await;
    }
}

fn random_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    key
}

/// The data-encryption key is the deployment secret every replica shares, so
/// derive a separate rate-limit key from it. Without one (tests, no-database
/// dev), each process uses a random key and keeps its counters local.
fn shared_key_from_env() -> Option<[u8; 32]> {
    use base64::Engine;
    let raw = std::env::var("DATA_ENCRYPTION_KEY").ok()?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let hkdf = Hkdf::<Sha256>::new(None, &bytes);
    let mut key = [0u8; 32];
    hkdf.expand(b"pinpoint auth rate limit v1", &mut key).ok()?;
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_counts_per_bucket_and_client() {
        let limiter = AuthRateLimiter::new();
        let limit = AuthLimit {
            max: 2,
            window_secs: 60,
        };
        assert!(limiter.allow("/login", "203.0.113.7", limit).is_none());
        assert!(limiter.allow("/login", "203.0.113.7", limit).is_none());
        let wait = limiter
            .allow("/login", "203.0.113.7", limit)
            .expect("third attempt is throttled");
        assert!((1..=60).contains(&wait), "retry hint was {wait}");
        assert!(limiter.allow("/register", "203.0.113.7", limit).is_none());
        assert!(limiter.allow("/login", "203.0.113.8", limit).is_none());
    }

    #[test]
    fn write_cap_is_per_user() {
        let limiter = AuthRateLimiter::new();
        for _ in 0..120 {
            assert!(limiter.allow_write(7).is_none());
        }
        assert!(limiter.allow_write(7).is_some());
        assert!(limiter.allow_write(8).is_none());
    }

    #[test]
    fn diagnostics_reports_have_a_client_limit() {
        assert!(auth_limit("/api/v1/diagnostics/report").is_some());
        assert!(auth_limit("/api/v1/users/lookup").is_some());
        // Email change is authenticated, so it is limited per account (WRITE_LIMIT).
        assert!(auth_limit("/api/v1/auth/email/change").is_none());
        assert!(auth_limit("/api/v1/locations/me").is_none());
    }

    #[test]
    fn map_limits_cover_proxy_paths() {
        assert!(map_limit("/map/tiles/10/1/2").is_some());
        assert!(map_limit("/map/search").is_some());
        assert!(map_limit("/map/route").is_some());
        assert!(map_limit("/map/capabilities").is_none());
    }

    #[test]
    fn client_ip_ignores_forwarded_headers_unless_a_proxy_is_trusted() {
        let peer: IpAddr = "198.51.100.4".parse().unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.7, 10.0.0.1".parse().unwrap());
        assert_eq!(
            client_ip(&headers, Some(peer), true).as_deref(),
            Some("203.0.113.7")
        );
        // A client can send this header itself, so without a trusted proxy it must not count.
        assert_eq!(
            client_ip(&headers, Some(peer), false).as_deref(),
            Some("198.51.100.4")
        );

        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", "203.0.113.9".parse().unwrap());
        assert_eq!(
            client_ip(&headers, Some(peer), true).as_deref(),
            Some("203.0.113.9")
        );
        assert_eq!(client_ip(&HeaderMap::new(), None, true), None);
    }

    #[test]
    fn raw_ip_is_not_stored_in_the_key() {
        let limiter = AuthRateLimiter::new();
        let limit = AuthLimit {
            max: 1,
            window_secs: 60,
        };
        assert!(limiter.allow("/login", "203.0.113.7", limit).is_none());
        let windows = limiter
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(windows.keys().all(|key| !key.contains("203.0.113.7")));
    }
}
