//! Multi-factor (TOTP) enrolment, verification and disable for the auth service.

use super::*;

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

/// `POST /auth/mfa/enroll` with `{ current_password }` — generate a TOTP secret for the session user.
///
/// The current password is the step-up (owner decision): a session cookie alone cannot start
/// a new second factor. The check runs under the password attempt limit (M4).
pub async fn mfa_enroll(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(Extension(cu)) = cu else {
        return unauthenticated();
    };
    // Enrolment replaces the second factor, so it never runs while one is on: a stolen
    // session cookie cannot switch MFA off by enrolling. Turning MFA off needs a current code
    // (`/auth/mfa/disable`), and a new authenticator after a lost one needs the admin reset.
    if let Some((_, true, _)) = mfa_state(&state, cu.user_id).await {
        return error_with_status(
            StatusCode::CONFLICT,
            "MFA_ENABLED",
            "Two-factor sign-in is on. Turn it off with a current code before setting up a new authenticator.",
        );
    }
    let current_password = body
        .get("current_password")
        .and_then(Value::as_str)
        .unwrap_or("");
    if let Some(refused) = password_check_throttled(&state, cu.user_id).await {
        return refused;
    }
    let stored_hash = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match store.find_user_by_id(cu.user_id) {
            Some(me) => me.password_hash.clone(),
            None => return unauthenticated(),
        }
    };
    let Some(hash) = stored_hash else {
        // Accounts that sign in through a provider or as anonymous have no password to prove.
        return error_envelope(
            "NO_PASSWORD",
            "This account has no password, so two-factor sign-in cannot be set up with a password check here.",
        );
    };
    if current_password.is_empty()
        || !crate::security::password::verify_password(current_password, &hash)
    {
        return error_with_status(
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
            "Current password is incorrect.",
        );
    }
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
pub(crate) async fn mfa_code_throttled(
    state: &AppState,
    user_id: i64,
) -> Option<axum::response::Response> {
    let wait = state
        .throttle_shared("mfa-code", &format!("user:{user_id}"), MFA_CODE_LIMIT)
        .await?;
    security_events::record(Signal::RateLimited, Some(user_id), "/api/v1/auth/mfa");
    Some(crate::server::rate_limited(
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
    crate::server::admin_handlers::record_admin_action(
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
    crate::server::admin_handlers::record_admin_action(
        &state,
        cu.user_id,
        "user.mfa_disable",
        &format!("user:{}", cu.user_id),
        None,
    )
    .await;
    (StatusCode::OK, Json(json!({ "mfa_enabled": false }))).into_response()
}
