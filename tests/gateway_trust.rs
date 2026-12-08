//! The gateway must take forwarded client addresses from the Caddy edge only. Trusting the
//! whole Docker bridge range let a client that reached the gateway directly choose its
//! address in X-Forwarded-For and so skip the login rate limit. These checks keep the
//! three deployment files in step: the trusted address, the fixed address Caddy gets in
//! the compose network, and Caddy's replacement of the forwarded header.

use std::fs;
use std::path::Path;

const EDGE: &str = "10.66.44.10";

fn read(relative: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

#[test]
fn the_gateway_trusts_only_the_caddy_address() {
    let nginx = read("docker/nginx-gateway.conf");
    assert!(
        nginx.contains(&format!("set_real_ip_from {EDGE};")),
        "the gateway must trust the Caddy address"
    );
    let trusted: Vec<String> = nginx
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("set_real_ip_from"))
        .map(str::to_string)
        .collect();
    assert_eq!(
        trusted,
        vec![format!("set_real_ip_from {EDGE};")],
        "no other address or range may be trusted for X-Forwarded-For"
    );
}

#[test]
fn caddy_has_the_fixed_address_on_a_fixed_subnet() {
    let compose = read("docker-compose.yml");
    assert!(
        compose.contains("subnet: 10.66.44.0/24"),
        "pinpoint-net must have the fixed subnet"
    );
    assert!(
        compose.contains(&format!("ipv4_address: {EDGE}")),
        "caddy must have the trusted address"
    );
}

#[test]
fn the_edge_replaces_the_forwarded_header() {
    let caddy = read("docker/Caddyfile");
    assert!(
        caddy.contains("header_up X-Forwarded-For {remote_host}"),
        "caddy must replace any X-Forwarded-For the visitor sent, not append to it"
    );
}
