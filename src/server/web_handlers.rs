//! Static web UI (single-page app) served by the combined API server.
//!
//! The UI is plain HTML/CSS/JS (no third-party scripts, no build step) and
//! talks to the same `/api/v1` contract as the desktop/mobile clients with a
//! session cookie + `X-CSRF-Token`. CSP keeps it same-origin and tracker-free.
//!
//! The map uses the shared MapLibre GL JS + PMTiles foundation from `web/map/`
//! and the vendored libraries from `web/vendor/`. PMTiles reads tiles with
//! HTTP Range requests, so the fixture route implements byte serving.

use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;

const INDEX: &str = include_str!("../../web/app/index.html");
const PRIVACY: &str = include_str!("../../web/privacy.html");
const APP_JS: &str = include_str!("../../web/app/app.js");
const MESSAGE_CRYPTO_JS: &str = include_str!("../../web/app/message-crypto.js");
const MAP_JS: &str = include_str!("../../web/app/map.js");
const MEASURE_JS: &str = include_str!("../../web/app/measure.js");
const SERVER_ADDRESS_JS: &str = include_str!("../../web/app/server-address.js");
const SERVICES_JS: &str = include_str!("../../web/app/services.js");
const GUIDANCE_JS: &str = include_str!("../../web/app/guidance.js");
const MAP_LAYERS_JS: &str = include_str!("../../web/app/map-layers.js");
const NAV_JS: &str = include_str!("../../web/app/nav.js");
const DRAWER_DISMISS_JS: &str = include_str!("../../web/app/drawer-dismiss.js");
const SEARCH_SHORTCUT_JS: &str = include_str!("../../web/app/search-shortcut.js");
const SHARING_JS: &str = include_str!("../../web/app/sharing.js");
const APPEARANCE_JS: &str = include_str!("../../web/app/appearance.js");
const ADMIN_JS: &str = include_str!("../../web/app/admin.js");
const SOS_JS: &str = include_str!("../../web/app/sos.js");
const RECOVERY_JS: &str = include_str!("../../web/app/recovery.js");
const EMAIL_CHANGE_JS: &str = include_str!("../../web/app/email-change.js");
const ACCOUNT_DELETE_JS: &str = include_str!("../../web/app/account-delete.js");
const OFFLINE_BANNER_JS: &str = include_str!("../../web/app/offline-banner.js");
const PASSWORD_RESET_JS: &str = include_str!("../../web/app/password-reset.js");
const ADMIN_OVERVIEW_JS: &str = include_str!("../../web/app/admin/overview.js");
const ADMIN_USERS_JS: &str = include_str!("../../web/app/admin/users.js");
const ADMIN_DIAGNOSTICS_JS: &str = include_str!("../../web/app/admin/diagnostics.js");
const ADMIN_AUDIT_JS: &str = include_str!("../../web/app/admin/audit.js");
const APP_CSS: &str = include_str!("../../web/app/app.css");
const TOKENS_CSS: &str = include_str!("../../web/app/tokens.css");
pub(crate) const STATUS_CSS: &str = include_str!("../../web/status.css");
const FAVICON: &str = include_str!("../../web/app/favicon.svg");
const MANIFEST: &str = include_str!("../../web/app/manifest.webmanifest");

// Shared map foundation (web/map) and vendored browser libraries (web/vendor).
// Everything is compiled into the binary: no runtime file lookup, no CDN.
const MAP_FOUNDATION_JS: &str = include_str!("../../web/map/map.js");
const MAP_STYLE_JSON: &str = include_str!("../../web/map/style.json");
const MAP_README: &str = include_str!("../../web/map/README.md");
const MAP_FIXTURE_README: &str = include_str!("../../web/map/fixtures/README.md");
const MAP_FIXTURE: &[u8] = include_bytes!("../../web/map/fixtures/monaco.pmtiles");
const MAPLIBRE_JS: &str = include_str!("../../web/vendor/maplibre-gl.js");
const MAPLIBRE_WORKER: &str = include_str!("../../web/vendor/maplibre-gl-worker.mjs");
const MAPLIBRE_CSS: &str = include_str!("../../web/vendor/maplibre-gl.css");
const MAPLIBRE_LICENSE: &str = include_str!("../../web/vendor/maplibre-gl.LICENSE.txt");
const PMTILES_JS: &str = include_str!("../../web/vendor/pmtiles.js");
const PMTILES_LICENSE: &str = include_str!("../../web/vendor/pmtiles.LICENSE.txt");

