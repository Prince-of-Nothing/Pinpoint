//! Profile and settings screen (incl. MFA)
use super::theme;
use super::{PendingAction, PinpointAppUI};
use eframe::egui::{self, RichText};
use std::sync::Arc;

impl PinpointAppUI {
    /// Theme, font, text size and the free band round the window.
    fn draw_appearance_settings(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.label(RichText::new("Theme").strong());
        ui.horizontal_wrapped(|ui| {
            for option in &theme::THEMES {
                if ui
                    .selectable_label(self.prefs.theme_id() == option.id, option.name)
                    .clicked()
                {
                    self.prefs.theme = option.id.to_string();
                    // Kept in step for an older version reading the same file.
                    self.prefs.light_theme = theme::is_light_palette(option.palette);
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Font").strong());
        ui.horizontal_wrapped(|ui| {
            for (id, name) in super::fonts::FONTS {
                if ui.selectable_label(self.prefs.font == id, name).clicked() {
                    self.prefs.font = id.to_string();
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Text and button size").strong());
        ui.horizontal_wrapped(|ui| {
            for (percent, name) in [
                (90, "Small"),
                (100, "Normal"),
                (115, "Large"),
                (130, "Extra large"),
            ] {
                if ui
                    .selectable_label(self.prefs.text_size == percent, name)
                    .clicked()
                {
                    self.prefs.text_size = percent;
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Free space at the screen edges").strong());
        ui.horizontal_wrapped(|ui| {
            for permille in super::layout::EDGE_CHOICES {
                if ui
                    .selectable_label(
                        self.prefs.edge_permille == permille,
                        super::layout::edge_label(permille),
                    )
                    .clicked()
                {
                    self.prefs.edge_permille = permille;
                    changed = true;
                }
            }
        });
        if changed {
            self.save_prefs();
            ui.ctx().request_repaint();
        }
    }

    /// Backend URL editor shared by Settings and the sign-in screen.
    pub fn draw_server_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("Current: {}", self.app.backend_url()));
        theme::labelled_field(ui, "Server address", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.server.url_input)
                    .margin(crate::ui::theme::FIELD_MARGIN)
                    .hint_text("https://pinpoint-uj4y.onrender.com")
                    .char_limit(2048)
                    .desired_width(300.0),
            )
        });
        ui.horizontal_wrapped(|ui| {
            if theme::primary_button(ui, "Save & reconnect").clicked() {
                let url = self.server.url_input.clone();
                match self.switch_backend(&url) {
                    Ok(()) => self
                        .app
                        .set_notice(Some(format!("Connected to {}", self.app.backend_url()))),
                    Err(error) => self.server.error = Some(error),
                }
            }
            if ui.button("Reset to default").clicked() {
                match self.switch_backend("") {
                    Ok(()) => self
                        .app
                        .set_notice(Some(format!("Connected to {}", self.app.backend_url()))),
                    Err(error) => self.server.error = Some(error),
                }
            }
        });
        if let Some(error) = &self.server.error {
            ui.colored_label(theme::danger_col(), error);
        }
        ui.label(
            RichText::new(
                "HTTPS is required for any server except localhost. Changing the server signs you out.",
            )
            .size(crate::ui::tokens::type_scale::CAPTION)
            .color(theme::muted_col()),
        );
    }

    pub fn draw_profile_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("profile_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_profile_body(ui, ctx));
    }

    fn draw_profile_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.account.sessions_requested {
            self.account.sessions_requested = true;
            self.spawn_action(PendingAction::RefreshSessions, ctx);
        }
        ui.heading("Profile & settings");
        ui.add_space(8.0);
        let binding = self.app.data();
        let data = binding
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (email, name, username) = match &data.user {
            Some(u) => (u.email.clone(), u.full_name.clone(), u.username.clone()),
            None => ("—".to_string(), String::new(), String::new()),
        };
        let metric = data.settings.metric;
        drop(data);
        theme::full_card(ui, |ui| {
            ui.horizontal(|ui| {
                super::friends::avatar_sized(
                    ui,
                    if name.is_empty() { &email } else { &name },
                    0,
                    52.0,
                );
                ui.vertical(|ui| {
                    if !name.is_empty() {
                        theme::card_title(ui, name.clone());
                    }
                    theme::caption(ui, email.clone());
                    if !username.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("@{username}"));
                            if ui.small_button("Copy").clicked() {
                                ui.ctx().copy_text(username.clone());
                            }
                        });
                    }
                });
            });
            if !username.is_empty() {
                theme::caption(
                    ui,
                    "Share your @handle so friends can add you; names and emails stay private.",
                );
            }
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Display name");
            ui.add(
                egui::TextEdit::singleline(&mut self.account.name)
                    .margin(crate::ui::theme::FIELD_MARGIN)
                    .hint_text(&name)
                    .char_limit(100)
                    .desired_width(220.0),
            );
            if theme::primary_button(ui, "Save name").clicked()
                && !self.account.name.trim().is_empty()
            {
                self.spawn_action(
                    PendingAction::UpdateProfile {
                        full_name: self.account.name.clone(),
                    },
                    ctx,
                );
            }
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Appearance");
            self.draw_appearance_settings(ui);
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Server");
            self.draw_server_settings(ui);
        });
        ui.add_space(8.0);
        // The switch that withdraws consent for Wi-Fi positioning.
        if crate::wifi_location::available() {
            theme::full_card(ui, |ui| {
                theme::card_title(ui, "Location");
                let mut wifi = self.prefs.wifi_location;
                if ui
                    .checkbox(&mut wifi, "Find me by Wi-Fi when there is no GPS")
                    .changed()
                {
                    self.set_wifi_location(wifi);
                }
                theme::caption(
                    ui,
                    "Sends nearby router addresses to beacondb.net, only when you ask where you are.",
                );
            });
            ui.add_space(8.0);
        }
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Units");
            ui.horizontal_wrapped(|ui| {
                let data = self.app.data();
                let mut data = data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                ui.selectable_value(&mut data.settings.metric, true, "Metric (km/m)");
                ui.selectable_value(&mut data.settings.metric, false, "Imperial (mi/ft)");
            });
            let _ = metric;
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Saved places");
            let mut alerts = self.prefs.place_alerts;
            if ui
                .checkbox(
                    &mut alerts,
                    "Tell me when I arrive at or leave a saved place",
                )
                .changed()
            {
                self.prefs.place_alerts = alerts;
                // Turning the option on starts from the current position, so
                // opening it inside a place is not an arrival.
                self.places.watch = crate::place_alerts::PlaceWatch::default();
                self.places.last_check = None;
                self.save_prefs();
            }
            theme::caption(
                ui,
                "Checked on this device about every 30 seconds while Pinpoint is open. \
                 Nothing is sent to the server.",
            );
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Updates");
            let mut check_on_launch = self.prefs.update_check_on_launch;
            if ui
                .checkbox(
                    &mut check_on_launch,
                    "Check GitHub for a newer release at launch",
                )
                .changed()
            {
                self.prefs.update_check_on_launch = check_on_launch;
                self.save_prefs();
            }
            ui.label(
                RichText::new(
                    "At most once a day. Only GitHub's public releases feed is requested; no \
                     account, location or friend data is sent.",
                )
                .size(crate::ui::tokens::type_scale::CAPTION)
                .color(theme::muted_col()),
            );
        });
        ui.add_space(8.0);
        #[cfg(target_os = "android")]
        {
            theme::full_card(ui, |ui| {
                theme::card_title(ui, "Background sharing");
                ui.label(
                    "Publishes your latest location on a fixed interval while Pinpoint is in \
                     the background. A persistent notification stays visible; stop it here or \
                     in Android settings.",
                );
                let mut interval = self.prefs.background_interval_secs.clamp(15, 3600);
                egui::ComboBox::from_id_salt("background_interval")
                    .selected_text(format!("{interval}s"))
                    .show_ui(ui, |ui| {
                        for value in [15_u64, 30, 60, 120, 300, 600] {
                            ui.selectable_value(&mut interval, value, format!("{value}s"));
                        }
                    });
                if interval != self.prefs.background_interval_secs {
                    self.prefs.background_interval_secs = interval;
                    self.save_prefs();
                }
                let battery = crate::platform::battery_percent();
                let mut saver = self.prefs.battery_saver;
                if ui
                    .checkbox(&mut saver, "Battery saver: share at most every 5 minutes")
                    .changed()
                {
                    self.prefs.battery_saver = saver;
                    self.save_prefs();
                    if crate::platform::background_location_running() {
                        // A running service keeps the interval it started with,
                        // so restart it with the new one.
                        let next = crate::battery_policy::effective_interval_secs(
                            interval, saver, battery,
                        );
                        let _ = crate::platform::stop_background_location();
                        if let Err(error) = crate::platform::start_background_location(next) {
                            self.app.set_error(Some(error));
                        }
                    }
                }
                let effective = crate::battery_policy::effective_interval_secs(
                    interval,
                    self.prefs.battery_saver,
                    battery,
                );
                if battery.is_some_and(|p| p <= crate::battery_policy::LOW_BATTERY_PERCENT)
                    && !self.prefs.battery_saver
                {
                    theme::caption(
                        ui,
                        "The battery is low, so sharing is less frequent until it recovers.",
                    );
                }
                let running = crate::platform::background_location_running();
                if running {
                    ui.colored_label(theme::success_col(), format!("Running every {effective}s."));
                    if ui.button("Stop background sharing").clicked() {
                        match crate::platform::stop_background_location() {
                            Ok(()) => self
                                .app
                                .set_notice(Some("Background sharing stopped.".to_string())),
                            Err(error) => self.app.set_error(Some(error)),
                        }
                    }
                } else {
                    if theme::primary_button(ui, "Start background sharing").clicked() {
                        let fine = crate::platform::ensure_location_permission();
                        let background = crate::platform::ensure_background_location_permission();
                        if fine != crate::platform::LocationPermission::Granted {
                            self.app.set_notice(Some(
                                "Allow location access, then start background sharing again."
                                    .to_string(),
                            ));
                        } else if background != crate::platform::LocationPermission::Granted {
                            self.app.set_notice(Some(
                                "Allow location \"all the time\" in app settings, then start again."
                                    .to_string(),
                            ));
                        } else {
                            match crate::platform::start_background_location(
                                crate::battery_policy::effective_interval_secs(
                                    interval,
                                    self.prefs.battery_saver,
                                    battery,
                                ),
                            ) {
                                Ok(()) => {
                                    self.prefs.background_interval_secs = interval;
                                    self.save_prefs();
                                    self.app.set_notice(Some(
                                        "Background sharing started.".to_string(),
                                    ));
                                }
                                Err(error) => self.app.set_error(Some(error)),
                            }
                        }
                    }
                    if ui.button("Open app settings").clicked() {
                        if let Err(error) = crate::platform::open_app_settings() {
                            self.app.set_error(Some(error));
                        }
                    }
                }
                ui.label(
                    RichText::new(
                        "Only while signed in. Latest location is overwritten; your private trail stays on your account. \
                         Android may stop the service when the app is force-stopped.",
                    )
                    .size(crate::ui::tokens::type_scale::CAPTION)
                    .color(theme::muted_col()),
                );
            });
            ui.add_space(8.0);
        }
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Safety");
            ui.label("Share expiry, pause, and delete live under Sharing. Emergency alerts under Emergency.");
            ui.label(
                "Latest location is overwritten; your private 24-hour trail stays on your account.",
            );
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            ui.label(
                RichText::new("App lock (on-device PIN)")
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .strong(),
            );
            if self.pin.enabled {
                ui.label(
                    "Locations stay hidden until the PIN is entered after launch or \
                     returning to the app.",
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Lock now").clicked() {
                        self.pin.locked = true;
                        self.pin.input.clear();
                        self.pin.error = None;
                        self.pin.retry_at = None;
                        self.pin.focus_requested = true;
                        self.pin.biometric_auto_prompted = false;
                    }
                    if ui.button("Remove PIN").clicked() {
                        match crate::app_lock::LockStore::default_location().remove() {
                            Ok(()) => {
                                self.pin.enabled = false;
                                self.pin.locked = false;
                                self.app.set_notice(Some("App lock removed.".to_string()));
                            }
                            Err(error) => self
                                .app
                                .set_error(Some(format!("Could not remove the PIN: {error}"))),
                        }
                    }
                });
            } else {
                ui.label(
                    "Set a 4-12 digit PIN so cached locations stay hidden when the \
                     app is reopened.",
                );
            }
            ui.add_space(4.0);
            theme::labelled_field(ui, "New PIN", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.pin.setup)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .char_limit(12)
                        .desired_width(140.0),
                )
            });
            theme::labelled_field(ui, "Confirm PIN", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.pin.setup_confirm)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .char_limit(12)
                        .desired_width(140.0),
                )
            });
            let action = if self.pin.enabled {
                "Change PIN"
            } else {
                "Set PIN"
            };
            if ui.button(action).clicked() {
                if self.pin.setup != self.pin.setup_confirm {
                    self.app
                        .set_error(Some("The PIN entries do not match.".to_string()));
                } else {
                    let pin = self.pin.setup.clone();
                    match crate::app_lock::LockStore::default_location().set_pin(&pin) {
                        Ok(()) => {
                            self.pin.enabled = true;
                            self.pin.setup.clear();
                            self.pin.setup_confirm.clear();
                            self.app.set_notice(Some("App lock PIN saved.".to_string()));
                        }
                        Err(error) => self
                            .app
                            .set_error(Some(format!("Could not save the PIN: {error}"))),
                    }
                }
            }
            ui.label(
                RichText::new("The PIN is stored only as an Argon2id hash on this device.")
                    .size(crate::ui::tokens::type_scale::CAPTION)
                    .color(theme::muted_col()),
            );
            ui.label(
                RichText::new(
                    "Casual privacy lock only: it does not encrypt app data. The retry delay \
                     is persisted on this device, so force-stopping the app does not clear it.",
                )
                .size(crate::ui::tokens::type_scale::CAPTION)
                .color(theme::muted_col()),
            );
            #[cfg(target_os = "android")]
            if self.pin.enabled {
                ui.add_space(6.0);
                if crate::platform::biometric_supported() {
                    let mut enabled = self.prefs.biometric_unlock;
                    if ui
                        .checkbox(&mut enabled, "Unlock with biometrics")
                        .changed()
                    {
                        self.prefs.biometric_unlock = enabled;
                        self.save_prefs();
                        self.pin.error = None;
                        self.pin.biometric_auto_prompted = false;
                        if enabled {
                            let _ = crate::platform::start_biometric();
                        }
                    }
                    ui.label(
                        RichText::new(
                            "Fingerprint or face can unlock the app; the PIN remains the fallback.",
                        )
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::muted_col()),
                    );
                } else {
                    ui.label(
                        RichText::new("No enrolled biometrics are available on this device.")
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .color(theme::muted_col()),
                    );
                }
            }
        });
        ui.add_space(8.0);
        theme::full_card(ui, |ui| {
            ui.label(
                RichText::new("Two-factor authentication (TOTP)")
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .strong(),
            );
            let (enabled, pending, pending_uri) = {
                let d = self.app.data();
                let d = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                (
                    d.mfa_enabled,
                    d.totp_pending_secret.clone(),
                    d.totp_pending_uri.clone(),
                )
            };
            if enabled {
                ui.label(
                    "MFA is ON for this account. Enter a current authenticator code to disable it.",
                );
                theme::labelled_field(ui, "Authenticator code", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.account.mfa_code)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(6)
                            .desired_width(140.0),
                    )
                });
                if ui.button("Disable MFA").clicked() && self.account.mfa_code.trim().len() == 6 {
                    let code = self.account.mfa_code.clone();
                    let app = Arc::clone(&self.app);
                    self.rt.spawn(async move {
                        let _ = app.mfa_disable(code).await;
                    });
                    self.account.mfa_code.clear();
                }
            } else if let Some(key) = pending {
                ui.label(
                    "Scan this code in your authenticator app, then enter the 6-digit code it shows.",
                );
                if let Some(uri) = pending_uri.as_deref() {
                    super::qr::draw_qr(ui, uri, 200.0);
                }
                ui.label("If you cannot scan it, type this key into the app:");
                ui.monospace(&key);
                theme::labelled_field(ui, "Authenticator code", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.account.mfa_code)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(6)
                            .desired_width(140.0),
                    )
                });
                if theme::primary_button(ui, "Verify & enable").clicked()
                    && !self.account.mfa_code.trim().is_empty()
                {
                    let code = self.account.mfa_code.clone();
                    let app = Arc::clone(&self.app);
                    self.rt.spawn(async move {
                        let _ = app.mfa_verify(code).await;
                    });
                }
            } else {
                ui.label("MFA is OFF. Enrol to require an authenticator code at sign-in.");
                // Enrolment asks for the account password first. The field keeps its text in
                // egui's memory, so the account state holds nothing extra.
                let password_id = egui::Id::new("mfa_enrol_password");
                let mut password: String =
                    ui.data(|d| d.get_temp::<String>(password_id).unwrap_or_default());
                ui.horizontal(|ui| {
                    ui.label("Current password");
                    ui.add(
                        egui::TextEdit::singleline(&mut password)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .desired_width(180.0),
                    );
                });
                ui.data_mut(|d| d.insert_temp(password_id, password.clone()));
                if ui.button("Enrol MFA").clicked() && !password.is_empty() {
                    ui.data_mut(|d| d.remove::<String>(password_id));
                    let app = Arc::clone(&self.app);
                    self.rt.spawn(async move {
                        let _ = app.mfa_enroll(&password).await;
                    });
                }
            }
        });
        ui.add_space(8.0);

        theme::full_card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                theme::card_title(ui, "Active sessions");
                if ui.button("Refresh").clicked() {
                    self.spawn_action(PendingAction::RefreshSessions, ctx);
                }
            });
            let sessions = {
                let d = self.app.data();
                let d = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                d.sessions.clone()
            };
            if sessions.is_empty() {
                ui.label("No sessions loaded.");
            } else {
                for session in &sessions {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} · {} · {}",
                            session.auth_method, session.id, session.last_activity
                        ));
                        if session.current {
                            ui.label(RichText::new("this device").color(theme::success_col()));
                        }
                        if ui
                            .button(if session.current {
                                "Sign out"
                            } else {
                                "Revoke"
                            })
                            .clicked()
                        {
                            self.spawn_action(
                                PendingAction::RevokeSession {
                                    id: session.id.clone(),
                                    current: session.current,
                                },
                                ctx,
                            );
                        }
                    });
                }
            }
            if ui.button("Sign out everywhere").clicked() {
                self.spawn_action(PendingAction::LogoutAll, ctx);
            }
        });
        ui.add_space(8.0);

        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Help & diagnostics");
            ui.label("Sends only the category and message — no location, IP address or device ID.");
            egui::ComboBox::from_id_salt("diagnostic_category")
                .selected_text(&self.account.diagnostic_category)
                .show_ui(ui, |ui| {
                    for category in ["map", "routing", "connectivity", "crash", "other"] {
                        ui.selectable_value(
                            &mut self.account.diagnostic_category,
                            category.to_string(),
                            category,
                        );
                    }
                });
            ui.add(
                egui::TextEdit::multiline(&mut self.account.diagnostic_message)
                    .margin(crate::ui::theme::FIELD_MARGIN)
                    .hint_text("What happened?")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .char_limit(2000),
            );
            if ui.button("Send report").clicked()
                && !self.account.diagnostic_message.trim().is_empty()
            {
                self.spawn_action(
                    PendingAction::SubmitDiagnostic {
                        category: self.account.diagnostic_category.clone(),
                        message: self.account.diagnostic_message.trim().to_string(),
                    },
                    ctx,
                );
            }
            let email_ready = !self.account.diagnostic_message.trim().is_empty();
            if ui
                .add_enabled(email_ready, egui::Button::new("Email report"))
                .clicked()
            {
                let summary = format!("User report: {}", self.account.diagnostic_category);
                let note = self.account.diagnostic_message.trim().to_string();
                self.open_manual_report_with_note(&summary, &note);
            }
            ui.label(
                RichText::new(
                    "Send report uses the backend; Email report opens your mail app and works without a server.",
                )
                .size(crate::ui::tokens::type_scale::CAPTION),
            );
        });
        ui.add_space(8.0);

        theme::full_card(ui, |ui| {
            ui.label(
                RichText::new("Danger zone")
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .strong()
                    .color(theme::danger_col()),
            );
            ui.label(
                "Deleting your account removes your profile, friendships, shares, current \
                 location, private trail, notes, messages, check-ins, emergencies and sessions. \
                 This cannot be undone.",
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.account.delete_confirm)
                    .margin(crate::ui::theme::FIELD_MARGIN)
                    .hint_text("Type DELETE")
                    .desired_width(160.0),
            );
            let anonymous = self
                .app
                .data()
                .lock()
                .unwrap()
                .user
                .as_ref()
                .map(|u| u.auth_method == "anonymous")
                .unwrap_or(false);
            if !anonymous {
                ui.add(
                    egui::TextEdit::singleline(&mut self.account.delete_password)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .hint_text("Current password")
                        .char_limit(128)
                        .desired_width(220.0),
                );
            }
            if theme::button(ui, "Delete my account", theme::ButtonVariant::Danger).clicked() {
                let confirm = self.account.delete_confirm.trim().to_string();
                if confirm != "DELETE" {
                    self.app
                        .set_error(Some("Type DELETE to confirm account deletion.".to_string()));
                } else {
                    let password = if anonymous {
                        None
                    } else {
                        Some(self.account.delete_password.clone())
                    };
                    self.spawn_action(PendingAction::DeleteAccount { confirm, password }, ctx);
                }
            }
        });
        ui.add_space(8.0);

        if ui.button("About & updates").clicked() {
            self.app.set_screen(crate::app::CurrentScreen::About);
        }
        ui.add_space(8.0);

        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Map appearance");
            let (mut label, mut icon) = {
                let d = self.app.data();
                let d = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                (
                    d.map_label_size.unwrap_or(12.0),
                    d.map_icon_size.unwrap_or(26.0),
                )
            };
            if ui
                .add(egui::Slider::new(&mut label, 10.0..=18.0).text("Label size"))
                .changed()
            {
                self.app
                    .data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .map_label_size = Some(label);
            }
            if ui
                .add(egui::Slider::new(&mut icon, 18.0..=40.0).text("Icon size"))
                .changed()
            {
                self.app
                    .data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .map_icon_size = Some(icon);
            }
            if ui.button("Reset").clicked() {
                let data = self.app.data();
                let mut d = data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                d.map_label_size = None;
                d.map_icon_size = None;
            }
        });
    }
}
