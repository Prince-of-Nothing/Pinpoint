//! Arrival and leave notices for saved places. While the option is on and the
//! app is open, the device's own fix is checked against the saved places about
//! every half minute. Nothing is sent anywhere.

use super::PinpointAppUI;
use crate::bookmarks::BookmarkStore;
use crate::place_alerts::{Alert, WatchedPlace, DEFAULT_RADIUS_M};
use crate::platform;
use eframe::egui;
use std::time::{Duration, Instant};

/// How often the fix is checked against the saved places.
const CHECK_EVERY: Duration = Duration::from_secs(30);

impl PinpointAppUI {
    /// Called every frame. Does nothing unless the option is on.
    pub(crate) fn tick_place_alerts(&mut self, ctx: &egui::Context) {
        if !self.prefs.place_alerts {
            return;
        }
        let now = Instant::now();
        if self
            .places
            .last_check
            .is_some_and(|last| now.duration_since(last) < CHECK_EVERY)
        {
            return;
        }
        self.places.last_check = Some(now);
        ctx.request_repaint_after(CHECK_EVERY);

        let Some(fix) = platform::default_gps_provider().current_fix() else {
            return;
        };
        let places: Vec<WatchedPlace> = BookmarkStore::default_location()
            .list()
            .into_iter()
            .map(|bookmark| WatchedPlace {
                id: bookmark.id,
                name: bookmark.name,
                latitude: bookmark.latitude,
                longitude: bookmark.longitude,
                radius_m: DEFAULT_RADIUS_M,
            })
            .collect();
        let alerts = self
            .places
            .watch
            .update(&places, (fix.latitude, fix.longitude, fix.accuracy_m));
        for alert in alerts {
            let text = match alert {
                Alert::Arrived { name, .. } => format!("Arrived near {name}."),
                Alert::Left { name, .. } => format!("Left {name}."),
            };
            self.app.set_notice(Some(text));
        }
    }
}
