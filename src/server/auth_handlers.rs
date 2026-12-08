//! Auth service handlers (/api/v1/auth/*) with real server-side sessions.
use axum::{
    extract::{Extension, OriginalUri, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    Json,
};
use rand::RngCore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::security_events::{self, Signal};
use super::state::{AppState, PasswordSaved, MFA_CODE_LIMIT};
use super::{error_envelope, error_with_status, CurrentUser, IntoResponse};

/// One valid Argon2id hash used only to equalize login timing for unknown or
/// inactive accounts. It is never compared for access, so it hashes a random
/// throwaway secret: only its cost has to match a real hash.
fn dummy_password_hash() -> &'static str {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| {
        let throwaway = format!("{:032x}", rand::random::<u128>());
        crate::security::password::hash_password(&throwaway, 0)
    })
}

fn user_json(u: &crate::models::User) -> Value {
    json!({
        "id": u.id,
        "username": super::usernames::effective(u),
        "account_nonce": u.account_nonce,
        "email": u.email,
        "full_name": u.full_name,
        "role": u.role,
        "is_active": u.is_active,
        "must_change_password": u.must_change_password,
        "admin_reset_pending": u.admin_reset_pending,
        "mfa_enabled": u.mfa_enabled,
        "auth_method": u.auth_method,
    })
}

/// Session cookie on HTTPS. The `__Host-` prefix makes the browser reject a
/// copy scoped to a parent domain or a subdomain path, so a sibling host
/// cannot overwrite the session.
const HOST_SESSION_COOKIE: &str = "__Host-pinpoint_session";
/// Loopback HTTP dev keeps the plain name: `__Host-` requires `Secure`.
const SESSION_COOKIE: &str = "session_id";

/// The one answer for a refused sign-up. Duplicate emails get it too, so the
/// response never reveals which addresses already have an account.
const REGISTRATION_FAILED_MESSAGE: &str = "Could not register the account. Try again.";

pub(crate) fn session_cookie(session_id: &str, secure: bool) -> String {
    if secure {
        format!("{HOST_SESSION_COOKIE}={session_id}; Path=/; HttpOnly; SameSite=Lax; Secure")
    } else {
        format!("{SESSION_COOKIE}={session_id}; Path=/; HttpOnly; SameSite=Lax")
    }
}

/// Whether the session cookie gets `Secure`. HTTPS always does: TLS proxies
/// forward the original scheme in `X-Forwarded-Proto`, and an absolute-form
/// `https` request URI also counts. Plain HTTP is accepted only for a loopback
/// host (local development). Any other host gets `Secure`, so a browser never
/// keeps the session cookie from an unencrypted connection to a hosted server.
pub(crate) fn request_is_secure(headers: &HeaderMap, uri: &axum::http::Uri) -> bool {
    uri.scheme_str() == Some("https")
        || headers
            .get("x-forwarded-proto")
            .and_then(|value| value.to_str().ok())
            .map(|proto| proto.eq_ignore_ascii_case("https"))
            .unwrap_or(false)
        || host_is_remote(headers)
}

/// True when the `Host` header names a host other than loopback. A missing
/// header counts as local: HTTP/1.1 requires one, so only in-process callers
/// omit it.
fn host_is_remote(headers: &HeaderMap) -> bool {
    let Some(host) = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    // Drop the port. A bracketed IPv6 literal such as `[::1]:8000` keeps only `::1`.
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or_default(),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    let loopback_name =
        name.eq_ignore_ascii_case("localhost") || name.to_ascii_lowercase().ends_with(".localhost");
    let loopback_ip = name
        .parse::<std::net::IpAddr>()
        .map(|ip| ip.is_loopback())
        .unwrap_or(false);
    !(loopback_name || loopback_ip)
}

/// Both names are cleared: a client may still hold the legacy HTTP cookie
/// after an HTTPS login, and the `__Host-` variant needs `Secure` even to be
/// expired.
pub(crate) fn clear_cookies() -> [&'static str; 2] {
    [
        "session_id=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        "__Host-pinpoint_session=; Path=/; HttpOnly; SameSite=Lax; Secure; Max-Age=0",
    ]
}

pub(crate) fn append_clear_cookies(resp: &mut axum::response::Response) {
    for cookie in clear_cookies() {
        resp.headers_mut()
            .append("Set-Cookie", HeaderValue::from_static(cookie));
    }
}

/// A server-made token as a header value. Tokens and cookies are ASCII by
/// construction, so a failure is a server bug: the handler answers 500 instead
/// of panicking, and hands out no session.
#[allow(clippy::result_large_err)] // axum::Response is the error type by design
pub(super) fn token_header(value: &str) -> Result<HeaderValue, axum::response::Response> {
    HeaderValue::from_str(value).map_err(|_| {
        error_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL",
            "The session could not be started. Try again.",
        )
    })
}

/// The CSRF header and the `Set-Cookie` header of a session response.
#[allow(clippy::result_large_err)] // axum::Response is the error type by design
fn session_headers(
    csrf: &str,
    cookie: &str,
) -> Result<(HeaderValue, HeaderValue), axum::response::Response> {
    Ok((token_header(csrf)?, token_header(cookie)?))
}

fn session_response(
    user: &crate::models::User,
    csrf: &str,
    session_id: &str,
    secure: bool,
) -> axum::response::Response {
    let mut resp = (
        StatusCode::OK,
        Json(json!({
            // Legacy field kept empty for older clients; sessions are opaque
            // cookies now (ADR-0012). `expires_in` is the sliding idle window.
            "access_token": "",
            "token_type": "session",
            "expires_in": super::state::session_idle_seconds(),
            "csrf_token": csrf,
            "user": user_json(user),
        })),
    )
        .into_response();
    let (csrf_header, cookie_header) =
        match session_headers(csrf, &session_cookie(session_id, secure)) {
            Ok(headers) => headers,
            Err(failure) => return failure,
        };
    resp.headers_mut().insert("X-CSRF-Token", csrf_header);
    resp.headers_mut().insert("Set-Cookie", cookie_header);
    resp
}

pub(super) fn unauthenticated() -> axum::response::Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({"error": {"code": "UNAUTHENTICATED", "message": "Sign in required."}})),
    )
        .into_response()
}

