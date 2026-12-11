//! In-memory store for the Rust API server (modular: per-domain sub-stores).
//!
//! `store.rs` holds the aggregate shape, `users.rs` / `friendships.rs` /
//! `locations.rs` hold per-table load/persist, and this file orchestrates:
//! ownership (`ServiceKind`), boot (`from_env`/`init_postgres`), whole-store
//! load/refresh, and the persist tick (one transaction per tick).
//!
//! Demo/local only. Production uses Postgres behind the same handler logic.

#![allow(clippy::type_complexity, clippy::field_reassign_with_default)]

mod diagnostics;
mod domains;
mod email_changes;
mod friendships;
mod locations;
pub(crate) mod messages;
mod oauth;
mod password_resets;
mod rate_limit;
mod sessions;
mod store;
mod users;

pub use friendships::FriendshipRemoval;
#[cfg(test)]
pub(crate) use rate_limit::AuthLimit;
pub(crate) use rate_limit::MESSAGE_SEND_LIMIT;
pub(crate) use rate_limit::MFA_CODE_LIMIT;
pub(crate) use rate_limit::PASSWORD_CHECK_LIMIT;
pub use rate_limit::{auth_limit, client_ip, map_limit, AuthRateLimiter};
pub use sessions::session_idle_seconds;
pub use sessions::StoredSession;
pub use store::Store;
pub use users::PasswordSaved;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use domains::{changed_domains, read_domain_versions, Domain};

/// Remove erased accounts and every store row tied to them.
///
/// A concurrent persist can snapshot the store just before a delete commits
/// and upsert it just after. Tombstoning the ids and filtering every clone
/// before it reaches Postgres makes resurrection impossible. What counts as
/// "tied to an account" is defined once, by [`Store::erase_users`].
fn strip_deleted_users(store: &mut Store, deleted: &HashSet<i64>) {
    store.erase_users(deleted);
}

/// Application state shared between handlers.
#[derive(Debug, Clone)]
pub struct AppState {
    pub store: Arc<Mutex<Store>>,
    /// The database pool. Private on purpose: only this module and its children
    /// talk to Postgres, so a handler cannot run SQL. It asks `AppState` for an
    /// operation instead (see ADR 0028).
    pg: Option<sqlx::PgPool>,
    /// Which service owns this instance — scopes `persist()` to owned tables
    /// only, so services never clobber each other's rows.
    pub owner: ServiceKind,
    /// Last successful persist timestamp — used by `/sync-status` to report
    /// replication freshness across replicas.
    pub last_persist_at: Arc<Mutex<Option<SystemTime>>>,
    /// In-memory session cache (Postgres is authoritative when configured).
    pub sessions: Arc<Mutex<HashMap<String, StoredSession>>>,
    /// Accounts erased through the self/admin delete path. Stale snapshots
    /// must never upsert these ids back after the SQL delete.
    pub deleted_users: Arc<Mutex<HashSet<i64>>>,
    /// Per-client auth throttle (keyed HMAC of the address, never raw IP).
    pub auth_rate: Arc<AuthRateLimiter>,
    /// OAuth clients enabled by environment (empty on a stock deployment).
    pub oauth_clients: Arc<Mutex<HashMap<String, crate::security::oauth::OAuthClient>>>,
    /// Server-side client secrets, keyed by provider; kept apart from the
    /// endpoint URLs so a URL built from a client never carries a secret.
    pub oauth_secrets: Arc<Mutex<HashMap<String, String>>>,
    /// Provider endpoints, kept apart from both the secret and the client id.
    pub provider_endpoints: Arc<Mutex<HashMap<String, crate::security::oauth::OAuthEndpoints>>>,
    /// Single-use pending authorizations keyed by the opaque state.
    pub oauth_pending: Arc<Mutex<HashMap<String, oauth::PendingOAuth>>>,
    /// Column cipher for private notes/photos; `None` keeps plaintext (dev).
    pub data_cipher: Option<Arc<crate::security::encryption::AesGcmEncryption>>,
    /// HMAC key for password-reset codes, derived from `DATA_ENCRYPTION_KEY`. `None` without
    /// that key, and then the reset by email is refused.
    password_reset_key: Option<[u8; 32]>,
    /// Set `TRUST_PROXY=1` only behind a proxy that overwrites `X-Forwarded-For`
    /// (the bundled gateway does). It makes the header the rate-limit client key.
    pub trust_proxy: bool,
    /// Open live-update streams (ADR 0030). Signals reach them from handlers in this
    /// process and from each refresh from Postgres.
    pub events: Arc<super::events::EventHub>,
    /// The user rows this replica last loaded or saved. A save writes only the columns that
    /// differ from these (audit M1), so a stale copy cannot undo another replica's change.
    pub(crate) persisted_users: Arc<Mutex<HashMap<i64, users::UserRow>>>,
    /// The domain versions this replica last loaded, by domain name (audit M2). Empty until the
    /// first load, so that load reads every domain.
    pub(crate) domain_seen: Arc<Mutex<HashMap<&'static str, i64>>>,
    /// Bearer token for `GET /metrics` (`PINPOINT_METRICS_TOKEN`). `None` keeps the
    /// endpoint off, so an unset deployment exposes no metrics.
    pub metrics_token: Option<String>,
}

/// Which deployable this `AppState` backs (controls persistence ownership).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    /// Combined binary (`pinpoint-server`) — owns everything.
    All,
    Auth,
    Users,
    Locations,
    MapOnly,
    /// E2E message service (port 8007): public bundles, envelopes and read state.
    Messages,
    /// Diagnostics ingestion service (port 8005): reports only.
    Diag,
    /// Admin API service (port 8006): users, audit, report triage.
    Admin,
}

