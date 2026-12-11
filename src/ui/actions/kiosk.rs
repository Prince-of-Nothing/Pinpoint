//! Action bodies for kiosk. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;

pub(super) async fn kiosk_resolve_token(app: &PinpointApp, token: String) {
    let backend_url = app.backend().backend_url().to_string();
    let routes = crate::webapp::kiosk::KioskRestRoutes::default();
    if let Ok(adapter) = crate::webapp::kiosk_rest::RestKioskAdapter::new(&backend_url, routes) {
        use crate::webapp::kiosk::KioskBackend;
        match adapter.resolve_share_token(&token).await {
            Ok(view) => {
                app.set_notice(Some("Share token resolved.".into()));
                app.data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .kiosk_resolved = Some(view);
            }
            Err(e) => app.set_error(Some(format!("Failed to resolve token: {e}"))),
        }
    }
}

pub(super) async fn kiosk_submit_check_in(
    app: &PinpointApp,
    request: crate::webapp::kiosk::KioskCheckInRequest,
) {
    let backend_url = app.backend().backend_url().to_string();
    let routes = crate::webapp::kiosk::KioskRestRoutes::default();
    if let Ok(adapter) = crate::webapp::kiosk_rest::RestKioskAdapter::new(&backend_url, routes) {
        use crate::webapp::kiosk::KioskBackend;
        match adapter.submit_check_in(request).await {
            Ok(()) => {
                app.set_notice(Some("Check-in submitted successfully.".into()));
            }
            Err(e) => app.set_error(Some(format!("Check-in failed: {e}"))),
        }
    }
}
