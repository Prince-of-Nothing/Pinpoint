//! Navigation drawer: the side menu on wide screens and the overlay drawer on compact ones.

use super::{
    compact_nav_height, drawer_changes, drawer_overlays_map, egui, escape_dismisses, i18n, key,
    overlay_click_dismisses, sheet_click_dismisses, theme, CurrentScreen, Lang, PendingAction,
    PinpointAppUI, RichText,
};

impl PinpointAppUI {
    /// The "More" drawer: a bottom sheet on phones/narrow windows and a right
    /// side panel on wide desktop windows.
    pub(super) fn draw_nav_drawer(&mut self, ctx: &egui::Context, compact: bool) {
        let modal_open = self.crash.dialog.is_some()
            || self.updates.dialog_open
            || self.sharing.sheet.is_some()
            || self.route_planner.plan.open
            || self.shell.publish_open
            || self.shell.selected_place.is_some()
            || self.recovery_code_visible();
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape_dismisses(escape, modal_open) {
            self.shell.nav_open = false;
            return;
        }
        let screen_width = ctx.screen_rect().width();
        let screen_height = ctx.screen_rect().height();
        let compact_height = compact_nav_height(screen_height);
        let click = ctx.input(|i| {
            if i.pointer.any_click() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if compact {
            if !modal_open && sheet_click_dismisses(click, screen_height - compact_height) {
                self.shell.nav_open = false;
                return;
            }
        } else if drawer_overlays_map(screen_width)
            && overlay_click_dismisses(click, screen_width - 380.0)
        {
            self.shell.nav_open = false;
            return;
        }
        let lang = self.lang;
        let current = self.app.current_screen();
        let signed_in = self.app.is_signed_in();
        let mut chosen: Option<CurrentScreen> = None;
        let mut chosen_lang: Option<Lang> = None;
        let mut publish_requested = false;
        let mut refresh_requested = false;
        let mut sign_out_requested = false;
        let (is_admin, update_available, unread_messages) = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let is_admin = data
                .user
                .as_ref()
                .map(|u| {
                    (u.role.eq_ignore_ascii_case("admin")
                        || u.role.eq_ignore_ascii_case("administrator"))
                        && u.is_active
                })
                .unwrap_or(false);
            (
                is_admin,
                data.update_status.is_available(),
                data.unread_messages,
            )
        };
        let frame = egui::Frame::NONE;
        let mut draw = |ui: &mut egui::Ui| {
            if compact {
                let (handle, _) =
                    ui.allocate_exact_size(egui::vec2(42.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(handle, 2.0, theme::border_col());
                ui.add_space(6.0);
            }
            let close_button = theme::sheet_frame(
                ui,
                theme::sheet_corners(),
                theme::panel_col(),
                theme::border_col(),
                |ui| {
                    ui.label(
                        RichText::new("More")
                            .size(crate::ui::tokens::type_scale::TITLE)
                            .strong(),
                    );
                },
                |ui| {
                    theme::caption(
                        ui,
                        if compact {
                            "Places, saved pins and settings. The tabs stay at the bottom."
                        } else {
                            "Places, saved pins and settings."
                        },
                    );
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let tile_width = (ui.available_width() - 8.0) / 2.0;
                        ui.horizontal(|ui| {
                            for (label, icon, primary, requested) in [
                                ("Publish", "+", true, &mut publish_requested),
                                ("Refresh", "↻", false, &mut refresh_requested),
                            ] {
                                let ink = if primary {
                                    theme::accent_ink_col()
                                } else {
                                    theme::text_col()
                                };
                                let button = egui::Button::new(
                                    RichText::new(format!("{icon}\n{label}"))
                                        .size(crate::ui::tokens::type_scale::LABEL)
                                        .strong()
                                        .color(ink),
                                )
                                .fill(if primary {
                                    theme::accent_col()
                                } else {
                                    theme::panel2_col()
                                })
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    if primary {
                                        theme::accent_col()
                                    } else {
                                        theme::border_col()
                                    },
                                ))
                                .corner_radius(egui::CornerRadius::same(
                                    crate::ui::tokens::radius::LG,
                                ))
                                .min_size(egui::vec2(tile_width, 64.0));
                                if ui.add(button).clicked() {
                                    *requested = true;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let mut tools: Vec<(CurrentScreen, &str, &str)> = vec![
                            (CurrentScreen::Messages, "Messages", "M"),
                            (CurrentScreen::Places, "Places", "P"),
                            (CurrentScreen::Bookmarks, "Saved", "B"),
                            (CurrentScreen::Trips, "Trips", "T"),
                            (CurrentScreen::Emergency, "SOS", "!"),
                            (CurrentScreen::Profile, "Profile", "U"),
                            (
                                CurrentScreen::About,
                                if update_available {
                                    "Update!"
                                } else {
                                    "Updates"
                                },
                                "U",
                            ),
                            (CurrentScreen::Admin, "Admin", "A"),
                            (CurrentScreen::Kiosk, "Kiosk", "K"),
                            (CurrentScreen::ChangePassword, "Password", "PW"),
                        ];
                        if !is_admin {
                            tools.retain(|(screen, _, _)| *screen != CurrentScreen::Admin);
                        }
                        if compact {
                            // Chats is a tab on the phone, so the menu does not repeat it.
                            tools.retain(|(screen, _, _)| *screen != CurrentScreen::Messages);
                        }
                        egui::Grid::new("mobile_tools_grid")
                            .num_columns(2)
                            .spacing([8.0, 8.0])
                            .show(ui, |ui| {
                                for (index, (screen, label, icon)) in tools.iter().enumerate() {
                                    let selected = current == *screen;
                                    let tile_label = if *screen == CurrentScreen::Messages
                                        && unread_messages > 0
                                    {
                                        format!("{icon}\n{label} ({unread_messages})")
                                    } else {
                                        format!("{icon}\n{label}")
                                    };
                                    let button = egui::Button::new(
                                        RichText::new(tile_label)
                                            .size(crate::ui::tokens::type_scale::LABEL)
                                            .strong()
                                            .color(if selected {
                                                theme::accent_ink_col()
                                            } else {
                                                theme::text_col()
                                            }),
                                    )
                                    .fill(if selected {
                                        theme::accent_col()
                                    } else {
                                        theme::panel2_col()
                                    })
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        if selected {
                                            theme::accent_col()
                                        } else {
                                            theme::border_col()
                                        },
                                    ))
                                    .corner_radius(egui::CornerRadius::same(
                                        crate::ui::tokens::radius::LG,
                                    ))
                                    .min_size(egui::vec2(tile_width, 66.0));
                                    if ui.add(button).clicked() {
                                        chosen = Some(screen.clone());
                                    }
                                    if index % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        if signed_in {
                            // Sign out sits apart from the tools, in the danger colour,
                            // so it is not hit by accident while reaching for a tile.
                            ui.vertical_centered_justified(|ui| {
                                if theme::button(
                                    ui,
                                    i18n::t(lang, key::SIGN_OUT),
                                    theme::ButtonVariant::Danger,
                                )
                                .clicked()
                                {
                                    sign_out_requested = true;
                                }
                            });
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Language")
                                    .size(crate::ui::tokens::type_scale::CAPTION),
                            );
                            egui::ComboBox::from_id_salt("mobile_lang")
                                .selected_text(lang.native_name())
                                .show_ui(ui, |ui| {
                                    for l in Lang::translated().iter() {
                                        if ui
                                            .selectable_label(lang == *l, l.native_name())
                                            .clicked()
                                        {
                                            chosen_lang = Some(*l);
                                        }
                                    }
                                });
                        });
                    });
                },
            );
            if close_button.clicked() {
                chosen = Some(current.clone());
            }
        };
        if compact {
            egui::TopBottomPanel::bottom("mobile_nav")
                .resizable(false)
                .exact_height(compact_height)
                .frame(frame)
                .show(ctx, &mut draw);
        } else if drawer_overlays_map(screen_width) {
            egui::Area::new(egui::Id::new("desktop_nav_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(screen_width - 380.0, 0.0))
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.set_min_height(ctx.screen_rect().height());
                    frame.show(ui, |ui| draw(ui));
                });
        } else {
            egui::SidePanel::right("desktop_nav")
                .resizable(false)
                .exact_width(380.0)
                .frame(frame)
                .show(ctx, &mut draw);
        }
        let changes = drawer_changes(
            chosen,
            chosen_lang,
            publish_requested,
            refresh_requested,
            compact,
        );
        if let Some(screen) = changes.screen {
            self.app.set_screen(screen);
        }
        if let Some(lang) = changes.lang {
            self.lang = lang;
        }
        if let Some(publish_open) = changes.publish_open {
            self.shell.publish_open = publish_open;
            self.shell.publish_focus = publish_open;
        }
        if changes.close {
            self.shell.nav_open = false;
        }
        if changes.refresh {
            self.spawn_action(PendingAction::RefreshAll, ctx);
        }
        if sign_out_requested {
            self.spawn_action(PendingAction::Logout, ctx);
            self.shell.nav_open = false;
        }
    }
}
