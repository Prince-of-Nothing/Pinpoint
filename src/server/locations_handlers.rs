//! Locations + shares service handlers.
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use super::events::EventKind;
use super::handlers::{require_current_user, share_json};
use super::state::{AppState, IncidentChange, Store};
use super::{error_envelope, CurrentUser, IntoResponse};
use crate::models::{LocationShare, PlaceNote};

const ROUTE_NEEDS_EXACT: &str = "Routes can only be shared with an exact location share.";

/// Longest share the native and web UIs offer: seven days.
const MAX_SHARE_HOURS: i64 = 168;

/// A share expiry must be in the future and within the UI's maximum. A
/// malformed or already-expired value must never create an invisible share.
fn validate_share_expiry(raw: &str) -> Result<(), &'static str> {
    let expiry = chrono::DateTime::parse_from_rfc3339(raw)
        .map_err(|_| "expires_at must be RFC 3339")?
        .with_timezone(&chrono::Utc);
    let now = chrono::Utc::now();
    if expiry <= now {
        return Err("expires_at must be in the future");
    }
    if expiry > now + chrono::Duration::hours(MAX_SHARE_HOURS) {
        return Err("expires_at must be within 7 days");
    }
    Ok(())
}

/// Optional label shown to the owner; bound it like a note label so one
/// request cannot store an arbitrarily large string.
fn valid_share_label(label: &str) -> bool {
    label.chars().count() <= 120 && !crate::security::validation::contains_display_control(label)
}

/// The active share that lets `viewer` see `owner`'s latest location.
///
/// Consent is fail-closed: an accepted friendship alone grants nothing. The
/// location owner must have an active, non-expired `to_friend`/`mutual` share
/// for that friendship.
pub(crate) fn visible_share(store: &Store, viewer: i64, owner: i64) -> Option<&LocationShare> {
    let friendship = store.friendships.iter().find(|f| {
        f.status == "accepted"
            && ((f.requester_id == viewer && f.receiver_id == owner)
                || (f.requester_id == owner && f.receiver_id == viewer))
    })?;
    store.shares.iter().find(|s| {
        s.friendship_id == friendship.id
            && s.owner_id == owner
            && s.direction != "from_friend"
            && ["exact", "approximate", "city_only"].contains(&s.precision_level.as_str())
            && is_running(s)
    })
}

/// Neither paused nor past its expiry. An unreadable expiry counts as past.
fn is_running(share: &LocationShare) -> bool {
    share.is_active
        && share.expires_at.as_deref().is_none_or(|raw| {
            chrono::DateTime::parse_from_rfc3339(raw)
                .map(|expiry| expiry.with_timezone(&chrono::Utc) > chrono::Utc::now())
                .unwrap_or(false)
        })
}

fn round_for_precision(lat: f64, lon: f64, precision: &str) -> (f64, f64) {
    match precision {
        "exact" => (lat, lon),
        "approximate" => ((lat * 100.0).round() / 100.0, (lon * 100.0).round() / 100.0),
        "city_only" => ((lat * 10.0).round() / 10.0, (lon * 10.0).round() / 10.0),
        // Defense in depth for legacy/corrupt rows: an unknown level must
        // never fall through to exact coordinates.
        _ => ((lat * 10.0).round() / 10.0, (lon * 10.0).round() / 10.0),
    }
}

