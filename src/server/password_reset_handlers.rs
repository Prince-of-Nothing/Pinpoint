//! Password reset by emailed code (`/api/v1/auth/password/reset/*`).
//!
//! The reset is for an account that has forgotten its password, so it takes no session. It
//! cannot tell whether an address has an account: a request answers the same way either way,
//! and the mail goes out in the background so the answer takes the same time. A code is six
//! digits, kept only as a keyed digest, valid for 15 minutes; five wrong codes end it. A correct
//! code sets the new password, clears the sign-in lockout and signs out every session. When
//! two-factor is on, the authenticator code is needed as well, so a stolen mailbox alone cannot
//! reset past the second factor.

use axum::{extract::State, http::StatusCode, Json};
use hmac::{Hmac, Mac};
use rand::Rng;
use serde_json::{json, Value};
use sha2::Sha256;

use super::auth_handlers::{mfa_code_throttled, mfa_state};
use super::email_handlers::same_digest;
use super::mail::mailer;
use super::security_events::{self, Signal};
use super::state::{AppState, PasswordSaved};
use super::{error_envelope, error_with_status, IntoResponse};
use crate::models::is_six_digit_code;

const CODE_LIFETIME_SECONDS: i64 = 15 * 60;
const RESEND_WAIT_SECONDS: i64 = 60;
const MAX_WRONG_CODES: i16 = 5;

/// Six decimal digits from the thread-local CSPRNG.
fn new_code() -> String {
    format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32))
}

/// Keyed digest of a reset code. The key is the server key, so a stored digest cannot be
/// checked without it. The message binds the purpose, the account and the address, so a code
/// cannot be used for another account, another address, or another kind of code.
fn reset_code_digest(key: &[u8; 32], account_id: i64, email: &str, code: &str) -> String {
    // An empty digest never matches a stored one, so an unusable key fails closed.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) else {
        return String::new();
    };
    mac.update(format!("password-reset:{account_id}:{email}:{code}").as_bytes());
    format!("{:x}", mac.finalize().into_bytes())
}

/// The answer to every request that is not refused for its shape. It is the same whether or
/// not the address has an account.
fn accepted() -> axum::response::Response {
    (
        StatusCode::ACCEPTED,
        Json(json!({
            "status": "accepted",
            "expires_in_seconds": CODE_LIFETIME_SECONDS,
        })),
    )
        .into_response()
}

/// The one answer for a code that is wrong, expired, locked, or for an account that has no
/// code, so a caller cannot tell which.
fn code_invalid() -> axum::response::Response {
    error_envelope(
        "RESET_CODE_INVALID",
        "That code is not right, or it has expired. Ask for a new one.",
    )
}

fn normalized_email(body: &Value) -> String {
    body.get("email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

/// `POST /auth/password/reset/request` with `{ email }`. Sends a code when the address belongs
/// to an account that can reset by email, and answers `202` in every other case.
pub async fn request_reset(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let email = normalized_email(&body);
    if email.is_empty() {
        return error_envelope("VALIDATION_FAILED", "email is required");
    }
    let check = crate::security::validation::validate_email(&email);
    if !check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &check.errors.join("; "));
    }
    let Some(mailer) = mailer() else {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "EMAIL_UNAVAILABLE",
            "Password reset by email is off on this server. Ask the server's administrator.",
        );
    };
    let Some(key) = state.password_reset_key() else {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "STORE_UNAVAILABLE",
            "Password reset by email is not available on this server.",
        );
    };
    let account = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_email(&email).cloned()
    };
    // An anonymous account has no email to reset by, and a disabled one may not sign in.
    let Some(account) = account.filter(|user| {
        user.is_active && user.auth_method != "anonymous" && user.password_hash.is_some()
    }) else {
        return accepted();
    };
    let now = chrono::Utc::now().timestamp();
    if let Some(pending) = state.waiting_password_reset(account.id).await {
        if now - pending.created_at < RESEND_WAIT_SECONDS {
            return accepted();
        }
    }
    let code = new_code();
    let digest = reset_code_digest(
        &key,
        account.id,
        &account.email.to_ascii_lowercase(),
        &code,
    );
    if !state
        .sql_begin_password_reset(account.id, &digest, now, now + CODE_LIFETIME_SECONDS)
        .await
    {
        // Logged, and answered the same way: a database fault must not show which accounts exist.
        tracing::error!(user_id = account.id, "password reset code could not be stored");
        return accepted();
    }
    // The mail goes out in the background, so a code request costs the same time whether or
    // not the address belongs to an account.
    let to = account.email.clone();
    let minutes = (CODE_LIFETIME_SECONDS / 60) as u32;
    tokio::spawn(async move {
        if let Err(error) = mailer.send_password_reset_code(&to, &code, minutes).await {
            tracing::warn!("password reset code not sent: {error}");
        }
    });
    accepted()
}

