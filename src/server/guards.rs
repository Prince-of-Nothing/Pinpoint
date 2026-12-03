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
    http::{Request, StatusCode},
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
        .layer(middleware::from_fn_with_state(limits.deadline, deadline))
        .layer(DefaultBodyLimit::max(limits.max_body_bytes))
        .layer(CatchPanicLayer::custom(internal_error))
}

/// Answer `408` when the inner service has not finished within `limit`. The handler's
/// future is dropped at that point, so its work stops rather than running on unseen.
async fn deadline(State(limit): State<Duration>, req: Request<Body>, next: Next) -> Response {
    match tokio::time::timeout(limit, next.run(req)).await {
        Ok(response) => response,
        Err(_) => error_with_status(
            StatusCode::REQUEST_TIMEOUT,
            "request_timeout",
            "The request took too long. Try again.",
        ),
    }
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