/// `POST /locations/shares`.
pub async fn create_share(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let friendship_id = body
        .get("friendship_id")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let direction = body
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("to_friend")
        .to_string();
    let precision = body
        .get("precision_level")
        .and_then(Value::as_str)
        .unwrap_or("exact")
        .to_string();
    // Trust-boundary validation: an unknown precision must never fall through
    // to exact coordinates, and an unknown direction must not create a share.
    if !["exact", "approximate", "city_only"].contains(&precision.as_str()) {
        return error_envelope(
            "VALIDATION_FAILED",
            "precision_level must be exact, approximate, or city_only",
        );
    }
    if !["to_friend", "from_friend", "mutual"].contains(&direction.as_str()) {
        return error_envelope(
            "VALIDATION_FAILED",
            "direction must be to_friend, from_friend, or mutual",
        );
    }
    // Optional expiry: duration_hours (int) or explicit expires_at ISO-8601.
    // 0 means "no expiry"; positive values are bounded to the UI maximum.
    let expires_at: Option<String> =
        if let Some(h) = body.get("duration_hours").and_then(Value::as_i64) {
            if h < 0 {
                return error_envelope("VALIDATION_FAILED", "duration_hours must be >= 0");
            }
            if h > MAX_SHARE_HOURS {
                return error_envelope("VALIDATION_FAILED", "duration_hours must be at most 168");
            }
            if h == 0 {
                None
            } else {
                Some((chrono::Utc::now() + chrono::Duration::hours(h)).to_rfc3339())
            }
        } else if body.get("expires_at").is_some() {
            let Some(raw) = body.get("expires_at").and_then(Value::as_str) else {
                return error_envelope("VALIDATION_FAILED", "expires_at must be a string");
            };
            if let Err(message) = validate_share_expiry(raw) {
                return error_envelope("VALIDATION_FAILED", message);
            }
            Some(raw.to_string())
        } else {
            None
        };
    let label = body
        .get("label")
        .and_then(Value::as_str)
        .map(str::to_string);
    if label
        .as_deref()
        .is_some_and(|label| !valid_share_label(label))
    {
        return error_envelope("VALIDATION_FAILED", "label must be at most 120 characters");
    }
    if friendship_id <= 0 {
        return error_envelope("VALIDATION_FAILED", "friendship_id is required");
    }
    // Absent keeps what the owner chose before; a new share starts with it off.
    let share_route = match body.get("share_route").map(Value::as_bool) {
        Some(None) => return error_envelope("VALIDATION_FAILED", "share_route must be a boolean"),
        wanted => wanted.flatten(),
    };
    if share_route == Some(true) && precision != "exact" {
        return error_envelope("VALIDATION_FAILED", ROUTE_NEEDS_EXACT);
    }
    // Per-friend control is an upsert: one share per friendship + direction.
    // Shares are written directly to Postgres, never by a whole-store
    // snapshot, so a stale replica cannot resurrect a revoked share.
    let (status, share) = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !store.friendships.iter().any(|f| {
            f.id == friendship_id
                && f.status == "accepted"
                && (f.requester_id == cu.user_id || f.receiver_id == cu.user_id)
        }) {
            return error_envelope(
                "FRIENDSHIP_NOT_FOUND",
                "Friendship not found or not accepted.",
            );
        }
        if let Some(existing) = store.shares.iter_mut().find(|s| {
            s.owner_id == cu.user_id && s.friendship_id == friendship_id && s.direction == direction
        }) {
            // A paused or expired share made again starts with the switch off.
            let kept = is_running(existing) && existing.share_route;
            existing.share_route = precision == "exact" && share_route.unwrap_or(kept);
            existing.precision_level = precision;
            existing.expires_at = expires_at;
            existing.is_active = true;
            if label.is_some() {
                existing.label = label;
            }
            (StatusCode::OK, existing.clone())
        } else {
            let id = store.next_share_id;
            store.next_share_id += 1;
            let share = crate::models::LocationShare {
                id,
                friendship_id,
                owner_id: cu.user_id,
                direction: direction.clone(),
                precision_level: precision.clone(),
                is_active: true,
                last_location_update_at: None,
                expires_at,
                label,
                share_route: share_route.unwrap_or(false),
            };
            store.shares.push(share.clone());
            (StatusCode::CREATED, share)
        }
    };
    state.sql_upsert_share(&share).await;
    (status, Json(share_json(&share))).into_response()
}

/// `GET /locations/shares`.
pub async fn list_shares(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    // Copy the caller's shares under the store lock, then build the JSON after releasing
    // it: the lock is shared by every request, so serialising inside it serialises them all.
    let owned: Vec<crate::models::LocationShare> = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store
            .shares
            .iter()
            .filter(|s| s.owner_id == cu.user_id && s.direction != "from_friend")
            .cloned()
            .collect()
    };
    let shares: Vec<Value> = owned.iter().map(share_json).collect();
    (StatusCode::OK, Json(shares)).into_response()
}

