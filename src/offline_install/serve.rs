//! HTTP serving of installed offline packs (`GET|HEAD /packs/...`) with RFC 7233
//! `Range` support, which PMTiles requires.
//!
//! Both loopback map servers and the web server mount these handlers through
//! the re-exports in [`crate::offline_install`]. The code lives apart from the
//! installer (download, verify, install) because the two change for different
//! reasons: this module only reads files that are already installed.

use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Extension, Path as UrlPath};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use super::{OfflineInstaller, LEGACY_REGION, PACK_FILE};
use crate::region_catalog::{valid_file_name, valid_region_id};

pub(super) const MIME_PMTILES: &str = "application/octet-stream";
pub(super) const MIME_TEXT: &str = "text/plain; charset=utf-8";

/// `GET|HEAD /packs/<region>/<name>`
pub async fn serve_region_pack(
    Extension(installer): Extension<Arc<OfflineInstaller>>,
    UrlPath((region, name)): UrlPath<(String, String)>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    serve_region_pack_named(&installer, &region, &name, &method, &headers).await
}

/// Shared implementation for servers that dispatch `/packs/...` themselves.
pub async fn serve_region_pack_named(
    installer: &OfflineInstaller,
    region: &str,
    name: &str,
    method: &Method,
    headers: &HeaderMap,
) -> Response {
    if !method_is_readable(method) {
        return method_not_allowed();
    }
    if !valid_region_id(region) || !valid_file_name(name) {
        return text_response(StatusCode::NOT_FOUND, "Not Found");
    }
    let Some(packs_dir) = installer.packs_dir() else {
        return text_response(StatusCode::NOT_FOUND, "No offline pack directory");
    };
    // Resolve the name through the catalog; a filesystem listing is never
    // exposed and unknown names inside a region stay closed.
    let catalog = installer.catalog().await;
    let Some(entry) = catalog.region(region) else {
        return text_response(StatusCode::NOT_FOUND, "Not Found");
    };
    if !entry.files.iter().any(|file| file.installed_name == name) {
        return text_response(StatusCode::NOT_FOUND, "Not Found");
    }
    let root = match tokio::fs::canonicalize(packs_dir).await {
        Ok(root) => root,
        Err(_) => return text_response(StatusCode::NOT_FOUND, "Not Found"),
    };
    let mut candidates = vec![root.join(region).join(name)];
    if region == LEGACY_REGION {
        candidates.push(root.join(name));
    }
    for candidate in candidates {
        let Ok(path) = tokio::fs::canonicalize(&candidate).await else {
            continue;
        };
        if !path.starts_with(&root) {
            continue;
        }
        let Ok(metadata) = tokio::fs::metadata(&path).await else {
            continue;
        };
        if metadata.is_file() {
            return serve_file(&path, metadata.len(), name, method, headers).await;
        }
    }
    text_response(StatusCode::NOT_FOUND, "Not Found")
}

/// `GET|HEAD /packs/<name>.pmtiles` (v2.3.0 route)
///
/// Only a single `*.pmtiles` file name is accepted. The final path is
/// canonicalised under the configured packs directory to reject symlinks and
/// traversal. Responses are streamed; a 93 MB archive is never buffered.
pub async fn serve_pack(
    Extension(installer): Extension<Arc<OfflineInstaller>>,
    UrlPath(name): UrlPath<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    serve_pack_named(&installer, &name, &method, &headers).await
}

/// Shared implementation used by the explicit route and by servers that
/// dispatch `/packs/...` from their own wildcard handler.
pub async fn serve_pack_named(
    installer: &OfflineInstaller,
    name: &str,
    method: &Method,
    headers: &HeaderMap,
) -> Response {
    if !method_is_readable(method) {
        return method_not_allowed();
    }
    if !valid_pack_name(name) {
        return text_response(StatusCode::NOT_FOUND, "Not Found");
    }
    let Some(packs_dir) = installer.packs_dir() else {
        return text_response(StatusCode::NOT_FOUND, "No offline pack directory");
    };

    let root = match tokio::fs::canonicalize(packs_dir).await {
        Ok(root) => root,
        Err(_) => return text_response(StatusCode::NOT_FOUND, "Not Found"),
    };
    let mut candidates = vec![root.join(name)];
    // Keep the v2.3.0 URL alive after the root file moved into `packs/moldova/`.
    if name == PACK_FILE {
        candidates.push(root.join(LEGACY_REGION).join(name));
    }
    for candidate in candidates {
        let Ok(path) = tokio::fs::canonicalize(&candidate).await else {
            continue;
        };
        if !path.starts_with(&root) {
            continue;
        }
        let Ok(metadata) = tokio::fs::metadata(&path).await else {
            continue;
        };
        if metadata.is_file() {
            return serve_file(&path, metadata.len(), name, method, headers).await;
        }
    }
    text_response(StatusCode::NOT_FOUND, "Not Found")
}

fn method_is_readable(method: &Method) -> bool {
    method == Method::GET || method == Method::HEAD
}

fn method_not_allowed() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "GET, HEAD")],
        "Method Not Allowed",
    )
        .into_response()
}