/// Count one failed sign-in and lock the account for 15 minutes after five in a row.
fn record_failed_login(state: &AppState, user_id: i64) {
    let mut store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut locked = false;
    if let Some(u) = store.users.iter_mut().find(|u| u.id == user_id) {
        u.failed_login_attempts = u.failed_login_attempts.saturating_add(1);
        if u.failed_login_attempts >= 5 {
            u.locked_until =
                Some((chrono::Utc::now() + chrono::Duration::minutes(15)).to_rfc3339());
            locked = true;
        }
    }
    drop(store);
    if locked {
        security_events::record(Signal::AccountLocked, Some(user_id), "/api/v1/auth/login");
    }
}

/// `POST /auth/login` — password verification + real session cookie.
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let email = body
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");

    let invalid = || {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": {"code": "INVALID_CREDENTIALS", "message": "Invalid email or password."}})),
        )
            .into_response()
    };
    // Scope the store lock so it is never held across the session await.
    let user = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_email(email).cloned()
    };
    let Some(user) = user else {
        // Do the same Argon2 work as a real user so response timing does not
        // reveal whether an email exists.
        let _ = crate::security::password::verify_password(password, dummy_password_hash());
        security_events::record(Signal::SignInFailed, None, "/api/v1/auth/login");
        return invalid();
    };
    if !user.is_active {
        let _ = crate::security::password::verify_password(password, dummy_password_hash());
        security_events::record(Signal::SignInFailed, Some(user.id), "/api/v1/auth/login");
        return invalid();
    }
    // Lockout check.
    if let Some(until) = &user.locked_until {
        if until.as_str() > "2026-01-01T00:00:00Z" {
            let now = chrono::Utc::now().to_rfc3339();
            if until.as_str() > now.as_str() {
                security_events::record(Signal::AccountLocked, Some(user.id), "/api/v1/auth/login");
                return (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({"error": {"code": "ACCOUNT_LOCKED", "message": "Account temporarily locked. Try again later."}})),
                )
                    .into_response();
            }
        }
    }
    let ok = match &user.password_hash {
        Some(h) => crate::security::password::verify_password(password, h),
        None => false,
    };
    let user_id = user.id;
    if !ok {
        security_events::record(Signal::SignInFailed, Some(user_id), "/api/v1/auth/login");
        record_failed_login(&state, user_id);
        return invalid();
    }
    // Transparent upgrade: legacy PBKDF2 hashes are re-hashed to Argon2id.
    if crate::security::password::needs_rehash(user.password_hash.as_deref().unwrap_or_default()) {
        let new_hash = crate::security::password::hash_password(password, 0);
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(u) = store.users.iter_mut().find(|u| u.id == user_id) {
            u.password_hash = Some(new_hash);
        }
    }
    // MFA gate: enrolled users must present a valid TOTP in the login body.
    // The TOTP state is read from Postgres, so a change made on another replica
    // (enrolment, disable) applies here at once.
    let user = match state.sql_load_mfa(user_id).await {
        Some((secret, enabled, last_step)) => crate::models::User {
            totp_secret: secret,
            mfa_enabled: enabled,
            mfa_last_step: last_step,
            ..user
        },
        None => user,
    };
    if user.mfa_enabled {
        let now = chrono::Utc::now().timestamp() as u64;
        let code = body.get("totp").and_then(Value::as_str).unwrap_or("");
        let step = user
            .totp_secret
            .as_deref()
            .and_then(|s| crate::security::mfa::verify_totp(s, code, now));
        // The step is consumed in Postgres, so a replayed code fails on any replica.
        let accepted = match step {
            Some(st) if st > user.mfa_last_step => state
                .sql_accept_totp_step(user_id, st, false)
                .await
                .then_some(st),
            _ => None,
        };
        match accepted {
            Some(st) => {
                let mut store = state
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(u) = store.users.iter_mut().find(|u| u.id == user.id) {
                    u.mfa_last_step = st;
                }
            }
            None => {
                // A wrong or replayed code counts toward the lockout, like a wrong password.
                security_events::record(Signal::MfaFailed, Some(user_id), "/api/v1/auth/login");
                record_failed_login(&state, user_id);
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({"error": {"code": "MFA_REQUIRED", "message": "A valid 6-digit authenticator code is required."}})),
                )
                    .into_response();
            }
        }
    }

    // Reset only once the whole sign-in has succeeded, including the MFA step.
    {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(u) = store.users.iter_mut().find(|u| u.id == user_id) {
            u.failed_login_attempts = 0;
            u.locked_until = None;
        }
    }

    let (session_id, csrf) = state.create_session(user.id, "email", false).await;
    session_response(&user, &csrf, &session_id, request_is_secure(&headers, &uri))
}

/// `POST /auth/register`.
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let email = body
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");
    let full_name = body
        .get("full_name")
        .and_then(Value::as_str)
        .unwrap_or("New User")
        .to_string();
    let name_check = crate::security::validation::validate_name(&full_name);
    if !name_check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &name_check.errors.join("; "));
    }
    if email.is_empty() {
        return error_envelope("VALIDATION_FAILED", "email is required");
    }
    let email_check = crate::security::validation::validate_email(&email);
    if !email_check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &email_check.errors.join("; "));
    }
    if !crate::security::validation::validate_password(password).is_valid() {
        return error_envelope(
            "VALIDATION_FAILED",
            "password must be at least 8 characters",
        );
    }
    // The email pre-check avoids a duplicate insert and a confusing error.
    {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if store.find_user_by_email(&email).is_some() {
            // Same answer as any other refused sign-up, so the response never
            // confirms that an address already has an account.
            return error_envelope("REGISTRATION_FAILED", REGISTRATION_FAILED_MESSAGE);
        }
    }
    let password_hash = crate::security::password::hash_password(
        password,
        crate::security::password::DEFAULT_ITERS,
    );
    // Persist the row before creating the session. A session or the next
    // request can land on another replica, so a memory-only account must never
    // be acknowledged with 201.
    let id = match state
        .sql_insert_user_strict(&email, &full_name, "resident", Some(&password_hash))
        .await
    {
        Ok(id) => id,
        Err(error) => {
            tracing::error!(%error, "registration insert failed");
            return error_envelope("REGISTRATION_FAILED", REGISTRATION_FAILED_MESSAGE);
        }
    };
    let account_nonce = state.account_nonce_for(id).await;
    let username = state.new_account_handle(id).await;
    let user = crate::models::User {
        id,
        username,
        account_nonce,
        email: email.clone(),
        full_name: full_name.clone(),
        role: "resident".into(),
        is_active: true,
        must_change_password: false,
        password_hash: Some(password_hash),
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
    };
    {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.next_user_id = store.next_user_id.max(id + 1);
        store.users.push(user.clone());
    }

    let (session_id, csrf) = state.create_session(id, "email", false).await;
    let mut resp = (
        StatusCode::CREATED,
        Json(json!({
            "access_token": "",
            "token_type": "session",
            "expires_in": super::state::session_idle_seconds(),
            "csrf_token": csrf,
            "user": user_json(&user),
        })),
    )
        .into_response();
    let (csrf_header, cookie_header) = match session_headers(
        &csrf,
        &session_cookie(&session_id, request_is_secure(&headers, &uri)),
    ) {
        Ok(headers) => headers,
        Err(failure) => return failure,
    };
    resp.headers_mut().insert("X-CSRF-Token", csrf_header);
    resp.headers_mut().insert("Set-Cookie", cookie_header);
    resp
}

