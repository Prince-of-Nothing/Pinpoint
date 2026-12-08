//! Action bodies for system. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;

pub(super) async fn check_for_updates(app: &PinpointApp) {
    {
        app.data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .update_status = crate::update::UpdateStatus::Checking;
    }
    let next = match crate::update::check_latest().await {
        Ok(Some(latest)) => {
            let current = crate::update::current_version().to_string();
            if crate::update::is_newer(&current, &latest.tag) {
                crate::update::UpdateStatus::Available { current, latest }
            } else {
                crate::update::UpdateStatus::UpToDate { current }
            }
        }
        Ok(None) => crate::update::UpdateStatus::NoReleases,
        Err(_) => crate::update::UpdateStatus::Error(
            "Could not reach github.com. Check your connection and try again.".to_string(),
        ),
    };
    app.data()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .update_status = next;
}

pub(super) async fn submit_diagnostic(app: &PinpointApp, category: String, message: String) {
    match app.submit_diagnostic(category, message).await {
        Ok(id) => app.set_notice(Some(format!("Report #{id} sent. Thank you."))),
        Err(e) => app.set_error(Some(e.to_string())),
    }
}
