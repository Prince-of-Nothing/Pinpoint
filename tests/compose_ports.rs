//! Compose exposure: only the edge may publish a host port. The gateway binds to
//! loopback and the optional `public` profile adds Caddy. Postgres, diagnostics
//! and admin stay on the internal network, so nothing on the host reaches them
//! around the gateway's TLS, headers and rate limits. Native development opts
//! Postgres back in through `docker-compose.dev-db.yml`.

const COMPOSE: &str = include_str!("../docker-compose.yml");

#[test]
fn only_the_gateway_and_caddy_publish_host_ports() {
    let mut service = String::new();
    let mut publishing = Vec::new();
    for line in COMPOSE.lines() {
        // Service names sit two spaces in, directly under `services:`.
        if let Some(name) = line
            .strip_prefix("  ")
            .and_then(|rest| rest.strip_suffix(':'))
        {
            if !name.starts_with(' ') && !name.starts_with('#') {
                service = name.to_string();
            }
        }
        if line == "    ports:" {
            publishing.push(service.clone());
        }
    }
    publishing.sort();
    assert_eq!(publishing, ["caddy", "gateway"]);
}

#[test]
fn database_and_service_passwords_have_no_default() {
    for needle in ["PWD:-", "PASSWORD:-"] {
        assert!(
            !COMPOSE.contains(needle),
            "docker-compose.yml must not fall back to a default for {needle}"
        );
    }
}

const ENV_EXAMPLE: &str = include_str!("../.env.example");
const OVERLAYS: [(&str, &str); 6] = [
    ("docker-compose.yml", include_str!("../docker-compose.yml")),
    (
        "docker-compose.dev-db.yml",
        include_str!("../docker-compose.dev-db.yml"),
    ),
    (
        "docker-compose.geo.yml",
        include_str!("../docker-compose.geo.yml"),
    ),
    (
        "docker-compose.ha.yml",
        include_str!("../docker-compose.ha.yml"),
    ),
    (
        "docker-compose.https.yml",
        include_str!("../docker-compose.https.yml"),
    ),
    (
        "docker-compose.packs.yml",
        include_str!("../docker-compose.packs.yml"),
    ),
];

#[test]
fn every_required_variable_is_in_env_example() {
    // `${NAME:?message}` makes compose refuse to start without NAME, so each one
    // needs a line in .env.example that an operator can fill in.
    for (file, text) in OVERLAYS {
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            rest = &rest[start + 2..];
            let Some(end) = rest.find(":?") else { break };
            let name = &rest[..end];
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            {
                let documented = ENV_EXAMPLE
                    .lines()
                    .any(|line| line.starts_with(&format!("{name}=")));
                assert!(
                    documented,
                    "{file} requires {name}, which .env.example does not list"
                );
            }
        }
    }
}
