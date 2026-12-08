//! Sharing screen
use super::theme;
use super::{PendingAction, PinpointAppUI};
use crate::models::LocationShare;
use chrono::{DateTime, Utc};
use eframe::egui::{self};

/// How many people can see my location right now. The server shows a share
/// only while it is active and unexpired, on an accepted friendship, so this
/// counts one per such friendship. Shares a friend holds on me do not count.
pub(crate) fn people_who_can_see(
    shares: &[LocationShare],
    accepted_friendship_ids: &[i64],
    now: DateTime<Utc>,
) -> usize {
    let mut people: Vec<i64> = shares
        .iter()
        .filter(|share| share.direction != "from_friend")
        .filter(|share| accepted_friendship_ids.contains(&share.friendship_id))
        .filter(|share| share.is_active && not_expired(share, now))
        .map(|share| share.friendship_id)
        .collect();
    people.sort_unstable();
    people.dedup();
    people.len()
}

/// Mirrors the server: no expiry means the share stays on, and an expiry that
/// does not parse counts as already over.
fn not_expired(share: &LocationShare, now: DateTime<Utc>) -> bool {
    match share.expires_at.as_deref() {
        None => true,
        Some(raw) => DateTime::parse_from_rfc3339(raw)
            .map(|expiry| expiry.with_timezone(&Utc) > now)
            .unwrap_or(false),
    }
}

/// The quiet line under the sharing heading. Empty when nobody can see me.
pub(crate) fn visibility_line(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "1 person can see your location now.".to_string(),
        n => format!("{n} people can see your location now."),
    }
}

impl PinpointAppUI {
    pub fn draw_sharing_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .id_salt("sharing_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_sharing_body(ui, ctx));
    }

    fn draw_sharing_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Location Sharing");
        ui.add_space(4.0);
        theme::caption(ui, "Choose who sees your location, and how precisely");
        let visible = {
            let binding = self.app.data();
            let data = binding
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let accepted: Vec<i64> = data
                .friendships
                .iter()
                .filter(|f| f.status == "accepted")
                .map(|f| f.id)
                .collect();
            people_who_can_see(&data.shares, &accepted, Utc::now())
        };
        if visible > 0 {
            theme::caption(ui, visibility_line(visible));
        }
        ui.add_space(10.0);

