//! `GET /metrics`: Prometheus text for operators, behind a bearer token.
//!
//! The endpoint is off unless `PINPOINT_METRICS_TOKEN` is set. The token must be at least
//! [`MIN_TOKEN_CHARS`] characters with no spaces, and a bad value stops the start, as the
//! other security settings do. A scraper sends it as `Authorization: Bearer <token>`. With
//! no token configured the route answers 404, so an unset deployment exposes nothing.
//!
//! The body holds counts for this service. It carries no account names, emails,
//! coordinates or session ids, so a leaked scrape reveals volume only.

use super::state::AppState;
use super::{error_with_status, IntoResponse};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// The shortest token accepted from `PINPOINT_METRICS_TOKEN`.
pub const MIN_TOKEN_CHARS: usize = 32;

/// Read the token setting. Unset or blank leaves the endpoint off; anything shorter than
/// [`MIN_TOKEN_CHARS`], or containing a space, is an error.
pub fn parse_metrics_token(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let token = raw.trim();
    if token.is_empty() {
        return Ok(None);
    }
    if token.chars().count() < MIN_TOKEN_CHARS || token.chars().any(char::is_whitespace) {
        return Err(format!(
            "PINPOINT_METRICS_TOKEN must be at least {MIN_TOKEN_CHARS} characters with no spaces"
        ));
    }
    Ok(Some(token.to_string()))
}

/// The bearer token the request presents, if it uses the `Bearer` scheme.
fn presented_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Compare two tokens without stopping at the first difference. Both are hashed first, so
/// the comparison takes the same time whatever the presented token's length.
fn token_matches(expected: &str, presented: &str) -> bool {
    let a = Sha256::digest(expected.as_bytes());
    let b = Sha256::digest(presented.as_bytes());
    a.iter()
        .zip(b.iter())
        .fold(0u8, |difference, (x, y)| difference | (x ^ y))
        == 0
}

/// Counts this service holds. Read under the store lock, then rendered without it.
struct Snapshot {
    users: usize,
    active_users: usize,
    sessions: usize,
    friendships: usize,
    shares: usize,
    open_reports: usize,
    audit_events: usize,
}

/// Prometheus text exposition, version 0.0.4. Every value is a gauge.
fn render(snapshot: &Snapshot) -> String {
    let mut out = String::new();
    let mut gauge = |name: &str, help: &str, value: usize| {
        let _ = writeln!(out, "# HELP {name} {help}");
        let _ = writeln!(out, "# TYPE {name} gauge");
        let _ = writeln!(out, "{name} {value}");
    };
    gauge("pinpoint_up", "1 while the service answers.", 1);
    gauge("pinpoint_users_total", "Accounts stored.", snapshot.users);
    gauge(
        "pinpoint_users_active_total",
        "Accounts that are not deactivated.",
        snapshot.active_users,
    );
    gauge(
        "pinpoint_sessions",
        "Sessions held in memory by this service.",
        snapshot.sessions,
    );
    gauge(
        "pinpoint_friendships_total",
        "Friendships stored, in any state.",
        snapshot.friendships,
    );
    gauge(
        "pinpoint_location_shares_total",
        "Location shares stored.",
        snapshot.shares,
    );
    gauge(
        "pinpoint_diagnostic_reports_open",
        "Diagnostic reports that are still open.",
        snapshot.open_reports,
    );
    gauge(
        "pinpoint_admin_audit_events_total",
        "Admin audit events stored.",
        snapshot.audit_events,
    );
    let _ = writeln!(out, "# HELP pinpoint_build_info Version of this build.");
    let _ = writeln!(out, "# TYPE pinpoint_build_info gauge");
    let _ = writeln!(
        out,
        "pinpoint_build_info{{version=\"{}\"}} 1",
        env!("CARGO_PKG_VERSION")
    );
    out
}

/// `GET /metrics`
pub async fn metrics(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(expected) = state.metrics_token.as_deref() else {
        return error_with_status(StatusCode::NOT_FOUND, "NOT_FOUND", "not found");
    };
    let authorised = presented_token(&headers).is_some_and(|token| token_matches(expected, token));
    if !authorised {
        let mut res = error_with_status(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "a metrics token is required",
        );
        res.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return res;
    }
    // A replica may have started before accounts were created elsewhere (as the admin
    // overview does), so count after a refresh.
    state.refresh_from_db().await;
    let snapshot = {
        let store = state
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Snapshot {
            users: store.users.len(),
            active_users: store.users.iter().filter(|user| user.is_active).count(),
            sessions: state
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len(),
            friendships: store.friendships.len(),
            shares: store.shares.len(),
            open_reports: store
                .diagnostic_reports
                .iter()
                .filter(|report| report.status == "open")
                .count(),
            audit_events: store.admin_audit.len(),
        }
    };
    let mut res = (StatusCode::OK, render(&snapshot)).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unset_or_blank_token_leaves_the_endpoint_off() {
        assert_eq!(parse_metrics_token(None), Ok(None));
        assert_eq!(parse_metrics_token(Some("")), Ok(None));
        assert_eq!(parse_metrics_token(Some("   ")), Ok(None));
    }

    #[test]
    fn a_short_or_spaced_token_is_refused_and_a_long_one_is_kept() {
        let short = "a".repeat(MIN_TOKEN_CHARS - 1);
        assert!(parse_metrics_token(Some(&short)).is_err());
        let spaced = format!("{} {}", "a".repeat(20), "b".repeat(20));
        assert!(parse_metrics_token(Some(&spaced)).is_err());
        let exact = "t".repeat(MIN_TOKEN_CHARS);
        assert_eq!(parse_metrics_token(Some(&exact)), Ok(Some(exact.clone())));
        let padded = format!("  {exact}  ");
        assert_eq!(parse_metrics_token(Some(&padded)), Ok(Some(exact)));
    }

    #[test]
    fn only_the_exact_token_matches_whatever_its_length() {
        let token = "x".repeat(40);
        assert!(token_matches(&token, &token));
        assert!(!token_matches(&token, &"x".repeat(39)));
        assert!(!token_matches(&token, &"x".repeat(41)));
        assert!(!token_matches(&token, &format!("{}y", "x".repeat(39))));
        assert!(!token_matches(&token, ""));
    }

    #[test]
    fn the_bearer_scheme_is_read_case_blind_and_nothing_else_is() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("bearer abc"),
        );
        assert_eq!(presented_token(&headers), Some("abc"));
        headers.insert(header::AUTHORIZATION, HeaderValue::from_static("Basic abc"));
        assert_eq!(presented_token(&headers), None);
        headers.remove(header::AUTHORIZATION);
        assert_eq!(presented_token(&headers), None);
    }
}
