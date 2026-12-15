//! Friends screen
use super::theme;
use super::{PendingAction, PinpointAppUI};
use crate::app::CurrentScreen;
use crate::models::{AppData, FriendLocation, Friendship};
use crate::ui::share_sheet::ShareSheet;
use eframe::egui::{self};
use std::collections::BTreeMap;

impl PinpointAppUI {
    pub fn draw_friends_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("friends_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_friends_body(ui, ctx));
    }

    fn draw_friends_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Friends");
        ui.add_space(4.0);
        theme::caption(ui, "Requests, accepted friends and sharing");
        ui.add_space(10.0);

        let (my_id, friendships, shares, locations, names, routes) = {
            let binding = self.app.data();
            let data = binding
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                data.user.as_ref().map(|u| u.id),
                data.friendships.clone(),
                data.shares.clone(),
                data.locations.clone(),
                known_names(&data),
                data.shared_routes.clone(),
            )
        };
        let now = chrono::Utc::now().timestamp();

        // Incoming requests (I am the receiver) — the only ones I can answer.
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Received Requests");
            ui.add_space(4.0);

            let received: Vec<Friendship> = friendships
                .iter()
                .filter(|f| f.status == "pending" && Some(f.receiver_id) == my_id)
                .cloned()
                .collect();

            if received.is_empty() {
                ui.label("No pending friend requests");
            } else {
                for req in &received {
                    let id = req.id;
                    let name = req.requester_name.clone();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(name);
                        ui.add_space(4.0);
                        if theme::primary_button(ui, "Accept").clicked() {
                            self.spawn_action(
                                PendingAction::RespondFriendship {
                                    id,
                                    action: "accept".to_string(),
                                },
                                ctx,
                            );
                        }
                        if ui.button("Reject").clicked() {
                            self.spawn_action(
                                PendingAction::RespondFriendship {
                                    id,
                                    action: "reject".to_string(),
                                },
                                ctx,
                            );
                        }
                    });
                }
            }
        });

        ui.add_space(8.0);

        // Outgoing requests (I am the requester) — no actions available.
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Sent Requests");
            ui.add_space(4.0);

            let sent: Vec<Friendship> = friendships
                .iter()
                .filter(|f| f.status == "pending" && Some(f.requester_id) == my_id)
                .cloned()
                .collect();

            if sent.is_empty() {
                ui.label("No sent requests");
            } else {
                for req in &sent {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} (awaiting response)", req.receiver_name));
                        if ui.button("Cancel").clicked() {
                            self.spawn_action(PendingAction::DeleteFriendship { id: req.id }, ctx);
                        }
                    });
                }
            }
        });

        ui.add_space(8.0);

        // Accepted friends, with per-friend sharing and removal.
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Friends");
            ui.add_space(4.0);
            let nicknames = self.nicknames_snapshot();
            let accepted: Vec<Friendship> = friendships
                .iter()
                .filter(|f| f.status == "accepted")
                .cloned()
                .collect();
            if self.friends.nickname_target.is_some() {
                self.draw_nickname_editor(ui);
            }
            if accepted.is_empty() {
                ui.label("No accepted friends yet.");
            } else {
                for friend in &accepted {
                    let (friend_id, handle) = friend_of(friend, my_id);
                    let handle = handle.to_string();
                    let shown = friend_label(friend, my_id, &nicknames, &names);
                    let location = locations.iter().find(|loc| loc.user_id == friend_id);
                    let mut sharing = friend_sharing_line(location, now);
                    if location.is_some() {
                        sharing = format!("Shares with you: {sharing}");
                    }
                    if let Some(route) = routes.iter().find(|route| route.user_id == friend_id) {
                        sharing = format!("{sharing}\n{}", route.status_line());
                    }
                    let nickname = nicknames.get(&friend_id).cloned();
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            avatar(ui, &shown, friend_id);
                            ui.label(&shown);
                            if shown != handle {
                                theme::caption(ui, format!("({handle})"));
                            }
                            if ui.button("Nickname").clicked() {
                                self.friends.nickname_target = Some(friend_id);
                                self.friends.nickname_draft = nickname.clone().unwrap_or_default();
                            }
                            if ui.button("Message").clicked() {
                                self.select_message_friend(friend_id, ctx);
                                self.app.set_screen(CurrentScreen::Messages);
                            }
                            if ui.button("Sharing").clicked() {
                                let mut sheet = ShareSheet::for_friendship(friend, my_id, &shares);
                                sheet.friend_name = shown.clone();
                                self.sharing.sheet = Some(sheet);
                            }
                            if ui.button("Remove").clicked() {
                                self.spawn_action(
                                    PendingAction::DeleteFriendship { id: friend.id },
                                    ctx,
                                );
                            }
                        });
                        theme::caption(ui, sharing);
                    });
                }
            }
        });

        ui.add_space(8.0);

        // Add new friend
        theme::full_card(ui, |ui| {
            theme::card_title(ui, "Add Friend");
            ui.add_space(4.0);
            theme::labelled_field(ui, "Username", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.friends.handle)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .hint_text("calm-otter-42")
                        .desired_width(220.0),
                )
            });
            ui.label("Type their username exactly. They find it on their Profile screen.");
            ui.add_space(8.0);
            if theme::primary_button(ui, "Send Request").clicked()
                && !self.friends.handle.trim().is_empty()
            {
                self.spawn_action(
                    PendingAction::SendFriendRequest {
                        handle: self.friends.handle.clone(),
                    },
                    ctx,
                );
            }
        });
    }
}