        // Create new share targeting a selected accepted friendship.
        theme::card(ui, |ui| {
            theme::card_title(ui, "Share Location");
            ui.add_space(4.0);

            let accepted: Vec<(i64, String)> = {
                let binding = self.app.data();
                let data = binding
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                data.friendships
                    .iter()
                    .filter(|f| f.status == "accepted")
                    .map(|f| (f.id, format!("{} ↔ {}", f.requester_name, f.receiver_name)))
                    .collect()
            };

            if accepted.is_empty() {
                ui.label("Add an accepted friend first.");
            } else {
                ui.label("Share with:");
                for (id, label) in &accepted {
                    let selected = self.sharing.selected_friendship == Some(*id);
                    if ui.selectable_label(selected, label).clicked() {
                        self.sharing.selected_friendship = Some(*id);
                    }
                }
            }

            ui.add_space(4.0);

            let compact = Self::is_compact(ui.ctx());
            if compact {
                ui.label("Direction:");
            }
            ui.horizontal_wrapped(|ui| {
                if !compact {
                    ui.label("Direction:");
                }
                ui.selectable_value(
                    &mut self.sharing.direction,
                    "to_friend".to_string(),
                    "To friend",
                );
                ui.add_space(4.0);
                ui.selectable_value(
                    &mut self.sharing.direction,
                    "from_friend".to_string(),
                    "From friend",
                );
                ui.add_space(4.0);
                ui.selectable_value(&mut self.sharing.direction, "mutual".to_string(), "Mutual");
            });

            ui.add_space(4.0);
            if compact {
                ui.label("Precision:");
            }
            ui.horizontal_wrapped(|ui| {
                if !compact {
                    ui.label("Precision:");
                }
                ui.selectable_value(
                    &mut self.sharing.precision,
                    "exact".to_string(),
                    "Exact (GPS coordinates)",
                );
                ui.add_space(4.0);
                ui.selectable_value(
                    &mut self.sharing.precision,
                    "approximate".to_string(),
                    "Approximate (neighborhood)",
                );
                ui.add_space(4.0);
                ui.selectable_value(
                    &mut self.sharing.precision,
                    "city_only".to_string(),
                    "City only (city level)",
                );
            });

            ui.add_space(4.0);
            // Wraps on a narrow phone; the name is linked to the field either way.
            ui.horizontal_wrapped(|ui| {
                theme::labelled_field(ui, "Expires in (hours, blank = never)", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sharing.duration)
                            .hint_text("e.g. 24")
                            .desired_width(70.0),
                    )
                });
            });

            ui.add_space(12.0);
            if theme::primary_button(ui, "Create Share").clicked() {
                if let Some(friendship_id) = self.sharing.selected_friendship {
                    let dur = self.sharing.duration.trim().parse::<i64>().ok();
                    self.spawn_action(
                        PendingAction::CreateShareEx {
                            friendship_id,
                            direction: self.sharing.direction.clone(),
                            precision: self.sharing.precision.clone(),
                            duration_hours: dur,
                        },
                        ctx,
                    );
                } else {
                    self.app
                        .set_error(Some("Select a friend to share with first".to_string()));
                }
            }
        });

        ui.add_space(8.0);

        // Active shares
        theme::card(ui, |ui| {
            theme::card_title(ui, "Active Shares");
            ui.add_space(4.0);

            let binding = self.app.data();
            let data = binding
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if data.shares.is_empty() {
                ui.label("No active location sharing permissions");
            } else {
                for share in &data.shares {
                    let precision_color = match share.precision_level.as_str() {
                        "exact" => theme::success_col(),
                        "approximate" => theme::accent_col(),
                        "city_only" => theme::danger_col(),
                        _ => theme::muted_col(),
                    };
                    let is_active = share.is_active;
                    let share_id = share.id;
                    ui.horizontal_wrapped(|ui| {
                        let label_text = share
                            .label
                            .as_deref()
                            .map(str::trim)
                            .filter(|label| !label.is_empty())
                            .map(|label| format!("{label} · "))
                            .unwrap_or_default();
                        ui.colored_label(
                            precision_color,
                            format!(
                                "{label_text}{} sharing, {} · {}",
                                share.direction,
                                precision_words(&share.precision_level),
                                expiry_words(share.expires_at.as_deref())
                            ),
                        );
                        // Each row's buttons name the share they act on, so a
                        // screen reader does not hear "Pause" three times over.
                        let who = share_name(share.label.as_deref(), &share.direction);
                        let toggle = if is_active { "Pause" } else { "Resume" };
                        let toggled = ui.button(toggle);
                        toggled.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                format!("{toggle} share: {who}"),
                            )
                        });
                        if toggled.clicked() {
                            self.spawn_action(
                                PendingAction::ToggleShare {
                                    share_id,
                                    is_active: !is_active,
                                },
                                ctx,
                            );
                        }
                        // Delete asks once before it stops the share.
                        let confirm_id = egui::Id::new(("share_delete_confirm", share_id));
                        let confirming =
                            ui.data(|d| d.get_temp::<bool>(confirm_id).unwrap_or(false));
                        if confirming {
                            ui.colored_label(
                                theme::danger_col(),
                                format!("Delete share {who}? It cannot be undone."),
                            );
                            if ui.button("Yes, delete").clicked() {
                                ui.data_mut(|d| d.insert_temp(confirm_id, false));
                                self.spawn_action(PendingAction::DeleteShare { share_id }, ctx);
                            }
                            if ui.button("Cancel").clicked() {
                                ui.data_mut(|d| d.insert_temp(confirm_id, false));
                            }
                        } else {
                            let delete = ui.button("Delete");
                            delete.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    true,
                                    format!("Delete share: {who}"),
                                )
                            });
                            if delete.clicked() {
                                ui.data_mut(|d| d.insert_temp(confirm_id, true));
                            }
                        }
                    });
                }
            }
        });
    }
}