/// `PATCH /locations/shares/{id}`.
pub async fn update_share(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let (view, updated) = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pos = match store.shares.iter().position(|s| s.id == id) {
            Some(p) if store.shares[p].owner_id == cu.user_id => p,
            _ => return error_envelope("SHARE_NOT_FOUND", "Share not found."),
        };

        // Validate every supplied field before mutating the stored share: a
        // rejected PATCH must not flip is_active or silently widen precision.
        let mut next_active = None;
        if let Some(active) = body.get("is_active") {
            let Some(active) = active.as_bool() else {
                return error_envelope("VALIDATION_FAILED", "is_active must be a boolean");
            };
            next_active = Some(active);
        }
        let mut next_precision = None;
        if let Some(p) = body.get("precision_level").and_then(Value::as_str) {
            if !["exact", "approximate", "city_only"].contains(&p) {
                return error_envelope(
                    "VALIDATION_FAILED",
                    "precision_level must be exact, approximate, or city_only",
                );
            }
            next_precision = Some(p.to_string());
        }
        let mut next_direction = None;
        if let Some(d) = body.get("direction").and_then(Value::as_str) {
            if !["to_friend", "from_friend", "mutual"].contains(&d) {
                return error_envelope(
                    "VALIDATION_FAILED",
                    "direction must be to_friend, from_friend, or mutual",
                );
            }
            next_direction = Some(d.to_string());
        }
        let next_label = body
            .get("label")
            .and_then(Value::as_str)
            .map(str::to_string);
        if next_label
            .as_deref()
            .is_some_and(|label| !valid_share_label(label))
        {
            return error_envelope("VALIDATION_FAILED", "label must be at most 120 characters");
        }
        let next_expiry = if body.get("expires_at").is_some() {
            let Some(raw) = body.get("expires_at").and_then(Value::as_str) else {
                return error_envelope("VALIDATION_FAILED", "expires_at must be a string");
            };
            if let Err(message) = validate_share_expiry(raw) {
                return error_envelope("VALIDATION_FAILED", message);
            }
            Some(Some(raw.to_string()))
        } else if let Some(h) = body.get("duration_hours").and_then(Value::as_i64) {
            if h < 0 {
                return error_envelope("VALIDATION_FAILED", "duration_hours must be >= 0");
            }
            if h > MAX_SHARE_HOURS {
                return error_envelope("VALIDATION_FAILED", "duration_hours must be at most 168");
            }
            Some(if h == 0 {
                None
            } else {
                Some((chrono::Utc::now() + chrono::Duration::hours(h)).to_rfc3339())
            })
        } else {
            None
        };

        let next_route = match body.get("share_route").map(Value::as_bool) {
            Some(None) => {
                return error_envelope("VALIDATION_FAILED", "share_route must be a boolean")
            }
            wanted => wanted.flatten(),
        };
        let precision_after = next_precision
            .as_deref()
            .unwrap_or(&store.shares[pos].precision_level);
        if next_route == Some(true) && precision_after != "exact" {
            return error_envelope("VALIDATION_FAILED", ROUTE_NEEDS_EXACT);
        }

        let share = &mut store.shares[pos];
        let was_running = is_running(share);
        if let Some(allowed) = next_route {
            share.share_route = allowed;
        }
        if let Some(active) = next_active {
            share.is_active = active;
        }
        if let Some(p) = next_precision {
            share.precision_level = p;
        }
        if let Some(d) = next_direction {
            share.direction = d;
        }
        if let Some(l) = next_label {
            share.label = Some(l);
        }
        if let Some(e) = next_expiry {
            share.expires_at = e;
        }
        // Pausing, lapsing or coarsening turns the switch off, so resuming or
        // going back to exact does not quietly turn route sharing on again.
        let lapsed = !was_running && next_route.is_none();
        if lapsed || !share.is_active || share.precision_level != "exact" {
            share.share_route = false;
        }
        let updated = share.clone();
        (share_json(share), updated)
    };
    state.sql_upsert_share(&updated).await;
    (StatusCode::OK, Json(view)).into_response()
}

/// `DELETE /locations/shares/{id}` â€” revoke a share permanently.
pub async fn delete_share(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    if !state.revoke_share(id, cu.user_id).await {
        return error_envelope("SHARE_NOT_FOUND", "Share not found.");
    }
    (StatusCode::OK, Json(json!({"message": "Share deleted."}))).into_response()
}

