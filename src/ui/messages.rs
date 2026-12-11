//! E2E messages screen: inbox and a 1:1 thread. The app layer decrypts; this
//! module only renders plaintext and never touches ciphertext.

use super::{theme, PendingAction, PinpointAppUI};
use crate::models::{
    format_message_time, DecryptedMessage, MessageConversation, MessagePeer, SafetyState,
};
use crate::security::message_crypto::safety_number;
use eframe::egui::{self, RichText};
use std::collections::HashMap;

impl PinpointAppUI {
    pub fn draw_messages_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pending = self
            .messages
            .draft_restore
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        self.restore_failed_send(pending);
        // Unsent text belongs to one account: another account starts with none.
        let owner = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.user.as_ref().map(|user| user.id)
        };
        if self.messages.drafts_owner != owner {
            self.messages.drafts.clear();
            self.messages.draft.clear();
            self.messages.drafts_owner = owner;
        }
        if !self.messages.loaded {
            self.messages.loaded = true;
            self.spawn_action(PendingAction::RefreshMessages, ctx);
        }
        // Live updates (ADR 0030): a message signal reloads the open thread at once. The
        // five-second timer runs only while the messages stream is down.
        let refreshes = self.app.live().message_refreshes();
        let signal_due = refreshes != self.messages.seen_refreshes;
        self.messages.seen_refreshes = refreshes;
        let live = self.app.live().is_connected(crate::live::Channel::Messages);
        let now = std::time::Instant::now();
        let timer_due = !live
            && self
                .messages
                .poll_at
                .is_none_or(|last| now.duration_since(last).as_secs() >= 5);
        if timer_due {
            self.messages.poll_at = Some(now);
        }
        // An open thread must show incoming messages without a manual re-entry; the inbox
        // only needs its own refresh when closed.
        match self.messages.selected {
            Some(friend_id) if signal_due || timer_due => {
                self.spawn_action(PendingAction::LoadMessageThread { friend_id }, ctx);
            }
            None if timer_due => {
                self.spawn_action(PendingAction::RefreshMessages, ctx);
            }
            _ => {}
        }
        if !live {
            ctx.request_repaint_after(std::time::Duration::from_secs(5));
        }

        let (conversations, peer, messages, unread, has_older) = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                data.message_conversations.clone(),
                data.message_peer.clone(),
                data.message_messages.clone(),
                data.unread_messages,
                data.message_has_older,
            )
        };

        if Self::is_compact(ctx) {
            if self.messages.selected.is_none() {
                self.draw_message_inbox(ui, ctx, &conversations, unread);
            } else {
                self.draw_message_thread(ui, ctx, true, peer.as_ref(), &messages, has_older);
            }
        } else {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(300.0, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.draw_message_inbox(ui, ctx, &conversations, unread),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.draw_message_thread(
                            ui,
                            ctx,
                            false,
                            peer.as_ref(),
                            &messages,
                            has_older,
                        )
                    },
                );
            });
        }
    }

    fn draw_message_inbox(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        conversations: &[MessageConversation],
        unread: i64,
    ) {
        ui.horizontal(|ui| {
            ui.heading("Messages");
            if unread > 0 {
                ui.label(
                    RichText::new(format!("{unread} unread"))
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::accent_col()),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    self.spawn_action(PendingAction::RefreshMessages, ctx);
                }
            });
        });
        theme::caption(
            ui,
            "End-to-end encrypted 1:1 text. The server stores ciphertext only.",
        );
        ui.add_space(6.0);
        if conversations.is_empty() {
            theme::card(ui, |ui| {
                ui.label("No friends yet. Add a friend to start an encrypted conversation.");
            });
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("message_inbox")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for conversation in conversations {
                    let label = if conversation.unread > 0 {
                        format!("{}  ({})", conversation.full_name, conversation.unread)
                    } else {
                        conversation.full_name.clone()
                    };
                    let button = egui::Button::new(
                        RichText::new(label)
                            .size(crate::ui::tokens::type_scale::LABEL)
                            .color(theme::text_col()),
                    )
                    .fill(if conversation.unread > 0 {
                        theme::panel2_col()
                    } else {
                        theme::panel_col()
                    })
                    .stroke(egui::Stroke::new(1.0_f32, theme::border_col()))
                    .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::MD))
                    .min_size(egui::vec2(ui.available_width(), 44.0));
                    if ui.add(button).clicked() {
                        self.select_message_friend(conversation.user_id, ctx);
                    }
                    if let Some(last) = &conversation.last_message_at {
                        theme::caption(ui, format!("Last message {}", format_message_time(last)));
                    }
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_message_thread(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        compact: bool,
        peer: Option<&MessagePeer>,
        messages: &[DecryptedMessage],
        has_older: bool,
    ) {
        ui.horizontal_wrapped(|ui| {
            if compact && ui.button("Back").clicked() {
                self.park_open_draft();
                self.messages.selected = None;
                self.app.set_open_message_friend(None);
                self.messages.focus_composer = false;
            }
            match peer {
                Some(peer) => {
                    ui.heading(&peer.full_name);
                }
                None => {
                    ui.heading("Conversation");
                }
            }
        });
        if peer.is_none() {
            theme::caption(ui, "Loading or select a friend.");
        } else if peer.is_some_and(|peer| peer.key.is_none()) {
            theme::caption(ui, "Encryption key not published yet.");
        }
        let my_id = {
            let data = self.app.data();
            let id = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .user
                .as_ref()
                .map(|user| user.id);
            id
        };
        let my_bundle = self.app.message_public_bundle();
        if let Some(peer) = peer {
            let safety = my_bundle.as_ref().and_then(|mine| {
                peer.key.as_ref().and_then(|theirs| {
                    my_id.and_then(|id| safety_number(mine, id, theirs, peer.user_id))
                })
            });
            if let Some(safety) = safety {
                let state = {
                    let data = self.app.data();
                    let data = data
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    data.safety_state(peer.user_id, &safety)
                };
                // The number lives behind the "i" button, so the thread keeps
                // its room. The status word stays visible beside it.
                let info_id = egui::Id::new(("message_safety_info", peer.user_id));
                let mut info_open = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(info_id))
                    .unwrap_or(false);
                ui.horizontal(|ui| {
                    let info = ui.add(egui::Button::new("i").min_size(egui::vec2(44.0, 44.0)));
                    info.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Safety number")
                    });
                    if info.on_hover_text("Safety number").clicked() {
                        info_open = !info_open;
                    }
                    match state {
                        SafetyState::Verified => {
                            ui.label(
                                RichText::new("Verified")
                                    .size(crate::ui::tokens::type_scale::CAPTION)
                                    .color(theme::success_col()),
                            );
                        }
                        SafetyState::Changed => {
                            // A changed key is a warning, so it reads in the danger colour
                            // beside the header, not only inside the info window.
                            ui.label(
                                RichText::new("Key changed")
                                    .size(crate::ui::tokens::type_scale::CAPTION)
                                    .color(theme::danger_col()),
                            );
                        }
                        SafetyState::Unverified => {}
                    }
                });
                if info_open {
                    let mut open = true;
                    egui::Window::new("Safety number")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                        .show(ui.ctx(), |ui| {
                            ui.monospace(&safety);
                            theme::caption(
                                ui,
                                "Compare this with your friend in person to rule out a key swap.",
                            );
                            ui.add_space(8.0);
                            ui.label(safety_status_text(state));
                            if can_mark_verified(state)
                                && theme::primary_button(ui, "Mark as verified").clicked()
                            {
                                self.app.verify_message_peer(peer.user_id, &safety);
                            }
                        });
                    info_open = open;
                }
                ui.data_mut(|d| d.insert_temp(info_id, info_open));
            }
        }
        ui.separator();
        if has_older && ui.button("Load older messages").clicked() {
            if let Some(friend_id) = self.messages.selected {
                self.spawn_action(PendingAction::LoadOlderMessages { friend_id }, ctx);
            }
        }
        if messages.is_empty() {
            theme::card(ui, |ui| {
                ui.label("No messages yet. Say hello.");
            });
        }
        egui::ScrollArea::vertical()
            .id_salt("message_thread")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height((ui.available_height() - 64.0).max(160.0))
            .show(ui, |ui| {
                for message in messages {
                    let text = message
                        .text
                        .as_deref()
                        .unwrap_or("Unable to decrypt this message (the key changed).");
                    let fill = if message.mine {
                        theme::accent_col()
                    } else {
                        theme::panel2_col()
                    };
                    let ink = if message.mine {
                        theme::accent_ink_col()
                    } else {
                        theme::text_col()
                    };
                    let layout = if message.mine {
                        egui::Layout::right_to_left(egui::Align::TOP)
                    } else {
                        egui::Layout::left_to_right(egui::Align::TOP)
                    };
                    ui.with_layout(layout, |ui| {
                        egui::Frame::new()
                            .fill(fill)
                            .stroke(if message.mine {
                                egui::Stroke::NONE
                            } else {
                                egui::Stroke::new(1.0_f32, theme::border_col())
                            })
                            .shadow(if message.mine {
                                egui::Shadow::NONE
                            } else {
                                theme::card_shadow()
                            })
                            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::LG))
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_max_width((ui.available_width() * 0.72).max(180.0));
                                ui.label(
                                    RichText::new(text)
                                        .size(crate::ui::tokens::type_scale::LABEL)
                                        .color(ink),
                                );
                                let time = format_message_time(&message.created_at);
                                ui.label(
                                    RichText::new(time)
                                        .size(crate::ui::tokens::type_scale::CAPTION)
                                        .color(if message.mine {
                                            theme::accent_ink_col()
                                        } else {
                                            theme::muted_col()
                                        }),
                                );
                                if message.mine && message.read_at.is_some() {
                                    ui.label(
                                        RichText::new("Read")
                                            .size(crate::ui::tokens::type_scale::CAPTION)
                                            .color(theme::accent_ink_col()),
                                    );
                                }
                            });
                    });
                    ui.add_space(4.0);
                }
            });
        ui.separator();
        let Some(friend_id) = self.messages.selected else {
            return;
        };
        if peer.is_none() {
            return;
        }
        // A friend whose safety number changed must be compared again before
        // anything goes to them. The draft stays in the composer meanwhile.
        let send_allowed = match peer.and_then(|peer| self.peer_safety_state(peer)) {
            Some(state) => can_send_to(state),
            None => true,
        };
        if !send_allowed {
            theme::caption(
                ui,
                "Their safety number changed. Compare it again before you send.",
            );
        }
        ui.horizontal(|ui| {
            let send_width = 74.0;
            let input_width = (ui.available_width() - send_width - 8.0).max(120.0);
            let input = ui.add_sized(
                [input_width, 44.0],
                egui::TextEdit::singleline(&mut self.messages.draft)
                    .hint_text("Message (1-2000 characters)")
                    .char_limit(2000),
            );
            // The placeholder is the only hint on this compact bar, so the
            // field is also named for screen readers.
            input.widget_info(|| egui::WidgetInfo {
                label: Some("Message".to_owned()),
                ..egui::WidgetInfo::text_edit(
                    true,
                    &self.messages.draft,
                    &self.messages.draft,
                    "Message (1-2000 characters)",
                )
            });
            let enter = input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if composer_should_focus(self.messages.focus_composer, peer.is_some()) {
                input.request_focus();
                self.messages.focus_composer = false;
            }
            if (theme::primary_button(ui, "Send").clicked() || enter) && send_allowed {
                if let Some(text) = message_to_send(&self.messages.draft) {
                    self.messages.draft.clear();
                    self.spawn_action(PendingAction::SendMessage { friend_id, text }, ctx);
                }
            }
        });
    }

    /// The safety state of a friend's current key, or `None` while either side has
    /// no key to compare.
    fn peer_safety_state(&self, peer: &MessagePeer) -> Option<SafetyState> {
        let my_id = {
            let data = self.app.data();
            let id = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .user
                .as_ref()
                .map(|user| user.id);
            id
        };
        let mine = self.app.message_public_bundle()?;
        let theirs = peer.key.as_ref()?;
        let safety = safety_number(&mine, my_id?, theirs, peer.user_id)?;
        let data = self.app.data();
        let data = data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(data.safety_state(peer.user_id, &safety))
    }

    /// Keeps the open chat's unsent text under its friend and empties the composer.
    fn park_open_draft(&mut self) {
        let text = std::mem::take(&mut self.messages.draft);
        if let Some(friend_id) = self.messages.selected {
            park_draft(&mut self.messages.drafts, friend_id, text);
        }
    }

    /// A failed send goes back to the chat it was sent to: into the composer when that
    /// chat is open (a newer draft there wins), otherwise into that chat's drafts.
    fn restore_failed_send(&mut self, pending: Option<(i64, String)>) {
        let Some((friend_id, text)) = pending else {
            return;
        };
        if self.messages.selected == Some(friend_id) {
            restore_message_draft(&mut self.messages.draft, Some(text));
        } else {
            keep_failed_send(&mut self.messages.drafts, friend_id, text);
        }
    }

    pub(crate) fn select_message_friend(&mut self, friend_id: i64, ctx: &egui::Context) {
        self.park_open_draft();
        self.messages.selected = Some(friend_id);
        // Before the load starts, so a reply for the previous friend is already dropped.
        self.app.set_open_message_friend(Some(friend_id));
        self.messages.draft = take_draft(&mut self.messages.drafts, friend_id);
        self.messages.focus_composer = true;
        {
            let data = self.app.data();
            let mut data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.message_peer = None;
            data.message_messages.clear();
        }
        self.spawn_action(PendingAction::LoadMessageThread { friend_id }, ctx);
    }
}

