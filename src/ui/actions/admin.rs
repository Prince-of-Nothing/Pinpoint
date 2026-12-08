//! Action bodies for admin. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;

pub(super) async fn admin_load_overview(app: &PinpointApp) {
    let _ = app.admin_load_overview().await;
}

pub(super) async fn admin_load_users(app: &PinpointApp) {
    let _ = app.admin_load_users().await;
}

pub(super) async fn admin_load_audit(app: &PinpointApp) {
    let _ = app.admin_load_audit().await;
}

pub(super) async fn admin_load_diagnostics(app: &PinpointApp, status: Option<String>) {
    let _ = app.admin_load_diagnostics(status).await;
}

pub(super) async fn admin_update_user(
    app: &PinpointApp,
    id: i64,
    role: Option<String>,
    is_active: Option<bool>,
    must_change_password: Option<bool>,
) {
    let mut body = serde_json::json!({});
    if let Some(role) = role {
        body["role"] = serde_json::Value::String(role);
    }
    if let Some(active) = is_active {
        body["is_active"] = serde_json::Value::Bool(active);
    }
    if let Some(flag) = must_change_password {
        body["must_change_password"] = serde_json::Value::Bool(flag);
    }
    let _ = app.admin_update_user(id, body).await;
}

pub(super) async fn admin_delete_user(app: &PinpointApp, id: i64) {
    let _ = app.admin_delete_user(id).await;
}

pub(super) async fn admin_reset_password(
    app: &PinpointApp,
    id: i64,
    password: String,
    reset_mfa: bool,
) {
    match app.admin_reset_password(id, password, reset_mfa).await {
        Ok(()) => app.set_notice(Some(
            "Temporary password issued. Share it securely.".to_string(),
        )),
        Err(error) => app.set_error(Some(error.to_string())),
    }
}

pub(super) async fn admin_create_user(
    app: &PinpointApp,
    email: String,
    full_name: String,
    role: String,
    password: String,
) {
    match app
        .admin_create_user(email, full_name, role, password)
        .await
    {
        Ok(()) => app.set_notice(Some(
            "User created. Share the temporary password securely.".to_string(),
        )),
        Err(error) => app.set_error(Some(error.to_string())),
    }
}

pub(super) async fn admin_update_report(app: &PinpointApp, id: i64, status: String) {
    let _ = app.admin_update_report(id, status).await;
}
