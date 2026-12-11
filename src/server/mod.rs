//! Pure-Rust API server for Pinpoint (replaces the archived Go backend).
//!
//! Implements the `/api/v1` wire contract consumed by the Rust client
//! (`src/api.rs`) and the archived web/mobile clients:
//! - `POST /api/v1/auth/login` → `{csrf_token, user}` + `HttpOnly` session cookie
//! - `POST /api/v1/auth/register`, `/auth/logout`, `/auth/session`
//! - `POST /api/v1/auth/password/change`, `/auth/password/force-change`
//! - `POST|GET|DELETE /api/v1/auth/email/change` (request, pending code, cancel), `POST /auth/email/confirm`
//! - `GET /api/v1/auth/me`
//! - `GET /api/v1/users/`, `GET /api/v1/users/{id}`, `PATCH /api/v1/users/{id}`, admin `POST /users/`
//! - `POST /api/v1/friendships/`, `GET /api/v1/friendships/`, `POST /friendships/{id}/respond`
//! - `POST /locations/shares`, `GET /locations/shares`, `PATCH /locations/shares/{id}`
//! - `POST /locations/me`, `GET /locations/friends`
//! - `GET /health`, `GET /api/v1/sync-status`
//! - `GET /status`, `GET /api/v1/services` (read-only status/discovery, ADR-0016)
//!
//! In-memory store (demo/tests/local). For production, swap `Store` for
//! Postgres behind the same handlers. All validation/consent/precision
//! rules mirror the Go handlers exactly.
//!
//! Run: `cargo run --bin pinpoint-server` (listens on 127.0.0.1:8000).

mod admin_handlers;
mod auth_handlers;
mod diagnostic_handlers;
mod email_handlers;
mod password_reset_handlers;
mod events;
mod guards;
mod handlers;
mod locations_handlers;
mod logs;
mod mail;
mod messages_handlers;
mod metrics;
pub mod migrations;
mod oauth_handlers;
mod offline_handlers;
mod security_events;
mod shutdown;
mod state;
mod status;
mod usernames;
mod users_handlers;
mod web_handlers;

pub use guards::{guard, RequestLimits};
pub use handlers::health;
pub use handlers::sync_status;
pub use logs::init_logs;
pub use shutdown::shutdown_signal;
pub use state::{AppState, ServiceKind, Store, StoredSession};
pub use status::routes as status_routes;

pub use crate::models::{FriendLocation, Friendship, LocationShare, User};

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use serde_json::json;

/// Authenticated session extracted from the `session_id` cookie.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub user_id: i64,
    pub session_id: String,
    pub csrf_token: String,
    pub mfa_pending: bool,
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            if k == name {
                Some(v.to_string())
            } else {
                None
            }
        })
}

/// Routes a flagged account may still call so it can rotate its temporary
/// password. Everything else under `/api/` is blocked until the change.
fn password_change_path(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/auth/me"
            | "/api/v1/auth/logout"
            | "/api/v1/auth/logout-all"
            | "/api/v1/auth/sessions"
            | "/api/v1/auth/password/change"
            | "/api/v1/auth/password/force-change"
    ) || path.starts_with("/api/v1/auth/sessions/")
}

/// Routes that start a session from credentials, a recovery code or a provider
/// callback. They run before the browser has a session to prove, so
/// `session_auth` does not check the CSRF token or the password flag of a
/// session the browser still holds on them. The handlers still see that session
/// (anonymous sign-in refuses an active one with 409).
fn establishes_session(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/auth/login"
            | "/api/v1/auth/register"
            | "/api/v1/auth/anonymous"
            | "/api/v1/auth/anonymous/recover"
    ) || (path.starts_with("/api/v1/auth/oauth/") && path.ends_with("/callback"))
}

/// Validate the session cookie (and CSRF on unsafe methods) and inject
/// [`CurrentUser`] into request extensions. Unauthenticated requests pass
/// through without the extension; handlers that require auth fail closed.
pub async fn session_auth(
    State(state): State<AppState>,
    mut req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> axum::response::Response {
    // Only `/api/` handlers authenticate. Static assets, the map proxy,
    // privacy/status pages and health checks skip the session lookup (and its
    // cross-replica row check) entirely.
    if !req.uri().path().starts_with("/api/") {
        return next.run(req).await;
    }
    // Auth endpoints are unauthenticated, so throttle them per client before
    // any password or token work. The key is an HMAC of the address; the raw
    // address is never stored.
    if let Some(limit) = state::auth_limit(req.uri().path()) {
        let ip = rate_limit_client(&req, state.trust_proxy);
        // The sign-in limits key failures by client address, so the handler needs the same key.
        req.extensions_mut()
            .insert(auth_handlers::ClientAddress(ip.clone()));
        if let Some(wait) = state.throttle_auth(req.uri().path(), &ip, limit).await {
            security_events::record(security_events::Signal::RateLimited, None, req.uri().path());
            return rate_limited(wait, "Too many attempts. Try again later.");
        }
    }
    if let Some(session_id) = cookie_value(req.headers(), "__Host-pinpoint_session")
        .or_else(|| cookie_value(req.headers(), "session_id"))
    {
        if let Some(session) = state.get_session(&session_id).await {
            // A deactivated or deleted account must not keep using an old
            // session. Admin deactivation also revokes sessions; this check
            // covers stale caches and other replicas.
            if !state.account_is_active(session.user_id).await {
                return next.run(req).await;
            }
            // A sign-in, registration, recovery or provider callback starts a new
            // session. The one the browser still holds is not checked on it: the
            // client has no CSRF token before it has a session, and the old
            // account's password flag must not block another account's sign-in.
            let starts_session = establishes_session(req.uri().path());
            let unsafe_method = !matches!(
                *req.method(),
                axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
            );
            if unsafe_method && !starts_session {
                let csrf = req
                    .headers()
                    .get("X-CSRF-Token")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                if !crate::map_guard::constant_time_eq(
                    csrf.as_bytes(),
                    session.csrf_token.as_bytes(),
                ) {
                    security_events::record(
                        security_events::Signal::CsrfRejected,
                        Some(session.user_id),
                        req.uri().path(),
                    );
                    return (
                        StatusCode::FORBIDDEN,
                        Json(json!({"error": {"code": "CSRF_FAILED", "message": "Invalid CSRF token."}})),
                    )
                        .into_response();
                }
            }
            if unsafe_method && !starts_session && req.uri().path().starts_with("/api/") {
                if let Some(wait) = state.throttle_write(session.user_id).await {
                    security_events::record(
                        security_events::Signal::RateLimited,
                        Some(session.user_id),
                        req.uri().path(),
                    );
                    return rate_limited(wait, "Too many writes. Try again later.");
                }
            }
            // A temporary admin-issued password must be rotated before the
            // account can use anything else. Enforced here so every service
            // and every client gets the same rule.
            let must_change = if starts_session {
                false
            } else {
                let store = state
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                store
                    .find_user_by_id(session.user_id)
                    .is_some_and(|u| u.must_change_password)
            };
            if must_change
                && req.uri().path().starts_with("/api/")
                && !password_change_path(req.uri().path())
            {
                security_events::record(
                    security_events::Signal::Denied,
                    Some(session.user_id),
                    req.uri().path(),
                );
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({"error": {"code": "PASSWORD_CHANGE_REQUIRED", "message": "Change the temporary password before continuing."}})),
                )
                    .into_response();
            }
            req.extensions_mut().insert(CurrentUser {
                user_id: session.user_id,
                session_id: session.session_id.clone(),
                csrf_token: session.csrf_token.clone(),
                mfa_pending: session.mfa_pending,
            });
            state.touch_session(&session.session_id).await;
        }
    }
    next.run(req).await
}