impl ServiceKind {
    /// Stable lowercase name for `/status` and `/api/v1/services`.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Auth => "auth",
            Self::Users => "users",
            Self::Locations => "locations",
            Self::MapOnly => "map",
            Self::Messages => "messages",
            Self::Diag => "diag",
            Self::Admin => "admin",
        }
    }

    pub fn owns_users(self) -> bool {
        matches!(self, Self::All | Self::Auth)
    }
    /// Roles whose grants include the credential columns of `pinpoint_users`.
    pub fn may_load_user_secrets(self) -> bool {
        matches!(self, Self::All | Self::Auth | Self::Users)
    }
    pub fn owns_friendships(self) -> bool {
        matches!(self, Self::All | Self::Users)
    }
    pub fn owns_shares(self) -> bool {
        matches!(self, Self::All | Self::Locations)
    }
    pub fn owns_locations(self) -> bool {
        matches!(self, Self::All | Self::Locations)
    }
    pub fn owns_checkins(self) -> bool {
        matches!(self, Self::All | Self::Locations)
    }
    pub fn owns_emergencies(self) -> bool {
        matches!(self, Self::All | Self::Locations)
    }
    pub fn owns_reports(self) -> bool {
        matches!(self, Self::All | Self::Diag | Self::Admin)
    }
    pub fn owns_audit(self) -> bool {
        matches!(self, Self::All | Self::Admin)
    }
    pub fn owns_messages(self) -> bool {
        matches!(self, Self::All | Self::Messages)
    }
    pub fn owns_snapshot(self) -> bool {
        matches!(self, Self::All)
    }

    pub fn lock_key(self) -> i64 {
        match self {
            Self::All => 1,
            Self::Auth => 2,
            Self::Users => 3,
            Self::Locations => 4,
            Self::MapOnly => 5,
            Self::Messages => 8,
            Self::Diag => 6,
            Self::Admin => 7,
        }
    }
}

/// OAuth clients and secrets configured by the environment at startup.
fn default_oauth_clients() -> (
    HashMap<String, crate::security::oauth::OAuthClient>,
    HashMap<String, String>,
    HashMap<String, crate::security::oauth::OAuthEndpoints>,
) {
    let mut clients = HashMap::new();
    let mut secrets = HashMap::new();
    let mut endpoints = HashMap::new();
    if let Some((client, secret)) = crate::security::oauth::OAuthClient::google_from_env() {
        endpoints.insert("google".to_string(), client.endpoints());
        secrets.insert("google".to_string(), secret);
        clients.insert("google".to_string(), client);
    }
    if let Some((client, secret)) = crate::security::oauth::OAuthClient::github_from_env() {
        endpoints.insert("github".to_string(), client.endpoints());
        secrets.insert("github".to_string(), secret);
        clients.insert("github".to_string(), client);
    }
    (clients, secrets, endpoints)
}

/// Parse `DATA_ENCRYPTION_KEY`. Unset or blank means no key, which only a server without a
/// database may run with. Any other value must be a base64 key of exactly 32 bytes.
fn parse_data_key(
    raw: Option<&str>,
) -> Result<Option<crate::security::encryption::EncryptionKey>, String> {
    use base64::Engine;
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(raw))
        .map_err(|_| {
            "DATA_ENCRYPTION_KEY must be a base64 32-byte key. Generate one with `openssl rand -base64 32`."
                .to_string()
        })?;
    crate::security::encryption::EncryptionKey::from_bytes(&bytes)
        .map(Some)
        .map_err(|_| {
            format!(
                "DATA_ENCRYPTION_KEY must decode to exactly 32 bytes, but it decodes to {} bytes.",
                bytes.len()
            )
        })
}

/// Column cipher for private notes and photos. `DATA_ENCRYPTION_KEY` is a base64 32-byte key;
/// an invalid value refuses to start rather than silently storing plaintext.
/// `validate_security_env` reports the same problem before this runs.
fn data_cipher_from_env() -> Option<Arc<crate::security::encryption::AesGcmEncryption>> {
    let raw = std::env::var("DATA_ENCRYPTION_KEY").ok();
    refuse_to_start_on(parse_data_key(raw.as_deref()))
        .map(|key| Arc::new(crate::security::encryption::AesGcmEncryption::new(key)))
}

/// The HMAC key for password-reset codes. It is derived from `DATA_ENCRYPTION_KEY`, so the
/// stored digests cannot be checked without the server key, and the encryption key itself is
/// used for one purpose only. Unset means no key: a server without a database runs without one.
fn password_reset_key_from_env() -> Option<[u8; 32]> {
    use hmac::{Hmac, Mac};
    let raw = std::env::var("DATA_ENCRYPTION_KEY").ok();
    let key = refuse_to_start_on(parse_data_key(raw.as_deref()))?;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes()).ok()?;
    mac.update(b"pinpoint password reset code key v1");
    let mut derived = [0u8; 32];
    derived.copy_from_slice(&mac.finalize().into_bytes());
    Some(derived)
}

/// Stop the start when a security setting is malformed. `validate_security_env` checks
/// every setting before anything reads them, so this is the one place a bad value can
/// stop the process.
fn refuse_to_start_on<T>(setting: Result<T, String>) -> T {
    setting.unwrap_or_else(|message| panic!("{message}"))
}

/// Parse `TRUST_PROXY`. Unset, blank, `0`, `false` or `no` mean no proxy; `1`, `true` or
/// `yes` mean one, in any letter case. Any other value is refused, so a misspelling cannot
/// quietly switch the setting off.
fn parse_trust_proxy(raw: Option<&str>) -> Result<bool, String> {
    let value = raw.unwrap_or_default().trim();
    match value.to_ascii_lowercase().as_str() {
        "" | "0" | "false" | "no" => Ok(false),
        "1" | "true" | "yes" => Ok(true),
        _ => Err(format!(
            "TRUST_PROXY must be 1, true, yes, 0, false, no, or unset, got {value:?}."
        )),
    }
}

/// `TRUST_PROXY=1|true|yes` marks the server as running behind a trusted proxy.
fn trust_proxy_from_env() -> bool {
    let raw = std::env::var("TRUST_PROXY").ok();
    refuse_to_start_on(parse_trust_proxy(raw.as_deref()))
}