// Offline pack manager, offline search and the service worker. The app imports
// these by absolute path; they must be compiled in like the rest of the UI.
const OFFLINE_SEARCH_JS: &str = include_str!("../../web/app/offline-search.js");
const OFFLINE_JS: &str = include_str!("../../web/app/offline.js");
const OFFLINE_CATALOG_JS: &str = include_str!("../../web/app/offline-catalog.js");
const OFFLINE_DEMO: &str = include_str!("../../web/app/offline-demo.html");
const OFFLINE_DEMO_JS: &str = include_str!("../../web/app/offline-demo.js");
const OFFLINE_CSS: &str = include_str!("../../web/app/offline.css");
const OFFLINE_MANIFEST: &str = include_str!("../../web/app/fixtures/offline-pack/manifest.json");
const OFFLINE_MANIFEST_BROKEN: &str =
    include_str!("../../web/app/fixtures/offline-pack/manifest-broken.json");
const OFFLINE_LICENSE: &str = include_str!("../../web/app/fixtures/offline-pack/LICENSE.txt");
const SEARCH_JS: &str = include_str!("../../web/map/search.js");
const SQLITE_MODULE: &str = include_str!("../../web/vendor/sqlite3.mjs");
const SQLITE_WASM: &[u8] = include_bytes!("../../web/vendor/sqlite3.wasm");
const SW_JS: &str = include_str!("../../web/sw.js");

// Same-origin only: no Google Fonts, no CDN scripts, no third-party pixels.
// `font-src` is explicit even though the UI uses system fonts, so a future
// `@font-face` cannot silently pull a remote file. MapLibre's module worker is
// same-origin, and PMTiles range requests stay under `connect-src 'self'`.
// MapLibre positions its canvas and controls through the CSSOM
// (`element.style.*`), which CSP does not treat as inline CSS; the app's own
// styles live in same-origin stylesheets. No markup uses `style="..."`, so
// `style-src 'self'` is enough. Scripts stay strict: only same-origin modules
// and the SQLite WASM evaluator are allowed.
//
// Remote hosts are opt-in map layers only, all off by default (ADR-0021,
// ADR-0026): the OpenFreeMap basemap (style, tiles, glyphs and sprites on
// `tiles.openfreemap.org`), EOX Sentinel-2 satellite imagery
// (`tiles.maps.eox.at`) and the Terrain Tiles DEM on AWS
// (`elevation-tiles-prod.s3.amazonaws.com`). Each is reachable only while the
// user has that layer on, and only for tiles and images.
// The vendored MapLibre worker is same-origin, so `worker-src` stays `'self'`
// (`docs/offline/android-webview-online.md` §3).
const CSP: &str = "default-src 'self'; \
img-src 'self' data: https://tiles.openfreemap.org https://tiles.maps.eox.at \
https://elevation-tiles-prod.s3.amazonaws.com; \
script-src 'self' 'wasm-unsafe-eval'; \
worker-src 'self'; style-src 'self'; font-src 'self'; \
connect-src 'self' https://tiles.openfreemap.org https://tiles.maps.eox.at \
https://elevation-tiles-prod.s3.amazonaws.com; base-uri 'none'; \
frame-ancestors 'none'; form-action 'self'; object-src 'none'; \
manifest-src 'self'";

/// Remote map hosts the CSP allows, each behind an opt-in layer.
#[cfg(test)]
const OPT_IN_MAP_HOSTS: [&str; 3] = [
    "https://tiles.openfreemap.org",
    "https://tiles.maps.eox.at",
    "https://elevation-tiles-prod.s3.amazonaws.com",
];

const PERMISSIONS_POLICY: &str = "geolocation=(self), camera=(), microphone=(), payment=(), usb=()";

pub(crate) fn secure(mut resp: Response) -> Response {
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(PERMISSIONS_POLICY),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-embedder-policy"),
        HeaderValue::from_static("require-corp"),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    // Static modules may be revalidated; HTML overrides this with no-store.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp
}

