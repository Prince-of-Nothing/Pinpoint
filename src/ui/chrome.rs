//! App chrome: the header bar, the compact status line, the main toolbar and the sign-in prompt.

use super::{
    egui, i18n, key, phone_tabs, theme, Align, CurrentScreen, Lang, PendingAction, PinpointAppUI,
    RichText,
};

impl PinpointAppUI {
    pub(super) fn draw_header_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let signed_in = self.app.is_signed_in();
        let lang = self.lang;

        if Self::is_compact(ctx) {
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
                .unwrap()
                .user
                .as_ref()
                .map(|user| user.full_name.clone());
            ui.horizontal(|ui| {
                // Signed in, the lead is the avatar that opens the menu with
                // Account; signed out, it stays the plain menu button.
                // The two icon-only leads are named, so a screen reader says what
                // they do rather than reading the arrow or the three bars.
                let lead_clicked = if auth_screen {
                    let back = ui.add(egui::Button::new("⬅").min_size(egui::vec2(44.0, 44.0)));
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

        // Signed-in navigation lives in the side menu. The sign-in screens have no menu, so
        // they keep the name, the language picker and a way back to the map.
        if self.side_nav_hidden() {
            ui.horizontal(|ui| {
                theme::wordmark(ui);
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if self.app.is_loading() {
                        ui.spinner();
                    }
                    self.draw_language_picker(ui);
                    if ui.button(i18n::t(lang, key::GO_TO_MAP)).clicked() {
                        self.app.set_screen(CurrentScreen::Map);
                    }
                });
            });
        }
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

    /// True on the screens that stand alone: sign-in, registration and a forced password change.
    pub(super) fn side_nav_hidden(&self) -> bool {
        match self.app.current_screen() {
            CurrentScreen::Login | CurrentScreen::Register => true,
            CurrentScreen::ChangePassword => {
                self.app
                    .data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .must_change_password
            }
            _ => false,
        }
    }

    fn draw_language_picker(&mut self, ui: &mut egui::Ui) {
        if let Some(chosen) = language_combo(ui, "lang", self.lang) {
            self.lang = chosen;
        }
    }

    /// The desktop side menu: every screen in one column, account actions at the foot.
    pub(super) fn draw_side_nav(&mut self, ctx: &egui::Context) {
        if Self::is_compact(ctx) || self.side_nav_hidden() {
            return;
        }
        let lang = self.lang;
        let signed_in = self.app.is_signed_in();
        let (email, is_admin) = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let user = data.user.as_ref();
            (
                user.map(|u| u.email.clone()),
                user.is_some_and(|u| {
                    (u.role.eq_ignore_ascii_case("admin")
                        || u.role.eq_ignore_ascii_case("administrator"))
                        && u.is_active
                }),
            )
        };
        // Five things people do every day, then Settings. Everything else sits under "More",
        // which opens by itself when one of its screens is showing.
        let main: [(&[CurrentScreen], CurrentScreen, &str); 5] = [
            (&[CurrentScreen::Map], CurrentScreen::Map, key::MAP),
            (&[CurrentScreen::Today], CurrentScreen::Today, "Today"),
            (
                &[CurrentScreen::Messages],
                CurrentScreen::Messages,
                "Messages",
            ),
            (
                &[CurrentScreen::Friends, CurrentScreen::Sharing],
                CurrentScreen::Friends,
                "People",
            ),
            (
                &[CurrentScreen::Emergency],
                CurrentScreen::Emergency,
                key::EMERGENCY,
            ),
        ];
        let more: [(CurrentScreen, &str); 7] = [
            (CurrentScreen::Places, key::PLACES),
            (CurrentScreen::Bookmarks, key::SAVED),
            (CurrentScreen::Trips, key::TRIPS),
            (CurrentScreen::ChangePassword, key::PASSWORD),
            (CurrentScreen::Kiosk, key::KIOSK),
            (CurrentScreen::About, "Updates"),
            (CurrentScreen::Admin, key::ADMIN),
        ];
        let frame = egui::Frame::new()
            .fill(theme::panel_col())
            .stroke(egui::Stroke::new(1.0_f32, theme::border_col()))
            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::LG))
            .inner_margin(egui::Margin::same(12));
        egui::SidePanel::left("side_nav")
            .resizable(false)
            .show_separator_line(false)
            .exact_width(196.0)
            .frame(frame)
            .show(ctx, |ui| {
                egui::TopBottomPanel::bottom("side_nav_account")
                    .frame(egui::Frame::NONE)
                    .show_inside(ui, |ui| {
                        // The same short rows as the menu, to leave it more height.
                        ui.spacing_mut().interact_size.y = 34.0;
                        ui.spacing_mut().button_padding.y = 6.0;
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.add_space(8.0);
                        if let Some(email) = &email {
                            theme::caption(ui, email.as_str());
                        }
                        ui.horizontal(|ui| {
                            self.draw_language_picker(ui);
                            if self.app.is_loading() {
                                ui.spinner();
                            }
                        });
                        ui.with_layout(egui::Layout::top_down_justified(Align::Min), |ui| {
                            if ui.button(i18n::t(lang, key::REFRESH)).clicked() {
                                self.spawn_action(PendingAction::RefreshAll, ctx);
                            }
                            if signed_in {
                                if ui.button(i18n::t(lang, key::SIGN_OUT)).clicked() {
                                    self.spawn_action(PendingAction::Logout, ctx);
                                }
                            } else if theme::primary_button(ui, i18n::t(lang, key::SIGN_IN))
                                .clicked()
                            {
                                self.app.set_screen(CurrentScreen::Login);
                            }
                        });
                    });
                theme::wordmark(ui);
                if self.app.is_offline_mode() {
                    theme::caption(ui, i18n::t(lang, key::OFFLINE_MODE));
                }
                ui.add_space(8.0);
                // A solid bar, shown only when the menu overflows, says there is more below.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical()
                    .id_salt("side_nav_screens")
                    .show(ui, |ui| {
                        // A pointer menu: shorter rows than the touch target, so it all fits.
                        ui.spacing_mut().interact_size.y = 34.0;
                        ui.spacing_mut().button_padding.y = 6.0;
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.with_layout(egui::Layout::top_down_justified(Align::Min), |ui| {
                            let current = self.app.current_screen();
                            let mut go = None;
                            for (shown_on, target, label) in &main {
                                let selected = shown_on.contains(&current);
                                if ui
                                    .add(egui::Button::selectable(selected, i18n::t(lang, label)))
                                    .clicked()
                                {
                                    go = Some(target.clone());
                                }
                            }
                            ui.add_space(12.0);
                            let selected = current == CurrentScreen::Profile;
                            if ui
                                .add(egui::Button::selectable(
                                    selected,
                                    i18n::t(lang, key::PROFILE),
                                ))
                                .clicked()
                            {
                                go = Some(CurrentScreen::Profile);
                            }
                            let in_more = more.iter().any(|(screen, _)| {
                                *screen == current && (is_admin || *screen != CurrentScreen::Admin)
                            });
                            egui::CollapsingHeader::new("More")
                                .id_salt("side_nav_more")
                                .open(if in_more { Some(true) } else { None })
                                .show(ui, |ui| {
                                    for (screen, label) in &more {
                                        if *screen == CurrentScreen::Admin && !is_admin {
                                            continue;
                                        }
                                        let selected = current == *screen;
                                        if ui
                                            .add(egui::Button::selectable(
                                                selected,
                                                i18n::t(lang, label),
                                            ))
                                            .clicked()
                                        {
                                            go = Some(screen.clone());
                                        }
                                    }
                                });
                            if let Some(screen) = go {
                                self.app.set_screen(screen);
                            }
                        });
                    });
            });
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
                        egui::TextEdit::singleline(&mut self.auth.login_email)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .desired_width(250.0),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Password", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_password)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .desired_width(250.0),
                    )
                });
                ui.add_space(8.0);
                theme::labelled_field(ui, "Authenticator code (if MFA is on)", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auth.login_totp)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .desired_width(250.0),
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