/// Keeps a chat's unsent text. Empty text leaves no entry behind.
pub(crate) fn park_draft(drafts: &mut HashMap<i64, String>, friend_id: i64, text: String) {
    if text.is_empty() {
        drafts.remove(&friend_id);
    } else {
        drafts.insert(friend_id, text);
    }
}

/// Takes a chat's unsent text back, to show it in the composer.
pub(crate) fn take_draft(drafts: &mut HashMap<i64, String>, friend_id: i64) -> String {
    drafts.remove(&friend_id).unwrap_or_default()
}

/// Keeps a failed send in the drafts of the chat it was sent to. A draft typed there
/// since then wins.
pub(crate) fn keep_failed_send(drafts: &mut HashMap<i64, String>, friend_id: i64, text: String) {
    drafts.entry(friend_id).or_insert(text);
}

/// Put a failed send back in the composer, unless the user has typed a newer
/// draft in the meantime (the newer text wins).
pub(crate) fn restore_message_draft(current: &mut String, pending: Option<String>) {
    if current.is_empty() {
        if let Some(text) = pending {
            *current = text;
        }
    }
}

/// The text the composer may send: trimmed, not empty and at most 2000 characters.
pub(crate) fn message_to_send(draft: &str) -> Option<String> {
    let text = draft.trim();
    (!text.is_empty() && text.chars().count() <= 2000).then(|| text.to_string())
}