pub async fn index() -> Response {
    let mut resp = secure(Html(INDEX).into_response());
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// Public privacy policy. Same-origin, no scripts, no third-party assets.
pub async fn privacy() -> Response {
    let mut resp = secure(Html(PRIVACY).into_response());
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

fn module_js(content: &'static str) -> Response {
    let mut resp = content.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    secure(resp)
}

pub async fn app_css() -> Response {
    let mut resp = APP_CSS.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    secure(resp)
}

/// The generated colour, radius, spacing, type and motion tokens, loaded before app.css.
pub async fn tokens_css() -> Response {
    let mut resp = TOKENS_CSS.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    secure(resp)
}

/// Locally hosted icon (no favicon CDN, no network request beyond this app).
pub async fn favicon() -> Response {
    let mut resp = FAVICON.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml"),
    );
    let mut resp = secure(resp);
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}

/// Same-origin app manifest for home-screen installs.
pub async fn manifest() -> Response {
    let mut resp = MANIFEST.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/manifest+json"),
    );
    let mut resp = secure(resp);
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp
}

fn cached(mut resp: Response, mime: &'static str) -> Response {
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    let mut resp = secure(resp);
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}

// ---------------------------------------------------------------------------
// Shared map foundation + vendored MapLibre/PMTiles (all same-origin)
// ---------------------------------------------------------------------------

/// The pack-manager demo is a first-class same-origin page; the service worker
/// precaches it. It is useful for installing the Moldova pack before opening
/// the main app.
pub async fn offline_demo() -> Response {
    let mut resp = Html(OFFLINE_DEMO).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    secure(resp)
}

/// The SQLite WebAssembly module is bytes, so it stays out of the text table.
pub async fn sqlite_wasm() -> Response {
    cached(SQLITE_WASM.into_response(), "application/wasm")
}

/// Root service worker. `Service-Worker-Allowed: /` keeps the page's pack
/// routes (`/offline-packs/...`) in scope.
pub async fn service_worker() -> Response {
    let mut resp = module_js(SW_JS);
    resp.headers_mut().insert(
        header::HeaderName::from_static("service-worker-allowed"),
        HeaderValue::from_static("/"),
    );
    resp
}

// ---------------------------------------------------------------------------
// Asset tables. Serving a new file is one row here, not a handler plus a route.
// ---------------------------------------------------------------------------

/// Scripts served as `text/javascript` with the shared security headers and
/// `no-cache`: the path the page imports, and the file compiled into the binary.
const MODULE_ROUTES: &[(&str, &str)] = &[
    ("/app.js", APP_JS),
    ("/message-crypto.js", MESSAGE_CRYPTO_JS),
    ("/map.js", MAP_JS),
    ("/nav.js", NAV_JS),
    ("/drawer-dismiss.js", DRAWER_DISMISS_JS),
    ("/search-shortcut.js", SEARCH_SHORTCUT_JS),
    ("/measure.js", MEASURE_JS),
    ("/server-address.js", SERVER_ADDRESS_JS),
    ("/services.js", SERVICES_JS),
    ("/guidance.js", GUIDANCE_JS),
    ("/map-layers.js", MAP_LAYERS_JS),
    ("/sharing.js", SHARING_JS),
    ("/appearance.js", APPEARANCE_JS),
    ("/admin.js", ADMIN_JS),
    ("/sos.js", SOS_JS),
    ("/recovery.js", RECOVERY_JS),
    ("/email-change.js", EMAIL_CHANGE_JS),
    ("/account-delete.js", ACCOUNT_DELETE_JS),
    ("/offline-banner.js", OFFLINE_BANNER_JS),
    ("/password-reset.js", PASSWORD_RESET_JS),
    ("/admin/overview.js", ADMIN_OVERVIEW_JS),
    ("/admin/users.js", ADMIN_USERS_JS),
    ("/admin/diagnostics.js", ADMIN_DIAGNOSTICS_JS),
    ("/admin/audit.js", ADMIN_AUDIT_JS),
    ("/map-assets/map.js", MAP_FOUNDATION_JS),
    ("/offline-search.js", OFFLINE_SEARCH_JS),
    ("/offline.js", OFFLINE_JS),
    ("/offline-catalog.js", OFFLINE_CATALOG_JS),
    ("/map-assets/search.js", SEARCH_JS),
    ("/app/offline-demo.js", OFFLINE_DEMO_JS),
    ("/app/offline.js", OFFLINE_JS),
    ("/app/offline-catalog.js", OFFLINE_CATALOG_JS),
    ("/map/map.js", MAP_FOUNDATION_JS),
];