/// `POST /locations/me` â€” publish current location.
pub async fn publish_location(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let lat = body.get("latitude").and_then(Value::as_f64).unwrap_or(0.0);
    let lon = body.get("longitude").and_then(Value::as_f64).unwrap_or(0.0);
    let accuracy = body.get("accuracy").and_then(Value::as_f64);
    let accuracy_check = crate::security::validation::validate_accuracy(accuracy);
    if !accuracy_check.is_valid() {
        return error_envelope("VALIDATION_FAILED", &accuracy_check.errors.join("; "));
    }
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return error_envelope(
            "VALIDATION_FAILED",
            "latitude must be -90..90, longitude -180..180",
        );
    }
    let (shares_updated, location, viewers) = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let user_id = cu.user_id;
        let user_name = store
            .find_user_by_id(user_id)
            .map(|u| u.full_name.clone())
            .unwrap_or_default();
        if let Some(loc) = store.locations.iter_mut().find(|l| l.user_id == user_id) {
            loc.latitude = lat;
            loc.longitude = lon;
            loc.accuracy = accuracy;
            loc.updated_at = chrono::Utc::now().to_rfc3339();
        } else {
            store.locations.push(crate::models::FriendLocation {
                user_id,
                user_name,
                latitude: lat,
                longitude: lon,
                precision_level: "exact".into(),
                updated_at: chrono::Utc::now().to_rfc3339(),
                accuracy,
            });
        }
        let viewers = super::events::location_viewers(&store, user_id);
        (
            store.shares.iter().filter(|s| s.is_active).count(),
            store
                .locations
                .iter()
                .find(|l| l.user_id == user_id)
                .cloned(),
            viewers,
        )
    };
    if let Some(location) = &location {
        state.sql_upsert_location(location).await;
    }
    state.record_location(cu.user_id, lat, lon, accuracy).await;
    state.events.publish(viewers, EventKind::Locations);
    (
        StatusCode::OK,
        Json(json!({"message": "Location updated.", "shares_updated": shares_updated})),
    )
        .into_response()
}

/// `GET /locations/history?hours=24` - the owner's own trail only.
pub async fn list_history(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let cutoff = (chrono::Utc::now() - chrono::Duration::hours(24)).to_rfc3339();
    let points = state.location_trail_since(cu.user_id, &cutoff).await;
    (StatusCode::OK, Json(points)).into_response()
}

const MAX_PHOTO_CHARS: usize = 900_000;

/// A photo note is a data URL of a JPEG or PNG. The payload must be real
/// base64 and begin with the file signature of the declared type, so arbitrary
/// bytes cannot be stored as a photo.
fn valid_note_photo(photo: &str) -> bool {
    use base64::Engine as _;
    if photo.len() > MAX_PHOTO_CHARS {
        return false;
    }
    let (signature, payload): (&[u8], &str) =
        if let Some(rest) = photo.strip_prefix("data:image/jpeg;base64,") {
            (&[0xFF, 0xD8, 0xFF], rest)
        } else if let Some(rest) = photo.strip_prefix("data:image/png;base64,") {
            (&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], rest)
        } else {
            return false;
        };
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .is_ok_and(|bytes| bytes.starts_with(signature))
}

#[cfg(test)]
mod photo_tests {
    use super::valid_note_photo;

    // A 1x1 PNG and the start of a JPEG, as data URLs.
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    const JPEG: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";

    #[test]
    fn real_png_and_jpeg_are_accepted() {
        assert!(valid_note_photo(PNG));
        assert!(valid_note_photo(JPEG));
    }

    #[test]
    fn arbitrary_bytes_labelled_as_an_image_are_refused() {
        // "hello" is not a PNG, whatever the label says.
        assert!(!valid_note_photo("data:image/png;base64,aGVsbG8="));
        assert!(!valid_note_photo("data:image/jpeg;base64,aGVsbG8="));
    }

    #[test]
    fn a_png_label_on_jpeg_bytes_is_refused() {
        assert!(!valid_note_photo("data:image/png;base64,/9j/4AAQSkZJRg=="));
    }

    #[test]
    fn broken_base64_and_other_types_are_refused() {
        assert!(!valid_note_photo("data:image/png;base64,!!!not-base64!!!"));
        assert!(!valid_note_photo("data:image/svg+xml;base64,PHN2Zz4="));
        assert!(!valid_note_photo("data:text/html;base64,PGh0bWw+"));
        assert!(!valid_note_photo(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ"
        ));
    }

    #[test]
    fn oversized_photos_are_refused() {
        let big = format!("data:image/png;base64,{}", "A".repeat(900_000));
        assert!(!valid_note_photo(&big));
    }
}

/// Photo storage allowed per account. `PHOTO_NOTE_MAX_COUNT` and
/// `PHOTO_NOTE_MAX_MB` override the defaults of 200 photos and 500 MB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhotoQuota {
    pub max_count: usize,
    pub max_bytes: usize,
}

impl PhotoQuota {
    const DEFAULT_COUNT: usize = 200;
    const DEFAULT_MEGABYTES: usize = 500;

