//! Action bodies for account. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;

pub(super) async fn login(
    app: &PinpointApp,
    email: String,
    password: String,
    totp: Option<String>,
) {
    let _ = app.login(email, password, totp).await;
}

pub(super) async fn register(
    app: &PinpointApp,
    email: String,
    password: String,
    full_name: String,
) {
    let _ = app.register(email, password, full_name).await;
}

pub(super) async fn logout(app: &PinpointApp) {
    let _ = app.logout().await;
}

pub(super) async fn restore_persisted_session(app: &PinpointApp) {
    let _ = app.restore_persisted_session().await;
}

pub(super) async fn anonymous_sign_in(app: &PinpointApp) {
    let device = format!("Pinpoint {}", crate::platform::Platform::current().label());
    if let Ok(code) = app.sign_in_anonymous(device).await {
        app.data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recovery_code = Some(code);
    }
}

pub(super) async fn recover_anonymous(app: &PinpointApp, code: String) {
    if let Ok(new_code) = app.recover_anonymous(code).await {
        app.data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recovery_code = Some(new_code);
    }
}

pub(super) async fn change_password(
    app: &PinpointApp,
    current: Option<String>,
    new_password: String,
    confirm: String,
) {
    let _ = app.change_password(current, new_password, confirm).await;
}

pub(super) async fn update_profile(app: &PinpointApp, full_name: String) {
    let _ = app.update_profile(full_name).await;
}

pub(super) async fn refresh_sessions(app: &PinpointApp) {
    let _ = app.refresh_sessions().await;
}

pub(super) async fn revoke_session(app: &PinpointApp, id: String, current: bool) {
    if current {
        let _ = app.logout().await;
    } else {
        let _ = app.revoke_session(id).await;
    }
}

pub(super) async fn logout_all(app: &PinpointApp) {
    let _ = app.logout_all().await;
}

pub(super) async fn delete_account(app: &PinpointApp, confirm: String, password: Option<String>) {
    if let Err(error) = app.delete_my_account(confirm, password).await {
        app.set_error(Some(error.to_string()));
    }
}
