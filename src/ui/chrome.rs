//! App chrome: the header bar, the compact status line, the main toolbar and the sign-in prompt.

use super::{
    egui, i18n, key, phone_tabs, theme, Align, Arc, CurrentScreen, Lang, PendingAction,
    PinpointAppUI, RichText, Runtime,
};

impl PinpointAppUI {
    pub(super) fn draw_header_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let signed_in = self.app.is_signed_in();
        let lang = self.lang;

        if Self::is_compact(ctx) {
            // Android/iOS status bar sits over the window; leave a safe inset.
            ui.add_space(28.0);
            if self.app.current_screen() == CurrentScreen::Map {
                // The phone map puts account actions beside search, not in a
                // separate header row. Keep offline/error/loading visible.
                self.draw_compact_status(ui, lang);
                ui.add_space(6.0);
                return;
            }
            let auth_screen = matches!(
                self.app.current_screen(),
                CurrentScreen::Login | CurrentScreen::Register
            );
            let mut back = false;
            let mut nav_open = self.shell.nav_open;
            let mut sign_in = false;
            let avatar_name = self
                .app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .user
                .as_ref()
                .map(|user| user.full_name.clone());
            ui.horizontal(|ui| {
                // Signed in, the lead is the avatar that opens the menu with
                // Account; signed out, it stays the plain menu button.
                // The two icon-only leads are named, so a screen reader says what
                // they do rather than reading the arrow or the three bars.
                let lead_clicked = if auth_screen {
                    let back = ui.add(egui::Button::new("←").min_size(egui::vec2(44.0, 44.0)));
                    back.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Back")
                    });
                    back.clicked()
                } else if signed_in {
                    phone_tabs::avatar_button(ui, avatar_name.as_deref()).clicked()
                } else {
                    let menu = ui.add(egui::Button::new("☰").min_size(egui::vec2(44.0, 44.0)));
                    menu.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Menu")
                    });
                    menu.clicked()
                };
                if lead_clicked {
                    if auth_screen {
                        back = true;
                    } else {
                        nav_open = !nav_open;
                    }
                }
                // Compact wordmark: the desktop one is too tall for a phone row.
                ui.label(
                    RichText::new("Pinpoint")
                        .size(crate::ui::tokens::type_scale::BODY_LG)
                        .strong()
                        .color(theme::text_col()),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    // Signed in, Sign out lives in the More menu behind the
                    // avatar, not in every header.
                    if !auth_screen
                        && !signed_in
                        && theme::primary_button(ui, i18n::t(lang, key::SIGN_IN)).clicked()
                    {
                        sign_in = true;
                    }
                });
            });
            self.shell.nav_open = nav_open;
            if back {
                self.app.set_screen(CurrentScreen::Map);
            }
            if sign_in {
                self.app.set_screen(CurrentScreen::Login);
            }
            self.draw_compact_status(ui, lang);
            ui.add_space(6.0);
            return;
        }

        ui.horizontal(|ui| {
            theme::wordmark(ui);
            if self.app.is_offline_mode() {
                ui.label(
                    RichText::new(i18n::t(lang, key::OFFLINE_MODE))
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .strong()
                        .color(theme::accent_col()),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if self.app.is_loading() {
                    ui.spinner();
                }
                // Language picker: only the languages with a translation.
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(self.lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::translated().iter() {
                            if ui
                                .selectable_label(self.lang == *l, l.native_name())
                                .clicked()
                            {
                                self.lang = *l;
                            }
                        }
                    });
                if signed_in {
                    if ui.button(i18n::t(lang, key::SIGN_OUT)).clicked() {
                        self.spawn_action(PendingAction::Logout, ctx);
                    }
                    if let Some(user) = &self
                        .app
                        .data()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .user
                    {
                        egui::Frame::new()
                            .fill(theme::panel2_col())
                            .stroke(egui::Stroke::new(1.0_f32, theme::border_col()))
                            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::LG))
                            .inner_margin(egui::Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&user.email)
                                        .size(crate::ui::tokens::type_scale::CAPTION)
                                        .color(theme::muted_col()),
                                );
                            });
                    }
                } else {
                    if theme::primary_button(ui, i18n::t(lang, key::SIGN_IN)).clicked() {
                        self.app.set_screen(CurrentScreen::Login);
                    }
                    ui.label(
                        RichText::new("Private location sharing for trusted friends")
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .color(theme::muted_col()),
                    );
                }
            });
        });
        if let Some(notice) = self.app.notice_message() {
            ui.colored_label(theme::success_col(), notice);
        }
        if let Some(err) = self.app.error_message() {
            ui.colored_label(theme::danger_col(), err);
        }
        ui.add_space(4.0);
    }

    /// Compact status line shared by the phone header and the map's search row.
    pub(super) fn draw_compact_status(&self, ui: &mut egui::Ui, lang: Lang) {
        let offline = self.app.is_offline_mode();
        let status = self
            .app
            .error_message()
            .map(|text| (text, theme::danger_col()))
            .or_else(|| {
                self.app
                    .notice_message()
                    .map(|text| (text, theme::success_col()))
            });
        if offline || status.is_some() || self.app.is_loading() {
            ui.horizontal_wrapped(|ui| {
                if self.app.is_loading() {
                    ui.spinner();
                }
                if offline {
                    ui.label(
                        RichText::new(i18n::t(lang, key::OFFLINE_MODE))
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .strong()
                            .color(theme::accent_col()),
                    );
                }
                if let Some((text, color)) = status {
                    ui.colored_label(color, text);
                }
            });
        }
    }

    pub(super) fn draw_main_toolbar(&mut self, ui: &mut egui::Ui) {
        if Self::is_compact(ui.ctx()) {
            return;
        }
        let lang = self.lang;
        let is_admin = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.user
                .as_ref()
                .map(|u| {
                    (u.role.eq_ignore_ascii_case("admin")
                        || u.role.eq_ignore_ascii_case("administrator"))
                        && u.is_active
                })
                .unwrap_or(false)
        };
        let screens = [
            (CurrentScreen::Map, key::MAP),
            (CurrentScreen::Today, "Today"),
            (CurrentScreen::Messages, "Messages"),
            (CurrentScreen::Friends, key::FRIENDS),
            (CurrentScreen::Sharing, key::SHARING),
            (CurrentScreen::Places, key::PLACES),
            (CurrentScreen::Bookmarks, key::SAVED),
            (CurrentScreen::Trips, key::TRIPS),
            (CurrentScreen::Emergency, key::EMERGENCY),
            (CurrentScreen::Profile, key::PROFILE),
            (CurrentScreen::Admin, key::ADMIN),
            (CurrentScreen::Kiosk, key::KIOSK),
            (CurrentScreen::ChangePassword, key::PASSWORD),
        ];
        ui.horizontal(|ui| {
            // Room for the "More" drawer button plus Refresh.
            let trailing_width = 190.0;
            let tabs_width = (ui.available_width() - trailing_width).max(240.0);
            ui.allocate_ui_with_layout(
                egui::vec2(tabs_width, 44.0),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("screen_tabs")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (screen, key_str) in screens {
                                    if screen == CurrentScreen::Admin && !is_admin {
                                        continue;
                                    }
                                    let selected = self.app.current_screen() == screen;
                                    if ui
                                        .add(egui::Button::selectable(
                                            selected,
                                            RichText::new(i18n::t(lang, key_str))
                                                .size(crate::ui::tokens::type_scale::LABEL),
                                        ))
                                        .clicked()
                                    {
                                        self.app.set_screen(screen);
                                    }
                                }
                            });
                        });
                },
            );
            if ui
                .add(egui::Button::selectable(
                    self.shell.nav_open,
                    RichText::new("More ☰").size(crate::ui::tokens::type_scale::LABEL),
                ))
                .clicked()
            {
                self.shell.nav_open = !self.shell.nav_open;
            }
            if ui.button(i18n::t(lang, key::REFRESH)).clicked() {
                let app = self.app.clone();
                let rt = Arc::new(Runtime::new().expect("tokio"));
                // Fire-and-forget refresh on a throwaway runtime thread.
                std::thread::spawn(move || {
                    rt.block_on(async move {
                        let _ = app.refresh_all().await;
                        let _ = app.refresh_my_location().await;
                        let _ = app.refresh_check_ins().await;
                        let _ = app.refresh_emergencies().await;
                    });
                });
            }
        });
        ui.add_space(6.0);
    }

    pub(super) fn draw_sign_in_required(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        feature: &str,
    ) {
        let lang = self.lang;
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading(i18n::t(lang, key::SIGN_IN_REQUIRED));
            ui.add_space(16.0);
            ui.label(i18n::t(lang, key::SIGN_IN_TO_USE).replace("{feature}", feature));
            ui.add_space(24.0);
            theme::card(ui, |ui| {
                ui.label(i18n::t(lang, key::SIGN_IN));
                ui.add_space(8.0);
                theme::labelled_field(ui, "Email", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_email).desired_width(250.0),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Password", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_password)
                            .password(true)
                            .desired_width(250.0),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Authenticator code (if MFA is on)", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_totp).desired_width(250.0),
                    )
                });
                ui.add_space(16.0);
                if ui.button(i18n::t(lang, key::SIGN_IN)).clicked()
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
                ui.label(i18n::t(lang, key::OFFLINE_MAP_HINT));
                ui.add_space(8.0);
                if ui.button(i18n::t(lang, key::GO_TO_MAP)).clicked() {
                    self.app.set_screen(CurrentScreen::Map);
                }
            });
            ui.add_space(24.0);
        });
    }
}
