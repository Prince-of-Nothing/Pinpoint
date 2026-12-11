//! In-app update prompt: the launch update check, the banner and the update dialog.

use super::{egui, escape_dismisses, theme, CurrentScreen, PendingAction, PinpointAppUI, RichText};

impl PinpointAppUI {
    /// Record the check time, persist it, and start a GitHub releases check.
    /// Manual checks are always allowed; launch checks are throttled by
    /// [`crate::prefs::update_check_due`].
    pub(super) fn request_update_check(&mut self, ctx: &egui::Context) {
        self.prefs.last_update_check_unix = crate::prefs::now_unix();
        self.prefs.last_update_check_version = crate::update::current_version().to_string();
        self.save_prefs();
        self.spawn_action(PendingAction::CheckForUpdates, ctx);
    }

    /// Dismiss the banner for one release tag; a later release shows it again.
    pub(super) fn dismiss_update_banner(&mut self) {
        let tag = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match &data.update_status {
                crate::update::UpdateStatus::Available { latest, .. } => latest.tag.clone(),
                _ => return,
            }
        };
        self.prefs.dismissed_update_tag = tag;
        self.save_prefs();
    }

    /// Non-blocking banner shown when a newer GitHub release exists. It is
    /// deliberately visible on every screen except About (which has its own
    /// update card) and remembers a per-release dismissal.
    pub(super) fn draw_update_banner(&mut self, ui: &mut egui::Ui) {
        if self.app.current_screen() == CurrentScreen::About {
            return;
        }
        let latest = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            crate::update::banner_release(&data.update_status, &self.prefs.dismissed_update_tag)
                .cloned()
        };
        let Some(latest) = latest else { return };
        egui::Frame::new()
            .fill(theme::panel2_col())
            .stroke(egui::Stroke::new(1.0_f32, theme::accent_col()))
            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::MD))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Pinpoint {} is available (you have {}).",
                                latest.tag,
                                crate::update::current_version()
                            ))
                            .size(crate::ui::tokens::type_scale::LABEL)
                            .strong()
                            .color(theme::text_col()),
                        );
                        if cfg!(target_os = "android") {
                            if let Some(download) = latest.download_url() {
                                if ui.button("Download APK").clicked() {
                                    let _ = webbrowser::open(download);
                                }
                            }
                        }
                        if ui.button("What's new").clicked() {
                            self.app.set_screen(CurrentScreen::About);
                        }
                        if ui.button("Later").clicked() {
                            self.dismiss_update_banner();
                        }
                    });
                    let summary = crate::update::notes_plain(&latest.notes)
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if !summary.is_empty() {
                        theme::caption(ui, summary);
                    }
                });
            });
        ui.add_space(6.0);
    }

    /// Open the release-notes dialog once per available tag. Dismissing it
    /// stores the tag, so a later launch does not nag for the same release.
    pub(super) fn maybe_open_update_dialog(&mut self) {
        let tag = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            crate::update::banner_release(&data.update_status, &self.prefs.dismissed_update_tag)
                .map(|latest| latest.tag.clone())
        };
        if let Some(tag) = tag {
            if self.updates.dialog_for.as_deref() != Some(tag.as_str()) {
                self.updates.dialog_for = Some(tag);
                self.updates.dialog_open = true;
            }
        }
    }

    pub(super) fn draw_update_dialog(&mut self, ctx: &egui::Context) {
        if !self.updates.dialog_open {
            return;
        }
        let latest = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match &data.update_status {
                crate::update::UpdateStatus::Available { latest, .. } => Some(latest.clone()),
                _ => None,
            }
        };
        let Some(latest) = latest else {
            self.updates.dialog_open = false;
            return;
        };
        // The dialog is topmost; Escape dismisses it like "Later" does.
        if escape_dismisses(ctx.input(|i| i.key_pressed(egui::Key::Escape)), false) {
            self.updates.dialog_open = false;
            self.dismiss_update_banner();
            self.updates.dialog_for = None;
            return;
        }
        let mut open = self.updates.dialog_open;
        let mut close_and_dismiss = false;
        egui::Window::new(format!("Pinpoint {} is available", latest.tag))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "You have {}. Here is what changed:",
                        crate::update::current_version()
                    ))
                    .size(crate::ui::tokens::type_scale::CAPTION),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("update_dialog_notes")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(crate::update::notes_plain(&latest.notes))
                                .size(crate::ui::tokens::type_scale::CAPTION),
                        );
                    });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if cfg!(target_os = "android") {
                        if let Some(download) = latest.download_url() {
                            if theme::primary_button(ui, "Download APK").clicked() {
                                let _ = webbrowser::open(download);
                            }
                        }
                    }
                    if ui.button("Open release page").clicked() {
                        let _ = webbrowser::open(&latest.url);
                    }
                    if ui.button("Later").clicked() {
                        close_and_dismiss = true;
                    }
                });
                if cfg!(target_os = "android") {
                    if let Some(name) = latest.apk_name() {
                        let size = latest
                            .assets
                            .iter()
                            .find(|asset| asset.name == name)
                            .map(|asset| asset.size)
                            .unwrap_or(0);
                        ui.label(
                            RichText::new(format!(
                                "{name} · {:.1} MB · direct download",
                                size as f64 / 1_048_576.0
                            ))
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .color(theme::muted_col()),
                        );
                    }
                }
            });
        self.updates.dialog_open = open && !close_and_dismiss;
        if close_and_dismiss || !self.updates.dialog_open {
            self.dismiss_update_banner();
            self.updates.dialog_for = None;
        }
    }
}
