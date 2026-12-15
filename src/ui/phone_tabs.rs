//! Phone shell: the four bottom tabs (Map, People, Today, Chats), the avatar
//! that opens the menu with Account, and the Friends | Sharing switch on the
//! People tab. Screen-to-tab mapping is plain data so it can be tested
//! without a frame; the drawing helpers only call it.

use super::theme;
use crate::app::CurrentScreen;
use eframe::egui::{self, RichText};

/// One of the four bottom tabs, in web order. Account lives in the avatar menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhoneTab {
    Map,
    People,
    Today,
    Chats,
}

impl PhoneTab {
    /// Tabs from left to right.
    pub(crate) const ALL: [PhoneTab; 4] = [
        PhoneTab::Map,
        PhoneTab::People,
        PhoneTab::Today,
        PhoneTab::Chats,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            PhoneTab::Map => "Map",
            PhoneTab::People => "People",
            PhoneTab::Today => "Today",
            PhoneTab::Chats => "Chats",
        }
    }

    /// The screen a tap opens. People opens Friends; Sharing is one tap away.
    pub(crate) fn screen(self) -> CurrentScreen {
        match self {
            PhoneTab::Map => CurrentScreen::Map,
            PhoneTab::People => CurrentScreen::Friends,
            PhoneTab::Today => CurrentScreen::Today,
            PhoneTab::Chats => CurrentScreen::Messages,
        }
    }

    /// The tab that owns a screen, or `None` for screens reached from the menu.
    pub(crate) fn owning(screen: &CurrentScreen) -> Option<PhoneTab> {
        match screen {
            CurrentScreen::Map => Some(PhoneTab::Map),
            CurrentScreen::Friends | CurrentScreen::Sharing => Some(PhoneTab::People),
            CurrentScreen::Today => Some(PhoneTab::Today),
            CurrentScreen::Messages => Some(PhoneTab::Chats),
            _ => None,
        }
    }
}

/// The two views behind the People tab, in switch order.
pub(crate) const PEOPLE_VIEWS: [(CurrentScreen, &str); 2] = [
    (CurrentScreen::Friends, "Friends"),
    (CurrentScreen::Sharing, "Sharing"),
];

/// The avatar letter: the first letter of the name in upper case, or `?`
/// when there is no name or it does not start with a letter.
pub(crate) fn avatar_initial(full_name: Option<&str>) -> char {
    full_name
        .and_then(|name| name.trim().chars().next())
        .filter(|c| c.is_alphabetic())
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('?')
}

/// Full height of the tab bar panel: a 4 pt top margin, the floating pill, and
/// a 20 pt bottom margin that keeps the pill clear of the gesture bar.
pub(crate) const BAR_HEIGHT: f32 = 78.0;
/// Side inset of the floating pill, as on the web tab bar.
const PILL_SIDE_INSET: i8 = 12;
/// Height of one tab's target inside the pill (at least 48 pt with the pill's
/// own 4 pt padding).
const TAB_HEIGHT: f32 = 48.0;
const PILL_PADDING: i8 = 4;
const TAB_BOTTOM_INSET: i8 = 20;