/// Client key for rate limits: the socket peer, or the proxy header when trusted.
/// A request with no known address shares one bucket, so it can't skip the limit.
fn rate_limit_client(req: &axum::http::Request<axum::body::Body>, trust_proxy: bool) -> String {
    let peer = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|connect| connect.0.ip());
    state::client_ip(req.headers(), peer, trust_proxy).unwrap_or_else(|| "unknown".to_string())
}

/// Throttle the public map proxy per client so one script cannot exhaust the
/// upstream tile, search or route providers.
pub async fn map_rate_limit(
    State(state): State<AppState>,
    req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> axum::response::Response {
    if let Some((bucket, limit)) = state::map_limit(req.uri().path()) {
        let ip = rate_limit_client(&req, state.trust_proxy);
        if let Some(wait) = state.throttle_shared(bucket, &ip, limit).await {
            security_events::record(security_events::Signal::RateLimited, None, req.uri().path());
            return rate_limited(wait, "Too many map requests. Try again later.");
        }
    }
    next.run(req).await
}

/// Log the requests that handlers refuse with 403 or 429. It sits inside the session
/// layer, so the signed-in user is known when there is one. The refusals that
/// `session_auth` and `map_rate_limit` make before any handler runs are logged there.
async fn log_denials(
    req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> axum::response::Response {
    let actor = req
        .extensions()
        .get::<CurrentUser>()
        .map(|user| user.user_id);
    let route = req.uri().path().to_owned();
    let response = next.run(req).await;
    match response.status() {
        StatusCode::FORBIDDEN => {
            security_events::record(security_events::Signal::Denied, actor, &route);
        }
        StatusCode::TOO_MANY_REQUESTS => {
            security_events::record(security_events::Signal::RateLimited, actor, &route);
        }
        _ => {}
    }
    response
}

/// Privacy: logs never include query strings (search terms, coordinates).
fn loggable_uri(uri: &axum::http::Uri) -> &str {
    uri.path()
}

/// Per-request convergence for multi-replica determinism.
///
/// With 2 replicas, reading only the in-memory `Store` (5s tick) serves
/// stale data and breaks read-after-write (the e2e saw 29/38 at scale 2).
/// This middleware makes every request converge: refresh from Postgres
/// before the handler, and persist after mutating requests. In-memory
/// mode (no `DATABASE_URL`) and all unit/router tests are a no-op (both
/// calls early-return), so the suite stays green.
/// State is read from request extensions (not a `State` extractor) so this
/// layer composes on `Router<AppState>` before `with_state`.
/// Only API handlers read the shared store. A page load pulls ~20 static
/// assets; refreshing every table for each one is pure overhead.
fn needs_store_refresh(path: &str) -> bool {
    path.starts_with("/api/") && !STORE_INDEPENDENT_API.contains(&path)
}

/// `/api/` routes that answer from this replica's own settings and timestamps, not from the
/// store. A reload for them would read every table and answer nothing from it. Anyone can
/// call them without signing in, so they are the cheapest way to make the server reload on
/// every request (audit M2).
const STORE_INDEPENDENT_API: [&str; 2] = ["/api/v1/sync-status", "/api/v1/auth/providers"];

pub async fn converge(
    State(state): State<AppState>,
    req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> axum::response::Response {
    let method = req.method().clone();
    tracing::debug!("CONVERGE run {} {}", method, loggable_uri(req.uri()));
    if needs_store_refresh(req.uri().path()) {
        state.refresh_from_db().await;
    }
    let res = next.run(req).await;
    if method != axum::http::Method::GET {
        state.persist().await;
        tracing::debug!("CONVERGE persisted");
    }
    res
}

/// 429 with the `Retry-After` seconds RFC 6585 asks for, so a well-behaved
/// client waits for the window instead of retrying immediately.
pub(crate) fn rate_limited(retry_after_secs: u64, message: &str) -> axum::response::Response {
    let mut res = (
        StatusCode::TOO_MANY_REQUESTS,
        Json(json!({"error": {"code": "RATE_LIMITED", "message": message}})),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&retry_after_secs.to_string()) {
        res.headers_mut().insert(header::RETRY_AFTER, value);
    }
    res
}

/// Baseline security headers on every response. HTML/assets already carry a
/// stricter set via `web_handlers::secure`; API JSON had none. Does not touch
/// `Content-Security-Policy`, so the HTML policy is neither replaced nor
/// duplicated. Public so the split service binaries in `src/bin/` apply the
/// same policy as the combined router.
pub async fn security_headers(
    req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> axum::response::Response {
    // Private API JSON and the geocoding/routing answers (they carry the
    // user's query and coordinates) must never be reused from a browser or
    // proxy cache: a shared device or intermediate cache could otherwise show
    // one person's data to another. Tiles keep their public cache header, and
    // static assets keep their own.
    let path = req.uri().path();
    let private = path.starts_with("/api/")
        || matches!(
            path,
            "/map/search" | "/map/reverse" | "/map/route" | "/metrics"
        );
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    if private {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    // The app needs geolocation only for its own origin; no camera, microphone,
    // payment or USB surfaces exist. CORP keeps other sites from embedding this
    // origin's responses, and COOP severs `window.opener` for external links.
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static(
            "geolocation=(self), camera=(), microphone=(), payment=(), usb=()",
        ),
    );
    headers.insert(
        "cross-origin-opener-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        "x-permitted-cross-domain-policies",
        HeaderValue::from_static("none"),
    );
    res
}

/// Build the full Axum router with all `/api/v1` routes + health.
pub fn router(state: AppState) -> Router {
    let app_state = state.clone();
    let map_state = state.clone();
    let session_state = state.clone();
    let app = auth_router()
        .merge(users_router())
        .merge(locations_router())
        .merge(messages_router())
        .merge(map_router())
        .merge(admin_router())
        .merge(diagnostic_router())
        .merge(status_routes())
        .merge(offline_router())
        .route("/", get(web_handlers::index))
        .route("/privacy", get(web_handlers::privacy))
        .route("/app.css", get(web_handlers::app_css))
        .route("/tokens.css", get(web_handlers::tokens_css))
        .route("/favicon.svg", get(web_handlers::favicon))
        .route("/favicon.ico", get(web_handlers::favicon))
        .route("/manifest.webmanifest", get(web_handlers::manifest))
        .route(
            "/map-assets/fixtures/monaco.pmtiles",
            get(web_handlers::map_fixture),
        )
        // Offline search, pack manager and service worker.
        .route("/sw.js", get(web_handlers::service_worker))
        // Pack-manager demo and its fixture, served under /app/ so the
        // service-worker precache and relative imports resolve.
        .route("/app/offline-demo.html", get(web_handlers::offline_demo))
        // Aliases used by the demo and the service-worker precache.
        .route(
            "/map/fixtures/monaco.pmtiles",
            get(web_handlers::map_fixture),
        )
        .route("/vendor/sqlite3.wasm", get(web_handlers::sqlite_wasm))
        .merge(web_handlers::module_routes())
        .merge(web_handlers::cached_routes())
        .route("/health", get(handlers::health))
        .route("/api/v1/sync-status", get(handlers::sync_status))
        .with_state(state)
        .layer(axum::middleware::from_fn(log_denials))
        .layer(axum::middleware::from_fn_with_state(app_state, converge))
        .layer(axum::middleware::from_fn_with_state(
            map_state,
            map_rate_limit,
        ))
        .layer(axum::middleware::from_fn_with_state(
            session_state,
            session_auth,
        ));
    // Guards sit outside the handler layers, so a panic or an oversized body below them
    // still gets a JSON answer. Security headers are outermost, so 401/403 shorts from
    // the layers above still get them.
    guard(app, RequestLimits::default()).layer(axum::middleware::from_fn(security_headers))
}

/// Auth service routes (`/api/v1/auth/*`). Independently scalable.
/// Stateless: the app state is supplied once by the binary's `with_state`.
pub fn auth_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/providers", get(oauth_handlers::providers))
        .route(
            "/api/v1/auth/oauth/:provider/start",
            get(oauth_handlers::start),
        )
        .route(
            "/api/v1/auth/oauth/:provider/callback",
            get(oauth_handlers::callback),
        )
        .route("/api/v1/auth/login", post(auth_handlers::login))
        .route("/api/v1/auth/register", post(auth_handlers::register))
        .route("/api/v1/auth/logout", post(auth_handlers::logout))
        .route("/api/v1/auth/logout-all", post(auth_handlers::logout_all))
        .route("/api/v1/auth/anonymous", post(auth_handlers::anonymous))
        .route(
            "/api/v1/auth/anonymous/recover",
            post(auth_handlers::anonymous_recover),
        )
        .route("/api/v1/auth/sessions", get(auth_handlers::list_sessions))
        .route(
            "/api/v1/auth/sessions/:id",
            delete(auth_handlers::revoke_session),
        )
        .route("/api/v1/auth/session", post(auth_handlers::session))
        .route("/api/v1/auth/me", get(auth_handlers::me))
        .route(
            "/api/v1/auth/password/change",
            post(auth_handlers::change_password),
        )
        .route(
            "/api/v1/auth/password/force-change",
            post(auth_handlers::force_change_password),
        )
        .route("/api/v1/auth/mfa/enroll", post(auth_handlers::mfa_enroll))
        .route("/api/v1/auth/mfa/verify", post(auth_handlers::mfa_verify))
        .route("/api/v1/auth/mfa/status", get(auth_handlers::mfa_status))
        .route("/api/v1/auth/mfa/disable", post(auth_handlers::mfa_disable))
        .route(
            "/api/v1/auth/email/change",
            post(email_handlers::request_change)
                .get(email_handlers::pending_change)
                .delete(email_handlers::cancel_change),
        )
        .route(
            "/api/v1/auth/email/confirm",
            post(email_handlers::confirm_change),
        )
        .route(
            "/api/v1/auth/password/reset/request",
            post(password_reset_handlers::request_reset),
        )
        .route(
            "/api/v1/auth/password/reset/confirm",
            post(password_reset_handlers::confirm_reset),
        )
}

/// E2E messaging routes. The server stores opaque envelopes only; all access
/// checks happen in the handlers (accepted friends, own key, rate limit).
pub fn messages_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/messages/key", put(messages_handlers::set_key))
        .route(
            "/api/v1/messages/key/:user_id",
            get(messages_handlers::get_key),
        )
        .route("/api/v1/messages", post(messages_handlers::send))
        .route(
            "/api/v1/messages/conversations",
            get(messages_handlers::conversations),
        )
        .route("/api/v1/messages/unread", get(messages_handlers::unread))
        .route("/api/v1/messages/read", post(messages_handlers::mark_read))
        .route(
            "/api/v1/messages/:friend_id",
            get(messages_handlers::thread),
        )
        .route("/api/v1/messages/stream", get(events::messages_stream))
}

/// Offline pack download routes (`/offline/packs/*`): the committed manifest
/// plus a Range-capable, same-origin proxy of the published release assets.
/// Also the region catalog (`/map/catalog`) shared with the native map
/// servers. The browser client installs packs itself (OPFS), so the catalog
/// here reports metadata only and no pack is marked installed.
/// Isolated in its own merge so web-app router work does not conflict here.
pub fn offline_router() -> Router<AppState> {
    // Bundled catalog metadata, no packs directory: the browser client installs
    // packs itself (OPFS), so nothing is reported as installed here.
    let installer = std::sync::Arc::new(crate::offline_install::OfflineInstaller::with_catalog(
        None,
        crate::region_catalog::RegionCatalog::bundled(),
        crate::offline_install::LEGACY_REGION,
    ));
    offline_handlers::routes()
        .route("/map/catalog", get(crate::offline_install::catalog))
        .layer(axum::extract::Extension(installer))
}

/// Admin console routes (`/api/v1/admin/*`). Role-gated per handler so the
/// same router can later run on a dedicated admin binary/port.
pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/overview", get(admin_handlers::overview))
        .route("/api/v1/admin/users", get(admin_handlers::list_users))
        .route(
            "/api/v1/admin/users/:id",
            patch(admin_handlers::update_user).delete(admin_handlers::delete_user),
        )
        .route(
            "/api/v1/admin/users/:id/password",
            post(admin_handlers::reset_password),
        )
        .route(
            "/api/v1/admin/diagnostics",
            get(diagnostic_handlers::list_reports),
        )
        .route(
            "/api/v1/admin/diagnostics/:id",
            patch(diagnostic_handlers::update_report),
        )
        .route("/api/v1/admin/audit", get(diagnostic_handlers::list_audit))
        // Token-gated scrape endpoint (404 unless PINPOINT_METRICS_TOKEN is set).
        .route("/metrics", get(metrics::metrics))
}

/// Diagnostics ingestion routes. The dedicated `pinpoint-diag` binary mounts
/// this on port 8005; the combined server also merges it so the web client can
/// report on the same origin (same data when Postgres is configured).
pub fn diagnostic_router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/diagnostics/report",
        post(diagnostic_handlers::submit_report),
    )
}

