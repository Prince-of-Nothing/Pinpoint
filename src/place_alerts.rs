//! Arrival and leave alerts for saved places, worked out on the device.
//!
//! Nothing here touches the network. The caller gives the saved places and the
//! current fix; this module says which places were just entered or left. A
//! place is entered when a fix falls inside its radius, and left only when a fix
//! falls past the radius plus [`LEAVE_MARGIN_M`], so GPS jitter at the edge does
//! not announce a leave and an arrival on every fix. The first fix only sets the
//! starting state: opening the app inside a place is not an arrival.

use crate::tracks::haversine_m;
use std::collections::HashSet;

/// Radius used for a saved place that has none of its own.
pub const DEFAULT_RADIUS_M: f64 = 100.0;
/// Smallest radius a place may have; smaller ones are lost in GPS noise.
pub const MIN_RADIUS_M: f64 = 25.0;
/// Largest radius a place may have.
pub const MAX_RADIUS_M: f64 = 2_000.0;
/// A fix less accurate than this says nothing about where the user is.
pub const MAX_ACCURACY_M: f64 = 100.0;
/// How far past the radius a fix must be before a place counts as left.
pub const LEAVE_MARGIN_M: f64 = 50.0;

/// A saved place to watch.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchedPlace {
    pub id: String,
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: f64,
}

/// A change of state worth telling the user about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
    Arrived { id: String, name: String },
    Left { id: String, name: String },
}

/// Remembers which watched places the user is inside, between fixes.
#[derive(Debug, Default)]
pub struct PlaceWatch {
    inside: HashSet<String>,
    started: bool,
}

impl PlaceWatch {
    /// Feeds one fix and returns the alerts it causes. A fix that is invalid or
    /// too inaccurate changes nothing.
    pub fn update(&mut self, places: &[WatchedPlace], fix: (f64, f64, f64)) -> Vec<Alert> {
        let (latitude, longitude, accuracy_m) = fix;
        if !crate::tracks::valid_coordinate(latitude, longitude)
            || !accuracy_m.is_finite()
            || accuracy_m > MAX_ACCURACY_M
        {
            return Vec::new();
        }
        let first = !self.started;
        self.started = true;
        // A place that was deleted is forgotten without an alert.
        self.inside
            .retain(|id| places.iter().any(|place| &place.id == id));

        let mut alerts = Vec::new();
        for place in places {
            let radius = if place.radius_m.is_finite() {
                place.radius_m.clamp(MIN_RADIUS_M, MAX_RADIUS_M)
            } else {
                DEFAULT_RADIUS_M
            };
            let distance = haversine_m(latitude, longitude, place.latitude, place.longitude);
            let was_inside = self.inside.contains(&place.id);
            if was_inside {
                if distance > radius + LEAVE_MARGIN_M {
                    self.inside.remove(&place.id);
                    if !first {
                        alerts.push(Alert::Left {
                            id: place.id.clone(),
                            name: place.name.clone(),
                        });
                    }
                }
            } else if distance <= radius {
                self.inside.insert(place.id.clone());
                if !first {
                    alerts.push(Alert::Arrived {
                        id: place.id.clone(),
                        name: place.name.clone(),
                    });
                }
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Degrees of latitude for a distance in metres (about 111 km per degree).
    fn lat_offset(metres: f64) -> f64 {
        metres / 111_195.0
    }

    fn cafe(radius_m: f64) -> WatchedPlace {
        WatchedPlace {
            id: "cafe".to_string(),
            name: "Cafe".to_string(),
            latitude: 47.0,
            longitude: 28.0,
            radius_m,
        }
    }

    fn fix_at(metres_north: f64) -> (f64, f64, f64) {
        (47.0 + lat_offset(metres_north), 28.0, 5.0)
    }

    #[test]
    fn arrival_is_announced_once_on_entering() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        assert!(
            watch.update(&places, fix_at(500.0)).is_empty(),
            "first fix is silent"
        );
        let arrive = watch.update(&places, fix_at(50.0));
        assert_eq!(
            arrive,
            vec![Alert::Arrived {
                id: "cafe".into(),
                name: "Cafe".into()
            }]
        );
        assert!(
            watch.update(&places, fix_at(40.0)).is_empty(),
            "no repeat while inside"
        );
    }

    #[test]
    fn leaving_needs_a_fix_past_the_margin() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        watch.update(&places, fix_at(500.0));
        watch.update(&places, fix_at(20.0));
        // Between the radius (100 m) and the margin (150 m): still inside.
        assert!(
            watch.update(&places, fix_at(130.0)).is_empty(),
            "jitter at the edge"
        );
        assert!(watch.update(&places, fix_at(140.0)).is_empty());
        let left = watch.update(&places, fix_at(200.0));
        assert_eq!(
            left,
            vec![Alert::Left {
                id: "cafe".into(),
                name: "Cafe".into()
            }]
        );
        assert!(
            watch.update(&places, fix_at(220.0)).is_empty(),
            "no repeat once outside"
        );
    }

    #[test]
    fn opening_the_app_inside_a_place_is_not_an_arrival() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        assert!(watch.update(&places, fix_at(10.0)).is_empty());
        // Still inside, so a later leave is announced.
        let left = watch.update(&places, fix_at(400.0));
        assert_eq!(
            left,
            vec![Alert::Left {
                id: "cafe".into(),
                name: "Cafe".into()
            }]
        );
    }

    #[test]
    fn an_inaccurate_fix_changes_nothing() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        watch.update(&places, fix_at(500.0));
        let noisy = (47.0 + lat_offset(10.0), 28.0, 250.0);
        assert!(watch.update(&places, noisy).is_empty());
        // The accurate fix that follows still produces the arrival.
        assert_eq!(watch.update(&places, fix_at(10.0)).len(), 1);
    }

    #[test]
    fn invalid_coordinates_are_ignored() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        assert!(watch.update(&places, (f64::NAN, 28.0, 5.0)).is_empty());
        assert!(watch.update(&places, (95.0, 28.0, 5.0)).is_empty());
        assert!(!watch.started, "invalid fixes do not start the watch");
    }

    #[test]
    fn radius_is_clamped_to_a_sensible_range() {
        let mut watch = PlaceWatch::default();
        let tiny = [cafe(1.0)];
        watch.update(&tiny, fix_at(500.0));
        // 1 m radius clamps to 25 m, so 40 m away is not inside.
        assert!(watch.update(&tiny, fix_at(40.0)).is_empty());
        assert_eq!(watch.update(&tiny, fix_at(10.0)).len(), 1);
    }

    #[test]
    fn only_the_place_entered_alerts() {
        let mut watch = PlaceWatch::default();
        let mut far = cafe(100.0);
        far.id = "far".into();
        far.name = "Far".into();
        far.latitude = 47.5;
        let places = [cafe(100.0), far];
        watch.update(&places, fix_at(500.0));
        let alerts = watch.update(&places, fix_at(10.0));
        assert_eq!(alerts.len(), 1);
        assert!(matches!(&alerts[0], Alert::Arrived { id, .. } if id == "cafe"));
    }

    #[test]
    fn a_deleted_place_is_forgotten_silently() {
        let mut watch = PlaceWatch::default();
        let places = [cafe(100.0)];
        watch.update(&places, fix_at(500.0));
        watch.update(&places, fix_at(10.0));
        assert!(watch.update(&[], fix_at(10.0)).is_empty());
        // Added back later, the place is entered again and announced.
        assert_eq!(watch.update(&places, fix_at(500.0)), Vec::new());
        assert_eq!(watch.update(&places, fix_at(10.0)).len(), 1);
    }
}