    /// Parse the two settings. An unset or unreadable value keeps its default.
    pub fn from_settings(count: Option<&str>, megabytes: Option<&str>) -> Self {
        let max_count = count
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(Self::DEFAULT_COUNT);
        let megabytes: usize = megabytes
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(Self::DEFAULT_MEGABYTES);
        Self {
            max_count,
            max_bytes: megabytes.saturating_mul(1024 * 1024),
        }
    }

    pub fn from_env() -> Self {
        Self::from_settings(
            std::env::var("PHOTO_NOTE_MAX_COUNT").ok().as_deref(),
            std::env::var("PHOTO_NOTE_MAX_MB").ok().as_deref(),
        )
    }

    /// Whether an account with `usage` = (photos, stored bytes) may store one
    /// more photo of `bytes`.
    pub fn admits(&self, usage: (usize, usize), bytes: usize) -> bool {
        usage.0 < self.max_count && usage.1.saturating_add(bytes) <= self.max_bytes
    }
}

/// `POST /locations/notes` - a private text/photo note attached to a place.
pub async fn create_note(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let lat = body.get("latitude").and_then(Value::as_f64).unwrap_or(0.0);
    let lon = body.get("longitude").and_then(Value::as_f64).unwrap_or(0.0);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return error_envelope(
            "VALIDATION_FAILED",
            "latitude must be -90..90, longitude -180..180",
        );
    }
    let label = body
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if label.chars().count() > 120 {
        return error_envelope("VALIDATION_FAILED", "label must be at most 120 characters");
    }
    if crate::security::validation::contains_display_control(&label) {
        return error_envelope("VALIDATION_FAILED", "label contains invalid characters");
    }
    let message = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if message.is_empty() || message.chars().count() > 2000 {
        return error_envelope("VALIDATION_FAILED", "message must be 1..2000 characters");
    }
    if crate::security::validation::contains_bidi_control(&message) {
        return error_envelope("VALIDATION_FAILED", "message contains invalid characters");
    }
    let photo = body
        .get("photo")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    if let Some(photo) = &photo {
        if !valid_note_photo(photo) {
            return error_envelope(
                "VALIDATION_FAILED",
                "photo must be a JPEG or PNG data URL under 675 KB",
            );
        }
    }
    let plaintext = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = store.next_note_id;
        store.next_note_id += 1;
        PlaceNote {
            id,
            user_id: cu.user_id,
            latitude: lat,
            longitude: lon,
            label,
            message,
            photo,
            created_at: chrono::Utc::now().to_rfc3339(),
        }
    };
    // Private fields are encrypted before they reach Postgres or the store;
    // the response keeps the plaintext the client just sent.
    let stored = match encrypt_note_fields(&state, &plaintext) {
        Ok(stored) => stored,
        Err(_) => return error_envelope("NOTE_SAVE_FAILED", "Could not save the note."),
    };
    if let Some(photo) = &stored.photo {
        let Some(usage) = state.photo_note_usage(cu.user_id).await else {
            return error_envelope("NOTE_SAVE_FAILED", "Could not save the note.");
        };
        if !PhotoQuota::from_env().admits(usage, photo.len()) {
            return (
                StatusCode::INSUFFICIENT_STORAGE,
                Json(json!({"error": {
                    "code": "PHOTO_QUOTA_EXCEEDED",
                    "message": "Photo storage is full. Delete a photo note to add another.",
                }})),
            )
                .into_response();
        }
    }
    let Some(id) = state.save_note(stored).await else {
        return error_envelope("NOTE_SAVE_FAILED", "Could not save the note.");
    };
    let saved = PlaceNote { id, ..plaintext };
    (StatusCode::CREATED, Json(saved)).into_response()
}

/// Encrypt the private fields of a note, or fail as a whole: a note is never
/// saved with one of its fields in plaintext.
fn encrypt_note_fields(state: &AppState, note: &PlaceNote) -> Result<PlaceNote, String> {
    Ok(PlaceNote {
        label: state.encrypt_note(&note.label)?,
        message: state.encrypt_note(&note.message)?,
        photo: note
            .photo
            .as_deref()
            .map(|photo| state.encrypt_note(photo))
            .transpose()?,
        ..note.clone()
    })
}

/// `GET /locations/notes` - the owner's private notes only.
pub async fn list_notes(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let notes = state.notes_of(cu.user_id).await;
    (StatusCode::OK, Json(notes)).into_response()
}

/// `DELETE /locations/notes/{id}` - owner only.
pub async fn delete_note(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    if !state.delete_note(id, cu.user_id).await {
        return error_envelope("NOTE_NOT_FOUND", "Note not found.");
    }
    (StatusCode::OK, Json(json!({"message": "Note deleted."}))).into_response()
}

