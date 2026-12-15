//! Email change with verification (`/api/v1/auth/email/*`).
//!
//! Nothing changes until the code sent to the new address is entered. The
//! request also needs the current password, and the authenticator code when
//! two-factor is on, so a stolen session alone cannot move the account. The
//! response is the same whether or not the new address already has an
//! account, so this endpoint cannot be used to look up addresses.

use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use rand::Rng;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::auth_handlers::{mfa_state, unauthenticated};
use super::handlers::user_json;
use super::mail::mailer;
use super::state::AppState;
use super::usernames::SaveError;
use super::{error_envelope, error_with_status, CurrentUser, IntoResponse};
use crate::security::validation::validate_email;

const CODE_LIFETIME_SECONDS: i64 = 15 * 60;
const RESEND_WAIT_SECONDS: i64 = 60;
const MAX_WRONG_CODES: i32 = 5;

/// Six decimal digits from the thread-local CSPRNG.
fn new_code() -> String {
    format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32))
}

/// Binds the code to the account and to the target address, so a code issued
/// for one request cannot confirm another.
fn code_digest(user_id: i64, new_email: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("pinpoint-email-change:{user_id}:{new_email}:{code}").as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Compares without an early exit, so timing does not show how much matched.
fn same_digest(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// `POST /auth/email/change` with `{ new_email, current_password, totp_code? }`.
pub async fn request_change(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let Some(mailer) = mailer() else {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "EMAIL_UNAVAILABLE",
            "Email changes are off until mail is set up on this server.",
        );
    };
    let new_email = body
        .get("new_email")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let current_password = body
        .get("current_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    let totp_code = body.get("totp_code").and_then(Value::as_str).unwrap_or("");
    if new_email.is_empty() {
        return error_envelope("VALIDATION_FAILED", "new_email is required");
    }
    let check = validate_email(&new_email);
    if !check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &check.errors.join("; "));
    }

    let user = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_id(cu.user_id).cloned()
    };
    let Some(user) = user else {
        return unauthenticated();
    };
    let Some(hash) = user.password_hash.as_deref() else {
        return error_envelope(
            "VALIDATION_FAILED",
            "This account signs in without a password, so its email cannot change here.",
        );
    };
    // Guesses at the current password are counted before any is checked (M4).
    if let Some(refused) = super::auth_handlers::password_check_throttled(&state, cu.user_id).await
    {
        return refused;
    }
    if current_password.is_empty()
        || !crate::security::password::verify_password(current_password, hash)
    {
        return error_with_status(
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
            "Current password is incorrect.",
        );
    }
    if new_email == user.email.trim().to_ascii_lowercase() {
        return error_envelope(
            "VALIDATION_FAILED",
            "That is already the email on this account.",
        );
    }
    if user.mfa_enabled {
        // Authenticator-code guesses share the sign-in limit, counted before any is checked.
        if let Some(refused) = super::auth_handlers::mfa_code_throttled(&state, cu.user_id).await {
            return refused;
        }
        let now = chrono::Utc::now().timestamp() as u64;
        let Some((Some(secret), _, last_step)) = mfa_state(&state, cu.user_id).await else {
            return error_with_status(
                StatusCode::UNAUTHORIZED,
                "INVALID_MFA_CODE",
                "Invalid or already-used authenticator code.",
            );
        };
        let accepted = match crate::security::mfa::verify_totp(&secret, totp_code, now) {
            Some(step) if step > last_step => {
                state.sql_accept_totp_step(cu.user_id, step, false).await
            }
            _ => false,
        };
        if !accepted {
            return error_with_status(
                StatusCode::UNAUTHORIZED,
                "INVALID_MFA_CODE",
                "Invalid or already-used authenticator code.",
            );
        }
    }

    let now = chrono::Utc::now().timestamp();
    // Checked before the address lookup, so the answer never depends on
    // whether the new address already has an account.
    if let Some(pending) = state.sql_pending_email_change(cu.user_id).await {
        if now - pending.created_at < RESEND_WAIT_SECONDS {
            return error_with_status(
                StatusCode::TOO_MANY_REQUESTS,
                "EMAIL_CODE_RECENT",
                "A code was sent a moment ago. Wait a minute before asking for another.",
            );
        }
    }
    let taken = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_email(&new_email).is_some()
    };
    if !taken {
        let code = new_code();
        let digest = code_digest(cu.user_id, &new_email, &code);
        if !state
            .sql_begin_email_change(
                cu.user_id,
                &new_email,
                &digest,
                now + CODE_LIFETIME_SECONDS,
                now,
            )
            .await
        {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORE_UNAVAILABLE",
                "The code could not be saved. Try again.",
            );
        }
        let minutes = (CODE_LIFETIME_SECONDS / 60) as u32;
        if let Err(error) = mailer
            .send_email_change_code(&new_email, &code, minutes)
            .await
        {
            tracing::warn!(user_id = cu.user_id, "email change code not sent: {error}");
            state.sql_clear_email_change(cu.user_id).await;
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "MAIL_FAILED",
                "The code could not be sent. Try again later.",
            );
        }
        super::admin_handlers::record_admin_action(
            &state,
            cu.user_id,
            "user.email_change_request",
            &format!("user:{}", cu.user_id),
            None,
        )
        .await;
    }
    (
        StatusCode::ACCEPTED,
        Json(json!({
            "status": "code_sent",
            "expires_in_seconds": CODE_LIFETIME_SECONDS,
        })),
    )
        .into_response()
}

