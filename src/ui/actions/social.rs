//! Action bodies for social. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;

pub(super) async fn send_friend_request(app: &PinpointApp, handle: String) {
    let _ = app.send_friend_request(handle).await;
}

pub(super) async fn respond_friendship(app: &PinpointApp, id: i64, action: String) {
    let _ = app.respond_friendship(id, action).await;
}

pub(super) async fn create_share(
    app: &PinpointApp,
    friendship_id: i64,
    direction: String,
    precision: String,
) {
    let _ = app.create_share(friendship_id, direction, precision).await;
}

pub(super) async fn toggle_share(app: &PinpointApp, share_id: i64, is_active: bool) {
    let _ = app
        .update_share(share_id, Some(is_active), None, None, None)
        .await;
}

pub(super) async fn delete_share(app: &PinpointApp, share_id: i64) {
    let _ = app.delete_share(share_id).await;
}

pub(super) async fn create_share_ex(
    app: &PinpointApp,
    friendship_id: i64,
    direction: String,
    precision: String,
    duration_hours: Option<i64>,
) {
    let _ = app
        .create_share_with_expiry(friendship_id, direction, precision, duration_hours, None)
        .await;
}

pub(super) async fn delete_friendship(app: &PinpointApp, id: i64) {
    let _ = app.delete_friendship(id).await;
}

pub(super) async fn save_share(
    app: &PinpointApp,
    friendship_id: i64,
    share_id: Option<i64>,
    enabled: bool,
    precision: String,
    duration_hours: Option<i64>,
    label: String,
) {
    if let Some(share_id) = share_id {
        let _ = app
            .update_share(
                share_id,
                Some(enabled),
                Some(precision),
                duration_hours,
                Some(label),
            )
            .await;
    } else if enabled {
        let expiry = duration_hours.filter(|hours| *hours > 0);
        let label = if label.trim().is_empty() {
            None
        } else {
            Some(label)
        };
        let _ = app
            .create_share_with_expiry(
                friendship_id,
                "to_friend".to_string(),
                precision,
                expiry,
                label,
            )
            .await;
    }
}
