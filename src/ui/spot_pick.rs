//! Choosing your own spot on the map, for computers that cannot find their position.

use super::{egui, theme, CurrentScreen, PendingAction, PinpointAppUI};
use crate::models::FriendLocation;
use crate::wifi_location;

/// Why the next map click is being taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpotPick {
    /// Put my own pin there. Nothing is sent.
    Show,
    /// Write it into a form's coordinate fields. Nothing is sent.
    Fill(Form),
}

/// What the person was doing when they were asked about Wi-Fi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wanted {
    Locate,
    Share,
    Fill(Form),
}

/// A screen with latitude and longitude fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    Emergency,
    Trips,
    Saved,
}

/// How exact a spot clicked on the map is taken to be, in metres.
const PICKED_ACCURACY_M: f64 = 50.0;

/// Desktop computers have no GPS of their own: true when nothing can supply a position.
pub(super) fn no_location_source() -> bool {
    !cfg!(any(target_os = "android", target_os = "ios"))
        && crate::platform::default_gps_provider()
            .current_position()
            .is_none()
}

impl PinpointAppUI {
    /// True when this computer can say where it is: GPS, or Wi-Fi the person allowed.
    pub(super) fn can_locate(&self) -> bool {
        !no_location_source() || (self.prefs.wifi_location && wifi_location::available())
    }

    /// True when Wi-Fi would work here but has not been allowed yet.
    pub(super) fn could_allow_wifi(&self) -> bool {
        no_location_source() && !self.prefs.wifi_location && wifi_location::available()
    }

    pub(super) fn set_wifi_location(&mut self, on: bool) {
        self.prefs.wifi_location = on;
        self.app.set_wifi_allowed(on);
        self.save_prefs();
    }

    /// Fill a form from the device: its GPS, or else Wi-Fi.
    fn fill_from_device(&mut self, form: Form, ctx: &egui::Context) {
        if let Some((lat, lon, _)) = crate::platform::default_gps_provider().current_position() {
            self.fill_form(form, lat, lon);
        } else if self.can_locate() {
            self.app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .measured_fix = None;
            self.map_view.awaiting_fix = Some(form);
            self.spawn_action(PendingAction::Locate, ctx);
        } else if self.could_allow_wifi() {
            self.map_view.wifi_prompt = Some(Wanted::Fill(form));
        } else {
            self.app.set_error(Some("No GPS position yet.".to_string()));
        }
    }

    /// Ask once before anything about nearby networks leaves the computer.
    pub(super) fn draw_wifi_prompt(&mut self, ctx: &egui::Context) {
        let Some(wanted) = self.map_view.wifi_prompt else {
            return;
        };
        let lift = if Self::is_compact(ctx) { -96.0 } else { -24.0 };
        let mut allow = false;
        egui::Area::new(egui::Id::new("wifi_location_prompt"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, lift))
            .show(ctx, |ui| {
                ui.set_max_width((ctx.screen_rect().width() - 32.0).min(420.0));
                theme::card(ui, |ui| {
                    theme::card_title(ui, "Find you using Wi-Fi?");
                    theme::caption(
                        ui,
                        "This computer has no GPS. Pinpoint can send the hardware addresses and \
                         signal strength of nearby Wi-Fi routers to beacondb.net, which answers \
                         with your position. Only when you ask. Network names are not sent.",
                    );
                    ui.horizontal_wrapped(|ui| {
                        if theme::primary_button(ui, "Allow").clicked() {
                            allow = true;
                        }
                        if wanted == Wanted::Locate
                            && ui.button("Pick on the map instead").clicked()
                        {
                            self.map_view.wifi_prompt = None;
                            self.begin_spot_pick(SpotPick::Show);
                        }
                        if ui.button("Not now").clicked() {
                            self.map_view.wifi_prompt = None;
                        }
                    });
                });
            });
        if allow {
            self.map_view.wifi_prompt = None;
            self.set_wifi_location(true);
            match wanted {
                Wanted::Locate => self.spawn_action(PendingAction::Locate, ctx),
                Wanted::Share => self.request_gps_publish(ctx),
                Wanted::Fill(form) => self.fill_from_device(form, ctx),
            }
        }
    }