/// The composer asks for focus once, after the opened chat's peer has loaded.
pub(crate) fn composer_should_focus(requested: bool, peer_ready: bool) -> bool {
    requested && peer_ready
}

/// One line about a friend's safety number, shown in the info window.
pub(crate) fn safety_status_text(state: SafetyState) -> &'static str {
    match state {
        SafetyState::Unverified => "Not compared with your friend yet.",
        SafetyState::Verified => "You checked this number.",
        SafetyState::Changed => "The number changed, so compare it again before you trust it.",
    }
}

/// Only a number that is not yet checked offers "Mark as verified".
pub(crate) fn can_mark_verified(state: SafetyState) -> bool {
    state != SafetyState::Verified
}

/// Sending waits while a friend's safety number has changed and nobody has
/// compared it again. Marking it verified is the way back to sending.
pub(crate) fn can_send_to(state: SafetyState) -> bool {
    state != SafetyState::Changed
}

#[cfg(test)]
mod tests {
    use super::{
        composer_should_focus, keep_failed_send, message_to_send, park_draft,
        restore_message_draft, take_draft,
    };
    use std::collections::HashMap;

    #[test]
    fn a_draft_stays_with_its_own_friend() {
        let (bob, carol) = (9001, 9002);
        let mut drafts = HashMap::new();
        // Bob's chat is open with text typed; the user moves to Carol's chat.
        park_draft(&mut drafts, bob, "for bob".to_owned());
        assert_eq!(take_draft(&mut drafts, carol), "");
        park_draft(&mut drafts, carol, "for carol".to_owned());
        // Back to Bob: his text returns, and Carol's stays with her.
        assert_eq!(take_draft(&mut drafts, bob), "for bob");
        assert_eq!(take_draft(&mut drafts, carol), "for carol");
    }