/// Whether a language answers a search: the text is part of its own name, its English name or
/// its code, in any letter case. An empty search matches every language.
pub(crate) fn language_matches(lang: Lang, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || lang.native_name().to_lowercase().contains(&query)
        || lang.english_name().to_lowercase().contains(&query)
        || lang.code().to_lowercase().contains(&query)
}

/// A language drop-down with a search box at the top. Typing narrows the list, and Enter picks
/// the first match. Returns the language chosen this frame, if any.
pub(crate) fn language_combo(ui: &mut egui::Ui, id: &str, current: Lang) -> Option<Lang> {
    let mut chosen = None;
    let search_id = egui::Id::new((id, "search"));
    let selected = format!("{} ({})", current.native_name(), current.english_name());
    egui::ComboBox::from_id_salt(id)
        .selected_text(current.native_name())
        .show_ui(ui, |ui| {
            let mut query: String = ui.data_mut(|d| d.get_temp(search_id).unwrap_or_default());
            let field = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Search languages")
                    .desired_width(220.0),
            );
            // The box is ready for typing as soon as the list opens.
            if !field.has_focus() && query.is_empty() {
                field.request_focus();
            }
            ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
            let matches: Vec<Lang> = Lang::all()
                .iter()
                .copied()
                .filter(|lang| language_matches(*lang, &query))
                .collect();
            if field.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !query.trim().is_empty()
            {
                chosen = matches.first().copied();
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    if matches.is_empty() {
                        ui.label("No language matches.");
                    }
                    for lang in &matches {
                        let label = if lang.native_name() == lang.english_name() {
                            lang.native_name().to_string()
                        } else {
                            format!("{}  ·  {}", lang.native_name(), lang.english_name())
                        };
                        if ui.selectable_label(current == *lang, label).clicked() {
                            chosen = Some(*lang);
                        }
                    }
                });
        })
        .response
        .on_hover_text(selected);
    if chosen.is_some() {
        // The next time the list opens it starts from the full list.
        ui.data_mut(|d| d.remove::<String>(search_id));
    }
    chosen
}

#[cfg(test)]
mod language_search_tests {
    use super::language_matches;
    use crate::i18n::Lang;

    #[test]
    fn a_language_is_found_by_its_own_name_its_english_name_or_its_code() {
        assert!(language_matches(Lang::De, "deutsch"));
        assert!(language_matches(Lang::De, "GERM"));
        assert!(language_matches(Lang::Ro, "ro"));
        assert!(language_matches(Lang::Ru, "русс"));
        assert!(!language_matches(Lang::Fr, "german"));
    }

    #[test]
    fn an_empty_search_keeps_every_language_and_every_language_has_an_english_name() {
        for lang in Lang::all() {
            assert!(language_matches(*lang, "  "));
            assert!(!lang.english_name().is_empty());
        }
    }
}