    /// Go to the map and wait for a click on the person's own spot.
    pub(crate) fn begin_spot_pick(&mut self, pick: SpotPick) {
        {
            let data = self.app.data();
            let mut data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Measuring also takes map clicks, and an earlier click must not count.
            data.measure_mode = false;
            data.measure_points.clear();
            data.map_click = None;
            data.map_bookmark_click = None;
        }
        // Sheets over the map would swallow the click.
        self.shell.publish_open = false;
        self.shell.nav_open = false;
        self.shell.selected_place = None;
        self.route_planner.plan.open = false;
        self.app.set_error(None);
        self.app.set_screen(CurrentScreen::Map);
        self.map_view.pick = Some(pick);
    }

    /// Use the latest map click as the person's spot. True while a pick is in progress, so
    /// the click is not also treated as a tap on a place.
    pub(crate) fn finish_spot_pick(&mut self) -> bool {
        let Some(pick) = self.map_view.pick else {
            return false;
        };
        let point = {
            let data = self.app.data();
            let mut data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let tapped = data.map_click.take();
            tapped.or_else(|| {
                data.map_bookmark_click
                    .take()
                    .map(|(_, lat, lon)| (lat, lon))
            })
        };
        let Some((lat, lon)) = point else {
            return true;
        };
        self.map_view.pick = None;
        match pick {
            SpotPick::Fill(form) => {
                self.fill_form(form, lat, lon);
                self.app.set_screen(match form {
                    Form::Emergency => CurrentScreen::Emergency,
                    Form::Trips => CurrentScreen::Trips,
                    Form::Saved => CurrentScreen::Bookmarks,
                });
            }
            SpotPick::Show => {
                let data = self.app.data();
                let mut data = data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (user_id, user_name) = data
                    .user
                    .as_ref()
                    .map(|u| (u.id, u.full_name.clone()))
                    .unwrap_or((0, "Me".to_string()));
                data.my_location = Some(FriendLocation {
                    user_id,
                    user_name,
                    latitude: lat,
                    longitude: lon,
                    precision_level: "exact".to_string(),
                    updated_at: chrono::Utc::now().to_rfc3339(),
                    accuracy: Some(PICKED_ACCURACY_M),
                });
            }
        }
        true
    }

    /// Write a position into a form. The person still has to press its button.
    fn fill_form(&mut self, form: Form, lat: f64, lon: f64) {
        let (lat_field, lon_field) = match form {
            Form::Emergency => (&mut self.emergency.lat, &mut self.emergency.lon),
            Form::Trips => (&mut self.trips.lat, &mut self.trips.lon),
            Form::Saved => (&mut self.bookmarks.lat, &mut self.bookmarks.lon),
        };
        *lat_field = format!("{lat:.6}");
        *lon_field = format!("{lon:.6}");
    }

    /// Ways to fill a form's coordinates without typing them.
    pub(super) fn draw_position_helpers(&mut self, ui: &mut egui::Ui, form: Form) {
        // A position that arrived since the person asked for it.
        if self.map_view.awaiting_fix == Some(form) {
            let fix = self
                .app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .measured_fix
                .take();
            if let Some((lat, lon, _)) = fix {
                self.map_view.awaiting_fix = None;
                self.fill_form(form, lat, lon);
            }
        }
        // The alert goes to friends, so it takes the device's own position or
        // what is typed, never a spot chosen on the map.
        let findable = !no_location_source() || wifi_location::available();
        if findable && ui.button("Use my current position").clicked() {
            let ctx = ui.ctx().clone();
            self.fill_from_device(form, &ctx);
        }
        if form == Form::Emergency {
            if !findable {
                theme::caption(
                    ui,
                    "This computer cannot find its position. Type where you are.",
                );
            }
            return;
        }
        let pin = self
            .app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .my_location
            .as_ref()
            .map(|l| (l.latitude, l.longitude, l.updated_at.clone()));
        ui.horizontal_wrapped(|ui| {
            if let Some((lat, lon, _)) = &pin {
                if ui.button("Use my pin").clicked() {
                    self.fill_form(form, *lat, *lon);
                }
            }
            if ui.button("Pick on the map").clicked() {
                self.begin_spot_pick(SpotPick::Fill(form));
            }
        });
        // An old pin may not be where the person is now, so say how old it is.
        if let Some((_, _, updated_at)) = &pin {
            theme::caption(
                ui,
                format!(
                    "Your pin was set {}.",
                    crate::models::format_age(updated_at)
                ),
            );
        }
    }