/// Draws the four-tab bar as a floating rounded pill over the bottom of the
/// screen. Returns the screen to open when a different tab is tapped; tapping
/// the tab that is already open does nothing, so a tap on People keeps Sharing
/// open.
pub(crate) fn draw_tab_bar(
    ctx: &egui::Context,
    current: &CurrentScreen,
    unread: i64,
) -> Option<CurrentScreen> {
    let owner = PhoneTab::owning(current);
    let mut chosen: Option<CurrentScreen> = None;
    egui::TopBottomPanel::bottom("mobile_tabbar")
        .resizable(false)
        .show_separator_line(false)
        .exact_height(BAR_HEIGHT)
        .frame(
            egui::Frame::NONE
                // Only the pill is painted; the map stays visible around it.
                .fill(egui::Color32::TRANSPARENT)
                .inner_margin(egui::Margin {
                    left: PILL_SIDE_INSET,
                    right: PILL_SIDE_INSET,
                    top: 4,
                    bottom: TAB_BOTTOM_INSET,
                }),
        )
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme::float_fill())
                .stroke(egui::Stroke::new(1.0_f32, theme::border_col()))
                .shadow(theme::float_shadow())
                .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::LG))
                .inner_margin(egui::Margin::same(PILL_PADDING))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let tab_width = ui.available_width() / PhoneTab::ALL.len() as f32;
                    ui.horizontal(|ui| {
                        for tab in PhoneTab::ALL {
                            let selected = owner == Some(tab);
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(tab_width, TAB_HEIGHT),
                                egui::Sense::click(),
                            );
                            let ink = if selected {
                                theme::accent_col()
                            } else {
                                theme::muted_col()
                            };
                            let painter = ui.painter();
                            if selected {
                                painter.rect_filled(
                                    rect.shrink(2.0),
                                    egui::CornerRadius::same(crate::ui::tokens::radius::LG),
                                    theme::panel2_col(),
                                );
                            }
                            paint_icon(painter, tab, rect.center() + egui::vec2(0.0, -8.0), ink);
                            painter.text(
                                rect.center() + egui::vec2(0.0, 13.0),
                                egui::Align2::CENTER_CENTER,
                                tab.label(),
                                egui::FontId::proportional(crate::ui::tokens::type_scale::LABEL),
                                ink,
                            );
                            if let Some(badge) = unread_badge(tab, unread) {
                                let centre = rect.center() + egui::vec2(14.0, -18.0);
                                painter.circle_filled(centre, 9.0, theme::accent_col());
                                painter.text(
                                    centre,
                                    egui::Align2::CENTER_CENTER,
                                    badge,
                                    egui::FontId::proportional(
                                        crate::ui::tokens::type_scale::CAPTION,
                                    ),
                                    theme::accent_ink_col(),
                                );
                            }
                            // Keyboard focus on a painted tab: a 2 px accent ring.
                            if response.has_focus() {
                                painter.rect_stroke(
                                    rect.shrink(1.0),
                                    egui::CornerRadius::same(crate::ui::tokens::radius::LG),
                                    egui::Stroke::new(2.0_f32, theme::accent_col()),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let accessible = tab_accessible_label(tab, unread);
                            // Announced as a button that is selected, not only coloured.
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Button,
                                    true,
                                    selected,
                                    accessible.clone(),
                                )
                            });
                            if response.clicked() && !selected {
                                chosen = Some(tab.screen());
                            }
                        }
                    });
                });
        });
    chosen
}

/// Paints the tab's line icon centred on `center`: a folded map, two people,
/// a clock, and a speech bubble. Drawn with the painter so the bar needs no
/// icon font.
fn paint_icon(painter: &egui::Painter, tab: PhoneTab, center: egui::Pos2, ink: egui::Color32) {
    let stroke = egui::Stroke::new(1.6_f32, ink);
    let at = |x: f32, y: f32| center + egui::vec2(x, y);
    match tab {
        PhoneTab::Map => {
            let outline = vec![
                at(-8.0, -6.0),
                at(-3.0, -8.0),
                at(3.0, -6.0),
                at(8.0, -8.0),
                at(8.0, 6.0),
                at(3.0, 8.0),
                at(-3.0, 6.0),
                at(-8.0, 8.0),
            ];
            painter.add(egui::Shape::closed_line(outline, stroke));
            painter.line_segment([at(-3.0, -8.0), at(-3.0, 6.0)], stroke);
            painter.line_segment([at(3.0, -6.0), at(3.0, 8.0)], stroke);
        }
        PhoneTab::People => {
            painter.circle_stroke(at(-3.0, -4.0), 3.5, stroke);
            painter.circle_stroke(at(4.5, -5.0), 2.8, stroke);
            let arc: Vec<egui::Pos2> = (0..=12)
                .map(|step| {
                    let angle = std::f32::consts::PI + step as f32 * std::f32::consts::PI / 12.0;
                    at(-3.0 + 6.5 * angle.cos(), 9.0 + 6.5 * angle.sin())
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
        PhoneTab::Today => {
            painter.circle_stroke(center, 8.0, stroke);
            painter.line_segment([center, at(0.0, -4.5)], stroke);
            painter.line_segment([center, at(3.5, 1.5)], stroke);
        }
        PhoneTab::Chats => {
            let bubble = egui::Rect::from_min_max(at(-8.0, -7.0), at(8.0, 4.0));
            painter.rect_stroke(
                bubble,
                egui::CornerRadius::same(crate::ui::tokens::radius::SM),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([at(-3.0, 4.0), at(-6.0, 8.0)], stroke);
            painter.line_segment([at(-6.0, 8.0), at(-1.0, 4.0)], stroke);
        }
    }
}

/// Friends | Sharing switch at the top of the People tab. Returns the view
/// that was tapped when it is not the one showing.
pub(crate) fn draw_people_switch(
    ui: &mut egui::Ui,
    current: &CurrentScreen,
) -> Option<CurrentScreen> {
    let mut chosen: Option<CurrentScreen> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let width = ui.available_width() / PEOPLE_VIEWS.len() as f32;
        for (screen, label) in PEOPLE_VIEWS {
            let selected = *current == screen;
            let text_color = if selected {
                theme::accent_ink_col()
            } else {
                theme::text_col()
            };
            let button = egui::Button::new(
                RichText::new(label)
                    .size(crate::ui::tokens::type_scale::LABEL)
                    .strong()
                    .color(text_color),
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
            .min_size(egui::vec2(width, TAB_HEIGHT))
            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::MD));
            let response = ui.add(button);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
            });
            if response.clicked() && !selected {
                chosen = Some(screen);
            }
        }
    });
    chosen
}