/// Users + friendships service routes. Independently scalable.
/// NOTE: matchit 0.7 (axum 0.7) uses `:param` syntax, NOT `{param}` (that is axum 0.8).
pub fn users_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/users/",
            get(users_handlers::list_users).post(users_handlers::create_user),
        )
        .route("/api/v1/users/me", delete(users_handlers::delete_me))
        .route(
            "/api/v1/users/:id",
            get(users_handlers::get_user)
                .patch(users_handlers::update_user)
                .delete(users_handlers::delete_user),
        )
        .route("/api/v1/users/lookup", get(users_handlers::lookup_user))
        .route("/api/v1/users/search", get(users_handlers::search_users))
        .route(
            "/api/v1/friendships/",
            get(users_handlers::list_friendships).post(users_handlers::create_friendship),
        )
        .route(
            "/api/v1/friendships/:id/respond",
            post(users_handlers::respond_friendship),
        )
        .route(
            "/api/v1/friendships/:id",
            delete(users_handlers::delete_friendship),
        )
}

/// Locations + shares service routes. Independently scalable.
pub fn locations_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/locations/shares",
            get(locations_handlers::list_shares).post(locations_handlers::create_share),
        )
        .route(
            "/api/v1/locations/shares/:id",
            patch(locations_handlers::update_share).delete(locations_handlers::delete_share),
        )
        .route(
            "/api/v1/locations/me",
            post(locations_handlers::publish_location).get(locations_handlers::get_my_location),
        )
        .route(
            "/api/v1/locations/friends",
            get(locations_handlers::list_friend_locations),
        )
        .route(
            "/api/v1/locations/history",
            get(locations_handlers::list_history),
        )
        .route(
            "/api/v1/locations/notes",
            get(locations_handlers::list_notes).post(locations_handlers::create_note),
        )
        .route(
            "/api/v1/locations/notes/:id",
            delete(locations_handlers::delete_note),
        )
        .route(
            "/api/v1/locations/check-ins",
            get(locations_handlers::list_check_ins).post(locations_handlers::create_check_in),
        )
        .route(
            "/api/v1/locations/check-ins/:id",
            delete(locations_handlers::delete_check_in),
        )
        .route(
            "/api/v1/locations/emergency",
            get(locations_handlers::list_emergencies).post(locations_handlers::trigger_emergency),
        )
        .route(
            "/api/v1/locations/emergency/:id",
            patch(locations_handlers::resolve_emergency),
        )
        .route("/api/v1/locations/stream", get(events::locations_stream))
}

