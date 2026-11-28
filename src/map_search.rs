//! `GET /map/search?q=` for the native MapLibre page: place search through the
//! configured geocoder (`PINPOINT_NOMINATIM_URL`). Self-host it in production; see
//! docs/SELF_HOSTED_GEO.md. Only the user's own query text goes to that geocoder.
//! No friend or account data is sent.

use crate::osm::{OsmClient, SearchPlace};
use axum::{
    extract::Query,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

/// Most results the page shows at once.
const MAX_RESULTS: usize = 8;

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    pub q: String,
}

/// Answers in the same shape as the server's `/map/search`: `{ "results": [...] }`.
pub async fn search(Query(params): Query<SearchParams>) -> Response {
    let query = params.q.trim();
    let len = query.chars().count();
    if !(3..=120).contains(&len) {
        return error(
            StatusCode::BAD_REQUEST,
            "VALIDATION_FAILED",
            "Search needs 3–120 characters.",
        );
    }
    let client = match OsmClient::new() {
        Ok(client) => client,
        Err(_) => return unavailable(),
    };
    match client.search(query).await {
        Ok(places) => {
            let results: Vec<Value> = places.iter().take(MAX_RESULTS).map(place_json).collect();
            (StatusCode::OK, Json(json!({ "results": results }))).into_response()
        }
        Err(_) => unavailable(),
    }
}

fn place_json(place: &SearchPlace) -> Value {
    json!({
        "short_name": place.short_name,
        "display_name": place.display_name,
        "latitude": place.latitude,
        "longitude": place.longitude,
        "category": place.category,
        "place_type": place.place_type,
        "distance_m": place.distance_m,
    })
}

fn unavailable() -> Response {
    error(
        StatusCode::BAD_GATEWAY,
        "UPSTREAM_FAILED",
        "Search is unavailable right now. Check the connection and try again.",
    )
}

fn error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({ "error": { "code": code, "message": message } })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_short_query_is_refused_before_any_request_leaves_the_device() {
        let response = search(Query(SearchParams { q: "ab".into() })).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let response = search(Query(SearchParams { q: "   ".into() })).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