/// Check every security setting read from the environment before the server starts.
///
/// A bad value stops the process with a message that names the variable. None of these
/// settings falls back to a default when it is malformed: a quietly ignored timeout or
/// proxy setting would leave a weaker configuration running without anyone noticing.
pub fn validate_security_env(get: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    sessions::parse_idle_minutes(get("PINPOINT_SESSION_IDLE_MINUTES").as_deref())?;
    sessions::parse_max_days(get("PINPOINT_SESSION_MAX_DAYS").as_deref())?;
    parse_trust_proxy(get("TRUST_PROXY").as_deref())?;
    parse_data_key(get("DATA_ENCRYPTION_KEY").as_deref())?;
    parse_pool_settings(&get)?;
    crate::server::metrics::parse_metrics_token(get("PINPOINT_METRICS_TOKEN").as_deref())?;
    Ok(())
}

/// Database pool settings for the server. The defaults are sqlx's own limit of ten
/// connections, a five-second wait for a free one, and no statement limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolSettings {
    pub max_connections: u32,
    pub acquire_timeout_secs: u64,
    /// Longest a statement may run, in milliseconds. Zero means no limit.
    pub statement_timeout_ms: u64,
}

/// Read the `PINPOINT_DB_*` pool settings. A malformed value stops the start, as the other
/// startup settings do, so a typo cannot quietly change the pool size or the timeouts.
pub fn parse_pool_settings(get: impl Fn(&str) -> Option<String>) -> Result<PoolSettings, String> {
    let max_connections = whole_number(
        get("PINPOINT_DB_MAX_CONNECTIONS").as_deref(),
        "PINPOINT_DB_MAX_CONNECTIONS",
        "connections",
        1,
        200,
        10,
    )?;
    let acquire_timeout_secs = whole_number(
        get("PINPOINT_DB_ACQUIRE_TIMEOUT_SECS").as_deref(),
        "PINPOINT_DB_ACQUIRE_TIMEOUT_SECS",
        "seconds",
        1,
        300,
        5,
    )?;
    let statement_timeout_ms = whole_number(
        get("PINPOINT_DB_STATEMENT_TIMEOUT_MS").as_deref(),
        "PINPOINT_DB_STATEMENT_TIMEOUT_MS",
        "milliseconds",
        0,
        3_600_000,
        0,
    )?;
    Ok(PoolSettings {
        max_connections: max_connections as u32,
        acquire_timeout_secs: acquire_timeout_secs as u64,
        statement_timeout_ms: statement_timeout_ms as u64,
    })
}

fn whole_number(
    raw: Option<&str>,
    name: &str,
    unit: &str,
    min: i64,
    max: i64,
    default: i64,
) -> Result<i64, String> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(default);
    };
    match raw.parse::<i64>() {
        Ok(number) if (min..=max).contains(&number) => Ok(number),
        _ => Err(format!(
            "{name} must be a whole number of {unit} from {min} to {max}, got {raw:?}. Unset it to use the default of {default}."
        )),
    }
}

/// Pool options for the server's database. Each new connection runs the statement timeout
/// when one is set, so a runaway query ends with an error instead of holding a connection.
fn pool_options(settings: PoolSettings) -> sqlx::postgres::PgPoolOptions {
    let statement_timeout_ms = settings.statement_timeout_ms;
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(settings.max_connections)
        .acquire_timeout(std::time::Duration::from_secs(
            settings.acquire_timeout_secs,
        ))
        .after_connect(move |conn, _meta| {
            Box::pin(async move {
                if statement_timeout_ms > 0 {
                    let statement = format!("SET statement_timeout = {statement_timeout_ms}");
                    sqlx::query(&statement).execute(conn).await?;
                }
                Ok(())
            })
        })
}

#[cfg(test)]
mod startup_settings_tests {
    use super::{parse_pool_settings, parse_trust_proxy, validate_security_env, PoolSettings};
    use std::collections::HashMap;

