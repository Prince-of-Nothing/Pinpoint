//! Request guards every HTTP service applies, whichever binary serves the route: a
//! body limit, a deadline and a panic guard.
//!
//! They sit outside the handlers, so a request that is too large, too slow or hits a
//! bug in a handler gets a JSON answer from the same envelope as every other error,
//! instead of holding a connection open or having it dropped.

use std::time::Duration;

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, State},
    http::{HeaderValue, Request, StatusCode},
    middleware::{self, Next},
    response::Response,
    Router,
};
use tower_http::catch_panic::CatchPanicLayer;

use super::error_with_status;

/// Largest request body any route will read. Axum's own default for `Json` and `String`
/// is 2 MiB; the API's bodies are small JSON documents, so this is stricter on purpose.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Longest a request may take before the server answers `408 Request Timeout`.
pub const REQUEST_DEADLINE: Duration = Duration::from_secs(30);

/// The limits one service applies to all of its routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestLimits {
    /// Largest body a handler may read, in bytes.
    pub max_body_bytes: usize,
    /// Longest a request may run before it is answered with 408.
    pub deadline: Duration,
}

impl Default for RequestLimits {
    fn default() -> Self {
        Self {
            max_body_bytes: MAX_BODY_BYTES,
            deadline: REQUEST_DEADLINE,
        }
    }
}

/// Apply `limits` and the panic guard to every route of `router`.
///
/// Call it after the service's own middleware and before the outermost security
/// headers, so every response, including the guard's own errors, carries them.
pub fn guard(router: Router, limits: RequestLimits) -> Router {
    router
        // Set before the layers below, so the request ID, deadline and panic guard also
        // cover the answers for unknown paths and wrong methods.
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn_with_state(limits.deadline, deadline))
        .layer(DefaultBodyLimit::max(limits.max_body_bytes))
        .layer(CatchPanicLayer::custom(internal_error))
        // Outermost, so even the guard's own error answers carry the request ID.
        .layer(middleware::from_fn(request_id))
}

/// Header that carries a request's ID in both directions, for matching a client report to a log line.
pub const REQUEST_ID_HEADER: &str = "x-request-id";

/// Longest ID a caller may supply. Longer or unusual values are replaced.
const MAX_REQUEST_ID_LEN: usize = 64;

/// Echo the caller's `x-request-id` when it is short and made of letters, digits, `-` and
/// `_`; otherwise make a new one. The ID is not a secret and is not used for access
/// decisions, so a fresh random value is enough.
pub async fn request_id(req: Request<Body>, next: Next) -> Response {
    let id = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| valid_request_id(value))
        .map(str::to_owned)
        .unwrap_or_else(new_request_id);
    let mut response = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(&id) {
        response.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    response
}

fn valid_request_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_REQUEST_ID_LEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn new_request_id() -> String {
    format!("{:032x}", rand::random::<u128>())
}

/// Routes that answer with a stream open for as long as the client listens. A request
/// deadline would cut every live update off after thirty seconds, so these are exempt.
/// Their connections are kept alive by the signals the stream sends instead.
pub const LONG_LIVED_PATHS: [&str; 2] = ["/api/v1/messages/stream", "/api/v1/locations/stream"];

/// Answer `408` when the inner service has not finished within `limit`. The handler's
/// future is dropped at that point, so its work stops rather than running on unseen.
async fn deadline(State(limit): State<Duration>, req: Request<Body>, next: Next) -> Response {
    if LONG_LIVED_PATHS.contains(&req.uri().path()) {
        return next.run(req).await;
    }
    match tokio::time::timeout(limit, next.run(req)).await {
        Ok(response) => response,
        Err(_) => error_with_status(
            StatusCode::REQUEST_TIMEOUT,
            "request_timeout",
            "The request took too long. Try again.",
        ),
    }
}

/// No route matches the path. The answer uses the same JSON envelope as every other error,
/// not axum's empty 404.
async fn not_found() -> Response {
    error_with_status(
        StatusCode::NOT_FOUND,
        "not_found",
        "There is no route at this address.",
    )
}

/// The path exists, but not for this method. Answered in the JSON envelope, like `not_found`.
async fn method_not_allowed() -> Response {
    error_with_status(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "This address does not accept that method.",
    )
}

/// A handler panicked. The panic message goes to stderr through the default hook; the
/// client gets the same JSON shape as every other error and no internal detail.
fn internal_error(_panic: Box<dyn std::any::Any + Send + 'static>) -> Response {
    error_with_status(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        "Something went wrong on the server. Try again.",
    )
}