/// The account avatar in the compact header. Tapping it opens the menu, which
/// holds Account and the tools that are not tabs.
pub(crate) fn avatar_button(ui: &mut egui::Ui, full_name: Option<&str>) -> egui::Response {
    let letter = avatar_initial(full_name).to_string();
    let response = ui.add(
        egui::Button::new(
            RichText::new(letter)
                .size(crate::ui::tokens::type_scale::BODY_LG)
                .strong()
                .color(theme::accent_ink_col()),
        )
        .fill(theme::accent_col())
        .min_size(egui::vec2(44.0, 44.0))
        .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::LG)),
    );
    // The letter alone says nothing; the name says whose menu it opens.
    let spoken = account_menu_label(full_name);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, spoken.clone()));
    response.on_hover_text("Account and more")
}

/// What a screen reader says for the avatar: "Account menu", with the name
/// when there is one.
pub(crate) fn account_menu_label(full_name: Option<&str>) -> String {
    match full_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("Account menu, {name}"),
        None => "Account menu".to_string(),
    }
}

/// The badge on a tab, if it has one. Only Chats carries unread messages.
/// Counts above nine read "9+" so the badge stays small.
pub(crate) fn unread_badge(tab: PhoneTab, unread: i64) -> Option<String> {
    if tab != PhoneTab::Chats || unread <= 0 {
        return None;
    }
    Some(if unread > 9 {
        "9+".to_string()
    } else {
        unread.to_string()
    })
}