/// `POST /auth/password/reset/confirm` with `{ email, code, new_password, confirm_password,
/// totp_code? }`. Sets the new password when the code is right.
pub async fn confirm_reset(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let email = normalized_email(&body);
    let code = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let new_password = body
        .get("new_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    let confirm = body
        .get("confirm_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    let totp_code = body.get("totp_code").and_then(Value::as_str).unwrap_or("");
    // Shape checks come first: a mistyped password does not use up a code attempt.
    if new_password != confirm {
        return error_envelope("VALIDATION_FAILED", "new passwords do not match");
    }
    if !crate::security::validation::validate_password(new_password).is_valid() {
        return error_envelope("VALIDATION_FAILED", "password must be at least 8 characters");
    }
    let account = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_email(&email).cloned()
    };
    let Some(account) = account.filter(|user| {
        user.is_active && user.auth_method != "anonymous" && user.password_hash.is_some()
    }) else {
        return code_invalid();
    };
    let Some(key) = state.password_reset_key() else {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "STORE_UNAVAILABLE",
            "Password reset by email is not available on this server.",
        );
    };
    let Some(pending) = state.waiting_password_reset(account.id).await else {
        return code_invalid();
    };
    let now = chrono::Utc::now().timestamp();
    if now >= pending.expires_at || pending.attempts >= MAX_WRONG_CODES {
        return code_invalid();
    }
    let digest = reset_code_digest(
        &key,
        account.id,
        &account.email.to_ascii_lowercase(),
        &code,
    );
    let matches = is_six_digit_code(&code) && same_digest(&digest, &pending.code_digest);
    if !matches {
        state.record_wrong_password_reset_code(account.id).await;
        security_events::record(
            Signal::EmailCodeFailed,
            Some(account.id),
            "/api/v1/auth/password/reset/confirm",
        );
        return code_invalid();
    }
    // With two-factor on, the authenticator code is checked before anything changes. A wrong
    // authenticator code does not use up the emailed code.
    if account.mfa_enabled {
        if let Some(refused) = mfa_code_throttled(&state, account.id).await {
            return refused;
        }
        let step_now = now as u64;
        let Some((Some(secret), _, last_step)) = mfa_state(&state, account.id).await else {
            return error_with_status(
                StatusCode::UNAUTHORIZED,
                "INVALID_MFA_CODE",
                "Invalid or already-used authenticator code.",
            );
        };
        let totp_ok = match crate::security::mfa::verify_totp(&secret, totp_code, step_now) {
            Some(step) if step > last_step => state.sql_accept_totp_step(account.id, step, false).await,
            _ => false,
        };
        if !totp_ok {
            return error_with_status(
                StatusCode::UNAUTHORIZED,
                "INVALID_MFA_CODE",
                "Invalid or already-used authenticator code.",
            );
        }
    }
    let new_hash = crate::security::password::hash_password(
        new_password,
        crate::security::password::DEFAULT_ITERS,
    );
    // The compare-and-set in `change_password_hash` refuses the save if the account's hash
    // changed while this request ran, so a concurrent change is not overwritten.
    match state
        .change_password_hash(
            account.id,
            (account.password_hash.as_deref(), account.must_change_password),
            new_hash,
        )
        .await
    {
        PasswordSaved::Saved => {}
        PasswordSaved::Missing => return code_invalid(),
        PasswordSaved::Stale => {
            return error_with_status(
                StatusCode::CONFLICT,
                "PASSWORD_CHANGED",
                "The password changed while this request was running. Ask for a new code and retry.",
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
    // The code is used up once the password is saved.
    state.clear_password_reset(account.id).await;
    if !state.clear_login_lockout(account.id).await {
        tracing::warn!(user_id = account.id, "sign-in lockout could not be cleared in PostgreSQL");
    }
    super::admin_handlers::record_admin_action(
        &state,
        account.id,
        "user.password_reset_email",
        &format!("user:{}", account.id),
        None,
    )
    .await;
    if !state.delete_user_sessions(account.id).await {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSIONS_NOT_REVOKED",
            "The password changed, but other sessions could not be signed out. Sign out everywhere again.",
        );
    }
    (
        StatusCode::OK,
        Json(json!({"message": "Password changed. Sign in with the new password."})),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_code_is_six_digits() {
        for _ in 0..200 {
            let code = new_code();
            assert_eq!(code.len(), 6);
            assert!(code.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[test]
    fn a_reset_digest_binds_the_account_the_address_and_the_code() {
        let key = [7u8; 32];
        let digest = reset_code_digest(&key, 7, "new@example.org", "123456");
        assert!(same_digest(
            &digest,
            &reset_code_digest(&key, 7, "new@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &reset_code_digest(&key, 8, "new@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &reset_code_digest(&key, 7, "other@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &reset_code_digest(&key, 7, "new@example.org", "123457")
        ));
    }

    #[test]
    fn a_reset_digest_needs_the_server_key() {
        let digest = reset_code_digest(&[7u8; 32], 7, "new@example.org", "123456");
        assert!(!same_digest(
            &digest,
            &reset_code_digest(&[8u8; 32], 7, "new@example.org", "123456")
        ));
    }
}
