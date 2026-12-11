//! Action bodies for today. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::LocateOutcome;
use crate::app::PinpointApp;
use std::sync::Mutex;

pub(super) async fn publish_location(app: &PinpointApp, lat: f64, lon: f64, accuracy: f64) {
    let _ = app.publish_location(lat, lon, accuracy).await;
}

pub(super) async fn create_note(
    app: &PinpointApp,
    note_saved: &Mutex<Option<(String, String)>>,
    latitude: f64,
    longitude: f64,
    label: String,
    message: String,
) {
    match app
        .create_place_note(latitude, longitude, label.clone(), message.clone())
        .await
    {
        Ok(_) => {
            *note_saved
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((label, message));
            app.set_notice(Some("Note saved.".to_string()));
        }
        Err(e) => app.set_error(Some(e.to_string())),
    }
}

pub(super) async fn delete_note(app: &PinpointApp, id: i64) {
    match app.delete_place_note(id).await {
        Ok(()) => app.set_notice(Some("Note deleted.".to_string())),
        Err(e) => app.set_error(Some(e.to_string())),
    }
}

pub(super) async fn refresh_today(app: &PinpointApp) {
    app.set_loading(true);
    let result = app.refresh_today().await;
    app.set_loading(false);
    match result {
        Ok(()) => app.set_notice(Some("Today refreshed.".to_string())),
        Err(e) => app.set_error(Some(e.to_string())),
    }
}

pub(super) async fn create_check_in(
    app: &PinpointApp,
    lat: f64,
    lon: f64,
    note: String,
    kind: String,
) {
    let _ = app.create_check_in(lat, lon, note, kind).await;
}

pub(super) async fn trigger_emergency(app: &PinpointApp, lat: f64, lon: f64) {
    let _ = app.trigger_emergency(lat, lon).await;
}

pub(super) async fn publish_gps_location(app: &PinpointApp) {
    let _ = app.publish_my_location().await;
}

pub(super) async fn locate(app: &PinpointApp) {
    let outcome = app
        .locate_me(|| {
            app.set_notice(Some("Getting your location...".to_string()));
        })
        .await;
    match outcome {
        LocateOutcome::PermissionDenied => {
            app.set_notice(Some(
                "Allow location access in system settings, then tap Locate again.".to_string(),
            ));
        }
        LocateOutcome::Located {
            latitude,
            longitude,
        } => {
            app.set_notice(Some(format!("Located: {latitude:.5}, {longitude:.5}")));
        }
        LocateOutcome::NoFix => app.set_error(Some(
            "No location fix yet. Check that device Location is on, then try again.".to_string(),
        )),
    }
}

pub(super) async fn refresh_all(app: &PinpointApp) {
    let _ = app.refresh_all().await;
    let _ = app.refresh_my_location().await;
    let _ = app.refresh_check_ins().await;
    let _ = app.refresh_emergencies().await;
    let _ = app.refresh_users().await;
}
