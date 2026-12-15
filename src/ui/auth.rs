//! Auth screens (login / register)
use super::theme;
use super::{PendingAction, PinpointAppUI};
use crate::app::CurrentScreen;
use eframe::egui::{self};

impl PinpointAppUI {
    pub fn draw_login_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.app.is_backend_unavailable() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.heading("Offline mode");
                ui.label(
                    "No backend is configured for this build. The map is \
                     available, but sign-in is disabled.",
                );
            });
            ui.add_space(8.0);
            theme::card(ui, |ui| self.draw_server_settings(ui));
            return;
        }
        let compact = Self::is_compact(ctx);
        column(ui, |ui| {
            if !compact {
                ui.heading("Welcome back");
                theme::caption(ui, "Private location sharing for trusted friends");
            }
            ui.add_space(if compact { 10.0 } else { 20.0 });

            theme::card(ui, |ui| {
                let field_width = ui.available_width();
                theme::labelled_field(ui, "Email", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_email)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .hint_text("you@example.com")
                            .char_limit(254)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Password", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_password)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .char_limit(128)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Authenticator code (if MFA is on)", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_totp)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .hint_text("6 digits")
                            .char_limit(6)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(16.0);
                if wide(ui, |ui| theme::primary_button(ui, "Sign in")).clicked()
                    && !self.auth.login_email.is_empty()
                    && !self.auth.login_password.is_empty()
                {
                    let email = self.auth.login_email.clone();
                    let password = std::mem::take(&mut self.auth.login_password);
                    let totp = {
                        let code = std::mem::take(&mut self.auth.login_totp);
                        let code = code.trim();
                        if code.is_empty() {
                            None
                        } else {
                            Some(code.to_string())
                        }
                    };
                    self.spawn_action(
                        PendingAction::Login {
                            email,
                            password,
                            totp,
                        },
                        ctx,
                    );
                }
                ui.add_space(8.0);
                if wide(ui, |ui| ui.button("Create account")).clicked() {
                    self.app.set_screen(CurrentScreen::Register);
                }
            });

            ui.add_space(8.0);
            let field_width = ui.available_width();
            let now = std::time::Instant::now();
            let anonymous_busy = self.app.is_loading()
                || self
                    .auth
                    .anonymous_busy_until
                    .map(|until| until > now)
                    .unwrap_or(false);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!anonymous_busy, egui::Button::new("Continue anonymously"))
                    .clicked()
                {
                    self.auth.anonymous_busy_until = Some(now + std::time::Duration::from_secs(5));
                    self.spawn_action(PendingAction::AnonymousSignIn, ctx);
                }
                if ui.button("Recover with code").clicked() {
                    self.auth.show_recover_form = !self.auth.show_recover_form;
                }
            });
            if self.auth.show_recover_form {
                ui.add_space(8.0);
                theme::card(ui, |ui| {
                    ui.label("Recover anonymous account");
                    theme::labelled_field(ui, "Recovery code", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.auth.recover_code_input)
                                .margin(crate::ui::theme::FIELD_MARGIN)
                                .char_limit(64)
                                .desired_width(field_width),
                        )
                    });
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, "Recover").clicked()
                            && !self.auth.recover_code_input.trim().is_empty()
                        {
                            let code = std::mem::take(&mut self.auth.recover_code_input);
                            self.spawn_action(PendingAction::RecoverAnonymous { code }, ctx);
                        }
                        if ui.button("Cancel").clicked() {
                            self.auth.show_recover_form = false;
                            self.auth.recover_code_input.clear();
                        }
                    });
                });
            }
            ui.add_space(8.0);
            // The header names the server, so nobody signs in to the wrong one unawares.
            egui::CollapsingHeader::new(format!("Server: {}", self.app.backend_url()))
                .id_salt("sign_in_server")
                .show(ui, |ui| self.draw_server_settings(ui));
        });
    }

    /// One-time recovery-code panel shown after anonymous sign-in/recovery.
    pub(crate) fn draw_recovery_code(&mut self, ctx: &egui::Context) {
        let Some(code) = self
            .app
            .data()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recovery_code
            .clone()
        else {
            return;
        };
        let blocked = self.updates.dialog_open || self.crash.dialog.is_some();
        if super::escape_dismisses(ctx.input(|i| i.key_pressed(egui::Key::Escape)), blocked) {
            self.app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .recovery_code = None;
            self.auth.show_recover_form = false;
            return;
        }
        let mut copy = false;
        let mut dismiss = false;
        egui::Area::new(egui::Id::new("recovery_code_panel"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 32.0).min(420.0));
                egui::Frame::new()
                    .fill(theme::panel_col())
                    .stroke(egui::Stroke::new(1.0_f32, theme::accent_col()))
                    .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::MD))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Save your recovery code")
                                .size(crate::ui::tokens::type_scale::BODY_LG)
                                .strong(),
                        );
                        ui.label(
                            "This anonymous account exists only on this device session. \
                             The code is shown once and is the only way to restore it.",
                        );
                        ui.add_space(6.0);
                        ui.monospace(&code);
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Copy code").clicked() {
                                copy = true;
                            }
                            if theme::primary_button(ui, "I saved it").clicked() {
                                dismiss = true;
                            }
                        });
                    });
            });
        if copy {
            ctx.copy_text(code);
        }
        if dismiss {
            self.app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .recovery_code = None;
            self.auth.show_recover_form = false;
        }
    }

    pub fn draw_register(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.app.is_backend_unavailable() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.heading("Offline mode");
                ui.label(
                    "No backend is configured for this build. The map is \
                     available, but registration is disabled.",
                );
            });
            ui.add_space(8.0);
            theme::card(ui, |ui| self.draw_server_settings(ui));
            return;
        }
        let compact = Self::is_compact(ctx);
        column(ui, |ui| {
            if !compact {
                ui.heading("Create Account");
            }
            ui.add_space(if compact { 10.0 } else { 20.0 });

            theme::card(ui, |ui| {
                ui.label("New to Pinpoint?");
                ui.add_space(10.0);
                let field_width = ui.available_width();
                theme::labelled_field(ui, "Email", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.register_email)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(254)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(5.0);
                theme::labelled_field(ui, "Password", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.register_password)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .char_limit(128)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(5.0);
                theme::labelled_field(ui, "Full name", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.register_full_name)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(100)
                            .desired_width(field_width),
                    )
                });
                ui.add_space(10.0);

                ui.horizontal_wrapped(|ui| {
                    if theme::primary_button(ui, "Create Account").clicked() {
                        // Validate with the server's own rules before sending;
                        // the server counts characters, not UTF-8 bytes.
                        let check = crate::security::validation::validate_registration_form(
                            &self.auth.register_email,
                            &self.auth.register_password,
                        );
                        if !check.is_valid() {
                            self.app.set_error(Some(check.errors.join("; ")));
                        } else {
                            let password = std::mem::take(&mut self.auth.register_password);
                            self.spawn_action(
                                PendingAction::Register {
                                    email: self.auth.register_email.clone(),
                                    password,
                                    full_name: self.auth.register_full_name.clone(),
                                },
                                ctx,
                            );
                        }
                    }
                    ui.add_space(10.0);
                    if ui.button("Sign in instead").clicked() {
                        self.app.set_screen(CurrentScreen::Login);
                    }
                });
            });
        });
    }
}

/// A centred column for the sign-in and registration forms, scrolling in short windows.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width().min(380.0);
            let side = (ui.available_width() - width) / 2.0;
            ui.horizontal_top(|ui| {
                ui.add_space((side - ui.spacing().item_spacing.x).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(width);
                    add(ui);
                });
            });
        });
}

/// One control stretched across the column.
fn wide(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    ui.vertical_centered_justified(add).inner
}