/// `POST /auth/logout` — revoke the current session and clear the cookie.
pub async fn logout(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let mut resp = (
        StatusCode::OK,
        Json(json!({"message": "Successfully logged out"})),
    )
        .into_response();
    // The cookie is cleared only once the server has revoked the session. If the
    // revocation could not be saved, the cookie stays so the sign-out can be retried.
    if let Some(Extension(cu)) = cu {
        if !state.delete_session(&cu.session_id).await {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "SESSION_NOT_REVOKED",
                "Could not sign out on the server. Try again.",
            );
        }
    }
    append_clear_cookies(&mut resp);
    resp
}

/// `POST /auth/session` — validate the session cookie and return the user.
pub async fn session(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(user) = store.find_user_by_id(cu.user_id).cloned() else {
        return unauthenticated();
    };
    drop(store);
    let csrf_header = match token_header(&cu.csrf_token) {
        Ok(value) => value,
        Err(failure) => return failure,
    };
    let mut resp = (StatusCode::OK, Json(json!({ "user": user_json(&user) }))).into_response();
    resp.headers_mut().insert("X-CSRF-Token", csrf_header);
    resp
}

/// `GET /auth/me`.
pub async fn me(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match store.find_user_by_id(cu.user_id) {
        Some(user) => {
            let csrf_header = match token_header(&cu.csrf_token) {
                Ok(value) => value,
                Err(failure) => return failure,
            };
            let mut resp = (StatusCode::OK, Json(user_json(user))).into_response();
            // Lets a reloaded page re-arm the CSRF double-submit without a
            // second credential (the cookie is HttpOnly and unreadable to JS).
            resp.headers_mut().insert("X-CSRF-Token", csrf_header);
            resp
        }
        None => unauthenticated(),
    }
}

/// `POST /auth/mfa/enroll` — generate a TOTP secret for the session user.
/// The TOTP state of a user: `(secret, enabled, last_step)`. Postgres is the
/// source when it is configured, so every replica sees the same enrolment.
pub(super) async fn mfa_state(
    state: &AppState,
    user_id: i64,
) -> Option<(Option<String>, bool, u64)> {
    if let Some(stored) = state.sql_load_mfa(user_id).await {
        return Some(stored);
    }
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    store
        .find_user_by_id(user_id)
        .map(|u| (u.totp_secret.clone(), u.mfa_enabled, u.mfa_last_step))
}

/// Mirrors a change into the in-memory copy used by this replica's handlers.
fn set_mfa_memory(
    state: &AppState,
    user_id: i64,
    secret: Option<String>,
    enabled: bool,
    step: u64,
) {
    let mut store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(u) = store.users.iter_mut().find(|u| u.id == user_id) {
        u.totp_secret = secret;
        u.mfa_enabled = enabled;
        u.mfa_last_step = step;
    }
}

/// `POST /auth/mfa/enroll` — generate a TOTP secret for the session user.
pub async fn mfa_enroll(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let email = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match store.find_user_by_id(cu.user_id) {
            Some(me) => me.email.clone(),
            None => return unauthenticated(),
        }
    };
    let secret = crate::security::mfa::generate_secret();
    let uri = crate::security::mfa::otpauth_uri(&secret, &email, "Pinpoint");
    if !state.sql_set_totp_secret(cu.user_id, &secret).await {
        return error_envelope(
            "MFA_UNAVAILABLE",
            "Two-factor setup could not be saved. Try again.",
        );
    }
    set_mfa_memory(&state, cu.user_id, Some(secret.clone()), false, 0);
    // The same URI as a QR code, so an authenticator app can scan it. `null` only when
    // the URI is too long for the QR generator, which the manual key covers.
    let qr_svg = crate::security::qrcode::qr_svg(&uri);
    // `manual_key` is the base32 form authenticator apps read when a person types the
    // key. `secret` stays base64, the form the server stores, for existing clients.
    let manual_key = crate::security::mfa::manual_key(&secret).unwrap_or_default();
    (
        StatusCode::OK,
        Json(json!({
            "secret": secret,
            "manual_key": manual_key,
            "otpauth_uri": uri,
            "qr_svg": qr_svg,
        })),
    )
        .into_response()
}

/// The one answer for a wrong or already-used authenticator code.
fn invalid_mfa_code() -> axum::response::Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({"error": {"code": "INVALID_MFA_CODE", "message": "Invalid or already-used authenticator code."}})),
    )
        .into_response()
}

/// Refuse an authenticator-code guess once the account's window is full. The check
/// runs before any code is verified, so a refused request learns nothing, not even
/// whether the code it sent was right.
async fn mfa_code_throttled(state: &AppState, user_id: i64) -> Option<axum::response::Response> {
    let wait = state
        .throttle_shared("mfa-code", &format!("user:{user_id}"), MFA_CODE_LIMIT)
        .await?;
    security_events::record(Signal::RateLimited, Some(user_id), "/api/v1/auth/mfa");
    Some(super::rate_limited(
        wait,
        "Too many authenticator code attempts. Try again later.",
    ))
}

