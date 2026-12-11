//! Admin API (`/api/v1/admin/*`) — role-gated, modular by domain.
//!
//! Every handler calls [`require_admin`]; the web console is only a view over
//! these endpoints. New admin domains (diagnostics, audit, jobs) add a handler
//! module + one route here, without touching map/social code.

use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use super::state::AppState;
use super::{error_envelope, error_with_status, CurrentUser, IntoResponse};

fn forbidden() -> axum::response::Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({"error": {"code": "FORBIDDEN", "message": "Administrator role required."}})),
    )
        .into_response()
}

fn unauthenticated() -> axum::response::Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({"error": {"code": "UNAUTHENTICATED", "message": "Sign in required."}})),
    )
        .into_response()
}

/// Fail-closed role gate shared by every admin endpoint.
#[allow(clippy::result_large_err)] // axum::Response is the error type by design
pub(crate) fn require_admin(
    state: &AppState,
    cu: Option<Extension<CurrentUser>>,
) -> Result<CurrentUser, axum::response::Response> {
    let Some(Extension(cu)) = cu else {
        return Err(unauthenticated());
    };
    let role = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.find_user_by_id(cu.user_id).map(|u| u.role.clone())
    };
    match role.as_deref() {
        Some("admin") | Some("administrator") => Ok(cu),
        Some(_) => Err(forbidden()),
        None => Err(unauthenticated()),
    }
}

fn admin_user_json(u: &crate::models::User) -> Value {
    json!({
        "id": u.id,
        "username": super::usernames::effective(u),
        "email": u.email,
        "full_name": u.full_name,
        "role": u.role,
        "is_active": u.is_active,
        "must_change_password": u.must_change_password,
        "admin_reset_pending": u.admin_reset_pending,
        "auth_method": u.auth_method,
        "mfa_enabled": u.mfa_enabled,
    })
}

/// Record an admin action in the append-only audit table (ids/handles only).
pub(crate) async fn record_admin_action(
    state: &AppState,
    actor_id: i64,
    action: &str,
    target: &str,
    detail: Option<&str>,
) {
    let actor_username = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store
            .find_user_by_id(actor_id)
            .map(super::usernames::effective)
            .unwrap_or_else(|| format!("user-{actor_id}"))
    };
    state
        .record_audit(actor_id, &actor_username, action, target, detail)
        .await;
}

/// `GET /api/v1/admin/overview` — counters for the console landing page.
pub async fn overview(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&state, cu) {
        return resp;
    }
    // A replica may have started before accounts were created elsewhere.
    state.refresh_from_db().await;
    let (users, active, friendships, shares, diagnostics, audit_events) = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            store.users.len(),
            store.users.iter().filter(|u| u.is_active).count(),
            store.friendships.len(),
            store.shares.len(),
            store
                .diagnostic_reports
                .iter()
                .filter(|r| r.status == "open")
                .count(),
            store.admin_audit.len(),
        )
    };
    let sessions = state
        .sessions
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len();
    (
        StatusCode::OK,
        Json(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "users": users,
            "active_users": active,
            "sessions": sessions,
            "friendships": friendships,
            "shares": shares,
            "diagnostics": diagnostics,
            "audit_events": audit_events,
        })),
    )
        .into_response()
}

/// `GET /api/v1/admin/users` — private user listing (email included).
pub async fn list_users(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&state, cu) {
        return resp;
    }
    state.refresh_from_db().await;
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let users: Vec<Value> = store.users.iter().map(admin_user_json).collect();
    (StatusCode::OK, Json(json!({ "users": users }))).into_response()
}

/// `PATCH /api/v1/admin/users/:id` — role / active flag. Self-demotion and
/// self-deactivation are refused so an admin cannot lock themselves out.
pub async fn update_user(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let admin = match require_admin(&state, cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    if admin.user_id == id {
        return error_envelope(
            "VALIDATION_FAILED",
            "Use profile settings to change your own account.",
        );
    }
    let role = body.get("role").and_then(Value::as_str).map(str::to_string);
    if let Some(role) = &role {
        if !["resident", "admin", "administrator"].contains(&role.as_str()) {
            return error_envelope("VALIDATION_FAILED", "Invalid role.");
        }
    }
    let is_active = body.get("is_active").and_then(Value::as_bool);
    let must_change = body.get("must_change_password").and_then(Value::as_bool);
    // The values before the change are kept, so a change the database refuses can be undone.
    let (before, after) = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(user) = store.users.iter_mut().find(|u| u.id == id) else {
            return error_envelope("USER_NOT_FOUND", "User not found.");
        };
        let before = (user.role.clone(), user.is_active, user.must_change_password);
        if let Some(role) = role.as_ref() {
            user.role = role.clone();
        }
        if let Some(active) = is_active {
            user.is_active = active;
        }
        if let Some(flag) = must_change {
            user.must_change_password = flag;
        }
        let after = (user.role.clone(), user.is_active, user.must_change_password);
        (before, after)
    };
    if !state.persist().await {
        restore_user(&state, id, &before);
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "STORAGE_UNAVAILABLE",
            "The change could not be saved. Try again.",
        );
    }
    let (old_role, old_active, old_must_change) = before;
    let (new_role, new_active, new_must_change) = after;
    if old_role != new_role {
        record_admin_action(
            &state,
            admin.user_id,
            "user.role_change",
            &format!("user:{id}"),
            Some(&format!("{old_role} -> {new_role}")),
        )
        .await;
    }
    if old_active != new_active {
        record_admin_action(
            &state,
            admin.user_id,
            "user.active_change",
            &format!("user:{id}"),
            Some(&format!("{old_active} -> {new_active}")),
        )
        .await;
    }
    if old_must_change != new_must_change {
        record_admin_action(
            &state,
            admin.user_id,
            "user.must_change_password",
            &format!("user:{id}"),
            Some(if new_must_change {
                "required"
            } else {
                "cleared"
            }),
        )
        .await;
    }
    if is_active == Some(false) && !state.delete_user_sessions(id).await {
        // A disabled account must lose every live session, not just fail the next sign-in.
        // Disabling again runs the sign-out again, so the admin can retry.
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSIONS_NOT_REVOKED",
            "The account was disabled, but its sessions could not be signed out. Disable it again to retry.",
        );
    }
    (StatusCode::OK, Json(json!({"message": "User updated."}))).into_response()
}

