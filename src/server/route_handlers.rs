//! Showing a planned route to chosen friends (ADR 0033).
//!
//! A friend sees a route only while all of these hold: the owner's share to that
//! friend is active, unexpired and exact, its route switch is on, and the route
//! itself has not expired. The switch is off until the owner turns it on.

use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use super::events::EventKind;
use super::handlers::require_current_user;
use super::locations_handlers::visible_share;
use super::state::{AppState, Store};
use super::{error_envelope, CurrentUser, IntoResponse};
use crate::models::SharedRoute;

const MAX_PATH_POINTS: usize = 500;
const MAX_NAME_CHARS: usize = 200;
/// No route is shown for longer than this, whatever it claims.
const MAX_ROUTE_SECONDS: i64 = 24 * 3600;
/// How long after the expected arrival a route stays up, for someone running late.
const LATE_SECONDS: i64 = 2 * 3600;

/// Whether `viewer` may see `owner`'s route right now.
fn may_see_route(store: &Store, viewer: i64, owner: i64) -> bool {
    visible_share(store, viewer, owner)
        .is_some_and(|share| share.share_route && share.precision_level == "exact")
}

/// Everyone on the other side of an accepted friendship with `user`.
fn friends_of(store: &Store, user: i64) -> Vec<i64> {
    store
        .friendships
        .iter()
        .filter(|f| f.status == "accepted")
        .filter_map(|f| match user {
            id if id == f.requester_id => Some(f.receiver_id),
            id if id == f.receiver_id => Some(f.requester_id),
            _ => None,
        })
        .collect()
}

/// The friends who may see `owner`'s route.
fn route_viewers(state: &AppState, owner: i64) -> Vec<i64> {
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    friends_of(&store, owner)
        .into_iter()
        .filter(|viewer| may_see_route(&store, *viewer, owner))
        .collect()
}

fn coordinate(value: Option<&Value>, limit: f64) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|degrees| degrees.abs() <= limit)
}

/// The route and its travel time from a request body, or why it is refused.
fn parse_route(user_id: i64, body: &Value) -> Result<(SharedRoute, i64), &'static str> {
    let name = body
        .get("destination_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or("destination_name is required")?;
    if name.chars().count() > MAX_NAME_CHARS
        || crate::security::validation::contains_display_control(name)
    {
        return Err("destination_name must be at most 200 plain characters");
    }
    let destination_lat =
        coordinate(body.get("destination_lat"), 90.0).ok_or("destination_lat must be -90..90")?;
    let destination_lon = coordinate(body.get("destination_lon"), 180.0)
        .ok_or("destination_lon must be -180..180")?;
    let points = body
        .get("path")
        .and_then(Value::as_array)
        .ok_or("path is required")?;
    if !(2..=MAX_PATH_POINTS).contains(&points.len()) {
        return Err("path must have 2 to 500 points");
    }
    let path = points
        .iter()
        .map(|point| {
            Some((
                coordinate(point.get(0), 90.0)?,
                coordinate(point.get(1), 180.0)?,
            ))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("path points must be [latitude, longitude]")?;
    let seconds = body
        .get("duration_s")
        .and_then(Value::as_i64)
        .filter(|seconds| (1..=MAX_ROUTE_SECONDS).contains(seconds))
        .ok_or("duration_s must be 1..86400")?;
    Ok((
        SharedRoute {
            user_id,
            destination_name: name.to_string(),
            destination_lat,
            destination_lon,
            path,
            eta: (chrono::Utc::now() + chrono::Duration::seconds(seconds)).to_rfc3339(),
        },
        seconds,
    ))
}

/// `PUT /locations/route` - start (or replace) the caller's shared route.
pub async fn set_route(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let (route, seconds) = match parse_route(cu.user_id, &body) {
        Ok(parsed) => parsed,
        Err(message) => return error_envelope("VALIDATION_FAILED", message),
    };
    let lasts = (seconds + LATE_SECONDS).min(MAX_ROUTE_SECONDS);
    let expires_at = (chrono::Utc::now() + chrono::Duration::seconds(lasts)).to_rfc3339();
    let eta = route.eta.clone();
    if !state.set_route(route, expires_at).await {
        return error_envelope("STORE_UNAVAILABLE", "The route could not be saved.");
    }
    let viewers = route_viewers(&state, cu.user_id);
    let seen_by = viewers.len();
    state.events.publish(viewers, EventKind::Locations);
    (
        StatusCode::OK,
        Json(json!({"eta": eta, "seen_by": seen_by})),
    )
        .into_response()
}

/// `DELETE /locations/route` - stop showing the caller's route.
pub async fn clear_route(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let viewers = route_viewers(&state, cu.user_id);
    if !state.clear_route(cu.user_id).await {
        return error_envelope("STORE_UNAVAILABLE", "The route could not be stopped.");
    }
    state.events.publish(viewers, EventKind::Locations);
    (
        StatusCode::OK,
        Json(json!({"message": "Route sharing stopped."})),
    )
        .into_response()
}

/// `GET /locations/routes` - the caller's own route and the ones friends show them.
pub async fn list_routes(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let me = cu.user_id;
    let owners: Vec<i64> = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        friends_of(&store, me)
            .into_iter()
            .filter(|owner| may_see_route(&store, me, *owner))
            .chain(std::iter::once(me))
            .collect()
    };
    (StatusCode::OK, Json(state.routes_of(&owners).await)).into_response()
}