    /// A stand-in for the process environment, built from name/value pairs.
    fn env(pairs: &[(&str, String)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        move |name: &str| map.get(name).cloned()
    }

    /// Base64 of 32 zero bytes, which the key check accepts.
    fn valid_key() -> String {
        format!("{}=", "A".repeat(43))
    }

    #[test]
    fn a_short_metrics_token_stops_the_start_and_names_the_variable() {
        let short = env(&[("PINPOINT_METRICS_TOKEN", "too-short".to_string())]);
        let message = validate_security_env(short).expect_err("a short token is refused");
        assert!(message.contains("PINPOINT_METRICS_TOKEN"), "{message}");
        let long = env(&[("PINPOINT_METRICS_TOKEN", "k".repeat(40))]);
        assert!(validate_security_env(long).is_ok());
    }

    #[test]
    fn an_unset_environment_is_valid() {
        assert_eq!(validate_security_env(env(&[])), Ok(()));
    }

    #[test]
    fn a_complete_valid_configuration_is_accepted() {
        let settings = [
            ("PINPOINT_SESSION_IDLE_MINUTES", "30".to_string()),
            ("PINPOINT_SESSION_MAX_DAYS", "7".to_string()),
            ("TRUST_PROXY", "1".to_string()),
            ("DATA_ENCRYPTION_KEY", valid_key()),
        ];
        assert_eq!(validate_security_env(env(&settings)), Ok(()));
    }

    #[test]
    fn each_bad_setting_is_refused_and_named() {
        let bad_values = [
            ("PINPOINT_SESSION_IDLE_MINUTES", "soon"),
            ("PINPOINT_SESSION_IDLE_MINUTES", "0"),
            ("PINPOINT_SESSION_MAX_DAYS", "-1"),
            ("PINPOINT_SESSION_MAX_DAYS", "a month"),
            ("TRUST_PROXY", "on"),
            ("DATA_ENCRYPTION_KEY", "not base64 at all!"),
            ("DATA_ENCRYPTION_KEY", "AAAA"),
            ("PINPOINT_DB_MAX_CONNECTIONS", "0"),
            ("PINPOINT_DB_ACQUIRE_TIMEOUT_SECS", "301"),
            ("PINPOINT_DB_STATEMENT_TIMEOUT_MS", "-1"),
        ];
        for (name, value) in bad_values {
            let error = validate_security_env(env(&[(name, value.to_string())]))
                .expect_err("a malformed setting must stop the start");
            assert!(error.contains(name), "{error}");
        }
    }

    #[test]
    fn pool_settings_default_when_unset_and_take_tuned_values() {
        assert_eq!(
            parse_pool_settings(env(&[])),
            Ok(PoolSettings {
                max_connections: 10,
                acquire_timeout_secs: 5,
                statement_timeout_ms: 0,
            })
        );
        let tuned = parse_pool_settings(env(&[
            ("PINPOINT_DB_MAX_CONNECTIONS", "25".to_string()),
            ("PINPOINT_DB_STATEMENT_TIMEOUT_MS", "5000".to_string()),
        ]))
        .expect("valid pool settings");
        assert_eq!(tuned.max_connections, 25);
        assert_eq!(tuned.acquire_timeout_secs, 5);
        assert_eq!(tuned.statement_timeout_ms, 5000);
    }

    #[test]
    fn trust_proxy_accepts_the_documented_words_in_any_case() {
        for yes in ["1", "true", "YES", " True "] {
            assert_eq!(parse_trust_proxy(Some(yes)), Ok(true), "{yes}");
        }
        for no in ["0", "false", "No", ""] {
            assert_eq!(parse_trust_proxy(Some(no)), Ok(false), "{no:?}");
        }
        assert_eq!(parse_trust_proxy(None), Ok(false));
        assert!(parse_trust_proxy(Some("maybe")).is_err());
    }
}

/// Delete share rows whose friendship no longer exists.
///
/// Unfriending used to delete the friendship row and leave its shares behind. Reloads now
/// ignore such rows (`Store::drop_orphaned_shares`), and this removes them from the database
/// as well. Only the role that owns `pinpoint_shares` may delete from it, so only the
/// shares-owning service runs this, and a role without the privilege just logs a warning.
async fn prune_orphaned_shares(pool: &sqlx::PgPool) {
    match sqlx::query(
        "DELETE FROM pinpoint_shares WHERE friendship_id NOT IN (SELECT id FROM pinpoint_friendships)",
    )
    .execute(pool)
    .await
    {
        Ok(result) if result.rows_affected() > 0 => {
            tracing::info!(
                "removed {} share row(s) whose friendship no longer exists",
                result.rows_affected()
            );
        }
        Ok(_) => {}
        Err(error) => {
            tracing::warn!("could not remove share rows whose friendship is gone: {error}");
        }
    }
}

/// How many times the server tries to reach the database named by `DATABASE_URL`.
const DATABASE_CONNECT_ATTEMPTS: u32 = 5;

/// Connect to the database, pausing 1, 2, 4 and 8 seconds between attempts.
///
/// When it still cannot connect, the process stops. Running in memory instead would
/// accept writes, lose them at the next restart, and show every user a success. Unsetting
/// `DATABASE_URL` is the deliberate way to run without persistence.
async fn connect_or_refuse(database_url: &str, settings: PoolSettings) -> sqlx::PgPool {
    let mut attempt = 1;
    loop {
        let options = pool_options(settings);
        match options.connect(database_url).await {
            Ok(pool) => return pool,
            Err(error) if attempt < DATABASE_CONNECT_ATTEMPTS => {
                tracing::warn!(
                    "Postgres did not answer (attempt {attempt} of {DATABASE_CONNECT_ATTEMPTS}): {error}. Retrying."
                );
                tokio::time::sleep(std::time::Duration::from_secs(1u64 << (attempt - 1))).await;
                attempt += 1;
            }
            Err(error) => panic!(
                "DATABASE_URL is set, but Postgres did not answer after {DATABASE_CONNECT_ATTEMPTS} attempts: {error}. Refusing to run in memory, because writes would be lost at the next restart. Fix the database, or unset DATABASE_URL to run without persistence."
            ),
        }
    }
}

/// Private notes are encrypted at rest, so a database-backed server refuses to start without a key.
fn check_data_key(key: Option<&str>) -> Result<(), String> {
    match key.map(str::trim) {
        Some(value) if !value.is_empty() => Ok(()),
        _ => Err("DATA_ENCRYPTION_KEY must be set when DATABASE_URL is set, because private notes are stored encrypted at rest. Generate one with `openssl rand -base64 32`.".to_string()),
    }
}

/// Marks an encrypted column value (`enc:v1:` + base64 nonce||ciphertext).
const NOTE_CIPHER_PREFIX: &str = "enc:v1:";

impl AppState {
    /// Encrypt one private-note field. Without a configured key (in-memory
    /// mode only; Postgres requires a key) the value is returned unchanged.
    /// A crypto failure is an error: a private field is never written in
    /// plaintext, so the caller must refuse the save.
    pub fn encrypt_note(&self, plaintext: &str) -> Result<String, String> {
        let Some(cipher) = &self.data_cipher else {
            return Ok(plaintext.to_string());
        };
        cipher
            .encrypt_string(plaintext)
            .map(|ciphertext| format!("{NOTE_CIPHER_PREFIX}{ciphertext}"))
            .map_err(|error| {
                tracing::error!("note encryption failed; refusing to store the field");
                format!("note encryption failed: {error}")
            })
    }

    /// Stored form of one private-note field: encrypted unless it already is.
    pub fn note_field_at_rest(&self, stored: &str) -> Result<String, String> {
        if stored.starts_with(NOTE_CIPHER_PREFIX) {
            Ok(stored.to_string())
        } else {
            self.encrypt_note(stored)
        }
    }