/// `POST /auth/mfa/verify` {code} — confirm enrolment / consume the step.
pub async fn mfa_verify(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let code = body.get("code").and_then(Value::as_str).unwrap_or("");
    if let Some(refused) = mfa_code_throttled(&state, cu.user_id).await {
        return refused;
    }
    let now = chrono::Utc::now().timestamp() as u64;
    let Some((secret, _enabled, last_step)) = mfa_state(&state, cu.user_id).await else {
        return unauthenticated();
    };
    let Some(secret) = secret else {
        return error_envelope("MFA_NOT_ENROLLED", "No MFA secret to verify.");
    };
    let accepted =
        crate::security::mfa::verify_totp(&secret, code, now).filter(|step| *step > last_step);
    let Some(step) = accepted else {
        security_events::record(
            Signal::MfaFailed,
            Some(cu.user_id),
            "/api/v1/auth/mfa/verify",
        );
        return invalid_mfa_code();
    };
    // Enables MFA only if this request is the one that consumes the step.
    if !state.sql_accept_totp_step(cu.user_id, step, true).await {
        return invalid_mfa_code();
    }
    set_mfa_memory(&state, cu.user_id, Some(secret), true, step);
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.mfa_enable",
        &format!("user:{}", cu.user_id),
        None,
    )
    .await;
    (StatusCode::OK, Json(json!({ "mfa_enabled": true }))).into_response()
}

/// `GET /auth/mfa/status`.
pub async fn mfa_status(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let enabled = mfa_state(&state, cu.user_id)
        .await
        .map(|(_, enabled, _)| enabled)
        .unwrap_or(false);
    (StatusCode::OK, Json(json!({ "mfa_enabled": enabled }))).into_response()
}

/// `POST /auth/mfa/disable` - disable MFA after proving a current TOTP code.
///
/// A live session alone is not enough: a stolen cookie must not remove the
/// second factor. The code uses the same replay guard as `/auth/mfa/verify`.
pub async fn mfa_disable(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let code = body.get("code").and_then(Value::as_str).unwrap_or("");
    if let Some(refused) = mfa_code_throttled(&state, cu.user_id).await {
        return refused;
    }
    let now = chrono::Utc::now().timestamp() as u64;
    let Some((secret, _enabled, last_step)) = mfa_state(&state, cu.user_id).await else {
        return unauthenticated();
    };
    let Some(secret) = secret else {
        return error_envelope("MFA_NOT_ENROLLED", "No MFA secret to disable.");
    };
    let accepted =
        crate::security::mfa::verify_totp(&secret, code, now).filter(|step| *step > last_step);
    let Some(step) = accepted else {
        security_events::record(
            Signal::MfaFailed,
            Some(cu.user_id),
            "/api/v1/auth/mfa/disable",
        );
        return invalid_mfa_code();
    };
    // Consumes the step, then clears the secret, so a code cannot be replayed.
    if !state.sql_accept_totp_step(cu.user_id, step, false).await
        || !state.sql_clear_totp(cu.user_id).await
    {
        return invalid_mfa_code();
    }
    set_mfa_memory(&state, cu.user_id, None, false, 0);
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.mfa_disable",
        &format!("user:{}", cu.user_id),
        None,
    )
    .await;
    (StatusCode::OK, Json(json!({ "mfa_enabled": false }))).into_response()
}

/// `POST /auth/password/change` and `/auth/password/force-change`.
pub async fn change_password(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let new_password = body
        .get("new_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    let current_password = body
        .get("current_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    let confirm = body
        .get("confirm_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    if new_password != confirm {
        return error_envelope("VALIDATION_FAILED", "new passwords do not match");
    }
    if !crate::security::validation::validate_password(new_password).is_valid() {
        return error_envelope(
            "VALIDATION_FAILED",
            "password must be at least 8 characters",
        );
    }
    // Argon2 takes tens of milliseconds, and the store lock is shared by every request.
    // Read the stored hash under the lock, verify and hash outside it, then swap the
    // new hash in only if the account still holds the hash that was verified.
    let (verified_hash, verified_must_change) = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(user) = store.users.iter().find(|u| u.id == cu.user_id) else {
            return unauthenticated();
        };
        (user.password_hash.clone(), user.must_change_password)
    };
    // A normal change must prove the current password; the force-change path is for
    // accounts the server already flagged as must-change and has no current password
    // to check.
    if !verified_must_change {
        let Some(hash) = verified_hash.as_deref() else {
            return error_envelope("VALIDATION_FAILED", "This account has no password.");
        };
        if current_password.is_empty()
            || !crate::security::password::verify_password(current_password, hash)
        {
            security_events::record(
                Signal::PasswordChangeFailed,
                Some(cu.user_id),
                "/api/v1/auth/password/change",
            );
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": {"code": "INVALID_CREDENTIALS", "message": "Current password is incorrect."}})),
            )
                .into_response();
        }
    }
    let new_hash = crate::security::password::hash_password(
        new_password,
        crate::security::password::DEFAULT_ITERS,
    );
    // One AppState operation saves the change: PostgreSQL first, then this replica's
    // memory. The store reloads from PostgreSQL every few seconds, so a hash held only
    // in memory is lost at the next reload: the old password comes back and the new
    // one stops working.
    match state
        .change_password_hash(
            cu.user_id,
            (verified_hash.as_deref(), verified_must_change),
            new_hash,
        )
        .await
    {
        PasswordSaved::Saved => {}
        PasswordSaved::Missing => return unauthenticated(),
        PasswordSaved::Stale => {
            return error_with_status(
                StatusCode::CONFLICT,
                "PASSWORD_CHANGED",
                "The password changed while this request was running. Sign in again and retry.",
            );
        }
        PasswordSaved::Unavailable => {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORE_UNAVAILABLE",
                "The new password could not be saved. Nothing changed; try again.",
            );
        }
    }
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.password_change",
        &format!("user:{}", cu.user_id),
        verified_must_change.then_some("forced"),
    )
    .await;
    // Revoke every session for the user (regular + forced change). The new password
    // is saved; if the old sessions could not be revoked, say so instead of claiming success.
    if !state.delete_user_sessions(cu.user_id).await {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSIONS_NOT_REVOKED",
            "The password changed, but other sessions could not be signed out. Sign out everywhere again.",
        );
    }
    let mut resp = (
        StatusCode::OK,
        Json(json!({"message": "Password changed."})),
    )
        .into_response();
    append_clear_cookies(&mut resp);
    resp
}

pub async fn force_change_password(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    change_password(State(state), cu, Json(body)).await
}

/// Public session descriptor. The full session id is a bearer secret, so only
/// an 8-hex-character prefix is exposed; it is enough to revoke one session.
fn session_json(s: &super::state::StoredSession, current_session: &str) -> Value {
    let prefix: String = s.session_id.chars().take(8).collect();
    json!({
        "id": prefix,
        "current": s.session_id == current_session,
        "auth_method": s.auth_method,
        "mfa_pending": s.mfa_pending,
        "created_at": s.created_at.to_rfc3339(),
        "last_activity": s.last_activity.to_rfc3339(),
    })
}

