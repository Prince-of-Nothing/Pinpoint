//! Anonymous (device-bound) accounts and their recovery codes (ADR-0009).

use super::*;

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
            "expires_in": crate::server::state::session_idle_seconds(),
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

    crate::server::admin_handlers::record_admin_action(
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