    #[test]
    fn an_emptied_draft_leaves_no_entry_behind() {
        let mut drafts = HashMap::new();
        park_draft(&mut drafts, 9001, "unsent".to_owned());
        park_draft(&mut drafts, 9001, String::new());
        assert!(drafts.is_empty());
    }

    #[test]
    fn a_failed_send_goes_back_to_the_friend_it_was_sent_to() {
        let (bob, carol) = (9001, 9002);
        let mut drafts = HashMap::new();
        // The send to Bob fails while Carol's chat is open: Bob's draft gets the text,
        // and nothing is added to Carol's.
        keep_failed_send(&mut drafts, bob, "hello bob".to_owned());
        assert_eq!(drafts.get(&bob).map(String::as_str), Some("hello bob"));
        assert!(!drafts.contains_key(&carol));
        // A draft typed in Bob's chat since then is kept rather than overwritten.
        let mut newer = HashMap::new();
        newer.insert(bob, "typed since".to_owned());
        keep_failed_send(&mut newer, bob, "hello bob".to_owned());
        assert_eq!(newer.get(&bob).map(String::as_str), Some("typed since"));
    }
    use crate::models::SafetyState;

    #[test]
    fn empty_and_whitespace_drafts_are_not_sent() {
        assert_eq!(message_to_send(""), None);
        assert_eq!(message_to_send("  \n\t "), None);
    }