/// `GET /auth/sessions` — list the caller's active sessions (device management).
pub async fn list_sessions(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let sessions = state.list_sessions(cu.user_id).await;
    let items: Vec<Value> = sessions
        .iter()
        .map(|s| session_json(s, &cu.session_id))
        .collect();
    (StatusCode::OK, Json(json!({ "sessions": items }))).into_response()
}

/// `DELETE /auth/sessions/:id` — revoke one of the caller's sessions by prefix.
pub async fn revoke_session(
    State(state): State<AppState>,
    axum::extract::Path(prefix): axum::extract::Path<String>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let prefix = prefix.trim().to_ascii_lowercase();
    if prefix.len() < 8 || !prefix.chars().all(|c| c.is_ascii_hexdigit()) {
        return error_envelope("VALIDATION_FAILED", "invalid session id");
    }
    let Some(target) = state
        .list_sessions(cu.user_id)
        .await
        .into_iter()
        .find(|s| s.session_id.starts_with(&prefix))
    else {
        return error_envelope("NOT_FOUND", "session not found");
    };
    let revoking_current = target.session_id == cu.session_id;
    let prefix: String = target.session_id.chars().take(8).collect();
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.session_revoke",
        &format!("user:{}/session:{prefix}", cu.user_id),
        None,
    )
    .await;
    if !state.delete_session(&target.session_id).await {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSION_NOT_REVOKED",
            "The session could not be revoked. Try again.",
        );
    }
    let mut resp = (
        StatusCode::OK,
        Json(json!({"message": "Session revoked.", "current": revoking_current})),
    )
        .into_response();
    if revoking_current {
        append_clear_cookies(&mut resp);
    }
    resp
}

/// `POST /auth/logout-all` — revoke every session for the caller.
pub async fn logout_all(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.sessions_revoke_all",
        &format!("user:{}", cu.user_id),
        None,
    )
    .await;
    if !state.delete_user_sessions(cu.user_id).await {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSIONS_NOT_REVOKED",
            "Some sessions could not be signed out. Try again.",
        );
    }
    let mut resp = (
        StatusCode::OK,
        Json(json!({"message": "All sessions revoked."})),
    )
        .into_response();
    append_clear_cookies(&mut resp);
    resp
}

// ---------------------------------------------------------------------------
// Anonymous (device-bound) accounts — ADR-0009 phase 2
// ---------------------------------------------------------------------------

/// Strip formatting so a user can type the code with or without dashes/spaces.
fn normalize_recovery_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// 160-bit one-time recovery code, shown once, stored only as a hash.
/// A plain SHA-256 is enough here (unlike passwords): the code is uniformly
/// random, so there is no dictionary to brute-force.
fn generate_recovery_code() -> String {
    let mut bytes = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut bytes);
    let hex: String = bytes.iter().map(|b| format!("{:02X}", b)).collect();
    hex.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("-")
}

fn recovery_code_hash(code: &str) -> String {
    let normalized = normalize_recovery_code(code);
    let digest = Sha256::digest(normalized.as_bytes());
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

fn anonymous_response(
    status: StatusCode,
    user: &crate::models::User,
    csrf: &str,
    session_id: &str,
    recovery_code: &str,
    secure: bool,
) -> axum::response::Response {
    let mut resp = (
        status,
        Json(json!({
            "token_type": "session",
            "expires_in": super::state::session_idle_seconds(),
            "csrf_token": csrf,
            "user": user_json(user),
            "recovery_code": recovery_code,
            "recovery_notice": "Store this code now. It is shown once and is the only way to recover this anonymous account.",
        })),
    )
        .into_response();
    let (csrf_header, cookie_header) =
        match session_headers(csrf, &session_cookie(session_id, secure)) {
            Ok(headers) => headers,
            Err(failure) => return failure,
        };
    resp.headers_mut().insert("X-CSRF-Token", csrf_header);
    resp.headers_mut().insert("Set-Cookie", cookie_header);
    resp
}

/// `POST /auth/anonymous` — create a device-bound anonymous account.
pub async fn anonymous(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    Json(body): Json<Value>,
) -> axum::response::Response {
    // One active session per install: a repeated tap must not create a second
    // anonymous account or a second session.
    if cu.is_some() {
        return (
            StatusCode::CONFLICT,
            Json(json!({"error": {"code": "ALREADY_SIGNED_IN", "message": "A session is already active. Sign out before creating another anonymous account."}})),
        )
            .into_response();
    }
    let device_name = body
        .get("device_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Anonymous device")
        .to_string();
    let name_check = crate::security::validation::validate_name(&device_name);
    if !name_check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &name_check.errors.join("; "));
    }
    let public_key = body
        .get("public_key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if public_key.as_deref().is_some_and(|key| {
        key.chars().count() > 512 || crate::security::validation::contains_display_control(key)
    }) {
        return error_envelope("VALIDATION_FAILED", "public_key is invalid");
    }
    let recovery_code = generate_recovery_code();
    let recovery_hash = recovery_code_hash(&recovery_code);

    // The row is written before the session exists, so a session never points
    // at an account that Postgres does not hold.
    let id = match state
        .sql_insert_anonymous_user(&device_name, public_key.as_deref(), &recovery_hash)
        .await
    {
        Ok(id) => id,
        Err(_) => {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORE_UNAVAILABLE",
                "The account could not be created. Try again.",
            );
        }
    };
    let account_nonce = state.account_nonce_for(id).await;
    let username = state.new_account_handle(id).await;
    let user = crate::models::User {
        id,
        username,
        account_nonce,
        // Unroutable by design: an anonymous account has no email inbox.
        email: format!("anon-{id}@device.pinpoint.invalid"),
        full_name: device_name,
        role: "resident".into(),
        is_active: true,
        must_change_password: false,
        password_hash: None,
        totp_secret: None,
        mfa_enabled: false,
        mfa_last_step: 0,
        failed_login_attempts: 0,
        locked_until: None,
        auth_method: "anonymous".into(),
        public_key,
        recovery_code_hash: Some(recovery_hash),
        identity_subject: None,
        admin_reset_pending: false,
    };
    {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.next_user_id = store.next_user_id.max(id + 1);
        store.users.push(user.clone());
    }

    let (session_id, csrf) = state.create_session(id, "anonymous", false).await;
    anonymous_response(
        StatusCode::CREATED,
        &user,
        &csrf,
        &session_id,
        &recovery_code,
        request_is_secure(&headers, &uri),
    )
}