    /// Encrypt place-note rows written before the key was required. Runs once at boot.
    async fn encrypt_legacy_place_notes(&self) {
        // Only the locations owner reads and writes place notes.
        if !self.owner.owns_locations() {
            return;
        }
        let Some(pool) = &self.pg else { return };
        let rows = match sqlx::query_as::<_, (i64, String, String, Option<String>)>(
            "SELECT id, label, message, photo FROM pinpoint_place_notes",
        )
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!("warning: could not check place notes for encryption: {error}");
                return;
            }
        };
        let mut encrypted = 0usize;
        for (id, label, message, photo) in rows {
            // A row that cannot be encrypted stays as it is and is retried on
            // the next boot; reads still accept legacy plaintext.
            let (Ok(label_at_rest), Ok(message_at_rest)) = (
                self.note_field_at_rest(&label),
                self.note_field_at_rest(&message),
            ) else {
                tracing::warn!(
                    "warning: could not encrypt place note {id}; leaving it for the next boot"
                );
                continue;
            };
            let photo_at_rest = match photo.as_deref().map(|p| self.note_field_at_rest(p)) {
                Some(Ok(value)) => Some(value),
                Some(Err(_)) => {
                    tracing::warn!(
                        "warning: could not encrypt place note {id}; leaving it for the next boot"
                    );
                    continue;
                }
                None => None,
            };
            if label_at_rest == label && message_at_rest == message && photo_at_rest == photo {
                continue;
            }
            let result = sqlx::query(
                "UPDATE pinpoint_place_notes SET label = $1, message = $2, photo = $3 WHERE id = $4",
            )
            .bind(&label_at_rest)
            .bind(&message_at_rest)
            .bind(&photo_at_rest)
            .bind(id)
            .execute(pool)
            .await;
            if result.is_ok() {
                encrypted += 1;
            }
        }
        if encrypted > 0 {
            tracing::info!("encrypted {encrypted} legacy private note row(s) at rest");
        }
    }

    /// Decrypt one private-note field. Legacy plaintext and a missing key return
    /// the stored value unchanged; a ciphertext is never silently dropped.
    pub fn decrypt_note_text(&self, stored: &str) -> String {
        let Some(rest) = stored.strip_prefix(NOTE_CIPHER_PREFIX) else {
            return stored.to_string();
        };
        let Some(cipher) = &self.data_cipher else {
            return stored.to_string();
        };
        cipher.decrypt_string(rest).unwrap_or_else(|_| {
            tracing::warn!("note decryption failed; returning the stored ciphertext");
            stored.to_string()
        })
    }

    /// Decrypt the three private fields of a note.
    pub fn decrypt_note(&self, note: &crate::models::PlaceNote) -> crate::models::PlaceNote {
        crate::models::PlaceNote {
            label: self.decrypt_note_text(&note.label),
            message: self.decrypt_note_text(&note.message),
            photo: note
                .photo
                .as_deref()
                .map(|photo| self.decrypt_note_text(photo)),
            ..note.clone()
        }
    }
}
impl AppState {
    pub fn new() -> Self {
        Self::for_owner(ServiceKind::All)
    }
    pub fn for_owner(owner: ServiceKind) -> Self {
        let (oauth_clients, oauth_secrets, provider_endpoints) = default_oauth_clients();
        Self {
            store: Arc::new(Mutex::new(Store::new())),
            pg: None,
            owner,
            last_persist_at: Arc::new(Mutex::new(None)),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            deleted_users: Arc::new(Mutex::new(HashSet::new())),
            auth_rate: Arc::new(AuthRateLimiter::new()),
            oauth_clients: Arc::new(Mutex::new(oauth_clients)),
            oauth_secrets: Arc::new(Mutex::new(oauth_secrets)),
            provider_endpoints: Arc::new(Mutex::new(provider_endpoints)),
            oauth_pending: Arc::new(Mutex::new(HashMap::new())),
            data_cipher: data_cipher_from_env(),
            password_reset_key: password_reset_key_from_env(),
            trust_proxy: trust_proxy_from_env(),
            events: Arc::new(super::events::EventHub::new()),
            persisted_users: Arc::new(Mutex::new(HashMap::new())),
            domain_seen: Arc::new(Mutex::new(HashMap::new())),
            metrics_token: None,
        }
    }

    /// State over an existing Postgres pool, without running migrations or loading
    /// the store. The Postgres tests use it to act as one restricted role: their
    /// pool runs `SET ROLE` on every connection.
    pub fn over_pool_for(owner: ServiceKind, pool: sqlx::PgPool) -> Self {
        let mut app = Self::for_owner(owner);
        app.pg = Some(pool);
        app
    }

    pub async fn from_env() -> Self {
        Self::from_env_for(ServiceKind::All).await
    }

    pub async fn from_env_for(owner: ServiceKind) -> Self {
        // Checked first, in every mode, so a bad security setting stops the start even
        // when the server would run in memory.
        refuse_to_start_on(validate_security_env(|name| std::env::var(name).ok()));
        let database_url = std::env::var("DATABASE_URL").unwrap_or_default();
        if database_url.trim().is_empty() {
            return Self::for_owner(owner);
        }
        if let Err(message) = check_data_key(std::env::var("DATA_ENCRYPTION_KEY").ok().as_deref()) {
            panic!("{message}");
        }
        let settings = refuse_to_start_on(parse_pool_settings(|name| std::env::var(name).ok()));
        let pool = connect_or_refuse(&database_url, settings).await;
        let (oauth_clients, oauth_secrets, provider_endpoints) = default_oauth_clients();
        let app = AppState {
            store: Arc::new(Mutex::new(Store::new())),
            pg: Some(pool),
            owner,
            last_persist_at: Arc::new(Mutex::new(None)),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            deleted_users: Arc::new(Mutex::new(HashSet::new())),
            auth_rate: Arc::new(AuthRateLimiter::new()),
            oauth_clients: Arc::new(Mutex::new(oauth_clients)),
            oauth_secrets: Arc::new(Mutex::new(oauth_secrets)),
            provider_endpoints: Arc::new(Mutex::new(provider_endpoints)),
            oauth_pending: Arc::new(Mutex::new(HashMap::new())),
            data_cipher: data_cipher_from_env(),
            password_reset_key: password_reset_key_from_env(),
            trust_proxy: trust_proxy_from_env(),
            events: Arc::new(super::events::EventHub::new()),
            persisted_users: Arc::new(Mutex::new(HashMap::new())),
            domain_seen: Arc::new(Mutex::new(HashMap::new())),
            metrics_token: crate::server::metrics::parse_metrics_token(
                std::env::var("PINPOINT_METRICS_TOKEN").ok().as_deref(),
            )
            .ok()
            .flatten(),
        };
        app.init_postgres().await;
        app.encrypt_legacy_place_notes().await;
        app
    }