    #[test]
    fn a_normal_draft_is_trimmed_before_sending() {
        assert_eq!(
            message_to_send("  see you at 18:00 \n"),
            Some("see you at 18:00".to_string())
        );
    }

    #[test]
    fn the_2000_character_limit_is_inclusive() {
        let at_limit = "a".repeat(2000);
        assert_eq!(message_to_send(&at_limit), Some(at_limit.clone()));

        let over_limit = "a".repeat(2001);
        assert_eq!(message_to_send(&over_limit), None);
    }

    #[test]
    fn composer_focus_waits_for_the_peer_and_runs_once() {
        assert!(!composer_should_focus(false, true));
        assert!(!composer_should_focus(true, false));
        assert!(composer_should_focus(true, true));
    }

    #[test]
    fn failed_send_restores_only_an_empty_composer() {
        let mut draft = String::new();
        restore_message_draft(&mut draft, Some("lost text".into()));
        assert_eq!(draft, "lost text");

        let mut newer = "typed again".to_string();
        restore_message_draft(&mut newer, Some("old text".into()));
        assert_eq!(newer, "typed again");
        restore_message_draft(&mut newer, None);
        assert_eq!(newer, "typed again");
    }

    #[test]
    fn an_unchecked_number_says_it_has_not_been_compared() {
        assert_eq!(
            super::safety_status_text(SafetyState::Unverified),
            "Not compared with your friend yet."
        );
    }

    #[test]
    fn a_checked_number_says_so() {
        assert_eq!(
            super::safety_status_text(SafetyState::Verified),
            "You checked this number."
        );
    }

    #[test]
    fn a_changed_number_asks_for_a_new_comparison() {
        assert!(super::safety_status_text(SafetyState::Changed).contains("compare it again"));
    }

    #[test]
    fn only_a_number_not_yet_checked_offers_mark_as_verified() {
        assert!(super::can_mark_verified(SafetyState::Unverified));
        assert!(super::can_mark_verified(SafetyState::Changed));
        assert!(!super::can_mark_verified(SafetyState::Verified));
    }

    #[test]
    fn a_changed_safety_number_holds_sending_until_it_is_verified() {
        assert!(super::can_send_to(SafetyState::Unverified));
        assert!(super::can_send_to(SafetyState::Verified));
        assert!(!super::can_send_to(SafetyState::Changed));
    }
}
