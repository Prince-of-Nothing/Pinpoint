//! Passphrase gate for the keychain on Linux without a Secret Service (SEC-47).
//!
//! The keys Pinpoint keeps on this computer are stored behind a passphrase. The
//! gate is drawn at launch, before any data, and stays up until the keychain is
//! open. The passphrase never leaves this screen: it is wiped after each try.

use super::theme;
use crate::app::PinpointApp;
use crate::security::keychain::{self, WrongPassphrase, MIN_PASSPHRASE_CHARS};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use zeroize::Zeroize;

pub(crate) struct KeychainGate {
    dir: PathBuf,
    /// No passphrase has been set yet, so the screen asks for it twice.
    creating: bool,
    passphrase: String,
    confirm: String,
    error: Option<String>,
    focus_requested: bool,
}

impl KeychainGate {
    pub(crate) fn new(dir: PathBuf) -> Self {
        let creating = !keychain::passphrase_is_set(&dir);
        Self {
            dir,
            creating,
            passphrase: String::new(),
            confirm: String::new(),
            error: None,
            focus_requested: true,
        }
    }

    /// Draw the gate. Returns true once the keychain is open and attached to
    /// the app, so the caller can drop the gate and show the app.
    pub(crate) fn show(&mut self, ctx: &egui::Context, app: &PinpointApp) -> bool {
        let mut unlocked = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::bg_col())
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    let (title, hint) = if self.creating {
                        (
                            "Choose a passphrase",
                            "It protects the keys Pinpoint keeps on this computer. \
                             Nobody can recover it for you, so keep it safe.",
                        )
                    } else {
                        (
                            "Enter your passphrase",
                            "It opens the keys Pinpoint keeps on this computer.",
                        )
                    };
                    ui.label(
                        RichText::new(title)
                            .size(crate::ui::tokens::type_scale::DISPLAY)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(hint)
                            .size(crate::ui::tokens::type_scale::LABEL)
                            .color(theme::muted_col()),
                    );
                    ui.add_space(20.0);

                    let field = theme::labelled_field(ui, "Passphrase", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.passphrase)
                                .margin(crate::ui::theme::FIELD_MARGIN)
                                .password(true)
                                .desired_width(240.0),
                        )
                    });
                    if self.focus_requested {
                        field.request_focus();
                        self.focus_requested = false;
                    }
                    let mut submitted =
                        field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let confirm = if self.creating {
                        ui.add_space(8.0);
                        let repeat = theme::labelled_field(ui, "Repeat passphrase", |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.confirm)
                                    .margin(crate::ui::theme::FIELD_MARGIN)
                                    .password(true)
                                    .desired_width(240.0),
                            )
                        });
                        submitted |=
                            repeat.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        Some(self.confirm.as_str())
                    } else {
                        None
                    };
                    ui.add_space(10.0);

                    let ready = !self.passphrase.is_empty()
                        && confirm.is_none_or(|repeat| !repeat.is_empty());
                    let label = if self.creating {
                        "Create keychain"
                    } else {
                        "Unlock"
                    };
                    if ui.add_enabled(ready, egui::Button::new(label)).clicked()
                        || (submitted && ready)
                    {
                        unlocked = self.submit(app);
                    }
                    if let Some(error) = &self.error {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(error)
                                .size(crate::ui::tokens::type_scale::CAPTION)
                                .color(theme::danger_col()),
                        );
                    }
                });
            });
        unlocked
    }

    /// Open the keychain with the typed passphrase and attach it to the app.
    fn submit(&mut self, app: &PinpointApp) -> bool {
        let repeat = self.creating.then_some(self.confirm.as_str());
        if let Some(problem) = passphrase_problem(&self.passphrase, repeat) {
            self.error = Some(problem);
            self.focus_requested = true;
            return false;
        }
        match keychain::open_with_passphrase(self.dir.clone(), &self.passphrase) {
            Ok(keychain) => match app.key_manager().attach_keychain(keychain) {
                Ok(()) => {
                    self.wipe();
                    true
                }
                Err(error) => {
                    self.error = Some(format!("The keychain could not be used: {error}"));
                    false
                }
            },
            Err(error) if error.downcast_ref::<WrongPassphrase>().is_some() => {
                self.passphrase.zeroize();
                self.error = Some("That passphrase does not open this keychain.".to_string());
                self.focus_requested = true;
                false
            }
            Err(error) => {
                self.error = Some(format!("The keychain could not be opened: {error}"));
                false
            }
        }
    }

    fn wipe(&mut self) {
        self.passphrase.zeroize();
        self.confirm.zeroize();
        self.error = None;
    }
}

impl Drop for KeychainGate {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Why the typed passphrase cannot be used, or `None` when it can. `repeat` is
/// the second entry when a new passphrase is being chosen.
pub(crate) fn passphrase_problem(passphrase: &str, repeat: Option<&str>) -> Option<String> {
    if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
        return Some(format!("Use at least {MIN_PASSPHRASE_CHARS} characters."));
    }
    match repeat {
        Some(repeat) if repeat != passphrase => {
            Some("The two passphrases do not match.".to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::passphrase_problem;

    #[test]
    fn a_short_passphrase_is_refused() {
        assert!(passphrase_problem("short", None).is_some());
        assert!(passphrase_problem("long enough", None).is_none());
    }

    #[test]
    fn a_new_passphrase_must_be_repeated_exactly() {
        assert!(passphrase_problem("long enough", Some("long enogh")).is_some());
        assert!(passphrase_problem("long enough", Some("long enough")).is_none());
    }
}