    async fn init_postgres(&self) {
        let Some(pool) = &self.pg else { return };
        // Services never change the schema. The pinpoint_migrator role does, through
        // pinpoint-migrate. A service whose schema is behind must not run on it.
        let pending = crate::server::migrations::pending_migrations(pool).await;
        if !pending.is_empty() {
            panic!(
                "the database schema is behind: migrations {pending:?} are not recorded. \
                 Run pinpoint-migrate with the pinpoint_migrator role first."
            );
        }
        if self.owner.owns_shares() {
            prune_orphaned_shares(pool).await;
        }
        if self.load_normalized().await {
            return;
        }
        let loaded: Option<(serde_json::Value,)> =
            sqlx::query_as("SELECT data FROM pinpoint_state WHERE id = 1")
                .fetch_optional(pool)
                .await
                .ok()
                .flatten();
        if let Some((data,)) = loaded {
            if let Ok(store) = serde_json::from_value::<Store>(data) {
                *self
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = store;
                let _ = self.persist().await;
                return;
            }
        }
        self.persist().await;
    }

    /// Reloads the domains whose version moved since this replica last loaded them (audit M2).
    /// Domains that did not move keep their in-memory data.
    async fn load_normalized(&self) -> bool {
        let Some(pool) = &self.pg else {
            return false;
        };
        // Read the versions before any data. A write that commits after this read bumps a
        // version this replica has not seen, so the next refresh loads it. Reading the data
        // first could skip a write that lands in between.
        let versions = read_domain_versions(pool).await;
        // Without versions (migration 25 not applied, or no read grant), every domain reloads
        // as it did before, and nothing is remembered.
        let trusted = !versions.is_empty();
        let loads = |domain: Domain| domain != Domain::Messages || self.owner.owns_messages();
        let changed = if trusted {
            let seen = self
                .domain_seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            changed_domains(&versions, &seen, loads)
        } else {
            Domain::ALL
                .into_iter()
                .filter(|domain| loads(*domain))
                .collect()
        };
        if changed.is_empty() {
            return true;
        }

        let mut fresh = Store::default();
        fresh.next_user_id = 1;
        fresh.next_friendship_id = 1;
        fresh.next_share_id = 1;
        fresh.next_check_in_id = 1;
        fresh.next_emergency_id = 1;
        fresh.next_report_id = 1;
        fresh.next_audit_id = 1;
        fresh.next_message_id = 1;
        if changed.contains(&Domain::Users) && !self.load_users(&mut fresh).await {
            return false;
        }
        if changed.contains(&Domain::Friendships) {
            self.load_friendships(&mut fresh).await;
        }
        if changed.contains(&Domain::Locations) {
            self.load_locations_domain(&mut fresh).await;
        }
        if changed.contains(&Domain::Diagnostics) {
            self.load_diagnostics(&mut fresh).await;
        }
        if changed.contains(&Domain::Messages) {
            self.load_messages_domain(&mut fresh).await;
        }

        // Swap only the reloaded domains in. The replaced ones are kept aside so that open
        // streams hear about changes made by other replicas and services. Skipped while
        // nobody is listening.
        let mut incoming = Store::default();
        let changes = {
            let mut current = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            current.raise_counters(&fresh, &changed);
            let mut replaced = Store::default();
            domains::move_domains(&mut current, &mut replaced, &changed);
            domains::move_domains(&mut fresh, &mut incoming, &changed);
            let changes = if self.events.has_subscribers() {
                super::events::changed_streams(
                    &replaced,
                    &incoming,
                    self.owner.owns_messages(),
                    self.owner.owns_locations(),
                )
            } else {
                Vec::new()
            };
            domains::move_domains(&mut incoming, &mut current, &changed);
            if changed
                .iter()
                .any(|domain| matches!(domain, Domain::Friendships | Domain::Locations))
            {
                let orphaned = current.drop_orphaned_shares();
                if orphaned > 0 {
                    tracing::info!(
                        "ignored {orphaned} share row(s) whose friendship no longer exists"
                    );
                }
            }
            changes
        };
        self.events.publish_changes(changes);
        if trusted {
            let mut seen = self
                .domain_seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for domain in &changed {
                if let Some(version) = versions.get(domain.name()) {
                    seen.insert(domain.name(), *version);
                }
            }
        }
        true
    }

    pub async fn refresh_from_db(&self) {
        let Some(_) = &self.pg else { return };
        self.load_normalized().await;
    }

    /// Whether a database is configured, as opposed to the in-memory demo mode.
    pub fn uses_postgres(&self) -> bool {
        self.pg.is_some()
    }