/// Static text files served with a day of caching: path, file, content type.
const CACHED_ROUTES: &[(&str, &str, &str)] = &[
    (
        "/vendor/maplibre-gl.js",
        MAPLIBRE_JS,
        "text/javascript; charset=utf-8",
    ),
    (
        "/vendor/maplibre-gl-worker.mjs",
        MAPLIBRE_WORKER,
        "text/javascript; charset=utf-8",
    ),
    (
        "/vendor/maplibre-gl.css",
        MAPLIBRE_CSS,
        "text/css; charset=utf-8",
    ),
    (
        "/vendor/maplibre-gl.LICENSE.txt",
        MAPLIBRE_LICENSE,
        "text/plain; charset=utf-8",
    ),
    (
        "/vendor/pmtiles.js",
        PMTILES_JS,
        "text/javascript; charset=utf-8",
    ),
    (
        "/vendor/pmtiles.LICENSE.txt",
        PMTILES_LICENSE,
        "text/plain; charset=utf-8",
    ),
    ("/map-assets/style.json", MAP_STYLE_JSON, "application/json"),
    (
        "/map-assets/README.md",
        MAP_README,
        "text/plain; charset=utf-8",
    ),
    (
        "/map-assets/fixtures/README.md",
        MAP_FIXTURE_README,
        "text/plain; charset=utf-8",
    ),
    (
        "/vendor/sqlite3.mjs",
        SQLITE_MODULE,
        "text/javascript; charset=utf-8",
    ),
    ("/app/offline.css", OFFLINE_CSS, "text/css; charset=utf-8"),
    (
        "/app/fixtures/offline-pack/manifest.json",
        OFFLINE_MANIFEST,
        "application/json",
    ),
    (
        "/app/fixtures/offline-pack/manifest-broken.json",
        OFFLINE_MANIFEST_BROKEN,
        "application/json",
    ),
    (
        "/app/fixtures/offline-pack/LICENSE.txt",
        OFFLINE_LICENSE,
        "text/plain; charset=utf-8",
    ),
    ("/map/style.json", MAP_STYLE_JSON, "application/json"),
];

/// The routes for [`MODULE_ROUTES`], ready to merge into the app router.
pub(crate) fn module_routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    MODULE_ROUTES
        .iter()
        .fold(Router::new(), |router, &(path, body)| {
            router.route(path, get(move || async move { module_js(body) }))
        })
}

/// The routes for [`CACHED_ROUTES`], ready to merge into the app router.
pub(crate) fn cached_routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    CACHED_ROUTES
        .iter()
        .fold(Router::new(), |router, &(path, body, mime)| {
            router.route(
                path,
                get(move || async move { cached(body.into_response(), mime) }),
            )
        })
}

enum ByteRange {
    None,
    Invalid,
    Satisfiable(usize, usize),
}

/// Parse a single `Range: bytes=...` header. Multipart ranges are not needed
/// by PMTiles and are treated as invalid rather than partially served.
fn parse_range(headers: &HeaderMap, len: usize) -> ByteRange {
    let Some(value) = headers.get(header::RANGE) else {
        return ByteRange::None;
    };
    let Ok(text) = value.to_str() else {
        return ByteRange::Invalid;
    };
    let Some((unit, spec)) = text.trim().split_once('=') else {
        return ByteRange::Invalid;
    };
    if !unit.trim().eq_ignore_ascii_case("bytes") || spec.contains(',') || len == 0 {
        return ByteRange::Invalid;
    }
    let Some((start, end)) = spec.trim().split_once('-') else {
        return ByteRange::Invalid;
    };
    let start = start.trim();
    let end = end.trim();

    let (start, end) = if start.is_empty() {
        // Suffix range: the last N bytes.
        let Ok(suffix) = end.parse::<usize>() else {
            return ByteRange::Invalid;
        };
        if suffix == 0 {
            return ByteRange::Invalid;
        }
        (len.saturating_sub(suffix), len - 1)
    } else {
        let Ok(start) = start.parse::<usize>() else {
            return ByteRange::Invalid;
        };
        let end = if end.is_empty() {
            len - 1
        } else {
            match end.parse::<usize>() {
                Ok(end) => end.min(len - 1),
                Err(_) => return ByteRange::Invalid,
            }
        };
        (start, end)
    };

    if start >= len || end < start {
        return ByteRange::Invalid;
    }
    ByteRange::Satisfiable(start, end)
}