/// `GET /locations/friends` â€” locations visible to the caller.
/// Consent model: only an accepted friendship plus an active, non-expired
/// `to_friend`/`mutual` share owned by the location owner. Fail closed.
/// One friend's location as the viewer may see it, copied out of the store.
struct Visible {
    location: crate::models::FriendLocation,
    precision_level: String,
    expires_at: Option<String>,
    sos: Option<crate::models::EmergencyAlert>,
}

/// The locations `me` may see, by the same rule as `visible_share`: an accepted friendship
/// and an active, unexpired share from the owner. Each table is read once, so the cost is
/// linear in the stored data rather than one scan per location.
fn visible_locations(store: &Store, me: i64) -> Vec<Visible> {
    let now = chrono::Utc::now();
    // The first accepted friendship with each other user, which `visible_share` also finds.
    let mut friendship_of = std::collections::HashMap::new();
    for f in &store.friendships {
        if f.status != "accepted" {
            continue;
        }
        let other = if f.requester_id == me {
            f.receiver_id
        } else if f.receiver_id == me {
            f.requester_id
        } else {
            continue;
        };
        friendship_of.entry(other).or_insert(f.id);
    }
    // The first share per (owner, friendship) that `visible_share` would accept.
    let mut share_of = std::collections::HashMap::new();
    for s in &store.shares {
        let visible = s.is_active
            && s.direction != "from_friend"
            && ["exact", "approximate", "city_only"].contains(&s.precision_level.as_str())
            && s.expires_at.as_deref().is_none_or(|raw| {
                chrono::DateTime::parse_from_rfc3339(raw)
                    .map(|expiry| expiry.with_timezone(&chrono::Utc) > now)
                    .unwrap_or(false)
            });
        if visible {
            share_of.entry((s.owner_id, s.friendship_id)).or_insert(s);
        }
    }
    // The latest unresolved alert per owner.
    let mut sos_of: std::collections::HashMap<i64, &crate::models::EmergencyAlert> =
        std::collections::HashMap::new();
    for e in store.emergencies.iter().filter(|e| !e.resolved) {
        sos_of
            .entry(e.user_id)
            .and_modify(|current| {
                if e.id > current.id {
                    *current = e;
                }
            })
            .or_insert(e);
    }
    store
        .locations
        .iter()
        .filter(|l| l.user_id != me)
        .filter_map(|l| {
            let friendship = *friendship_of.get(&l.user_id)?;
            let share = share_of.get(&(l.user_id, friendship))?;
            Some(Visible {
                location: l.clone(),
                precision_level: share.precision_level.clone(),
                expires_at: share.expires_at.clone(),
                // The owner's latest unresolved SOS follows the same consent as the location.
                sos: sos_of.get(&l.user_id).map(|alert| (*alert).clone()),
            })
        })
        .collect()
}

pub async fn list_friend_locations(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let me = cu.user_id;
    // Copy what the response needs under the store lock, then build the JSON after releasing
    // it: the lock is shared by every request.
    let rows: Vec<Visible> = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        visible_locations(&store, me)
    };
    let locations: Vec<Value> = rows
        .iter()
        .map(|row| {
            let l = &row.location;
            let (lat, lon) = round_for_precision(l.latitude, l.longitude, &row.precision_level);
            json!({
                "user_id": l.user_id,
                "user_name": l.user_name,
                "latitude": lat,
                "longitude": lon,
                "accuracy": l.accuracy,
                "updated_at": l.updated_at,
                "precision_level": row.precision_level,
                "expires_at": row.expires_at,
                "emergency": row
                    .sos
                    .as_ref()
                    .map(|e| json!({"id": e.id, "created_at": e.created_at, "resolved": e.resolved})),
            })
        })
        .collect();
    (StatusCode::OK, Json(locations)).into_response()
}

/// `GET /locations/me` â€” my own latest published location (or 404).
pub async fn get_my_location(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match store.locations.iter().find(|l| l.user_id == cu.user_id) {
        Some(l) => (
            StatusCode::OK,
            Json(json!({
                "user_id": l.user_id, "user_name": l.user_name,
                "latitude": l.latitude, "longitude": l.longitude,
                "accuracy": l.accuracy, "updated_at": l.updated_at,
                "precision_level": l.precision_level,
            })),
        )
            .into_response(),
        None => error_envelope("LOCATION_NOT_FOUND", "No location published yet."),
    }
}