/// What a screen reader says for a tab, including its unread count.
pub(crate) fn tab_accessible_label(tab: PhoneTab, unread: i64) -> String {
    match unread_badge(tab, unread) {
        Some(_) => format!("{}, {unread} unread", tab.label()),
        None => tab.label().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_shows_four_tabs_in_web_order_with_short_labels() {
        let labels: Vec<&str> = PhoneTab::ALL.iter().map(|tab| tab.label()).collect();
        assert_eq!(labels, ["Map", "People", "Today", "Chats"]);
    }

    #[test]
    fn each_tab_opens_a_screen_that_it_owns() {
        for tab in PhoneTab::ALL {
            assert_eq!(PhoneTab::owning(&tab.screen()), Some(tab), "{tab:?}");
        }
    }

    #[test]
    fn people_tab_opens_friends_and_owns_sharing_too() {
        assert_eq!(PhoneTab::People.screen(), CurrentScreen::Friends);
        assert_eq!(
            PhoneTab::owning(&CurrentScreen::Sharing),
            Some(PhoneTab::People)
        );
    }

    #[test]
    fn chats_tab_opens_messages_and_today_opens_today() {
        assert_eq!(PhoneTab::Chats.screen(), CurrentScreen::Messages);
        assert_eq!(PhoneTab::Today.screen(), CurrentScreen::Today);
        assert_eq!(
            PhoneTab::owning(&CurrentScreen::Messages),
            Some(PhoneTab::Chats)
        );
    }

    #[test]
    fn screens_reached_from_the_menu_belong_to_no_tab() {
        for screen in [
            CurrentScreen::Profile,
            CurrentScreen::Places,
            CurrentScreen::Bookmarks,
            CurrentScreen::Trips,
            CurrentScreen::Emergency,
            CurrentScreen::About,
            CurrentScreen::Admin,
            CurrentScreen::Kiosk,
            CurrentScreen::ChangePassword,
            CurrentScreen::Login,
        ] {
            assert_eq!(PhoneTab::owning(&screen), None, "{screen:?}");
        }
    }

    #[test]
    fn people_switch_lists_friends_before_sharing() {
        let screens: Vec<CurrentScreen> = PEOPLE_VIEWS.iter().map(|(s, _)| s.clone()).collect();
        assert_eq!(screens, [CurrentScreen::Friends, CurrentScreen::Sharing]);
    }

    #[test]
    fn avatar_uses_the_first_letter_of_the_name_in_upper_case() {
        assert_eq!(avatar_initial(Some("ada lovelace")), 'A');
        assert_eq!(avatar_initial(Some("  Émile")), 'É');
    }

    /// Runs one frame of the bar on a 360 x 800 phone with the given events.
    fn bar_frame(
        ctx: &egui::Context,
        current: &CurrentScreen,
        events: Vec<egui::Event>,
    ) -> Option<CurrentScreen> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(360.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut chosen = None;
        let _ = ctx.run(input, |ctx| {
            chosen = draw_tab_bar(ctx, current, 0);
        });
        chosen
    }

    /// Presses and releases at `pos` over two frames, as a real tap does, and
    /// returns what the release frame chose.
    fn tap(ctx: &egui::Context, current: &CurrentScreen, pos: egui::Pos2) -> Option<CurrentScreen> {
        let press = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let release = vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = bar_frame(ctx, current, press);
        bar_frame(ctx, current, release)
    }

    /// Centre of tab `index` in the 360 pt wide bar: the 12 pt side inset, the
    /// pill's 4 pt padding, and four equal columns. The row starts 4 pt below
    /// the top of the bar plus the pill's 4 pt padding.
    fn tab_centre(index: usize) -> egui::Pos2 {
        let column = (360.0 - 2.0 * 12.0 - 2.0 * 4.0) / 4.0;
        egui::pos2(
            12.0 + 4.0 + column * (index as f32 + 0.5),
            800.0 - 78.0 + 4.0 + 4.0 + 24.0,
        )
    }

    #[test]
    fn tapping_a_tab_opens_its_screen() {
        let ctx = egui::Context::default();
        // Lay out the bar once so the taps have widget rects to hit.
        let _ = bar_frame(&ctx, &CurrentScreen::Map, Vec::new());

        assert_eq!(
            tap(&ctx, &CurrentScreen::Map, tab_centre(3)),
            Some(CurrentScreen::Messages),
            "Chats tab"
        );
        assert_eq!(
            tap(&ctx, &CurrentScreen::Map, tab_centre(1)),
            Some(CurrentScreen::Friends),
            "People tab"
        );
    }

    #[test]
    fn tapping_the_open_tab_keeps_the_current_screen() {
        let ctx = egui::Context::default();
        let _ = bar_frame(&ctx, &CurrentScreen::Sharing, Vec::new());

        // People is already open on Sharing; a tap on it must not reset to Friends.
        assert_eq!(tap(&ctx, &CurrentScreen::Sharing, tab_centre(1)), None);
    }

    #[test]
    fn avatar_falls_back_to_a_question_mark() {
        assert_eq!(avatar_initial(None), '?');
        assert_eq!(avatar_initial(Some("   ")), '?');
        assert_eq!(avatar_initial(Some("7 seas")), '?');
    }

    #[test]
    fn chats_shows_the_unread_count() {
        assert_eq!(unread_badge(PhoneTab::Chats, 3).as_deref(), Some("3"));
    }

    #[test]
    fn chats_shows_no_badge_when_nothing_is_unread() {
        assert_eq!(unread_badge(PhoneTab::Chats, 0), None);
    }

    #[test]
    fn only_chats_carries_a_badge() {
        assert_eq!(unread_badge(PhoneTab::Map, 5), None);
        assert_eq!(unread_badge(PhoneTab::People, 5), None);
    }

    #[test]
    fn large_counts_cap_at_nine_plus() {
        assert_eq!(unread_badge(PhoneTab::Chats, 12).as_deref(), Some("9+"));
    }

    #[test]
    fn the_avatar_is_announced_as_the_account_menu_with_the_name() {
        assert_eq!(account_menu_label(Some(" Ada ")), "Account menu, Ada");
        assert_eq!(account_menu_label(Some("  ")), "Account menu");
        assert_eq!(account_menu_label(None), "Account menu");
    }

    #[test]
    fn screen_readers_hear_the_unread_count_on_chats() {
        assert_eq!(tab_accessible_label(PhoneTab::Chats, 3), "Chats, 3 unread");
        assert_eq!(tab_accessible_label(PhoneTab::Chats, 0), "Chats");
    }
}