    /// How this instance keeps its data, for the health, status and sync
    /// reports.
    pub fn storage_mode(&self) -> &'static str {
        if self.uses_postgres() {
            "postgres"
        } else {
            "in-memory"
        }
    }

    /// Probe the database with a trivial query. `None` when no database is
    /// configured; `Some(Err(reason))` when one is but does not answer.
    pub async fn probe_database(&self) -> Option<Result<(), String>> {
        let pool = self.pg.as_ref()?;
        Some(
            sqlx::query("SELECT 1")
                .fetch_one(pool)
                .await
                .map(|_| ())
                .map_err(|error| error.to_string()),
        )
    }

    /// Writes the snapshot. `true` when every part was kept, or when there is no database and
    /// nothing is written. `false` when a part or the commit was refused, so the caller can
    /// undo the change it just made.
    pub async fn persist(&self) -> bool {
        let Some(pool) = &self.pg else { return true };
        let mut tx = match pool.begin().await {
            Ok(tx) => tx,
            Err(error) => {
                tracing::error!(%error, "snapshot not saved: no database transaction");
                return false;
            }
        };
        if let Err(error) = sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(self.owner.lock_key())
            .execute(&mut *tx)
            .await
        {
            tracing::error!(%error, "snapshot not saved: the write lock could not be taken");
            return false;
        }
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot();
        {
            let deleted = self
                .deleted_users
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            strip_deleted_users(&mut store, &deleted);
        }
        let mut all_saved = true;
        // Each part of the snapshot is written inside its own savepoint. A refused write
        // rolls back that part only: the other parts still commit, and the failure is logged
        // by name. Before, one refused statement aborted the whole transaction, and the
        // commit's own failure was ignored.
        if self.owner.owns_snapshot() {
            let data = serde_json::to_value(&store).unwrap_or_default();
            savepoint(&mut tx, "snapshot_state").await;
            let result = sqlx::query(
                "INSERT INTO pinpoint_state(id, data) VALUES (1, $1) ON CONFLICT (id) DO UPDATE SET data = EXCLUDED.data",
            )
            .bind(data)
            .execute(&mut *tx)
            .await
            .map(|_| ());
            all_saved &= settle(&mut tx, "snapshot_state", result).await;
        }
        savepoint(&mut tx, "users").await;
        let mut users_written = Vec::new();
        let result = match self.persist_users(&mut tx, &store).await {
            Ok(rows) => {
                users_written = rows;
                Ok(())
            }
            Err(error) => Err(error),
        };
        all_saved &= settle(&mut tx, "users", result).await;

        savepoint(&mut tx, "friendships").await;
        let result = self.persist_friendships(&mut tx, &store).await;
        all_saved &= settle(&mut tx, "friendships", result).await;

        savepoint(&mut tx, "locations").await;
        let result = self.persist_locations_domain(&mut tx, &store).await;
        all_saved &= settle(&mut tx, "locations", result).await;

        savepoint(&mut tx, "counters").await;
        let result = self.persist_counters(&mut tx, &store).await;
        all_saved &= settle(&mut tx, "counters", result).await;

        match tx.commit().await {
            Ok(()) => {
                // Only a committed save becomes the baseline for the next one (audit M1).
                self.persisted_users
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .extend(users_written);
                *self
                    .last_persist_at
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(SystemTime::now());
                all_saved
            }
            Err(error) => {
                tracing::error!(%error, "snapshot not saved: the transaction did not commit");
                false
            }
        }
    }

    /// The id counters this service owns, written with the rest of the snapshot.
    async fn persist_counters(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        store: &Store,
    ) -> Result<(), sqlx::Error> {
        if self.owner.owns_users() {
            sqlx::query("UPDATE pinpoint_counters SET next_user_id=$1 WHERE id=1")
                .bind(store.next_user_id)
                .execute(&mut **tx)
                .await?;
        }
        if self.owner.owns_friendships() {
            sqlx::query("UPDATE pinpoint_counters SET next_friendship_id=$1 WHERE id=1")
                .bind(store.next_friendship_id)
                .execute(&mut **tx)
                .await?;
        }
        if self.owner.owns_shares() {
            sqlx::query("UPDATE pinpoint_counters SET next_share_id=$1, next_checkin_id=$2, next_emergency_id=$3 WHERE id=1")
                .bind(store.next_share_id)
                .bind(store.next_check_in_id)
                .bind(store.next_emergency_id)
                .execute(&mut **tx)
                .await?;
        }
        if self.owner.owns_reports() {
            sqlx::query("UPDATE pinpoint_counters SET next_report_id=$1 WHERE id=1")
                .bind(store.next_report_id)
                .execute(&mut **tx)
                .await?;
        }
        if self.owner.owns_audit() {
            sqlx::query("UPDATE pinpoint_counters SET next_audit_id=$1 WHERE id=1")
                .bind(store.next_audit_id)
                .execute(&mut **tx)
                .await?;
        }
        Ok(())
    }
}
/// Opens the savepoint that guards one part of a snapshot write.
async fn savepoint(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, part: &'static str) {
    if let Err(error) = sqlx::query(&format!("SAVEPOINT {part}"))
        .execute(&mut **tx)
        .await
    {
        tracing::error!(%error, part, "snapshot save: a savepoint could not be opened");
    }
}

/// Keeps one part's writes when they all succeeded. When one was refused, rolls back to
/// the part's savepoint so only that part is undone and the transaction stays usable.
/// `true` when the part's writes were kept.
async fn settle(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    part: &'static str,
    result: Result<(), sqlx::Error>,
) -> bool {
    match result {
        Ok(()) => {
            if let Err(error) = sqlx::query(&format!("RELEASE SAVEPOINT {part}"))
                .execute(&mut **tx)
                .await
            {
                tracing::error!(%error, part, "snapshot save: a savepoint could not be released");
            }
            true
        }
        Err(error) => {
            tracing::error!(%error, part, "snapshot save refused: this part was not saved, the other parts were");
            if let Err(error) = sqlx::query(&format!("ROLLBACK TO SAVEPOINT {part}"))
                .execute(&mut **tx)
                .await
            {
                tracing::error!(%error, part, "snapshot save: the rollback to the savepoint failed");
            }
            false
        }
    }
}

#[cfg(test)]
impl AppState {
    /// A state whose database cannot be reached: every snapshot save is refused. Lets a test
    /// exercise the refused-save path without PostgreSQL.
    pub(crate) fn with_refusing_database(mut self) -> Self {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(200))
            .connect_lazy("postgres://pinpoint:unused@127.0.0.1:1/pinpoint")
            .expect("a lazy pool parses its address");
        self.pg = Some(pool);
        self
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::ServiceKind;