/// `POST /locations/check-ins` â€” create a check-in (manual/scheduled/trip).
pub async fn create_check_in(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let lat = body.get("latitude").and_then(Value::as_f64).unwrap_or(0.0);
    let lon = body.get("longitude").and_then(Value::as_f64).unwrap_or(0.0);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return error_envelope(
            "VALIDATION_FAILED",
            "latitude must be -90..90, longitude -180..180",
        );
    }
    let note = body
        .get("note")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if note.chars().count() > 2000 {
        return error_envelope("VALIDATION_FAILED", "note must be 2000 characters or fewer");
    }
    if crate::security::validation::contains_display_control(note) {
        return error_envelope("VALIDATION_FAILED", "note contains invalid characters");
    }
    let note = note.to_string();
    let kind = body
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("manual")
        .to_string();
    if !["manual", "scheduled", "trip"].contains(&kind.as_str()) {
        return error_envelope(
            "VALIDATION_FAILED",
            "kind must be manual, scheduled, or trip",
        );
    }
    let me = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .find_user_by_id(cu.user_id)
        .cloned();
    let Some(me) = me else {
        return error_envelope("USER_NOT_FOUND", "User not found.");
    };
    let check_in = crate::models::CheckIn {
        id: 0,
        user_id: me.id,
        user_name: me.full_name.clone(),
        latitude: lat,
        longitude: lon,
        note,
        kind,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    let Some(ci) = state.record_check_in(check_in).await else {
        return error_envelope("STORE_UNAVAILABLE", "The check-in could not be saved.");
    };
    (
        StatusCode::CREATED,
        Json(json!({
            "id": ci.id, "user_id": ci.user_id, "user_name": ci.user_name,
            "latitude": ci.latitude, "longitude": ci.longitude,
            "note": ci.note, "kind": ci.kind, "created_at": ci.created_at,
        })),
    )
        .into_response()
}

/// `GET /locations/check-ins` â€” all check-ins (newest first).
pub async fn list_check_ins(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut items: Vec<Value> = store
        .check_ins
        .iter()
        .filter(|c| c.user_id == cu.user_id)
        .map(|c| {
            json!({
                "id": c.id, "user_id": c.user_id, "user_name": c.user_name,
                "latitude": c.latitude, "longitude": c.longitude,
                "note": c.note, "kind": c.kind, "created_at": c.created_at,
            })
        })
        .collect();
    items.reverse();
    (StatusCode::OK, Json(items)).into_response()
}

/// `DELETE /locations/check-ins/{id}`.
pub async fn delete_check_in(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    match state.delete_check_in(id, cu.user_id).await {
        Ok(()) => {}
        Err(IncidentChange::NotFound) => {
            return error_envelope("CHECK_IN_NOT_FOUND", "Check-in not found.")
        }
        Err(IncidentChange::Unavailable) => {
            return error_envelope("STORE_UNAVAILABLE", "The check-in could not be deleted.")
        }
    }
    (
        StatusCode::OK,
        Json(json!({"message": "Check-in deleted."})),
    )
        .into_response()
}

/// `POST /locations/emergency` â€” panic share: records an alert + publishes the point.
pub async fn trigger_emergency(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let lat = body.get("latitude").and_then(Value::as_f64).unwrap_or(0.0);
    let lon = body.get("longitude").and_then(Value::as_f64).unwrap_or(0.0);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return error_envelope(
            "VALIDATION_FAILED",
            "latitude must be -90..90, longitude -180..180",
        );
    }
    let me = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .find_user_by_id(cu.user_id)
        .cloned();
    let Some(me) = me else {
        return error_envelope("USER_NOT_FOUND", "User not found.");
    };
    // The alert is saved first: if it cannot be, nothing else changes and the person is
    // told it did not go out.
    let new_alert = crate::models::EmergencyAlert {
        id: 0,
        user_id: me.id,
        user_name: me.full_name.clone(),
        latitude: lat,
        longitude: lon,
        created_at: chrono::Utc::now().to_rfc3339(),
        resolved: false,
    };
    let Some(alert) = state.record_emergency(new_alert).await else {
        return error_envelope(
            "STORE_UNAVAILABLE",
            "The alert could not be saved, so your friends have not been told.",
        );
    };
    let (location, viewers) = {
        let mut store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Publish the emergency point as the latest location. Paused shares
        // stay paused: an emergency must not override the owner's consent.
        if let Some(loc) = store.locations.iter_mut().find(|l| l.user_id == me.id) {
            loc.latitude = lat;
            loc.longitude = lon;
            loc.updated_at = chrono::Utc::now().to_rfc3339();
        } else {
            store.locations.push(crate::models::FriendLocation {
                user_id: me.id,
                user_name: me.full_name.clone(),
                latitude: lat,
                longitude: lon,
                precision_level: "exact".into(),
                updated_at: chrono::Utc::now().to_rfc3339(),
                accuracy: None,
            });
        }
        let viewers = super::events::location_viewers(&store, me.id);
        (
            store.locations.iter().find(|l| l.user_id == me.id).cloned(),
            viewers,
        )
    };
    // Persist the emergency point so a refresh cannot revert the location.
    if let Some(location) = &location {
        state.sql_upsert_location(location).await;
    }
    // Friends who can see the location hear about the alert at once, not on their next refresh.
    state.events.publish(viewers, EventKind::Locations);
    (
        StatusCode::CREATED,
        Json(json!({
            "id": alert.id, "user_id": alert.user_id, "user_name": alert.user_name,
            "latitude": alert.latitude, "longitude": alert.longitude,
            "created_at": alert.created_at, "resolved": alert.resolved,
        })),
    )
        .into_response()
}