/// Puts back the values an update changed, after the database refused to save them.
fn restore_user(state: &AppState, id: i64, before: &(String, bool, bool)) {
    let mut store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(user) = store.users.iter_mut().find(|u| u.id == id) {
        user.role = before.0.clone();
        user.is_active = before.1;
        user.must_change_password = before.2;
    }
}

/// `POST /api/v1/admin/users/:id/password` - issue a temporary password.
///
/// A reset revokes every session and forces a rotation at next sign-in. MFA is
/// cleared only when the admin explicitly asks, so a stolen admin session
/// cannot silently strip a second factor.
pub async fn reset_password(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let admin = match require_admin(&state, cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    if admin.user_id == id {
        return error_envelope(
            "VALIDATION_FAILED",
            "Use profile settings to change your own password.",
        );
    }
    let Some(password) = body.get("password").and_then(Value::as_str) else {
        return error_envelope("VALIDATION_FAILED", "password is required");
    };
    let check = crate::security::validation::validate_password(password);
    if !check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &check.errors.join("; "));
    }
    let reset_mfa = body
        .get("reset_mfa")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let hash = crate::security::password::hash_password(
        password,
        crate::security::password::DEFAULT_ITERS,
    );
    // Save first, then change memory: a reset that failed to save must not leave the
    // new password working in memory only.
    let handle = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(user) = store.users.iter().find(|u| u.id == id) else {
            return error_envelope("USER_NOT_FOUND", "User not found.");
        };
        super::usernames::effective(user)
    };
    if !state.sql_reset_user_auth(id, &hash, reset_mfa).await {
        return error_envelope(
            "STORAGE_UNAVAILABLE",
            "Password could not be reset. Try again.",
        );
    }
    {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(user) = store.users.iter_mut().find(|u| u.id == id) {
            user.password_hash = Some(hash.clone());
            user.must_change_password = true;
            user.admin_reset_pending = true;
            user.failed_login_attempts = 0;
            user.locked_until = None;
            if reset_mfa {
                user.totp_secret = None;
                user.mfa_enabled = false;
                user.mfa_last_step = 0;
            }
        }
    }
    // The old sessions must not outlive the reset: if they cannot be revoked, say so.
    if !state.delete_user_sessions(id).await {
        return error_with_status(
            StatusCode::SERVICE_UNAVAILABLE,
            "SESSIONS_NOT_REVOKED",
            "The password was reset, but the account's sessions could not be signed out. Reset again to retry.",
        );
    }
    let detail = if reset_mfa {
        format!("@{handle} temporary password issued, MFA cleared")
    } else {
        format!("@{handle} temporary password issued")
    };
    record_admin_action(
        &state,
        admin.user_id,
        "user.password_reset",
        &format!("user:{id}"),
        Some(&detail),
    )
    .await;
    (
        StatusCode::OK,
        Json(json!({"message": "Temporary password issued."})),
    )
        .into_response()
}

/// `DELETE /api/v1/admin/users/:id` - purge the account and everything tied
/// to it, then revoke every session. Refuses self-deletion.
pub async fn delete_user(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let admin = match require_admin(&state, cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    if admin.user_id == id {
        return error_envelope(
            "VALIDATION_FAILED",
            "Cannot delete your own account from the admin console.",
        );
    }
    // Handles only in the audit trail: no email or legal name.
    let Some(handle) = state.erase_account(id).await else {
        return error_envelope("USER_NOT_FOUND", "User not found.");
    };
    state.persist().await;
    record_admin_action(
        &state,
        admin.user_id,
        "user.delete",
        &format!("user:{id}"),
        Some(&format!("@{handle} deleted")),
    )
    .await;
    (StatusCode::OK, Json(json!({"message": "User deleted."}))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::User;

    fn person(id: i64, role: &str) -> User {
        User {
            id,
            username: String::new(),
            account_nonce: String::new(),
            email: format!("admin-handler-{id}@example.com"),
            full_name: format!("Admin handler {id}"),
            role: role.to_string(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".to_string(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
            admin_reset_pending: false,
        }
    }

    #[tokio::test]
    async fn a_change_the_database_refuses_is_undone_and_reported() {
        let state = AppState::new().with_refusing_database();
        {
            let mut store = state.store.lock().unwrap();
            store.users = vec![person(1, "administrator"), person(2, "resident")];
            store.next_user_id = 3;
        }
        let admin = CurrentUser {
            user_id: 1,
            session_id: String::new(),
            csrf_token: String::new(),
            mfa_pending: false,
        };
        let response = update_user(
            State(state.clone()),
            Some(Extension(admin)),
            Path(2),
            Json(json!({"role": "admin", "is_active": false})),
        )
        .await
        .into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let store = state.store.lock().unwrap();
        let user = store.users.iter().find(|u| u.id == 2).unwrap();
        assert_eq!(
            user.role, "resident",
            "a role the database refused is not kept"
        );
        assert!(
            user.is_active,
            "a deactivation the database refused is not kept"
        );
    }
}