async fn serve_file(
    path: &Path,
    size: u64,
    name: &str,
    method: &Method,
    headers: &HeaderMap,
) -> Response {
    let range = match headers.get(header::RANGE) {
        Some(value) => match value.to_str() {
            Ok(value) => Some(value),
            Err(_) => return range_not_satisfiable(size),
        },
        None => None,
    };

    match parse_range(range, size) {
        ByteRange::Unsatisfiable => range_not_satisfiable(size),
        ByteRange::Full => {
            if *method == Method::HEAD {
                return pack_response(StatusCode::OK, MIME_PMTILES, size, None, Body::empty());
            }
            match tokio::fs::File::open(path).await {
                Ok(file) => pack_response(
                    StatusCode::OK,
                    MIME_PMTILES,
                    size,
                    None,
                    Body::from_stream(ReaderStream::new(file)),
                ),
                Err(_) => text_response(StatusCode::NOT_FOUND, "Not Found"),
            }
        }
        ByteRange::Partial { start, end } => {
            let length = end - start + 1;
            if *method == Method::HEAD {
                return pack_response(
                    StatusCode::PARTIAL_CONTENT,
                    MIME_PMTILES,
                    length,
                    Some(format!("bytes {start}-{end}/{size}")),
                    Body::empty(),
                );
            }
            match tokio::fs::File::open(path).await {
                Ok(mut file) => {
                    if let Err(error) = file.seek(std::io::SeekFrom::Start(start)).await {
                        tracing::warn!(%error, pack = name, "map server: pack seek failed");
                        return text_response(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Internal Server Error",
                        );
                    }
                    pack_response(
                        StatusCode::PARTIAL_CONTENT,
                        MIME_PMTILES,
                        length,
                        Some(format!("bytes {start}-{end}/{size}")),
                        Body::from_stream(ReaderStream::new(file.take(length))),
                    )
                }
                Err(_) => text_response(StatusCode::NOT_FOUND, "Not Found"),
            }
        }
    }
}

pub(super) fn valid_pack_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && name.ends_with(".pmtiles")
        && !name
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
}

enum ByteRange {
    Full,
    Partial { start: u64, end: u64 },
    Unsatisfiable,
}

/// Parse one RFC 7233 byte range. Multipart ranges are rejected because
/// PMTiles only asks for a single contiguous range.
fn parse_range(raw: Option<&str>, size: u64) -> ByteRange {
    let Some(raw) = raw else {
        return ByteRange::Full;
    };
    let spec = raw.trim();
    let Some(spec) = spec
        .get(..6)
        .filter(|prefix| prefix.eq_ignore_ascii_case("bytes="))
        .map(|_| spec[6..].trim())
    else {
        return ByteRange::Unsatisfiable;
    };
    if size == 0 || spec.contains(',') {
        return ByteRange::Unsatisfiable;
    }
    let Some((start_raw, end_raw)) = spec.split_once('-') else {
        return ByteRange::Unsatisfiable;
    };
    if start_raw.is_empty() && end_raw.is_empty() {
        return ByteRange::Unsatisfiable;
    }
    let start_raw = start_raw.trim();
    let end_raw = end_raw.trim();

    if start_raw.is_empty() {
        let Ok(suffix) = end_raw.parse::<u64>() else {
            return ByteRange::Unsatisfiable;
        };
        if suffix == 0 {
            return ByteRange::Unsatisfiable;
        }
        return ByteRange::Partial {
            start: size.saturating_sub(suffix),
            end: size - 1,
        };
    }
    let Ok(start) = start_raw.parse::<u64>() else {
        return ByteRange::Unsatisfiable;
    };
    if start >= size {
        return ByteRange::Unsatisfiable;
    }
    let end = if end_raw.is_empty() {
        size - 1
    } else {
        match end_raw.parse::<u64>() {
            Ok(end) if end >= start => end.min(size - 1),
            _ => return ByteRange::Unsatisfiable,
        }
    };
    ByteRange::Partial { start, end }
}

pub(super) fn pack_response(
    status: StatusCode,
    mime: &'static str,
    content_length: u64,
    content_range: Option<String>,
    body: Body,
) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
    headers.insert(
        header::ACCEPT_RANGES,
        header::HeaderValue::from_static("bytes"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-cache"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if let Ok(value) = header::HeaderValue::from_str(&content_length.to_string()) {
        headers.insert(header::CONTENT_LENGTH, value);
    }
    if let Some(content_range) = content_range {
        if let Ok(value) = header::HeaderValue::from_str(&content_range) {
            headers.insert(header::CONTENT_RANGE, value);
        }
    }
    response
}

fn range_not_satisfiable(size: u64) -> Response {
    let mut response = text_response(StatusCode::RANGE_NOT_SATISFIABLE, "Range Not Satisfiable");
    if let Ok(value) = header::HeaderValue::from_str(&format!("bytes */{size}")) {
        response.headers_mut().insert(header::CONTENT_RANGE, value);
    }
    response
}

pub(super) fn text_response(status: StatusCode, message: &'static str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, MIME_TEXT)],
        Body::from(message),
    )
        .into_response()
}