/// The name a screen reader gives a share's buttons: the share's own label
/// when it has one, otherwise its direction.
pub(crate) fn share_name(label: Option<&str>, direction: &str) -> String {
    label
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .unwrap_or(direction)
        .to_string()
}

/// A share's precision in plain words, not the stored value.
pub(crate) fn precision_words(level: &str) -> &'static str {
    match level {
        "exact" => "exact location",
        "approximate" => "approximate area",
        "city_only" => "city only",
        _ => "precision unknown",
    }
}

/// When a share ends, in plain words. Only a share with no end date is "never".
pub(crate) fn expiry_words(expires_at: Option<&str>) -> String {
    match expires_at.map(str::trim).filter(|value| !value.is_empty()) {
        Some(when) => format!("expires {when}"),
        None => "never expires".to_string(),
    }
}

#[cfg(test)]
mod wording_tests {
    use super::*;

    #[test]
    fn precision_is_said_in_words() {
        assert_eq!(precision_words("city_only"), "city only");
        assert_eq!(precision_words("approximate"), "approximate area");
        assert_eq!(precision_words("exact"), "exact location");
    }

    #[test]
    fn a_share_without_an_end_date_says_never() {
        assert_eq!(expiry_words(None), "never expires");
        assert_eq!(expiry_words(Some("  ")), "never expires");
        assert_eq!(expiry_words(Some("2026-12-06")), "expires 2026-12-06");
    }

    #[test]
    fn buttons_name_the_share_by_its_label_or_direction() {
        assert_eq!(share_name(Some(" Work trip "), "outgoing"), "Work trip");
        assert_eq!(share_name(Some(" "), "outgoing"), "outgoing");
        assert_eq!(share_name(None, "incoming"), "incoming");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn share(
        friendship_id: i64,
        direction: &str,
        is_active: bool,
        expires_at: Option<&str>,
    ) -> LocationShare {
        LocationShare {
            id: friendship_id * 10,
            friendship_id,
            owner_id: 9,
            direction: direction.to_string(),
            precision_level: "exact".to_string(),
            is_active,
            last_location_update_at: None,
            expires_at: expires_at.map(str::to_string),
            label: None,
        }
    }

    fn noon() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 12, 0, 0).unwrap()
    }

    #[test]
    fn counts_one_person_per_accepted_friend_with_a_live_share() {
        let shares = vec![
            share(1, "to_friend", true, None),
            share(1, "mutual", true, None),
            share(2, "to_friend", false, None),
            share(3, "mutual", true, Some("2026-12-03T11:00:00Z")),
            share(4, "to_friend", true, None),
            share(2, "from_friend", true, None),
        ];
        assert_eq!(people_who_can_see(&shares, &[1, 2, 3], noon()), 1);
    }

    #[test]
    fn a_share_that_has_not_expired_yet_counts() {
        let later = vec![share(3, "to_friend", true, Some("2026-12-03T13:00:00Z"))];
        assert_eq!(people_who_can_see(&later, &[3], noon()), 1);
        let unreadable = vec![share(3, "to_friend", true, Some("tomorrow"))];
        assert_eq!(people_who_can_see(&unreadable, &[3], noon()), 0);
    }

    #[test]
    fn the_line_is_empty_for_nobody_and_names_the_count_otherwise() {
        assert_eq!(visibility_line(0), "");
        assert_eq!(visibility_line(1), "1 person can see your location now.");
        assert_eq!(visibility_line(3), "3 people can see your location now.");
    }
}
