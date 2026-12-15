//! Finding this computer's position from the Wi-Fi routers around it, for
//! computers without GPS. It runs only after the person allows it and only when
//! they ask where they are; never per frame and never in the background.
//! See `docs/PRIVACY.md` and ADR 0029.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const ENDPOINT: &str = "https://api.beacondb.net/v1/geolocate";
/// The service needs two routers, so that one router cannot be looked up.
const MIN_NETWORKS: usize = 2;
/// A vaguer answer than this is not worth showing to a friend.
const MAX_ACCURACY_M: f64 = 2_000.0;
/// How long an answer is reused while the same routers are in view.
const REUSE_FOR: Duration = Duration::from_secs(120);

/// Latitude, longitude and accuracy in metres.
pub type Fix = (f64, f64, f64);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Router {
    address: String,
    signal_dbm: i32,
}

/// The last answer and the routers it was worked out from.
static LAST: Mutex<Option<(Vec<String>, Instant, Fix)>> = Mutex::new(None);

/// Whether this computer can list Wi-Fi routers (Linux with NetworkManager).
pub fn available() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        cfg!(target_os = "linux")
            && std::env::var_os("PATH")
                .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join("nmcli").is_file()))
    })
}

/// Ask where this computer is. The error is a sentence for the person.
pub async fn locate() -> Result<Fix, &'static str> {
    let routers = tokio::task::spawn_blocking(scan)
        .await
        .ok()
        .flatten()
        .ok_or("Could not look for Wi-Fi networks. Check that Wi-Fi is on.")?;
    let addresses: Vec<String> = routers.iter().map(|r| r.address.clone()).collect();
    if let Some((seen, when, fix)) = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        if when.elapsed() < REUSE_FOR && mostly_the_same(seen, &addresses) {
            return Ok(*fix);
        }
    }
    let fix = look_up(ENDPOINT, &routers).await?;
    *LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((addresses, Instant::now(), fix));
    Ok(fix)
}

/// At least half of the routers in view now were in view last time.
fn mostly_the_same(before: &[String], now: &[String]) -> bool {
    let kept = now.iter().filter(|a| before.contains(a)).count();
    !now.is_empty() && kept * 2 >= now.len()
}

fn scan() -> Option<Vec<Router>> {
    let output = std::process::Command::new("nmcli")
        .args(["-t", "-f", "BSSID,SIGNAL,SSID", "device", "wifi", "list"])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| parse_scan(&String::from_utf8_lossy(&output.stdout)))
}

/// Split one line of `nmcli -t` output, where `\:` is a colon inside a field.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ':' => out.push(String::new()),
            '\\' => out
                .last_mut()
                .into_iter()
                .for_each(|f| f.extend(chars.next())),
            other => out.last_mut().into_iter().for_each(|f| f.push(other)),
        }
    }
    out
}

/// The routers worth sending. Left out: hidden networks, networks whose owner
/// opted out (`_nomap`), and made-up addresses such as phone hotspots, which
/// move around.
fn parse_scan(output: &str) -> Vec<Router> {
    output
        .lines()
        .filter_map(|line| {
            let fields = fields(line);
            let [address, signal, name] = fields.as_slice() else {
                return None;
            };
            let first = u8::from_str_radix(address.get(..2)?, 16).ok()?;
            let quality: i32 = signal.parse().ok()?;
            if address.len() != 17
                || first & 0b11 != 0
                || name.is_empty()
                || name.ends_with("_nomap")
            {
                return None;
            }
            Some(Router {
                address: address.to_ascii_lowercase(),
                // NetworkManager gives 0-100; the service wants dBm.
                signal_dbm: quality.clamp(0, 100) / 2 - 100,
            })
        })
        .collect()
}

/// What is sent: router addresses and signal strength. No network names, and no
/// fallback to guessing from the internet address.
fn request_body(routers: &[Router]) -> Value {
    json!({
        "considerIp": false,
        "fallbacks": { "ipf": false, "lacf": false },
        "wifiAccessPoints": routers
            .iter()
            .map(|r| json!({ "macAddress": r.address, "signalStrength": r.signal_dbm }))
            .collect::<Vec<_>>(),
    })
}