/// The other person in a friendship: their id and their handle.
pub(crate) fn friend_of(friendship: &Friendship, my_id: Option<i64>) -> (i64, &str) {
    if Some(friendship.requester_id) == my_id {
        (friendship.receiver_id, &friendship.receiver_name)
    } else {
        (friendship.requester_id, &friendship.requester_name)
    }
}

/// What to call a friend: my nickname for them, else their name, else their
/// handle. Friendships only carry handles, so names come from elsewhere.
pub(crate) fn friend_label(
    friendship: &Friendship,
    my_id: Option<i64>,
    nicknames: &BTreeMap<i64, String>,
    names: &BTreeMap<i64, String>,
) -> String {
    let (id, handle) = friend_of(friendship, my_id);
    nicknames
        .get(&id)
        .or_else(|| names.get(&id))
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(handle)
        .to_string()
}

/// Real names the app already holds, by user id: from the message inbox and
/// from the locations friends share.
pub(crate) fn known_names(data: &AppData) -> BTreeMap<i64, String> {
    data.message_conversations
        .iter()
        .map(|c| (c.user_id, c.full_name.clone()))
        .chain(
            data.locations
                .iter()
                .map(|l| (l.user_id, l.user_name.clone())),
        )
        .collect()
}

/// One line under a friend's name: what they share with you, and how old it
/// is. A friend who shares nothing says so, so the privacy state is always
/// visible.
pub(crate) fn friend_sharing_line(share: Option<&FriendLocation>, now_unix: i64) -> String {
    let Some(share) = share else {
        return "Not sharing location with you".to_string();
    };
    let precision = match share.precision_level.as_str() {
        "exact" => "Exact",
        "approximate" => "Approximate",
        "city_only" => "City only",
        _ => "Unknown precision",
    };
    let age = match crate::models::age_secs(&share.updated_at, now_unix) {
        Some(secs) if secs < 60 => "live now".to_string(),
        Some(secs) if secs < 3600 => format!("{} min ago", secs / 60),
        Some(secs) if secs < 86_400 => format!("{} h ago", secs / 3600),
        Some(secs) => format!("{} d ago", secs / 86_400),
        None => "time unknown".to_string(),
    };
    // A rough fix (Wi-Fi, say) must not look like a precise one.
    match share.accuracy {
        Some(metres) if share.precision_level == "exact" && metres > 100.0 => {
            format!("{precision} · {age} · within {metres:.0} m")
        }
        _ => format!("{precision} · {age}"),
    }
}

/// A round avatar with the friend's initials. The colour comes from the friend's
/// id, so it stays the same for that friend.
fn avatar(ui: &mut egui::Ui, name: &str, friend_id: i64) {
    avatar_sized(ui, name, friend_id, 28.0);
}

/// The same avatar at another size; the letters scale with the circle.
pub(super) fn avatar_sized(ui: &mut egui::Ui, name: &str, friend_id: i64, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let hue = crate::nicknames::avatar_hue(friend_id) / 360.0;
    let fill = egui::Color32::from(egui::ecolor::Hsva::new(hue, 0.45, 0.55, 1.0));
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        crate::nicknames::initials(name),
        egui::FontId::proportional(crate::ui::tokens::type_scale::CAPTION * size / 28.0),
        egui::Color32::WHITE,
    );
}

impl PinpointAppUI {
    /// The nicknames on this device. The file is read once and kept until a
    /// nickname is saved.
    pub(super) fn nicknames_snapshot(&mut self) -> std::collections::BTreeMap<i64, String> {
        if self.friends.nickname_cache.is_none() {
            self.friends.nickname_cache = Some(
                crate::nicknames::NicknameStore::default_location()
                    .load()
                    .unwrap_or_default(),
            );
        }
        self.friends.nickname_cache.clone().unwrap_or_default()
    }