/// `POST /auth/email/confirm` with `{ code }`. Applies the pending change.
pub async fn confirm_change(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    let code = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let Some(pending) = state.sql_pending_email_change(cu.user_id).await else {
        return error_envelope(
            "EMAIL_CODE_INVALID",
            "There is no pending code. Ask for a new one.",
        );
    };
    let now = chrono::Utc::now().timestamp();
    if now >= pending.expires_at || pending.attempts >= MAX_WRONG_CODES {
        state.sql_clear_email_change(cu.user_id).await;
        return error_envelope(
            "EMAIL_CODE_EXPIRED",
            "That code has expired, or too many wrong codes were entered. Ask for a new one.",
        );
    }
    let well_formed = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let matches = well_formed
        && same_digest(
            &code_digest(cu.user_id, &pending.new_email, &code),
            &pending.code_digest,
        );
    if !matches {
        state.sql_record_wrong_email_code(cu.user_id).await;
        super::security_events::record(
            super::security_events::Signal::EmailCodeFailed,
            Some(cu.user_id),
            "/api/v1/auth/email/confirm",
        );
        return error_envelope(
            "EMAIL_CODE_INVALID",
            "That code is not right. Check it, or ask for a new one.",
        );
    }
    match state.sql_set_email(cu.user_id, &pending.new_email).await {
        Ok(()) => {}
        Err(SaveError::Taken) => {
            state.sql_clear_email_change(cu.user_id).await;
            return error_with_status(
                StatusCode::CONFLICT,
                "EMAIL_TAKEN",
                "That address now belongs to another account.",
            );
        }
        Err(SaveError::Unavailable) => {
            return error_with_status(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORE_UNAVAILABLE",
                "The email could not be saved. Try again.",
            );
        }
    }
    state.sql_clear_email_change(cu.user_id).await;
    let updated = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(user) = store.users.iter_mut().find(|u| u.id == cu.user_id) else {
            return unauthenticated();
        };
        user.email = pending.new_email.clone();
        user.clone()
    };
    super::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.email_change",
        &format!("user:{}", cu.user_id),
        None,
    )
    .await;
    (StatusCode::OK, Json(user_json(&updated))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_six_digits() {
        for _ in 0..200 {
            let code = new_code();
            assert_eq!(code.len(), 6);
            assert!(code.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[test]
    fn a_code_only_confirms_the_request_it_was_issued_for() {
        let digest = code_digest(7, "new@example.org", "123456");
        assert!(same_digest(
            &digest,
            &code_digest(7, "new@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &code_digest(7, "other@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &code_digest(8, "new@example.org", "123456")
        ));
        assert!(!same_digest(
            &digest,
            &code_digest(7, "new@example.org", "123457")
        ));
    }
}
