//! Every answer carries the same security header set: the combined server and each
//! service binary in `src/bin/`. The service binaries are started for real and asked
//! over TCP, so the check covers the wiring each binary actually ships, not a copy of it.

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use pinpoint_desktop::server::{router, AppState};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tower::ServiceExt;

/// The header set `server::security_headers` puts on every response.
const SECURITY_HEADERS: &[(&str, &str)] = &[
    (
        "strict-transport-security",
        "max-age=31536000; includeSubDomains",
    ),
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    ("referrer-policy", "no-referrer"),
    (
        "permissions-policy",
        "geolocation=(self), camera=(), microphone=(), payment=(), usb=()",
    ),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
    ("x-permitted-cross-domain-policies", "none"),
];

/// Paths probed on every server: a route that exists, and an API path that does not.
/// The second one also checks that private API answers are never cached.
const PROBES: &[&str] = &["/health", "/api/v1/no-such-route"];

/// The API-serving binaries in `src/bin/`, each as Cargo built it for this test run.
const SERVICE_BINARIES: &[(&str, &str)] = &[
    ("pinpoint-server", env!("CARGO_BIN_EXE_pinpoint-server")),
    ("pinpoint-auth", env!("CARGO_BIN_EXE_pinpoint-auth")),
    ("pinpoint-users", env!("CARGO_BIN_EXE_pinpoint-users")),
    (
        "pinpoint-locations",
        env!("CARGO_BIN_EXE_pinpoint-locations"),
    ),
    ("pinpoint-messages", env!("CARGO_BIN_EXE_pinpoint-messages")),
    ("pinpoint-map", env!("CARGO_BIN_EXE_pinpoint-map")),
    ("pinpoint-diag", env!("CARGO_BIN_EXE_pinpoint-diag")),
    ("pinpoint-admin", env!("CARGO_BIN_EXE_pinpoint-admin")),
];

/// Lists what a response is missing. An empty list means the answer is fully covered.
fn missing_headers(path: &str, headers: &HashMap<String, String>) -> Vec<String> {
    let mut missing = Vec::new();
    for (name, expected) in SECURITY_HEADERS {
        if headers.get(*name).map(String::as_str) != Some(*expected) {
            missing.push(format!("{path}: {name} should be {expected:?}"));
        }
    }
    let private = path.starts_with("/api/");
    if private && headers.get("cache-control").map(String::as_str) != Some("no-store") {
        missing.push(format!("{path}: cache-control should be \"no-store\""));
    }
    missing
}

fn lowercase_map(headers: &HeaderMap) -> HashMap<String, String> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_string(), value.to_string()))
        })
        .collect()
}

#[tokio::test]
async fn combined_router_answers_carry_the_security_headers() {
    let mut failures = Vec::new();
    for path in PROBES {
        let app = router(AppState::new());
        let response = app
            .oneshot(Request::builder().uri(*path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        failures.extend(missing_headers(path, &lowercase_map(response.headers())));
    }
    assert!(
        failures.is_empty(),
        "combined router:\n{}",
        failures.join("\n")
    );
}

/// A started service process. It is killed when the test ends, whatever happens.
struct Service {
    child: Child,
    addr: SocketAddr,
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `exe` on a free loopback port, in memory (no `DATABASE_URL`), and waits
/// until it accepts connections. Panics if it exits or does not listen in time.
fn start(name: &str, exe: &str) -> Service {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("a free loopback port")
        .local_addr()
        .expect("the port's address")
        .port();
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    let child = Command::new(exe)
        .env("BIND_ADDR", addr.to_string())
        .env_remove("DATABASE_URL")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|error| panic!("{name} would not start: {error}"));
    let mut service = Service { child, addr };
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = service.child.try_wait().expect("the child's status") {
            panic!("{name} exited before it listened: {status}");
        }
        if TcpStream::connect(addr).is_ok() {
            return service;
        }
        assert!(
            Instant::now() < deadline,
            "{name} did not listen on {addr} within 30 seconds"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One plain HTTP/1.1 GET. Returns the status and the lowercased header names.
fn get(addr: SocketAddr, path: &str) -> (u16, HashMap<String, String>) {
    let mut stream = TcpStream::connect(addr).expect("connect to the service");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .expect("send the request");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read the answer");
    let text = String::from_utf8_lossy(&raw);
    let (head, _) = text.split_once("\r\n\r\n").expect("an HTTP response head");
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .expect("an HTTP status code");
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    (status, headers)
}

#[test]
fn every_service_binary_answers_carry_the_security_headers() {
    let mut failures = Vec::new();
    for (name, exe) in SERVICE_BINARIES {
        let service = start(name, exe);
        for path in PROBES {
            let (_status, headers) = get(service.addr, path);
            failures.extend(
                missing_headers(path, &headers)
                    .into_iter()
                    .map(|line| format!("{name} {line}")),
            );
        }
    }
    assert!(
        failures.is_empty(),
        "service binaries:\n{}",
        failures.join("\n")
    );
}