fn parse_reply(reply: &Value) -> Option<Fix> {
    // A "fallback" answer is a guess from something other than the routers.
    if reply.get("fallback").is_some() {
        return None;
    }
    let lat = reply.pointer("/location/lat")?.as_f64()?;
    let lon = reply.pointer("/location/lng")?.as_f64()?;
    let accuracy = reply.get("accuracy")?.as_f64()?;
    ((-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
        && accuracy > 0.0
        && accuracy <= MAX_ACCURACY_M)
        .then_some((lat, lon, accuracy))
}

async fn look_up(endpoint: &str, routers: &[Router]) -> Result<Fix, &'static str> {
    const UNKNOWN: &str = "The Wi-Fi location service does not know this area yet.";
    const UNREACHABLE: &str = "Could not reach the Wi-Fi location service.";
    if routers.len() < MIN_NETWORKS {
        return Err("Not enough Wi-Fi networks nearby to find you.");
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("Pinpoint/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| UNREACHABLE)?;
    let response = client
        .post(endpoint)
        .json(&request_body(routers))
        .send()
        .await
        .map_err(|_| UNREACHABLE)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(UNKNOWN);
    }
    if !response.status().is_success() {
        return Err(UNREACHABLE);
    }
    let reply: Value = response.json().await.map_err(|_| UNREACHABLE)?;
    parse_reply(&reply).ok_or(UNKNOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCAN: &str = "00\\:11\\:22\\:33\\:44\\:55:80:Home\\: upstairs\n\
                        0C\\:11\\:22\\:33\\:44\\:66:40:Cafe\n\
                        00\\:11\\:22\\:33\\:44\\:77:90:Private_nomap\n\
                        02\\:11\\:22\\:33\\:44\\:88:90:Phone hotspot\n\
                        00\\:11\\:22\\:33\\:44\\:99:90:\n\
                        garbage\n";

    #[test]
    fn only_fixed_routers_that_did_not_opt_out_are_sent_without_their_names() {
        let routers = parse_scan(SCAN);
        let addresses: Vec<&str> = routers.iter().map(|r| r.address.as_str()).collect();
        assert_eq!(addresses, ["00:11:22:33:44:55", "0c:11:22:33:44:66"]);
        assert_eq!(routers[0].signal_dbm, -60);
        let body = request_body(&routers);
        assert_eq!(body["considerIp"], false);
        assert_eq!(body["fallbacks"]["ipf"], false);
        let sent = body.to_string();
        assert!(!sent.contains("Home") && !sent.contains("Cafe"));
    }

    #[test]
    fn vague_guessed_or_impossible_answers_are_refused() {
        let good = json!({"location": {"lat": 47.0, "lng": 28.8}, "accuracy": 60.0});
        assert_eq!(parse_reply(&good), Some((47.0, 28.8, 60.0)));
        let mut guessed = good.clone();
        guessed["fallback"] = json!("ipf");
        assert_eq!(parse_reply(&guessed), None);
        let mut vague = good.clone();
        vague["accuracy"] = json!(25_000.0);
        assert_eq!(parse_reply(&vague), None);
        let mut impossible = good;
        impossible["location"]["lat"] = json!(91.0);
        assert_eq!(parse_reply(&impossible), None);
    }

    #[test]
    fn a_cached_answer_is_only_reused_among_the_same_routers() {
        let a = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(mostly_the_same(&a(&["1", "2"]), &a(&["1", "3"])));
        assert!(!mostly_the_same(&a(&["1", "2"]), &a(&["3", "4", "1"])));
        assert!(!mostly_the_same(&a(&["1"]), &a(&[])));
    }

    #[tokio::test]
    async fn the_answer_of_a_local_stand_in_service_is_read() {
        use axum::{routing::post, Json, Router as Routes};
        let routes = Routes::new().route(
            "/",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["wifiAccessPoints"].as_array().map(Vec::len), Some(2));
                Json(json!({"location": {"lat": 1.5, "lng": 2.5}, "accuracy": 40.0}))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("loopback");
        let url = format!("http://{}/", listener.local_addr().expect("address"));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        let routers = parse_scan(SCAN);
        assert_eq!(look_up(&url, &routers).await, Ok((1.5, 2.5, 40.0)));
        assert!(look_up(&url, &routers[..1]).await.is_err());
    }
}