/// PMTiles fixture. Range requests return `206` so MapLibre/PMTiles can read
/// the archive header and individual tiles without downloading the whole file.
pub async fn map_fixture(headers: HeaderMap) -> Response {
    let len = MAP_FIXTURE.len();
    let range = parse_range(&headers, len);

    let mut resp = match range {
        ByteRange::None => {
            let mut resp = MAP_FIXTURE.to_vec().into_response();
            resp.headers_mut().insert(
                header::CONTENT_LENGTH,
                HeaderValue::from_str(&len.to_string()).expect("fixture length"),
            );
            resp
        }
        ByteRange::Invalid => {
            let resp = (StatusCode::RANGE_NOT_SATISFIABLE, "").into_response();
            let mut resp = secure(resp);
            resp.headers_mut().insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes */{len}")).expect("content range"),
            );
            resp.headers_mut()
                .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return resp;
        }
        ByteRange::Satisfiable(start, end) => {
            let slice = MAP_FIXTURE[start..=end].to_vec();
            let mut resp = (StatusCode::PARTIAL_CONTENT, slice).into_response();
            resp.headers_mut().insert(
                header::CONTENT_LENGTH,
                HeaderValue::from_str(&(end - start + 1).to_string()).expect("slice length"),
            );
            resp.headers_mut().insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes {start}-{end}/{len}"))
                    .expect("content range"),
            );
            resp
        }
    };

    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    resp.headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    let mut resp = secure(resp);
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(value: &str, len: usize) -> ByteRange {
        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, HeaderValue::from_str(value).unwrap());
        parse_range(&headers, len)
    }

    fn directive(name: &str) -> &'static str {
        CSP.split(';')
            .map(str::trim)
            .find(|part| part.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("missing {name} directive in {CSP}"))
    }

    #[test]
    fn csp_allows_only_the_opt_in_map_hosts() {
        for name in ["connect-src", "img-src"] {
            let sources = directive(name);
            for host in OPT_IN_MAP_HOSTS {
                assert!(
                    sources.contains(host),
                    "{name} lacks the opt-in map host {host}: {sources}"
                );
            }
            assert!(
                sources.contains("'self'"),
                "{name} dropped same-origin access: {sources}"
            );
            // Nothing beyond 'self', data: images and the listed map hosts.
            for source in sources.split_whitespace().skip(1) {
                assert!(
                    source == "'self'"
                        || (name == "img-src" && source == "data:")
                        || OPT_IN_MAP_HOSTS.contains(&source),
                    "{name} allows an unlisted source {source}"
                );
            }
        }
        // Exact hosts, no wildcard subdomains, and no blob workers.
        assert!(!CSP.contains('*'), "wildcard source in {CSP}");
        assert!(!CSP.contains("blob:"), "blob source in {CSP}");
        assert_eq!(directive("worker-src"), "worker-src 'self'");
        assert_eq!(directive("font-src"), "font-src 'self'");
        // Styles are same-origin files or CSSOM assignments, never inline
        // markup; allowing 'unsafe-inline' would weaken the XSS barrier.
        assert_eq!(directive("style-src"), "style-src 'self'");
        assert!(!CSP.contains("style-src 'self' 'unsafe-inline'"));
        // Nothing that executes code or renders frames was widened.
        assert_eq!(directive("default-src"), "default-src 'self'");
        assert_eq!(
            directive("script-src"),
            "script-src 'self' 'wasm-unsafe-eval'"
        );
        assert_eq!(directive("frame-ancestors"), "frame-ancestors 'none'");
        assert_eq!(directive("object-src"), "object-src 'none'");
    }

    async fn fetch(router: Router, path: &str) -> Response {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;
        router
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[test]
    fn asset_paths_are_unique_across_both_tables() {
        let mut paths: Vec<&str> = MODULE_ROUTES.iter().map(|row| row.0).collect();
        paths.extend(CACHED_ROUTES.iter().map(|row| row.0));
        let unique: std::collections::HashSet<&str> = paths.iter().copied().collect();
        assert_eq!(unique.len(), paths.len(), "an asset path is listed twice");
        assert!(paths.iter().all(|path| path.starts_with('/')));
    }

    #[tokio::test]
    async fn module_routes_serve_their_files_with_the_shared_headers() {
        for &(path, body) in MODULE_ROUTES {
            let resp = fetch(module_routes::<()>(), path).await;
            assert_eq!(resp.status(), StatusCode::OK, "{path}");
            assert_eq!(
                resp.headers()[header::CONTENT_TYPE],
                "text/javascript; charset=utf-8",
                "{path}"
            );
            assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-cache", "{path}");
            assert_eq!(
                resp.headers()[header::X_CONTENT_TYPE_OPTIONS],
                "nosniff",
                "{path}"
            );
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            assert_eq!(bytes.as_ref(), body.as_bytes(), "{path}");
        }
    }

    #[tokio::test]
    async fn cached_routes_serve_their_files_with_a_day_of_caching() {
        for &(path, body, mime) in CACHED_ROUTES {
            let resp = fetch(cached_routes::<()>(), path).await;
            assert_eq!(resp.status(), StatusCode::OK, "{path}");
            assert_eq!(resp.headers()[header::CONTENT_TYPE], mime, "{path}");
            assert_eq!(
                resp.headers()[header::CACHE_CONTROL],
                "public, max-age=86400",
                "{path}"
            );
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            assert_eq!(bytes.as_ref(), body.as_bytes(), "{path}");
        }
    }

    /// The relative specifiers a script imports: `from "./x.js"`, `import "./x.js"` and
    /// `import("./x.js")`.
    fn relative_imports(source: &str) -> Vec<&str> {
        let mut found = Vec::new();
        for marker in ["from \"", "import \"", "import(\""] {
            let mut rest = source;
            while let Some(at) = rest.find(marker) {
                let after = &rest[at + marker.len()..];
                let Some(end) = after.find('"') else { break };
                let spec = &after[..end];
                if spec.starts_with("./") || spec.starts_with("../") {
                    found.push(spec);
                }
                rest = &after[end..];
            }
        }
        found
    }

    /// The served path that a specifier written in the script at `from` resolves to.
    fn resolve_module(from: &str, spec: &str) -> String {
        let mut segments: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
        segments.pop();
        for part in spec.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    segments.pop();
                }
                name => segments.push(name),
            }
        }
        format!("/{}", segments.join("/"))
    }

    #[test]
    fn every_import_in_a_served_script_is_served() {
        // A script that imports a file the server does not serve fails in the browser, and
        // the page does not start. This checks every relative import of every script.
        let served: std::collections::HashSet<&str> = MODULE_ROUTES
            .iter()
            .map(|row| row.0)
            .chain(CACHED_ROUTES.iter().map(|row| row.0))
            .collect();
        assert!(
            !relative_imports(APP_JS).is_empty(),
            "app.js imports modules"
        );
        for &(path, body) in MODULE_ROUTES {
            for spec in relative_imports(body) {
                let target = resolve_module(path, spec);
                assert!(
                    served.contains(target.as_str()),
                    "{path} imports {spec}, which is {target}, and no route serves it"
                );
            }
        }
    }

    #[test]
    fn range_parser_handles_pmtiles_requests() {
        assert!(matches!(
            range("bytes=0-126", 1000),
            ByteRange::Satisfiable(0, 126)
        ));
        assert!(matches!(
            range("bytes=900-", 1000),
            ByteRange::Satisfiable(900, 999)
        ));
        assert!(matches!(
            range("bytes=-100", 1000),
            ByteRange::Satisfiable(900, 999)
        ));
        assert!(matches!(
            range("bytes=0-9999", 1000),
            ByteRange::Satisfiable(0, 999)
        ));
        assert!(matches!(
            parse_range(&HeaderMap::new(), 1000),
            ByteRange::None
        ));
        assert!(matches!(range("bytes=1000-", 1000), ByteRange::Invalid));
        assert!(matches!(range("bytes=0-1,5-6", 1000), ByteRange::Invalid));
        assert!(matches!(range("items=0-1", 1000), ByteRange::Invalid));
    }
}
