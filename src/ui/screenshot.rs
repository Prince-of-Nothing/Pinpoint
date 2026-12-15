//! Screenshot mode: seeds example data so a --screenshot run renders a deterministic map without a backend.

use super::{route, CurrentScreen, PinpointAppUI};

impl PinpointAppUI {
    /// Give `--screenshot` a deterministic native map instead of the login
    /// screen. Uses example data only; no session or backend call.
    pub(super) fn seed_screenshot_state(&mut self) {
        // A screenshot artifact should show real tiles when the local backend
        // is reachable; `main` still sets offline mode for normal launches.
        // PINPOINT_SCREENSHOT_THEME names the theme to capture; light by default.
        self.prefs.theme =
            std::env::var("PINPOINT_SCREENSHOT_THEME").unwrap_or_else(|_| "light".into());
        // Evidence hook: show what a new user sees, signed out (optionally on the sign-in screen).
        if let Ok(screen) = std::env::var("PINPOINT_SCREENSHOT_SIGNED_OUT") {
            if screen == "login" {
                self.app.set_screen(CurrentScreen::Login);
            }
            self.set_offline_mode(true);
            return;
        }
        self.set_offline_mode(false);
        let now = chrono::Utc::now().to_rfc3339();
        let data = self.app.data();
        let mut data = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        data.user = Some(crate::models::User {
            id: 1,
            username: "demo-user".into(),
            account_nonce: String::new(),
            email: "demo@example.invalid".into(),
            full_name: "Demo User".into(),
            role: "resident".into(),
            is_active: true,
            must_change_password: false,
            password_hash: None,
            totp_secret: None,
            mfa_enabled: false,
            mfa_last_step: 0,
            failed_login_attempts: 0,
            locked_until: None,
            auth_method: "email".into(),
            public_key: None,
            recovery_code_hash: None,
            identity_subject: None,
            admin_reset_pending: false,
        });
        data.locations = vec![
            crate::models::FriendLocation {
                user_id: 2,
                user_name: "Sam".into(),
                latitude: 47.0245,
                longitude: 28.8322,
                precision_level: "exact".into(),
                updated_at: now.clone(),
                accuracy: Some(10.0),
            },
            crate::models::FriendLocation {
                user_id: 3,
                user_name: "Mira".into(),
                latitude: 47.0055,
                longitude: 28.8500,
                precision_level: "approximate".into(),
                updated_at: now,
                accuracy: Some(800.0),
            },
        ];
        data.my_location = Some(crate::models::FriendLocation {
            user_id: 1,
            user_name: "Demo User".into(),
            latitude: 47.0105,
            longitude: 28.8638,
            precision_level: "exact".into(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            accuracy: Some(8.0),
        });
        data.map_center_lat = 47.0105;
        data.map_center_lon = 28.8638;
        data.map_zoom = 13;
        // Evidence hook: open the drawer for the wide/narrow screenshots.
        if std::env::var("PINPOINT_SCREENSHOT_DRAWER").is_ok() {
            self.shell.nav_open = true;
        }
        if std::env::var("PINPOINT_SCREENSHOT_ROUTE").is_ok() {
            self.route_planner.plan.origin =
                Some(route::RoutePoint::new(47.0245, 28.8322, "Sam (start)"));
            self.route_planner.plan.destination = Some(route::RoutePoint::new(
                47.0055,
                28.8500,
                "Mira (destination)",
            ));
            self.route_planner.plan.routes = vec![crate::osm::Route {
                points: vec![
                    (47.0245, 28.8322),
                    (47.0180, 28.8420),
                    (47.0110, 28.8460),
                    (47.0055, 28.8500),
                ],
                distance_m: 2800.0,
                duration_s: 480.0,
                steps: vec![
                    crate::osm::RouteStep {
                        text: "Head south-east on Bulevardul Grigore Vieru".into(),
                        distance_m: Some(600.0),
                        duration_s: Some(110.0),
                        location: None,
                    },
                    crate::osm::RouteStep {
                        text: "Continue on Strada București".into(),
                        distance_m: Some(1200.0),
                        duration_s: Some(190.0),
                        location: None,
                    },
                    crate::osm::RouteStep {
                        text: "Arrive at Mira's pin".into(),
                        distance_m: Some(1000.0),
                        duration_s: Some(180.0),
                        location: None,
                    },
                ],
                summary: "Bulevardul Grigore Vieru".into(),
                legs: vec![crate::osm::RouteLeg {
                    distance_m: 2800.0,
                    duration_s: 480.0,
                }],
            }];
            self.route_planner.plan.selected = 0;
            self.route_planner.plan.open = true;
            self.route_planner.plan.apply_selected(&mut data);
        }
        drop(data);
        self.app.set_screen(CurrentScreen::Map);
        // Evidence hook: seeded screenshots can target About.
        if std::env::var("PINPOINT_SCREENSHOT_SCREEN").as_deref() == Ok("about") {
            self.app.set_screen(CurrentScreen::About);
        }
    }
}
