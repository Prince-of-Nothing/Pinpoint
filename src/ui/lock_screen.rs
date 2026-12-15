//! PIN and biometric lock screen: drawing, unlock attempts and the Android biometric prompt.

use super::{egui, theme, PinpointAppUI, RichText};

impl PinpointAppUI {
    #[cfg(target_os = "android")]
    pub(super) fn tick_android_biometric(&mut self) {
        if !self.prefs.biometric_unlock {
            return;
        }
        if !self.pin.biometric_auto_prompted {
            self.pin.biometric_auto_prompted = true;
            if !crate::platform::biometric_supported() {
                self.prefs.biometric_unlock = false;
                self.save_prefs();
                self.pin.error = Some("Biometrics are unavailable here; use your PIN.".to_string());
                return;
            }
            let _ = crate::platform::start_biometric();
        }
        match crate::platform::poll_biometric() {
            crate::platform::BiometricStatus::Success => {
                self.pin.locked = false;
                self.pin.input.clear();
                self.pin.error = None;
                self.pin.retry_at = None;
                self.pin.biometric_auto_prompted = false;
                tracing::info!("app lock: unlocked with biometrics");
            }
            crate::platform::BiometricStatus::Failed => {
                if self.pin.error.is_none() {
                    self.pin.error = Some("Biometrics cancelled; use your PIN.".to_string());
                }
            }
            crate::platform::BiometricStatus::Unavailable => {
                self.prefs.biometric_unlock = false;
                self.save_prefs();
                self.pin.error = Some("Biometrics are unavailable here; use your PIN.".to_string());
            }
            _ => {}
        }
    }

    pub(super) fn draw_lock_screen(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "android")]
        {
            self.tick_android_biometric();
            if !self.pin.locked {
                return;
            }
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::bg_col())
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.label(
                        RichText::new("Pinpoint is locked")
                            .size(crate::ui::tokens::type_scale::DISPLAY)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Enter your on-device PIN to view locations.")
                            .size(crate::ui::tokens::type_scale::LABEL)
                            .color(theme::muted_col()),
                    );
                    ui.add_space(20.0);
                    let response = theme::labelled_field(ui, "PIN", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pin.input)
                                .margin(crate::ui::theme::FIELD_MARGIN)
                                .password(true)
                                .char_limit(12)
                                .desired_width(160.0),
                        )
                    });
                    if self.pin.focus_requested {
                        response.request_focus();
                        self.pin.focus_requested = false;
                    }
                    let submitted =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(10.0);
                    let retry_secs = self
                        .pin
                        .retry_at
                        .and_then(|at| at.checked_duration_since(std::time::Instant::now()))
                        .map(|d| d.as_secs() + 1)
                        .unwrap_or(0);
                    let can_try = retry_secs == 0 && !self.pin.input.is_empty();
                    if ui
                        .add_enabled(can_try, egui::Button::new("Unlock"))
                        .clicked()
                        || (submitted && can_try)
                    {
                        self.attempt_unlock();
                    }
                    if retry_secs > 0 {
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                        ui.label(
                            RichText::new(format!("Try again in {retry_secs}s."))
                                .size(crate::ui::tokens::type_scale::CAPTION)
                                .color(theme::accent_col()),
                        );
                    } else if let Some(error) = &self.pin.error {
                        ui.label(
                            RichText::new(error)
                                .size(crate::ui::tokens::type_scale::CAPTION)
                                .color(theme::danger_col()),
                        );
                    }
                    #[cfg(target_os = "android")]
                    if self.prefs.biometric_unlock && crate::platform::biometric_supported() {
                        ui.add_space(8.0);
                        if ui.button("Unlock with biometrics").clicked() {
                            self.pin.error = None;
                            self.pin.biometric_auto_prompted = true;
                            let _ = crate::platform::start_biometric();
                        }
                    }
                });
            });
    }

    pub(super) fn attempt_unlock(&mut self) {
        let store = crate::app_lock::LockStore::default_location();
        match store.attempt(&self.pin.input) {
            crate::app_lock::LockAttempt::Unlocked => {
                self.pin.locked = false;
                self.pin.input.clear();
                self.pin.error = None;
                self.pin.retry_at = None;
                tracing::info!("app lock: unlocked");
            }
            crate::app_lock::LockAttempt::Wrong {
                failures,
                retry_after_ms,
            } => {
                let secs = retry_after_ms.div_ceil(1000);
                self.pin.retry_at = Some(
                    std::time::Instant::now() + std::time::Duration::from_millis(retry_after_ms),
                );
                self.pin.error = Some(if failures >= 3 {
                    format!("Wrong PIN ({secs}s lockout).")
                } else {
                    "Wrong PIN.".to_string()
                });
                self.pin.input.clear();
                self.pin.focus_requested = true;
            }
            crate::app_lock::LockAttempt::LockedOut { retry_after_ms } => {
                let secs = retry_after_ms.div_ceil(1000);
                self.pin.retry_at = Some(
                    std::time::Instant::now() + std::time::Duration::from_millis(retry_after_ms),
                );
                self.pin.error = Some(format!("Locked. Try again in {secs}s."));
                self.pin.input.clear();
                self.pin.focus_requested = true;
            }
        }
    }
}