/// `POST /auth/anonymous/recover` — restore an anonymous account on a new
/// device with a recovery code. The code rotates on every use (single-use).
pub async fn anonymous_recover(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let code = body
        .get("recovery_code")
        .and_then(Value::as_str)
        .unwrap_or("");
    if normalize_recovery_code(code).len() < 32 {
        security_events::record(
            Signal::RecoveryFailed,
            None,
            "/api/v1/auth/anonymous/recover",
        );
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": {"code": "INVALID_RECOVERY_CODE", "message": "Invalid recovery code."}})),
        )
            .into_response();
    }
    let hash = recovery_code_hash(code);
    let new_code = generate_recovery_code();
    let new_hash = recovery_code_hash(&new_code);

    let user = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(found) = store.users.iter().find(|u| {
            u.auth_method == "anonymous" && u.recovery_code_hash.as_deref() == Some(hash.as_str())
        }) else {
            security_events::record(
                Signal::RecoveryFailed,
                None,
                "/api/v1/auth/anonymous/recover",
            );
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": {"code": "INVALID_RECOVERY_CODE", "message": "Invalid recovery code."}})),
            )
                .into_response();
        };
        found.clone()
    };
    // One conditional UPDATE rotates the code only while the old one is still
    // current, so a recovery code works once, even across replicas.
    match state
        .sql_rotate_recovery_code(user.id, &hash, &new_hash)
        .await
    {
        Ok(true) => {}
        Ok(false) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": {"code": "INVALID_RECOVERY_CODE", "message": "Invalid recovery code."}})),
            )
                .into_response();
        }
        Err(_) => {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORE_UNAVAILABLE",
                "Recovery is unavailable right now. Try again.",
            );
        }
    }
    {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(stored) = store.users.iter_mut().find(|u| u.id == user.id) {
            stored.recovery_code_hash = Some(new_hash);
        }
    }

    super::admin_handlers::record_admin_action(
        &state,
        user.id,
        "user.recover",
        &format!("user:{}", user.id),
        None,
    )
    .await;
    let (session_id, csrf) = state.create_session(user.id, "anonymous", false).await;
    anonymous_response(
        StatusCode::OK,
        &user,
        &csrf,
        &session_id,
        &new_code,
        request_is_secure(&headers, &uri),
    )
}

