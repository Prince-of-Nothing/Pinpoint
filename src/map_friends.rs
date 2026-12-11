//! Friend locations for the native MapLibre page.
//!
//! The app already holds the friends' locations (`data.locations`). Each refresh
//! publishes them here, and the loopback map server answers `GET /map/friends`
//! with the latest list. The page polls that route, so one page serves the
//! desktop map window and the Android WebView alike.
//!
//! Nothing leaves the device through this path. The route lives on the
//! per-launch loopback origin, it is read-only, and the page is the only client
//! the map server's origin checks allow.

use crate::models::FriendLocation;
use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use std::sync::RwLock;

static LATEST: RwLock<String> = RwLock::new(String::new());

/// Replace the list the page reads. Called after every friend refresh.
pub fn publish(locations: &[FriendLocation]) {
    let json = serde_json::to_string(locations).unwrap_or_else(|_| "[]".to_string());
    if let Ok(mut latest) = LATEST.write() {
        *latest = json;
    }
}

/// The latest list as JSON; `[]` before the first refresh.
pub fn latest_json() -> String {
    match LATEST.read() {
        Ok(latest) if !latest.is_empty() => latest.clone(),
        _ => "[]".to_string(),
    }
}

/// `GET /map/friends`: the list the app last published.
pub async fn get() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        latest_json(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_reads_what_the_app_published_and_an_empty_list_before_that() {
        assert_eq!(latest_json(), "[]");
        publish(&[FriendLocation {
            user_id: 7,
            user_name: "Ana".into(),
            latitude: 47.01,
            longitude: 28.86,
            precision_level: "exact".into(),
            updated_at: "2026-11-28T10:00:00Z".into(),
            accuracy: Some(12.0),
        }]);
        let json: serde_json::Value = serde_json::from_str(&latest_json()).unwrap();
        assert_eq!(json[0]["user_name"], "Ana");
        assert_eq!(json[0]["latitude"], 47.01);
        publish(&[]);
        assert_eq!(latest_json(), "[]");
    }
}
