//! Password change, including the forced change for a flagged account.

use super::*;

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
        // Guesses at the current password are counted before any is checked (M4).
        if let Some(refused) = password_check_throttled(&state, cu.user_id).await {
            return refused;
        }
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
    crate::server::admin_handlers::record_admin_action(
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