#[cfg(test)]
mod registration_tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    /// CORE-07: a server-made token that cannot be a header value is a 500 with no
    /// session, never a panic in the handler.
    #[test]
    fn a_token_that_is_not_header_text_becomes_a_500_not_a_panic() {
        assert!(token_header("0123abcd-_").is_ok());
        let failure = token_header("bad\ntoken").unwrap_err();
        assert_eq!(failure.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(session_headers("ok", "bad\ncookie").is_err());
    }

    #[test]
    fn session_cookie_uses_the_host_prefix_only_on_https() {
        let secure = session_cookie("abc", true);
        assert!(secure.starts_with("__Host-pinpoint_session=abc;"));
        assert!(secure.contains("; Secure"));
        let plain = session_cookie("abc", false);
        assert!(plain.starts_with("session_id=abc;"));
        assert!(!plain.to_ascii_lowercase().contains("secure"));
    }

    #[test]
    fn clearing_removes_both_cookie_names() {
        let cookies = clear_cookies();
        assert!(cookies.iter().any(|c| c.starts_with("session_id=;")));
        assert!(cookies
            .iter()
            .any(|c| c.starts_with("__Host-pinpoint_session=;") && c.contains("Secure")));
    }

    #[test]
    fn request_is_secure_reads_forwarded_proto() {
        let uri = axum::http::Uri::from_static("/api/v1/auth/login");
        let mut headers = HeaderMap::new();
        assert!(!request_is_secure(&headers, &uri));
        headers.insert("x-forwarded-proto", "HTTPS".parse().unwrap());
        assert!(request_is_secure(&headers, &uri));
        assert!(request_is_secure(
            &HeaderMap::new(),
            &axum::http::Uri::from_static("https://pinpoint.example/api/v1/auth/login")
        ));
    }

    #[test]
    fn plain_http_is_secure_only_for_a_loopback_host() {
        let uri = axum::http::Uri::from_static("/api/v1/auth/login");
        let with_host = |host: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(axum::http::header::HOST, host.parse().unwrap());
            headers
        };
        for local in [
            "127.0.0.1:8000",
            "localhost:8000",
            "[::1]:8000",
            "app.localhost",
            "127.0.0.2",
        ] {
            assert!(
                !request_is_secure(&with_host(local), &uri),
                "{local} is local"
            );
        }
        for remote in [
            "pinpoint.example",
            "pinpoint.example:8000",
            "10.0.0.5:8000",
            "[2001:db8::1]",
        ] {
            assert!(
                request_is_secure(&with_host(remote), &uri),
                "{remote} must be Secure"
            );
        }
    }

    #[tokio::test]
    async fn a_poisoned_store_lock_does_not_stop_the_next_request() {
        let state = AppState::new();
        let store = state.store.clone();
        // A handler that panics while it holds the store lock poisons the mutex.
        let _ = std::thread::spawn(move || {
            let _guard = store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("handler panic while holding the store lock");
        })
        .join();
        assert!(state.store.is_poisoned());
        let app = crate::server::router(state);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"email":"after-poison@example.com","password":"StrongPass!2026","full_name":"After Poison"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn secure_registration_sets_a_host_prefixed_cookie() {
        let app = crate::server::router(AppState::new());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("x-forwarded-proto", "https")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"email":"host-cookie@example.com","password":"StrongPass!2026","full_name":"Host Cookie"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response
            .headers()
            .get("set-cookie")
            .expect("registration must set the session cookie")
            .to_str()
            .unwrap();
        assert!(cookie.starts_with("__Host-pinpoint_session="));
        assert!(cookie.contains("; Secure"));
    }

    #[tokio::test]
    async fn registration_returns_a_usable_session() {
        let app = crate::server::router(AppState::new());
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"email":"new-user@example.com","password":"StrongPass!2026","full_name":"New User"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response
            .headers()
            .get("set-cookie")
            .expect("registration must set the session cookie")
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        let me = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            me.status(),
            StatusCode::OK,
            "the new session must authenticate"
        );
    }

    /// Registers an account without a CSRF header and returns its session cookie.
    async fn register_without_csrf(app: &axum::Router, email: &str) -> String {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email": email, "password": "StrongPass!2026", "full_name": "Stale Cookie"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        response_cookie(&response)
    }

    /// Sign-in as the web client sends it: the browser still holds a session
    /// cookie, and the request has no `X-CSRF-Token`, because the client only
    /// has a token for a session it has already proven.
    async fn sign_in_with_stale_cookie(
        app: &axum::Router,
        cookie: &str,
        email: &str,
    ) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .header("cookie", cookie)
                    .body(Body::from(
                        json!({"email": email, "password": "StrongPass!2026"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    /// A cookie left in the browser from an earlier visit used to turn every
    /// sign-in into `403 CSRF_FAILED`, so the owner could not sign in on the
    /// hosted server and every friend call ran as the old anonymous session.
    #[tokio::test]
    async fn a_stale_session_cookie_does_not_block_sign_in() {
        let app = crate::server::router(AppState::new());
        let email = "stale-cookie@example.com";
        let cookie = register_without_csrf(&app, email).await;

        let response = sign_in_with_stale_cookie(&app, &cookie, email).await;
        let status = response.status();
        let body = json_body(response).await;
        assert_eq!(status, StatusCode::OK, "sign-in was blocked: {body}");
        assert!(
            body["csrf_token"].as_str().is_some_and(|t| !t.is_empty()),
            "the new session must carry its own CSRF token"
        );
    }

    /// The temporary-password gate applies to the requests of the session that
    /// is flagged, not to the sign-in that replaces it.
    #[tokio::test]
    async fn a_stale_temporary_password_session_does_not_block_sign_in() {
        let state = AppState::new();
        let app = crate::server::router(state.clone());
        let email = "temporary-password@example.com";
        let cookie = register_without_csrf(&app, email).await;
        {
            let mut store = state
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for user in store.users.iter_mut() {
                user.must_change_password = true;
            }
        }

        let response = sign_in_with_stale_cookie(&app, &cookie, email).await;
        let status = response.status();
        let body = json_body(response).await;
        assert_eq!(status, StatusCode::OK, "sign-in was blocked: {body}");
    }

    /// Anonymous sign-in keeps its own rule: an active session means 409, so a
    /// repeated tap never creates a second account. The stale-cookie exemption
    /// must not turn that into a CSRF failure or a silent second account.
    #[tokio::test]
    async fn anonymous_sign_in_still_refuses_an_active_session() {
        let app = crate::server::router(AppState::new());
        let cookie = register_without_csrf(&app, "anonymous-rule@example.com").await;

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/anonymous")
                    .header("content-type", "application/json")
                    .header("cookie", cookie)
                    .body(Body::from(
                        json!({"device_name": "Web browser"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = json_body(response).await;
        assert_eq!(body["error"]["code"], "ALREADY_SIGNED_IN");
    }

    /// The exemption is for the routes that start a session only. Any other
    /// write with a live session still needs that session's CSRF token.
    #[tokio::test]
    async fn session_writes_still_require_the_csrf_token() {
        let app = crate::server::router(AppState::new());
        let cookie = register_without_csrf(&app, "csrf-still-enforced@example.com").await;

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/logout")
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    async fn json_body(response: axum::response::Response) -> Value {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn response_cookie(response: &axum::response::Response) -> String {
        response
            .headers()
            .get("set-cookie")
            .expect("response must set the session cookie")
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    async fn post_json(
        app: &axum::Router,
        uri: &str,
        cookie: &str,
        csrf: &str,
        body: Value,
    ) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(uri)
                    .header("content-type", "application/json")
                    .header("cookie", cookie)
                    .header("x-csrf-token", csrf)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn mfa_status(app: &axum::Router, cookie: &str) -> bool {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/mfa/status")
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        json_body(response).await["mfa_enabled"].as_bool().unwrap()
    }

    #[tokio::test]
    async fn self_service_security_changes_are_audited() {
        let state = AppState::new();
        let app = crate::server::router(state.clone());
        let response = post_json(
            &app,
            "/api/v1/auth/register",
            "",
            "",
            json!({
                "email": "audited@example.com",
                "password": "StrongPass!2026",
                "full_name": "Audited User"
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let csrf = json_body(response).await["csrf_token"]
            .as_str()
            .unwrap()
            .to_string();

        // Promote the account so it can read the audit log. The router shares the store.
        {
            let mut store = state
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for user in store.users.iter_mut() {
                user.role = "admin".to_string();
            }
        }

        let response = post_json(&app, "/api/v1/auth/mfa/enroll", &cookie, &csrf, json!({})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let secret = json_body(response).await["secret"]
            .as_str()
            .unwrap()
            .to_string();
        let now = chrono::Utc::now().timestamp() as u64;
        let first = crate::security::mfa::totp(&secret, now).unwrap();
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/verify",
            &cookie,
            &csrf,
            json!({ "code": first }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let next = crate::security::mfa::totp(&secret, now + 30).unwrap();
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/disable",
            &cookie,
            &csrf,
            json!({ "code": next }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/admin/audit")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        let actions: Vec<&str> = body["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry["action"].as_str())
            .collect();
        assert!(actions.contains(&"user.mfa_enable"), "{actions:?}");
        assert!(actions.contains(&"user.mfa_disable"), "{actions:?}");
    }

    #[tokio::test]
    async fn mfa_enrolment_returns_a_scannable_code_and_the_manual_key() {
        let app = crate::server::router(AppState::new());
        let response = post_json(
            &app,
            "/api/v1/auth/register",
            "",
            "",
            json!({
                "email": "qr-enrol@example.com",
                "password": "StrongPass!2026",
                "full_name": "QR Enrol"
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let csrf = json_body(response).await["csrf_token"]
            .as_str()
            .unwrap()
            .to_string();

        let response = post_json(&app, "/api/v1/auth/mfa/enroll", &cookie, &csrf, json!({})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        let manual_key = body["manual_key"].as_str().unwrap();
        let uri = body["otpauth_uri"].as_str().unwrap();

        // The typed key and the QR code carry the same base32 key.
        assert!(uri.starts_with("otpauth://totp/Pinpoint:"), "{uri}");
        assert!(uri.contains(&format!("secret={manual_key}&")), "{uri}");
        assert!(
            crate::security::mfa::base32_decode(manual_key).is_some(),
            "manual key must be base32"
        );
        assert!(
            crate::security::qrcode::qr_matrix(uri).is_some(),
            "URI must fit the QR generator"
        );
        let svg = body["qr_svg"]
            .as_str()
            .expect("qr_svg is present for a normal address");
        assert!(svg.starts_with("<svg "), "not an SVG document");
        assert!(svg.contains("<rect"), "no modules drawn");
    }

    #[tokio::test]
    async fn mfa_code_guesses_stop_once_the_account_window_is_full() {
        let app = crate::server::router(AppState::new());
        let response = post_json(
            &app,
            "/api/v1/auth/register",
            "",
            "",
            json!({
                "email": "totp-window@example.com",
                "password": "StrongPass!2026",
                "full_name": "TOTP Window"
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let csrf = json_body(response).await["csrf_token"]
            .as_str()
            .unwrap()
            .to_string();

        let response = post_json(&app, "/api/v1/auth/mfa/enroll", &cookie, &csrf, json!({})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let secret = json_body(response).await["secret"]
            .as_str()
            .unwrap()
            .to_string();

        // The enrolment proof is the first attempt and uses one slot of the window.
        let now = chrono::Utc::now().timestamp() as u64;
        let code = crate::security::mfa::totp(&secret, now).unwrap();
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/verify",
            &cookie,
            &csrf,
            json!({ "code": code }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        // Spend the rest of the window on wrong codes. Each one is an ordinary 401.
        for _ in 1..MFA_CODE_LIMIT.max {
            let response = post_json(
                &app,
                "/api/v1/auth/mfa/disable",
                &cookie,
                &csrf,
                json!({ "code": "000000" }),
            )
            .await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }

        // The next guess is refused before any code is checked, so a right code fails too.
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/disable",
            &cookie,
            &csrf,
            json!({ "code": code }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(response.headers().get("retry-after").is_some());
        assert!(mfa_status(&app, &cookie).await, "MFA must stay enabled");
    }

    #[tokio::test]
    async fn password_change_requires_the_current_password_and_revokes_sessions() {
        let app = crate::server::router(AppState::new());
        let response = post_json(
            &app,
            "/api/v1/auth/register",
            "",
            "",
            json!({
                "email": "password-user@example.com",
                "password": "StrongPass!2026",
                "full_name": "Password User"
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let registration = json_body(response).await;
        let csrf = registration["csrf_token"].as_str().unwrap().to_string();

        let missing = post_json(
            &app,
            "/api/v1/auth/password/change",
            &cookie,
            &csrf,
            json!({
                "new_password": "NewStrong!2026",
                "confirm_password": "NewStrong!2026"
            }),
        )
        .await;
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

        let wrong = post_json(
            &app,
            "/api/v1/auth/password/change",
            &cookie,
            &csrf,
            json!({
                "current_password": "NotThePassword",
                "new_password": "NewStrong!2026",
                "confirm_password": "NewStrong!2026"
            }),
        )
        .await;
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

        let changed = post_json(
            &app,
            "/api/v1/auth/password/change",
            &cookie,
            &csrf,
            json!({
                "current_password": "StrongPass!2026",
                "new_password": "NewStrong!2026",
                "confirm_password": "NewStrong!2026"
            }),
        )
        .await;
        assert_eq!(changed.status(), StatusCode::OK);

        let me = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn mfa_disable_requires_a_current_totp_code() {
        let app = crate::server::router(AppState::new());
        let response = post_json(
            &app,
            "/api/v1/auth/register",
            "",
            "",
            json!({
                "email": "mfa-user@example.com",
                "password": "StrongPass!2026",
                "full_name": "MFA User"
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let registration = json_body(response).await;
        let csrf = registration["csrf_token"].as_str().unwrap().to_string();

        let response = post_json(&app, "/api/v1/auth/mfa/enroll", &cookie, &csrf, json!({})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let enrollment = json_body(response).await;
        let secret = enrollment["secret"].as_str().unwrap().to_string();

        let now = chrono::Utc::now().timestamp() as u64;
        let code = crate::security::mfa::totp(&secret, now).unwrap();
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/verify",
            &cookie,
            &csrf,
            json!({ "code": code }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        // Missing proof must not disable MFA.
        let response = post_json(&app, "/api/v1/auth/mfa/disable", &cookie, &csrf, json!({})).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(mfa_status(&app, &cookie).await);

        // A valid unused code disables it and clears the secret.
        let next = crate::security::mfa::totp(&secret, now + 30).unwrap();
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/disable",
            &cookie,
            &csrf,
            json!({ "code": next }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!mfa_status(&app, &cookie).await);

        // The used code cannot be replayed after the secret is cleared.
        let response = post_json(
            &app,
            "/api/v1/auth/mfa/disable",
            &cookie,
            &csrf,
            json!({ "code": next }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn anonymous_does_not_create_another_account_for_an_active_session() {
        let state = AppState::new();
        let store = state.store.clone();
        let sessions = state.sessions.clone();
        let app = crate::server::router(state);

        let response = post_json(
            &app,
            "/api/v1/auth/anonymous",
            "",
            "",
            json!({"device_name": "test device"}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let cookie = response_cookie(&response);
        let body = json_body(response).await;
        let csrf = body["csrf_token"].as_str().unwrap().to_string();

        let users_before = {
            store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .users
                .len()
        };
        let sessions_before = {
            sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len()
        };

        let response = post_json(
            &app,
            "/api/v1/auth/anonymous",
            &cookie,
            &csrf,
            json!({"device_name": "test device"}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            {
                store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .users
                    .len()
            },
            users_before
        );
        assert_eq!(
            {
                sessions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .len()
            },
            sessions_before
        );
    }

    #[tokio::test]
    async fn list_sessions_is_scoped_to_one_user() {
        let state = AppState::new();
        state.create_session(1, "anonymous", false).await;
        state.create_session(2, "anonymous", false).await;

        let one = state.list_sessions(1).await;
        let two = state.list_sessions(2).await;
        assert_eq!(one.len(), 1);
        assert_eq!(two.len(), 1);
        assert!(one.iter().all(|session| session.user_id == 1));
        assert!(two.iter().all(|session| session.user_id == 2));
    }

    #[test]
    fn dummy_hash_is_a_valid_argon2id_hash() {
        let hash = super::dummy_password_hash();
        // A real Argon2id hash, so verifying against it costs what a real
        // account costs; computed once per process.
        assert!(hash.starts_with("$argon2id$"));
        assert_eq!(hash, super::dummy_password_hash());
        // Its secret is random and never stored, so a guess does not unlock
        // it. Random guesses keep literal passwords out of the test.
        for _ in 0..3 {
            let guess = format!("{:032x}", rand::random::<u128>());
            assert!(!crate::security::password::verify_password(&guess, hash));
        }
    }
}
