//! Gateway trust boundary: the bundled nginx gateway must overwrite any
//! client-supplied `X-Forwarded-For`; otherwise the per-client throttles can be
//! bypassed by rotating a spoofed header.
//!
//! nginx does not inherit server-level `proxy_set_header` directives into a
//! location that defines any of its own, so every proxied location must stay
//! free of them and inherit the complete set from the server block.

const HTTP: &str = include_str!("../docker/nginx-gateway.conf");
const HTTPS: &str = include_str!("../docker/nginx-gateway-https.conf.template");

const HEADERS: [&str; 4] = [
    "proxy_set_header Host $host;",
    "proxy_set_header X-Real-IP $remote_addr;",
    "proxy_set_header X-Forwarded-For $remote_addr;",
    "proxy_set_header X-Forwarded-Proto $pinpoint_proto;",
];

#[test]
fn gateway_overwrites_forwarded_for() {
    for (name, config) in [("http", HTTP), ("https", HTTPS)] {
        assert!(
            !config.contains("$proxy_add_x_forwarded_for"),
            "{name}: appending lets a client spoof the first hop"
        );
        let first_location = config
            .find("\n    location ")
            .unwrap_or_else(|| panic!("{name}: no location block"));
        let server_head = &config[..first_location];
        for header in HEADERS {
            assert_eq!(
                config.matches(header).count(),
                1,
                "{name}: {header} must appear exactly once"
            );
            assert!(
                server_head.contains(header),
                "{name}: {header} must be set at server level"
            );
        }
        assert!(
            !config[first_location..].contains("proxy_set_header"),
            "{name}: a location-level proxy_set_header would drop the inherited set"
        );
    }
}

#[test]
fn every_location_sends_hsts() {
    // nginx: a location that sets any add_header drops the server-level ones, so
    // HSTS set once at server level never reaches the proxied responses.
    for (name, config) in [("http", HTTP), ("https", HTTPS)] {
        for block in config.split("\n    location ").skip(1) {
            let body = block.split("\n    }").next().unwrap_or(block);
            assert!(
                body.contains("Strict-Transport-Security"),
                "{name}: location {} must set HSTS itself",
                block.lines().next().unwrap_or_default()
            );
        }
    }
}

/// The text of the `location` block whose header line is `header`, up to its closing brace.
fn location_block<'a>(config: &'a str, header: &str) -> &'a str {
    let start = config
        .find(header)
        .unwrap_or_else(|| panic!("no location block starts with {header}"));
    let rest = &config[start..];
    &rest[..rest.find("\n    }").unwrap_or(rest.len())]
}

#[test]
fn live_streams_are_not_buffered_and_have_a_read_timeout() {
    // ADR 0030: a stream reaches the client as it is sent, and the gateway waits longer than
    // the server's 20 s keep-alive comment before it gives up on a silent upstream.
    let streams: [(&str, &str, &[&str]); 2] = [
        (
            "http",
            HTTP,
            &["/api/v1/messages/stream", "/api/v1/locations/stream"],
        ),
        (
            "https",
            HTTPS,
            &["/api/v1/messages/stream", "/api/v1/locations/stream"],
        ),
    ];
    for (name, config, paths) in streams {
        for path in paths {
            let block = location_block(config, &format!("location = {path} {{"));
            assert!(
                block.contains("proxy_buffering off;"),
                "{name}: {path} must not buffer"
            );
            assert!(
                block.contains("proxy_http_version 1.1;"),
                "{name}: {path} needs HTTP/1.1 to stream chunked"
            );
            assert!(
                block.contains("proxy_read_timeout 75s;"),
                "{name}: {path} needs a read timeout above the 20 s keep-alive"
            );
        }
    }
}

#[test]
fn no_gateway_config_names_the_upstream_replica() {
    // X-Upstream would tell every client which internal replica served the request.
    for (name, config) in [("http", HTTP), ("https", HTTPS)] {
        assert!(
            !config.contains("X-Upstream"),
            "{name}: the gateway must not send X-Upstream"
        );
    }
}

#[test]
fn every_gateway_config_routes_the_messages_api() {
    // The HTTPS profile once lacked these routes, so messages calls fell through to the 404 guard.
    for (name, config) in [("http", HTTP), ("https", HTTPS)] {
        for header in [
            "location = /api/v1/messages/stream {",
            "location /api/v1/messages {",
        ] {
            assert!(config.contains(header), "{name}: no block for `{header}`");
        }
    }
}

#[test]
fn plain_http_redirect_keeps_the_public_https_port() {
    // Rendered from the template by the nginx image, so the port comes from
    // PINPOINT_HTTPS_PORT. A redirect built from $host alone drops the port.
    assert!(
        HTTPS.contains("return 301 https://$host:${PINPOINT_HTTPS_PORT}$request_uri;"),
        "the HTTP-to-HTTPS redirect must carry the public HTTPS port"
    );
}

/// The service worker precaches three browser-app files that sit under `/map/`. The map
/// service does not serve them, so each must reach the web service. Otherwise the precache
/// fails, the worker never installs, and an offline download waits forever.
#[test]
fn browser_app_files_under_map_reach_the_web_service() {
    for (name, config) in [
        ("nginx-gateway.conf", HTTP),
        ("nginx-gateway-https.conf.template", HTTPS),
    ] {
        for header in [
            "location = /map/map.js {",
            "location = /map/style.json {",
            "location ^~ /map/fixtures/ {",
        ] {
            let block = location_block(config, header);
            assert!(
                block.contains("set $web_upstream http://web:8008;")
                    && block.contains("proxy_pass $web_upstream;"),
                "{name}: `{header}` must reach the web service"
            );
            assert!(
                block.contains("limit_except GET"),
                "{name}: `{header}` must accept GET only"
            );
        }
    }
}