/// Map service routes (`/map/*`): tile proxy + attribution + health.
/// Isolated so map load (tiles/search/routing) never starves auth or locations.
pub fn map_router() -> Router<AppState> {
    Router::new()
        .route("/map/tiles/:z/:x/:y", get(map_handlers::tile))
        .route("/map/search", get(map_handlers::search))
        .route("/map/reverse", get(map_handlers::reverse))
        .route("/map/route", get(map_handlers::route))
        .route("/map/capabilities", get(map_handlers::capabilities))
        .route("/map/attribution", get(map_handlers::attribution))
        .route("/map/health", get(map_handlers::health))
        // The Moldova pack for the browser basemap. The gateway forwards /map/ to
        // this service, so compose deployments serve it without a gateway change.
        .route(
            "/map/packs/:pack/manifest.json",
            get(offline_handlers::manifest),
        )
        .route(
            "/map/packs/:pack/:file",
            get(offline_handlers::asset).options(offline_handlers::preflight),
        )
}

pub mod map_handlers {
    use crate::osm::{OsmClient, SearchPlace, TravelMode};
    use axum::{
        extract::Query,
        http::{header, HeaderMap, StatusCode},
        response::IntoResponse,
        Json,
    };
    use serde::Deserialize;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    /// Cache key is the real tile coordinate (u32 — `u8` silently wrapped at
    /// z >= 9 and served the wrong tile).
    type TileKey = (u32, u32, u32);
    type TileCacheMap = HashMap<TileKey, CachedTile>;

    struct CachedTile {
        bytes: Vec<u8>,
        source: &'static str,
        inserted: Instant,
    }

    static TILE_CACHE: OnceLock<Mutex<TileCacheMap>> = OnceLock::new();
    const TILE_TTL: Duration = Duration::from_secs(3600);
    const TILE_CACHE_MAX: usize = 1024;

    /// Ordered list of tile sources tried in sequence on failure.
    /// All are ODbL-compliant (OSM-derived). Never uses tile.openstreetmap.org.
    /// `tile.openstreetmap.de` (FOSSGIS) is the demo fallback; production
    /// self-hosts via `PINPOINT_TILE_URL` (ADR-0011). CARTO is intentionally
    /// not used keyless because it serves an "API KEY REQUIRED" watermark.
    const TILE_SOURCES: &[TileSource] = &[TileSource {
        name: "osm-de",
        url_pattern: "https://tile.openstreetmap.de/{z}/{x}/{y}.png",
        attribution: "© OpenStreetMap contributors",
    }];

    struct TileSource {
        name: &'static str,
        url_pattern: &'static str,
        attribution: &'static str,
    }

    /// Attribution sent with every tile in a header. Header values must be ASCII in the
    /// current `http` crate, so the copyright sign is written "(c)". The JSON attribution
    /// keeps the sign.
    const TILE_ATTRIBUTION_HEADER: &str = "(c) OpenStreetMap contributors";