/// `GET /locations/emergency` â€” all emergency alerts (newest first).
pub async fn list_emergencies(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let store = state
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut items: Vec<Value> = store
        .emergencies
        .iter()
        .filter(|e| e.user_id == cu.user_id)
        .map(|e| {
            json!({
                "id": e.id, "user_id": e.user_id, "user_name": e.user_name,
                "latitude": e.latitude, "longitude": e.longitude,
                "created_at": e.created_at, "resolved": e.resolved,
            })
        })
        .collect();
    items.reverse();
    (StatusCode::OK, Json(items)).into_response()
}

/// `PATCH /locations/emergency/{id}` â€” resolve / re-open an alert.
pub async fn resolve_emergency(
    State(state): State<AppState>,
    cu: Option<Extension<CurrentUser>>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let cu = match require_current_user(cu) {
        Ok(cu) => cu,
        Err(resp) => return resp,
    };
    let resolved = body
        .get("resolved")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let alert = match state.set_emergency_resolved(id, cu.user_id, resolved).await {
        Ok(alert) => alert,
        Err(IncidentChange::NotFound) => {
            return error_envelope("EMERGENCY_NOT_FOUND", "Emergency alert not found.")
        }
        Err(IncidentChange::Unavailable) => {
            return error_envelope("STORE_UNAVAILABLE", "The change could not be saved.")
        }
    };
    let response_body = json!({
        "id": alert.id, "user_id": alert.user_id, "user_name": alert.user_name,
        "latitude": alert.latitude, "longitude": alert.longitude,
        "created_at": alert.created_at, "resolved": alert.resolved,
    });
    let owner = alert.user_id;
    let viewers = super::events::location_viewers(
        &state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        owner,
    );
    state.events.publish(viewers, EventKind::Locations);
    (StatusCode::OK, Json(response_body)).into_response()
}

#[cfg(test)]
mod photo_quota_tests {
    use super::PhotoQuota;

    #[test]
    fn defaults_are_200_photos_and_500_megabytes() {
        let quota = PhotoQuota::from_settings(None, None);
        assert_eq!(quota.max_count, 200);
        assert_eq!(quota.max_bytes, 500 * 1024 * 1024);
    }

    #[test]
    fn settings_override_the_defaults_and_bad_values_fall_back() {
        let quota = PhotoQuota::from_settings(Some(" 5 "), Some("2"));
        assert_eq!(quota.max_count, 5);
        assert_eq!(quota.max_bytes, 2 * 1024 * 1024);
        let fallback = PhotoQuota::from_settings(Some("many"), Some("-1"));
        assert_eq!(fallback, PhotoQuota::from_settings(None, None));
    }

    #[test]
    fn a_photo_is_refused_once_either_limit_is_reached() {
        let quota = PhotoQuota {
            max_count: 2,
            max_bytes: 100,
        };
        assert!(quota.admits((0, 0), 100));
        assert!(
            !quota.admits((0, 0), 101),
            "a photo larger than the byte budget"
        );
        assert!(!quota.admits((2, 0), 1), "the count is already full");
        assert!(
            !quota.admits((1, 60), 41),
            "the bytes would pass the budget"
        );
        assert!(quota.admits((1, 60), 40));
    }
}