    #[test]
    fn ownership_matrix_is_exclusive() {
        assert!(ServiceKind::Auth.owns_users());
        assert!(!ServiceKind::Auth.owns_friendships());
        assert!(!ServiceKind::Auth.owns_shares());
        assert!(ServiceKind::Users.owns_friendships());
        assert!(!ServiceKind::Users.owns_users());
        assert!(!ServiceKind::Users.owns_locations());
        assert!(ServiceKind::Locations.owns_shares());
        assert!(ServiceKind::Locations.owns_locations());
        assert!(ServiceKind::Locations.owns_checkins());
        assert!(ServiceKind::Locations.owns_emergencies());
        assert!(!ServiceKind::Locations.owns_users());
        assert!(!ServiceKind::MapOnly.owns_users());
        assert!(!ServiceKind::MapOnly.owns_friendships());
        assert!(!ServiceKind::MapOnly.owns_locations());
        assert!(ServiceKind::Diag.owns_reports());
        assert!(!ServiceKind::Diag.owns_audit());
        assert!(!ServiceKind::Diag.owns_users());
        assert!(ServiceKind::Admin.owns_reports());
        assert!(ServiceKind::Admin.owns_audit());
        assert!(!ServiceKind::Admin.owns_users());
        assert!(!ServiceKind::Admin.owns_snapshot());
        assert!(ServiceKind::All.owns_users());
        assert!(ServiceKind::All.owns_snapshot());
        assert!(!ServiceKind::Auth.owns_snapshot());
    }

    #[test]
    fn lock_keys_are_distinct_per_service() {
        let kinds = [
            ServiceKind::All,
            ServiceKind::Auth,
            ServiceKind::Users,
            ServiceKind::Locations,
            ServiceKind::MapOnly,
            ServiceKind::Diag,
            ServiceKind::Admin,
        ];
        let keys: Vec<i64> = kinds.iter().map(|k| k.lock_key()).collect();
        let mut deduped = keys.clone();
        deduped.sort_unstable();
        deduped.dedup();
        assert_eq!(deduped.len(), keys.len(), "lock keys must be distinct");
        assert!(keys.iter().all(|k| *k > 0));
    }

    #[test]
    fn erased_users_are_stripped_from_every_persisted_domain() {
        use super::{strip_deleted_users, Store};
        use crate::models::{
            AdminAuditEntry, CheckIn, DiagnosticReport, EmergencyAlert, FriendLocation, Friendship,
            LocationShare, User,
        };
        use std::collections::HashSet;

        fn user(id: i64) -> User {
            User {
                id,
                username: String::new(),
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

        let mut store = Store {
            users: vec![user(1), user(2)],
            friendships: vec![Friendship {
                id: 10,
                requester_id: 2,
                receiver_id: 1,
                requester_name: "User 2".into(),
                receiver_name: "User 1".into(),
                status: "accepted".into(),
                created_at: None,
                responded_at: None,
            }],
            shares: vec![LocationShare {
                id: 20,
                friendship_id: 10,
                owner_id: 2,
                direction: "to_friend".into(),
                precision_level: "exact".into(),
                is_active: true,
                last_location_update_at: None,
                expires_at: None,
                label: None,
            }],
            locations: vec![FriendLocation {
                user_id: 2,
                user_name: "User 2".into(),
                latitude: 0.0,
                longitude: 0.0,
                precision_level: "exact".into(),
                updated_at: "now".into(),
                accuracy: None,
            }],
            check_ins: vec![CheckIn {
                id: 30,
                user_id: 2,
                user_name: "User 2".into(),
                latitude: 0.0,
                longitude: 0.0,
                note: String::new(),
                kind: "manual".into(),
                created_at: "now".into(),
            }],
            emergencies: vec![EmergencyAlert {
                id: 40,
                user_id: 2,
                user_name: "User 2".into(),
                latitude: 0.0,
                longitude: 0.0,
                created_at: "now".into(),
                resolved: false,
            }],
            diagnostic_reports: vec![DiagnosticReport {
                id: 50,
                user_id: Some(2),
                username: Some("User 2".into()),
                category: "other".into(),
                message: "test".into(),
                app_version: "1.5.2".into(),
                platform: "web".into(),
                status: "open".into(),
                created_at: "now".into(),
            }],
            admin_audit: vec![AdminAuditEntry {
                id: 60,
                actor_id: 2,
                actor_username: "User 2".into(),
                action: "user.self_delete".into(),
                target: "user:2".into(),
                detail: None,
                created_at: "now".into(),
            }],
            ..Default::default()
        };

        let deleted: HashSet<i64> = [2].into_iter().collect();
        strip_deleted_users(&mut store, &deleted);

        assert_eq!(store.users.len(), 1);
        assert_eq!(store.users[0].id, 1);
        assert!(store.friendships.is_empty());
        assert!(store.shares.is_empty());
        assert!(store.locations.is_empty());
        assert!(store.check_ins.is_empty());
        assert!(store.emergencies.is_empty());
        assert!(store.diagnostic_reports.is_empty());
        assert!(store.admin_audit.is_empty());
    }
}

#[cfg(test)]
mod notes_at_rest_tests {
    use super::*;
    use crate::security::encryption::{AesGcmEncryption, EncryptionKey};
    use std::sync::Arc;

    fn encrypted_state() -> AppState {
        let mut state = AppState::for_owner(ServiceKind::All);
        let key = EncryptionKey::from_bytes(&[7u8; 32]).unwrap();
        state.data_cipher = Some(Arc::new(AesGcmEncryption::new(key)));
        state
    }

    #[test]
    fn a_data_key_is_required_when_postgres_is_configured() {
        assert!(check_data_key(None).is_err());
        assert!(check_data_key(Some("   ")).is_err());
        assert!(check_data_key(Some("c29tZS1rZXk=")).is_ok());
    }

    #[test]
    fn legacy_plaintext_note_fields_are_encrypted_exactly_once() {
        let state = encrypted_state();
        let once = state.note_field_at_rest("Home").unwrap();
        assert!(once.starts_with(NOTE_CIPHER_PREFIX));
        assert_eq!(state.decrypt_note_text(&once), "Home");
        assert_eq!(
            state.note_field_at_rest(&once).unwrap(),
            once,
            "encrypted fields are left alone"
        );
    }

    #[test]
    fn a_note_field_is_never_stored_as_plaintext_when_a_key_is_configured() {
        let state = encrypted_state();
        let stored = state.encrypt_note("Private").unwrap();
        assert!(stored.starts_with(NOTE_CIPHER_PREFIX));
        assert!(!stored.contains("Private"));
    }
}