    fn tile_cache() -> &'static Mutex<TileCacheMap> {
        TILE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn tile_cache_len() -> usize {
        tile_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    pub async fn health() -> Json<serde_json::Value> {
        Json(json!({"service": "map", "status": "healthy", "cache_entries": tile_cache_len()}))
    }

    /// What this deployment can actually do: search autocomplete (self-hosted
    /// Nominatim only) and configured routing profiles.
    pub async fn capabilities() -> Json<Value> {
        let mut modes = vec!["driving"];
        if crate::osm::osrm_base_for(TravelMode::Foot).is_some() {
            modes.push("foot");
        }
        if crate::osm::osrm_base_for(TravelMode::Bike).is_some() {
            modes.push("bike");
        }
        let autocomplete = std::env::var("PINPOINT_SEARCH_AUTOCOMPLETE")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        Json(
            json!({ "autocomplete": autocomplete, "modes": modes, "avoid": crate::osm::osrm_supports_avoid() }),
        )
    }

    pub async fn attribution() -> Json<serde_json::Value> {
        Json(json!({
            "data": "© OpenStreetMap contributors",
            "license": "https://opendatacommons.org/licenses/odbl/1-0/",
            "tiles": TILE_SOURCES.iter().map(|s| json!({
                "name": s.name,
                "url_pattern": s.url_pattern,
                "attribution": s.attribution,
            })).collect::<Vec<_>>(),
            "note": "Sources tried in order; first success wins. Never uses tile.openstreetmap.org.",
        }))
    }

    /// Proxies a single raster tile (policy-compliant, OSM ODbL).
    /// Source order: self-hosted (`PINPOINT_TILE_URL`), then the demo
    /// fallbacks. Never uses tile.openstreetmap.org. Cached in-memory
    /// (TTL 1h, 1024 entries) with the serving source recorded.
    pub async fn tile(
        axum::extract::Path((z, x, y)): axum::extract::Path<(u32, u32, u32)>,
    ) -> impl IntoResponse {
        if z > 19 {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": {"code": "INVALID_ZOOM", "message": "Zoom must be 0-19"}})),
            )
                .into_response();
        }
        // Reject impossible coordinates before paying for an upstream request.
        let side = 1u32 << z;
        if x >= side || y >= side {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": {"code": "INVALID_TILE", "message": "Tile coordinates are outside this zoom level"}})),
            )
                .into_response();
        }
        let key = (z, x, y);
        if let Some(cached) = tile_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
        {
            if cached.inserted.elapsed() < TILE_TTL {
                let mut headers = HeaderMap::new();
                headers.insert(
                    header::CONTENT_TYPE,
                    axum::http::HeaderValue::from_static("image/png"),
                );
                headers.insert(
                    header::CACHE_CONTROL,
                    axum::http::HeaderValue::from_static("public, max-age=3600"),
                );
                headers.insert(
                    "X-Data-Attribution",
                    axum::http::HeaderValue::from_static(TILE_ATTRIBUTION_HEADER),
                );
                headers.insert(
                    "X-Tile-Source",
                    axum::http::HeaderValue::from_static(cached.source),
                );
                return (StatusCode::OK, headers, cached.bytes.clone()).into_response();
            }
        }
        // Try each ODbL-compliant tile source in order; first success wins.
        // Public providers are demo fallbacks only (ADR-0011); none needs a key.
        // Never uses tile.openstreetmap.org (OSMF policy).
        let client = match reqwest::Client::builder()
            .local_address(Some(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)))
            .timeout(Duration::from_secs(10))
            .user_agent(concat!(
                "Pinpoint/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/Prince-of-Nothing/Pinpoint)"
            ))
            .build()
        {
            Ok(c) => c,
            Err(_) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({"error": {"code": "TILE_FETCH_FAILED", "message": "Tile service unavailable"}})),
                )
                    .into_response()
            }
        };

        // Self-hosted tile server (production default). `PINPOINT_TILE_URL`
        // is a template like `https://tiles.example.com/{z}/{x}/{y}.png`.
        // Public providers below remain demo fallbacks; ODbL attribution is
        // returned either way.
        if let Ok(template) = std::env::var("PINPOINT_TILE_URL") {
            let t = template.trim();
            if !t.is_empty() {
                let url = t
                    .replace("{z}", &z.to_string())
                    .replace("{x}", &x.to_string())
                    .replace("{y}", &y.to_string());
                if let Ok(resp) = client.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(body) = resp.bytes().await {
                            if !body.is_empty() {
                                let bytes = body.to_vec();
                                {
                                    let mut cache = tile_cache()
                                        .lock()
                                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                                    if cache.len() >= TILE_CACHE_MAX {
                                        cache.clear();
                                    }
                                    cache.insert(
                                        key,
                                        CachedTile {
                                            bytes: bytes.clone(),
                                            source: "self-hosted",
                                            inserted: Instant::now(),
                                        },
                                    );
                                }
                                let mut headers = HeaderMap::new();
                                headers.insert(
                                    header::CONTENT_TYPE,
                                    axum::http::HeaderValue::from_static("image/png"),
                                );
                                headers.insert(
                                    header::CACHE_CONTROL,
                                    axum::http::HeaderValue::from_static("public, max-age=3600"),
                                );
                                headers.insert(
                                    "X-Data-Attribution",
                                    axum::http::HeaderValue::from_static(TILE_ATTRIBUTION_HEADER),
                                );
                                headers.insert(
                                    "X-Tile-Source",
                                    axum::http::HeaderValue::from_static("self-hosted"),
                                );
                                return (StatusCode::OK, headers, bytes).into_response();
                            }
                        }
                    }
                }
            }
        }

        let mut last_error: Option<anyhow::Error> = None;
        for source in TILE_SOURCES {
            let url = source
                .url_pattern
                .replace("{z}", &z.to_string())
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string());
            // Public endpoints rate-limit bursts; one short retry keeps a
            // 15-tile screenful from falling back to a watermarked provider.
            let mut attempt = 0u8;
            loop {
                match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                        Ok(body) => {
                            let bytes = body.to_vec();
                            {
                                let mut cache = tile_cache()
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                                if cache.len() >= TILE_CACHE_MAX {
                                    cache.clear();
                                }
                                cache.insert(
                                    key,
                                    CachedTile {
                                        bytes: bytes.clone(),
                                        source: source.name,
                                        inserted: Instant::now(),
                                    },
                                );
                            }
                            let mut headers = HeaderMap::new();
                            headers.insert(
                                header::CONTENT_TYPE,
                                axum::http::HeaderValue::from_static("image/png"),
                            );
                            headers.insert(
                                header::CACHE_CONTROL,
                                axum::http::HeaderValue::from_static("public, max-age=3600"),
                            );
                            headers.insert(
                                "X-Data-Attribution",
                                axum::http::HeaderValue::from_static(TILE_ATTRIBUTION_HEADER),
                            );
                            headers.insert(
                                "X-Tile-Source",
                                header::HeaderValue::from_static(source.name),
                            );
                            return (StatusCode::OK, headers, bytes).into_response();
                        }
                        Err(_e) => {
                            last_error = Some(anyhow::anyhow!("{}: read failed", source.name));
                        }
                    },
                    Ok(resp) => {
                        last_error = Some(anyhow::anyhow!("{}: {}", source.name, resp.status()));
                    }
                    Err(_e) => {
                        last_error = Some(anyhow::anyhow!("{}: {}", source.name, _e));
                    }
                }
                attempt += 1;
                if attempt >= 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
        }

        // All sources failed. The upstream error text can carry the request URL, so the client
        // gets a fixed message and the detail goes to the log only.
        tracing::warn!(error = ?last_error, "all tile sources failed");
        (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "error": {
                    "code": "TILE_FETCH_FAILED",
                    "message": "Tile service unavailable",
                    "sources": TILE_SOURCES.iter().map(|s| s.name).collect::<Vec<_>>(),
                }
            })),
        )
            .into_response()
    }

    // -----------------------------------------------------------------------
    // OSM search / reverse / routing proxies (v1.1)
    // -----------------------------------------------------------------------

    #[derive(Deserialize)]
    pub struct SearchParams {
        q: String,
        lat: Option<f64>,
        lon: Option<f64>,
        limit: Option<usize>,
    }

    #[derive(Deserialize)]
    pub struct ReverseParams {
        lat: f64,
        lon: f64,
    }

    #[derive(Deserialize)]
    pub struct RouteParams {
        from_lat: f64,
        from_lon: f64,
        to_lat: f64,
        to_lon: f64,
        mode: Option<String>,
        alternatives: Option<bool>,
        via: Option<String>,
        avoid: Option<String>,
    }

    type MapCache = HashMap<String, (Value, Instant)>;
    static MAP_CACHE: OnceLock<Mutex<MapCache>> = OnceLock::new();
    static ROUTE_PERMITS: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    const MAP_CACHE_MAX: usize = 512;

    fn map_cache() -> &'static Mutex<MapCache> {
        MAP_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn cache_get(key: &str, ttl: Duration) -> Option<Value> {
        let cache = map_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (value, inserted) = cache.get(key)?;
        if inserted.elapsed() < ttl {
            Some(value.clone())
        } else {
            None
        }
    }

    fn cache_put(key: String, value: Value) {
        let mut cache = map_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache.len() >= MAP_CACHE_MAX {
            cache.clear();
        }
        cache.insert(key, (value, Instant::now()));
    }

    fn valid_coord(lat: f64, lon: f64) -> bool {
        lat.is_finite()
            && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
    }

    /// `via=lat,lon;lat,lon` (max 6 stops).
    fn parse_via(raw: Option<&str>) -> Result<Vec<(f64, f64)>, ()> {
        let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for pair in raw.split(';') {
            let mut parts = pair.split(',');
            let lat: f64 = parts.next().ok_or(())?.trim().parse().map_err(|_| ())?;
            let lon: f64 = parts.next().ok_or(())?.trim().parse().map_err(|_| ())?;
            if parts.next().is_some() || !valid_coord(lat, lon) {
                return Err(());
            }
            out.push((lat, lon));
            if out.len() > 6 {
                return Err(());
            }
        }
        Ok(out)
    }

    /// `avoid=motorway,toll,ferry`.
    fn parse_avoid(raw: Option<&str>) -> Result<Vec<String>, ()> {
        let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(Vec::new());
        };
        let mut out: Vec<String> = Vec::new();
        for item in raw.split(',') {
            let item = item.trim().to_ascii_lowercase();
            if !["motorway", "toll", "ferry"].contains(&item.as_str()) {
                return Err(());
            }
            if !out.contains(&item) {
                out.push(item);
            }
        }
        Ok(out)
    }

    fn parse_mode(mode: Option<&str>) -> Option<TravelMode> {
        match mode
            .unwrap_or("driving")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "driving" => Some(TravelMode::Driving),
            "foot" => Some(TravelMode::Foot),
            "bike" => Some(TravelMode::Bike),
            _ => None,
        }
    }

    fn api_error(status: StatusCode, code: &str, message: &str) -> axum::response::Response {
        (
            status,
            Json(json!({"error": {"code": code, "message": message}})),
        )
            .into_response()
    }

    fn upstream_error(what: &str) -> axum::response::Response {
        api_error(
            StatusCode::BAD_GATEWAY,
            "OSM_UNAVAILABLE",
            &format!("{what} is unavailable right now. Try again."),
        )
    }

    fn distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
        let r = 6_371_000.0_f64;
        let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
        let dp = (lat2 - lat1).to_radians();
        let dl = (lon2 - lon1).to_radians();
        let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
        2.0 * r * a.sqrt().atan2((1.0 - a).sqrt())
    }

    /// Drops a result that repeats an earlier one: the same label and place type
    /// within about 1 km. OpenStreetMap often holds a city twice (a node and a
    /// boundary), and the list then shows the same name twice.
    fn drop_repeated_places(results: Vec<Value>) -> Vec<Value> {
        let mut kept: Vec<Value> = Vec::with_capacity(results.len());
        for item in results {
            let repeats = kept.iter().any(|seen| {
                seen["display_name"] == item["display_name"]
                    && seen["place_type"] == item["place_type"]
                    && match (
                        seen["latitude"].as_f64(),
                        seen["longitude"].as_f64(),
                        item["latitude"].as_f64(),
                        item["longitude"].as_f64(),
                    ) {
                        (Some(a), Some(b), Some(c), Some(d)) => distance_m(a, b, c, d) < 1_000.0,
                        _ => false,
                    }
            });
            if !repeats {
                kept.push(item);
            }
        }
        kept
    }

    fn place_json(place: &SearchPlace, bias: Option<(f64, f64)>) -> Value {
        let distance = bias.map(|(lat, lon)| distance_m(lat, lon, place.latitude, place.longitude));
        json!({
            "display_name": place.display_name,
            "short_name": place.short_name,
            "latitude": place.latitude,
            "longitude": place.longitude,
            "category": place.category,
            "place_type": place.place_type,
            "distance_m": distance,
        })
    }

    fn route_json(route: &crate::osm::Route) -> Value {
        let points: Vec<[f64; 2]> = route.points.iter().map(|(lat, lon)| [*lat, *lon]).collect();
        let steps: Vec<Value> = route
            .steps
            .iter()
            .map(|s| {
                json!({
                    "text": s.text,
                    "distance_m": s.distance_m,
                    "duration_s": s.duration_s,
                })
            })
            .collect();
        let legs: Vec<Value> = route
            .legs
            .iter()
            .map(|leg| {
                json!({
                    "distance_m": leg.distance_m,
                    "duration_s": leg.duration_s,
                })
            })
            .collect();
        json!({
            "distance_m": route.distance_m,
            "duration_s": route.duration_s,
            "summary": route.summary,
            "points": points,
            "steps": steps,
            "legs": legs,
        })
    }

    /// `GET /map/search?q=&lat=&lon=&limit=`
    pub async fn search(Query(p): Query<SearchParams>) -> axum::response::Response {
        let q = p.q.trim();
        let len = q.chars().count();
        if !(3..=120).contains(&len) {
            return api_error(
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "Search needs 3–120 characters.",
            );
        }
        let bias = match (p.lat, p.lon) {
            (None, None) => None,
            (Some(lat), Some(lon)) if valid_coord(lat, lon) => Some((lat, lon)),
            _ => {
                return api_error(
                    StatusCode::BAD_REQUEST,
                    "VALIDATION_FAILED",
                    "lat and lon must be a valid pair.",
                )
            }
        };
        let limit = p.limit.unwrap_or(8);
        if !(1..=10).contains(&limit) {
            return api_error(
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "limit must be 1–10.",
            );
        }
        let key = format!(
            "search:{}:{}:{}:{}",
            q.to_lowercase(),
            bias.map(|(lat, _)| (lat * 1000.0).round() as i64)
                .unwrap_or(0),
            bias.map(|(_, lon)| (lon * 1000.0).round() as i64)
                .unwrap_or(0),
            limit
        );
        if let Some(value) = cache_get(&key, Duration::from_secs(60)) {
            return (StatusCode::OK, Json(value)).into_response();
        }
        let client = match OsmClient::new() {
            Ok(c) => c,
            Err(_) => return upstream_error("Search"),
        };
        match client.search(q).await {
            Ok(items) => {
                let mut results =
                    drop_repeated_places(items.iter().map(|p| place_json(p, bias)).collect());
                if bias.is_some() {
                    results.sort_by(|a, b| {
                        let da = a["distance_m"].as_f64().unwrap_or(f64::MAX);
                        let db = b["distance_m"].as_f64().unwrap_or(f64::MAX);
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                results.truncate(limit);
                let value = json!({ "results": results });
                cache_put(key, value.clone());
                (StatusCode::OK, Json(value)).into_response()
            }
            Err(_) => upstream_error("Search"),
        }
    }

    /// `GET /map/reverse?lat=&lon=`
    pub async fn reverse(Query(p): Query<ReverseParams>) -> axum::response::Response {
        if !valid_coord(p.lat, p.lon) {
            return api_error(
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "lat and lon must be valid coordinates.",
            );
        }
        let key = format!("reverse:{:.5}:{:.5}", p.lat, p.lon);
        if let Some(value) = cache_get(&key, Duration::from_secs(600)) {
            return (StatusCode::OK, Json(value)).into_response();
        }
        let client = match OsmClient::new() {
            Ok(c) => c,
            Err(_) => return upstream_error("Reverse geocoding"),
        };
        match client.reverse(p.lat, p.lon).await {
            Ok(place) => {
                let value = place_json(&place, None);
                cache_put(key, value.clone());
                (StatusCode::OK, Json(value)).into_response()
            }
            Err(_) => upstream_error("Reverse geocoding"),
        }
    }

    /// `GET /map/route?from_lat=&from_lon=&to_lat=&to_lon=&mode=&alternatives=`
    pub async fn route(Query(p): Query<RouteParams>) -> axum::response::Response {
        if !valid_coord(p.from_lat, p.from_lon) || !valid_coord(p.to_lat, p.to_lon) {
            return api_error(
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "from/to must be valid coordinates.",
            );
        }
        let Some(mode) = parse_mode(p.mode.as_deref()) else {
            return api_error(
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "mode must be driving, foot or bike.",
            );
        };
        if crate::osm::osrm_base_for(mode).is_none() {
            return api_error(
                StatusCode::BAD_REQUEST,
                "MODE_UNAVAILABLE",
                "This routing profile is not configured on this server.",
            );
        }
        let alternatives = p.alternatives.unwrap_or(true);
        let via = match parse_via(p.via.as_deref()) {
            Ok(v) => v,
            Err(_) => {
                return api_error(
                    StatusCode::BAD_REQUEST,
                    "VALIDATION_FAILED",
                    "via must be up to 6 lat,lon pairs separated by ';'.",
                )
            }
        };
        let avoid = match parse_avoid(p.avoid.as_deref()) {
            Ok(v) => v,
            Err(_) => {
                return api_error(
                    StatusCode::BAD_REQUEST,
                    "VALIDATION_FAILED",
                    "avoid must be motorway, toll or ferry.",
                )
            }
        };
        if !avoid.is_empty() && !crate::osm::osrm_supports_avoid() {
            return api_error(
                StatusCode::BAD_REQUEST,
                "AVOID_UNAVAILABLE",
                "Avoid options require a self-hosted OSRM instance.",
            );
        }
        let key = format!(
            "route:{:.5},{:.5};{:.5},{:.5}:{}:{}:{}:{}",
            p.from_lat,
            p.from_lon,
            p.to_lat,
            p.to_lon,
            mode.profile(),
            alternatives,
            via.iter()
                .map(|(lat, lon)| format!("{lat:.4},{lon:.4}"))
                .collect::<Vec<_>>()
                .join(";"),
            avoid.join(",")
        );
        if let Some(value) = cache_get(&key, Duration::from_secs(300)) {
            return (StatusCode::OK, Json(value)).into_response();
        }
        let permits = ROUTE_PERMITS.get_or_init(|| tokio::sync::Semaphore::new(2));
        let _permit = match permits.try_acquire() {
            Ok(p) => p,
            Err(_) => {
                return api_error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "BUSY",
                    "Routing is busy, try again.",
                )
            }
        };
        let client = match OsmClient::new() {
            Ok(c) => c,
            Err(_) => return upstream_error("Routing"),
        };
        match client
            .route_alternatives_via(
                (p.from_lat, p.from_lon),
                (p.to_lat, p.to_lon),
                mode,
                &via,
                &avoid,
            )
            .await
        {
            Ok(mut routes) => {
                if !alternatives {
                    routes.truncate(1);
                }
                if routes.is_empty() {
                    return api_error(
                        StatusCode::NOT_FOUND,
                        "NO_ROUTE",
                        "No route found between these points.",
                    );
                }
                let value = json!({ "routes": routes.iter().map(route_json).collect::<Vec<_>>() });
                cache_put(key, value.clone());
                (StatusCode::OK, Json(value)).into_response()
            }
            Err(e) if e.to_string().contains("No route") => api_error(
                StatusCode::NOT_FOUND,
                "NO_ROUTE",
                "No route found between these points.",
            ),
            Err(_) => upstream_error("Routing"),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_tile_attribution_header_is_a_valid_header_value() {
            assert!(
                TILE_ATTRIBUTION_HEADER
                    .parse::<axum::http::HeaderValue>()
                    .is_ok(),
                "{TILE_ATTRIBUTION_HEADER} is not a valid header value"
            );
        }

        #[test]
        fn mode_parsing_is_strict() {
            assert!(parse_mode(Some("walk")).is_none());
            assert_eq!(parse_mode(Some("foot")), Some(TravelMode::Foot));
            assert_eq!(parse_mode(Some("bike")), Some(TravelMode::Bike));
            assert_eq!(parse_mode(None), Some(TravelMode::Driving));
        }

        #[test]
        fn coordinate_validation_rejects_nan_and_out_of_range() {
            assert!(valid_coord(47.0, 28.8));
            assert!(!valid_coord(f64::NAN, 0.0));
            assert!(!valid_coord(999.0, 0.0));
            assert!(!valid_coord(0.0, 181.0));
        }

        #[test]
        fn place_json_has_all_fields() {
            let place = SearchPlace {
                display_name: "Pharmacy, Chișinău".into(),
                short_name: "Pharmacy".into(),
                latitude: 47.0,
                longitude: 28.8,
                category: "pharmacy".into(),
                place_type: "chemist".into(),
                distance_m: None,
            };
            let value = place_json(&place, Some((47.01, 28.81)));
            for key in [
                "display_name",
                "short_name",
                "latitude",
                "longitude",
                "category",
                "place_type",
                "distance_m",
            ] {
                assert!(value.get(key).is_some(), "missing {key}");
            }
            assert!(value["distance_m"].as_f64().unwrap() > 0.0);
        }

        #[test]
        fn a_city_listed_twice_is_shown_once() {
            let place = |lat: f64, lon: f64, place_type: &str| {
                place_json(
                    &SearchPlace {
                        display_name: "Bălți, Municipiul Bălți, Moldova".into(),
                        short_name: "Bălți".into(),
                        latitude: lat,
                        longitude: lon,
                        category: "place".into(),
                        place_type: place_type.into(),
                        distance_m: None,
                    },
                    None,
                )
            };
            // The same city twice, about 250 m apart, is one result.
            let twice = drop_repeated_places(vec![
                place(47.7624, 27.9286, "administrative"),
                place(47.7647, 27.9287, "administrative"),
            ]);
            assert_eq!(twice.len(), 1);
            // The same label far apart is a different place and stays.
            let apart = drop_repeated_places(vec![
                place(47.7624, 27.9286, "administrative"),
                place(47.9000, 28.1000, "administrative"),
            ]);
            assert_eq!(apart.len(), 2);
            // The same label nearby but another kind of place stays too.
            let kinds = drop_repeated_places(vec![
                place(47.7624, 27.9286, "administrative"),
                place(47.7647, 27.9287, "chemist"),
            ]);
            assert_eq!(kinds.len(), 2);
        }

        #[test]
        fn upstream_failure_is_502() {
            assert_eq!(upstream_error("Search").status(), StatusCode::BAD_GATEWAY);
        }

        #[test]
        fn via_and_avoid_parsing_is_strict() {
            assert_eq!(
                parse_via(Some("47.0,28.8;47.1,28.9")).unwrap(),
                vec![(47.0, 28.8), (47.1, 28.9)]
            );
            assert!(parse_via(Some("47.0")).is_err());
            assert!(parse_via(Some("999,28.8")).is_err());
            assert_eq!(
                parse_avoid(Some("toll,ferry")).unwrap(),
                vec!["toll".to_string(), "ferry".to_string()]
            );
            assert!(parse_avoid(Some("tunnel")).is_err());
        }
    }
}

/// Error envelope matching the Go API: `{"error": {"code": ..., "message": ...}}`.
pub fn error_envelope(code: &str, message: &str) -> axum::response::Response {
    (
        axum::http::StatusCode::BAD_REQUEST,
        Json(json!({"error": {"code": code, "message": message}})),
    )
        .into_response()
}

/// Error response with an explicit status. [`error_envelope`] is always 400.
pub fn error_with_status(
    status: axum::http::StatusCode,
    code: &str,
    message: &str,
) -> axum::response::Response {
    (
        status,
        Json(json!({"error": {"code": code, "message": message}})),
    )
        .into_response()
}

pub use axum::response::IntoResponse;

#[cfg(test)]
mod offline_router_tests {
    use super::*;
    use tower::ServiceExt;

    #[test]
    fn only_api_paths_refresh_the_store() {
        assert!(needs_store_refresh("/api/v1/locations/friends"));
        assert!(needs_store_refresh("/api/v1/auth/me"));
        // Public routes that never read the store do not reload it (M2).
        assert!(!needs_store_refresh("/api/v1/sync-status"));
        assert!(!needs_store_refresh("/api/v1/auth/providers"));
        assert!(!needs_store_refresh("/"));
        assert!(!needs_store_refresh("/app.js"));
        assert!(!needs_store_refresh("/map/tiles/10/1/2"));
        assert!(!needs_store_refresh("/health"));
        assert!(!needs_store_refresh("/offline-packs/demo/manifest.json"));
    }

    #[tokio::test]
    async fn the_pack_manifest_is_served_on_the_map_route_and_unknown_files_are_not() {
        let manifest = map_router()
            .with_state(AppState::new())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/map/packs/moldova/manifest.json")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(manifest.status(), axum::http::StatusCode::OK);
        let unknown = map_router()
            .with_state(AppState::new())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/map/packs/moldova/unknown.bin")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unknown.status(), axum::http::StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn offline_router_serves_the_map_catalog_as_json() {
        let response = offline_router()
            .with_state(AppState::new())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/map/catalog")
                    .body(axum::body::Body::empty())
                    .expect("catalog request"),
            )
            .await
            .expect("catalog response");
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        assert!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .starts_with("application/json"),
            "unexpected catalog content type: {:?}",
            response.headers().get(header::CONTENT_TYPE)
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("catalog body");
        let catalog: serde_json::Value = serde_json::from_slice(&body).expect("catalog JSON");
        let regions = catalog["regions"]
            .as_array()
            .unwrap_or_else(|| panic!("catalog has no regions array: {catalog}"));
        assert!(!regions.is_empty(), "bundled catalog is empty");
        assert!(regions.iter().all(|region| region["id"].is_string()));
        assert!(
            !serde_json::to_string(&catalog)
                .unwrap()
                .contains("https://"),
            "catalog view must not leak asset URLs"
        );
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn logs_drop_query_strings() {
        let uri = axum::http::Uri::from_static("/map/route?from_lat=47.0&to_lon=28.8");
        assert_eq!(loggable_uri(&uri), "/map/route");
    }
}