    /// The instruction shown while a pick is in progress, with a way out.
    pub(super) fn draw_spot_pick_banner(&mut self, ctx: &egui::Context) {
        if self.app.current_screen() != CurrentScreen::Map {
            self.map_view.pick = None;
        }
        let Some(pick) = self.map_view.pick else {
            return;
        };
        let mut cancel = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        // Clear of the phone's tab bar in a narrow window.
        let lift = if Self::is_compact(ctx) { -96.0 } else { -24.0 };
        egui::Area::new(egui::Id::new("spot_pick_banner"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, lift))
            .show(ctx, |ui| {
                ui.set_max_width((ctx.screen_rect().width() - 32.0).min(420.0));
                theme::card(ui, |ui| {
                    theme::card_title(
                        ui,
                        match pick {
                            SpotPick::Fill(_) => "Click the spot on the map",
                            SpotPick::Show => "Click the map where you are",
                        },
                    );
                    theme::caption(
                        ui,
                        match pick {
                            SpotPick::Show => "Only your own pin moves. Nothing is sent.",
                            SpotPick::Fill(_) => "It fills in the form. Nothing is sent yet.",
                        },
                    );
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            self.map_view.pick = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> PinpointAppUI {
        let backend =
            crate::backend::build_default_backend("http://127.0.0.1:9").expect("loopback");
        // Screenshot mode: no saved session is restored and nothing is drawn.
        PinpointAppUI::new(backend, Some("unused.png".to_string()))
    }

    #[test]
    fn a_click_while_picking_places_my_own_pin() {
        let mut app = app();
        app.begin_spot_pick(SpotPick::Show);
        app.app.data().lock().unwrap().map_click = Some((47.02, 28.83));
        app.handle_map_click(&egui::Context::default());

        let data = app.app.data();
        let data = data.lock().unwrap();
        let me = data.my_location.as_ref().expect("a pin");
        assert_eq!((me.latitude, me.longitude), (47.02, 28.83));
        assert!(app.map_view.pick.is_none(), "one click ends the pick");
    }

    #[test]
    fn a_click_picked_for_a_form_fills_it_and_returns_without_moving_my_pin() {
        let mut app = app();
        app.app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .my_location = None;
        app.begin_spot_pick(SpotPick::Fill(Form::Trips));
        app.app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map_click = Some((51.5, -0.125));
        assert!(app.finish_spot_pick());
        assert_eq!(app.trips.lat, "51.500000");
        assert_eq!(app.trips.lon, "-0.125000");
        assert_eq!(app.app.current_screen(), CurrentScreen::Trips);
        assert!(app
            .app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .my_location
            .is_none());
    }

    #[test]
    fn nothing_is_looked_up_by_wifi_before_it_is_allowed() {
        let mut app = app();
        // Not the saved choice on this computer, and nothing is saved here.
        app.prefs.wifi_location = false;
        app.app.set_wifi_allowed(false);
        if !no_location_source() {
            return; // This machine has a configured GPS fix.
        }
        let ctx = egui::Context::default();
        app.request_gps_publish(&ctx);
        if wifi_location::available() {
            assert_eq!(app.map_view.wifi_prompt, Some(Wanted::Share));
            let _ = ctx.run(Default::default(), |ctx| app.draw_wifi_prompt(ctx));
            assert!(
                !app.prefs.wifi_location,
                "drawing the question allows nothing"
            );
        }
        let outcome = app.rt.block_on(app.app.locate_me(|| {}));
        assert_eq!(outcome, crate::app::LocateOutcome::NoFix);
    }
}