    /// The nickname editor: a text box, Save and Cancel. It says plainly that the
    /// nickname stays on this device.
    fn draw_nickname_editor(&mut self, ui: &mut egui::Ui) {
        let Some(target) = self.friends.nickname_target else {
            return;
        };
        ui.vertical(|ui| {
            theme::caption(
                ui,
                "Nickname, on this device only. Your friend never sees it.",
            );
            ui.horizontal(|ui| {
                theme::labelled_field(ui, "Nickname", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.friends.nickname_draft)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(crate::nicknames::MAX_NICKNAME_CHARS),
                    )
                });
                if theme::primary_button(ui, "Save").clicked() {
                    self.save_nickname(target);
                }
                if ui.button("Cancel").clicked() {
                    self.friends.nickname_target = None;
                    self.friends.nickname_draft.clear();
                }
            });
        });
    }

    fn save_nickname(&mut self, friend_id: i64) {
        let draft = self.friends.nickname_draft.clone();
        match crate::nicknames::NicknameStore::default_location().set(friend_id, &draft) {
            Ok(()) => {
                self.friends.nickname_cache = None;
                self.friends.nickname_target = None;
                self.friends.nickname_draft.clear();
                self.app
                    .set_notice(Some("Nickname saved on this device.".to_string()));
            }
            Err(error) => self.app.set_error(Some(error.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_795_000_000;

    fn share(precision: &str, age_secs: i64) -> FriendLocation {
        let at = chrono::DateTime::from_timestamp(NOW - age_secs, 0)
            .unwrap()
            .to_rfc3339();
        FriendLocation {
            user_id: 7,
            user_name: "Sam".into(),
            latitude: 47.0,
            longitude: 28.8,
            precision_level: precision.into(),
            updated_at: at,
            accuracy: None,
        }
    }

    #[test]
    fn friend_who_shares_nothing_is_marked_not_sharing() {
        assert_eq!(
            friend_sharing_line(None, NOW),
            "Not sharing location with you"
        );
    }

    #[test]
    fn a_location_updated_just_now_reads_live_now() {
        let line = friend_sharing_line(Some(&share("exact", 10)), NOW);
        assert_eq!(line, "Exact · live now");
    }

    #[test]
    fn a_location_a_few_minutes_old_reads_in_minutes() {
        let line = friend_sharing_line(Some(&share("approximate", 5 * 60)), NOW);
        assert_eq!(line, "Approximate · 5 min ago");
    }

    #[test]
    fn an_old_city_only_location_reads_in_hours() {
        let line = friend_sharing_line(Some(&share("city_only", 2 * 3600 + 30)), NOW);
        assert_eq!(line, "City only · 2 h ago");
    }

    #[test]
    fn a_location_with_no_readable_time_says_so() {
        let mut loc = share("exact", 0);
        loc.updated_at = "not a time".into();
        assert_eq!(friend_sharing_line(Some(&loc), NOW), "Exact · time unknown");
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn a_friend_is_named_by_nickname_then_name_then_handle() {
        let friendship = Friendship {
            id: 1,
            requester_id: 7,
            receiver_id: 8,
            requester_name: "my-handle-1".into(),
            receiver_name: "tender-ember-2".into(),
            status: "accepted".into(),
            created_at: None,
            responded_at: None,
        };
        let mut nicknames = BTreeMap::new();
        let mut names = BTreeMap::new();
        let label = |nick: &_, name: &_| friend_label(&friendship, Some(7), nick, name);
        assert_eq!(label(&nicknames, &names), "tender-ember-2");
        names.insert(8, "Carol Demo".to_string());
        assert_eq!(label(&nicknames, &names), "Carol Demo");
        nicknames.insert(8, "Caz".to_string());
        assert_eq!(label(&nicknames, &names), "Caz");
    }

    #[test]
    fn a_rough_exact_fix_says_how_rough() {
        let mut share = FriendLocation {
            user_id: 1,
            user_name: "Bob".into(),
            latitude: 0.0,
            longitude: 0.0,
            precision_level: "exact".into(),
            updated_at: "1970-01-01T00:00:00Z".into(),
            accuracy: Some(30.0),
        };
        assert_eq!(friend_sharing_line(Some(&share), 10), "Exact · live now");
        share.accuracy = Some(850.0);
        assert_eq!(
            friend_sharing_line(Some(&share), 10),
            "Exact · live now · within 850 m"
        );
    }
}
