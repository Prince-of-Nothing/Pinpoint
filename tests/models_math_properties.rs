//! Property checks for the distance, bearing, compass and freshness maths in `models.rs`.
//! The inputs come from a fixed-seed generator, so a failure reproduces on every run.

use chrono::DateTime;
use pinpoint_desktop::models::{
    age_secs, bearing_deg, compass_label, format_distance, freshness_state, haversine_m,
    path_length_m,
};

const EARTH_RADIUS_M: f64 = 6_371_000.0;
const HALF_CIRCUMFERENCE_M: f64 = std::f64::consts::PI * EARTH_RADIUS_M;
const SAMPLES: usize = 2_000;
const NOW: i64 = 1_800_000_000;

/// xorshift64*: a small fixed-seed generator, so the test needs no extra crate.
struct Rng(u64);

impl Rng {
    fn new() -> Self {
        Rng(0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value in `[lo, hi)`.
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        let unit = (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        lo + unit * (hi - lo)
    }

    /// A `(lat, lon)` pair anywhere on the globe.
    fn point(&mut self) -> (f64, f64) {
        (self.between(-90.0, 90.0), self.between(-180.0, 180.0))
    }
}

fn rfc3339(unix: i64) -> String {
    DateTime::from_timestamp(unix, 0)
        .expect("a representable timestamp")
        .to_rfc3339()
}

#[test]
fn haversine_is_symmetric_finite_zero_on_itself_and_within_half_the_globe() {
    let mut rng = Rng::new();
    for _ in 0..SAMPLES {
        let (a, b) = (rng.point(), rng.point());
        let ab = haversine_m(a.0, a.1, b.0, b.1);
        let ba = haversine_m(b.0, b.1, a.0, a.1);
        assert!(ab.is_finite(), "{a:?} -> {b:?} gave {ab}");
        assert!((ab - ba).abs() < 1e-6, "{a:?} <-> {b:?}: {ab} vs {ba}");
        assert!(
            (0.0..=HALF_CIRCUMFERENCE_M + 1e-6).contains(&ab),
            "{a:?} -> {b:?} is {ab} m"
        );
        assert!(
            haversine_m(a.0, a.1, a.0, a.1).abs() < 1e-6,
            "{a:?} is not zero from itself"
        );
    }
}

#[test]
fn a_detour_through_a_third_point_is_never_shorter_than_the_direct_line() {
    let mut rng = Rng::new();
    for _ in 0..SAMPLES {
        let (a, b, c) = (rng.point(), rng.point(), rng.point());
        let ac = haversine_m(a.0, a.1, c.0, c.1);
        let ab = haversine_m(a.0, a.1, b.0, b.1);
        let bc = haversine_m(b.0, b.1, c.0, c.1);
        assert!(
            ac <= ab + bc + 1e-3,
            "{a:?} {b:?} {c:?}: direct {ac} m, detour {} m",
            ab + bc
        );
    }
}

#[test]
fn antipodal_points_are_finite_and_half_the_globe_apart() {
    // Antipodal pairs push the haversine term to its limit, where rounding can
    // push it past 1 and turn the answer into NaN.
    let mut rng = Rng::new();
    for _ in 0..SAMPLES {
        let (lat, lon) = rng.point();
        let far_lon = if lon <= 0.0 { lon + 180.0 } else { lon - 180.0 };
        let d = haversine_m(lat, lon, -lat, far_lon);
        assert!(d.is_finite(), "antipode of ({lat}, {lon}) gave {d}");
        assert!(
            (d - HALF_CIRCUMFERENCE_M).abs() < 1.0,
            "antipode of ({lat}, {lon}) is {d} m"
        );
    }
}

#[test]
fn bearing_is_in_0_to_360_and_the_compass_names_its_sector() {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let mut rng = Rng::new();
    for _ in 0..SAMPLES {
        let (a, b) = (rng.point(), rng.point());
        let bearing = bearing_deg(a.0, a.1, b.0, b.1);
        assert!(
            (0.0..360.0).contains(&bearing),
            "{a:?} -> {b:?}: bearing {bearing}"
        );
        // Sector i covers [45i - 22.5, 45i + 22.5), so north wraps past 0.
        let sector = (((bearing + 22.5) / 45.0).floor() as usize) % 8;
        assert_eq!(compass_label(bearing), NAMES[sector], "bearing {bearing}");
    }
}

#[test]
fn a_path_is_the_sum_of_its_legs_and_at_least_the_straight_line() {
    let mut rng = Rng::new();
    for _ in 0..(SAMPLES / 10) {
        let count = 2 + (rng.next_u64() % 8) as usize;
        let points: Vec<(f64, f64)> = (0..count).map(|_| rng.point()).collect();
        let legs: f64 = points
            .windows(2)
            .map(|p| haversine_m(p[0].0, p[0].1, p[1].0, p[1].1))
            .sum();
        let total = path_length_m(&points);
        assert!((total - legs).abs() < 1e-6, "{points:?}: {total} vs {legs}");
        let (first, last) = (points[0], points[count - 1]);
        let straight = haversine_m(first.0, first.1, last.0, last.1);
        assert!(
            total + 1e-3 >= straight,
            "{points:?}: path {total} m is shorter than the line {straight} m"
        );
    }
}

#[test]
fn distances_never_print_a_sign_or_a_non_number() {
    let mut rng = Rng::new();
    for _ in 0..SAMPLES {
        // Negative input is clamped to zero, so it must never show a minus sign.
        let metres = rng.between(-50_000.0, 25_000_000.0);
        for metric in [true, false] {
            let text = format_distance(metres, metric);
            assert!(
                !text.contains('-') && !text.contains("NaN") && !text.contains("inf"),
                "{metres} m (metric: {metric}) printed {text:?}"
            );
        }
    }
}

#[test]
fn freshness_only_gets_staler_as_the_fix_ages() {
    fn rank(state: &str) -> u8 {
        match state {
            "live" => 0,
            "fresh" => 1,
            "stale" => 2,
            "dead" => 3,
            other => panic!("a fix of a known age was called {other:?}"),
        }
    }
    let mut rng = Rng::new();
    let mut ages: Vec<i64> = (0..SAMPLES)
        .map(|_| rng.between(0.0, 200_000.0) as i64)
        .collect();
    ages.sort_unstable();
    let mut previous = 0;
    for age in ages {
        let current = rank(freshness_state(&rfc3339(NOW - age), NOW));
        assert!(
            current >= previous,
            "a {age} s old fix went from rank {previous} back to {current}"
        );
        previous = current;
    }
}

#[test]
fn a_fix_from_the_future_or_a_garbled_time_is_unknown_and_never_live() {
    assert_eq!(freshness_state(&rfc3339(NOW), NOW), "live");
    assert_eq!(freshness_state(&rfc3339(NOW + 1), NOW), "unknown");
    assert_eq!(age_secs(&rfc3339(NOW + 1), NOW), None);
    assert_eq!(freshness_state("not a time", NOW), "unknown");
    assert_eq!(freshness_state("", NOW), "unknown");
}
