//! Per-frame work before the screens are drawn: startup steps and lock gates, background
//! ticks, and screenshot capture. `eframe::App::update` calls these in order.

use super::central_margin;
use super::draw_sheet_input_gate;
use super::egui;
use super::phone_tabs;
use super::sheet_focus_guard;
#[cfg(target_os = "android")]
use super::store_android_context;
use super::theme;
use super::Arc;
use super::CrashDialog;
use super::CurrentScreen;
use super::PendingAction;
use super::PinpointAppUI;

/// Widest the content of a text screen grows on a big window, in points.
const READING_COLUMN: f32 = 920.0;

impl PinpointAppUI {
    /// Bring theme, font and text size in line with the saved choices.
    fn apply_appearance(&mut self, ctx: &egui::Context) {
        theme::sync_theme(ctx, self.prefs.theme_id());
        if self.applied_font.as_deref() != Some(self.prefs.font.as_str()) {
            super::fonts::apply(ctx, &self.prefs.font);
            self.applied_font = Some(self.prefs.font.clone());
        }
        // Only on a change, so the Ctrl +/- shortcuts keep working between changes.
        if self.applied_text_size != Some(self.prefs.text_size) {
            let factor = f32::from(self.prefs.text_size.clamp(70, 160)) / 100.0;
            ctx.set_zoom_factor(factor);
            self.applied_text_size = Some(self.prefs.text_size);
        }
    }

    /// Startup steps and lock gates. Returns true when this frame must stop before drawing.
    pub(super) fn start_frame(&mut self, ctx: &egui::Context) -> bool {
        if !self.theme_installed {
            self.theme_installed = true;
            theme::apply(ctx);
            // Live signals arrive on background threads; they wake the UI through this.
            let repaint_ctx = ctx.clone();
            self.app
                .set_repaint_hook(move || repaint_ctx.request_repaint());
        }
        self.apply_appearance(ctx);
        #[cfg(target_os = "android")]
        store_android_context(ctx);
        // Nothing of the app is shown until the keychain is open (Linux only).
        if let Some(gate) = self.keychain_gate.as_mut() {
            if !gate.show(ctx, &self.app) {
                return true;
            }
            self.keychain_gate = None;
        }
        if self.pin.enabled {
            self.update_focus_lock(ctx);
            if self.pin.locked {
                self.draw_lock_screen(ctx);
                return true;
            }
        }
        false
    }

    /// Ticks that run every frame: sign-out cleanup, crash and update checks, route, track
    /// and place-alert ticks, and restoring the last session.
    pub(super) fn tick_background(&mut self, ctx: &egui::Context) {
        if !self.app.is_signed_in() {
            self.account.delete_confirm.clear();
            self.account.delete_password.clear();
        }
        if !self.crash.checked {
            self.crash.checked = true;
            if let Some(stored) = crate::crash::pending_report() {
                self.crash.dialog = Some(CrashDialog::from_pending(stored));
            }
        }
        if !self.updates.check_started {
            self.updates.check_started = true;
            if self.prefs.update_check_on_launch
                && crate::prefs::update_check_due_for(
                    self.prefs.last_update_check_unix,
                    crate::prefs::now_unix(),
                    &self.prefs.last_update_check_version,
                    crate::update::current_version(),
                )
            {
                self.request_update_check(ctx);
            }
        }
        self.maybe_open_update_dialog();
        self.sync_route_results();
        self.tick_navigation();
        self.tick_track_recording(ctx);
        self.tick_place_alerts(ctx);
        if !self.session_restore_attempted {
            self.session_restore_attempted = true;
            if self.app.has_persisted_session() && !self.app.is_backend_unavailable() {
                self.spawn_action(PendingAction::RestorePersistedSession, ctx);
            }
        }
        #[cfg(target_os = "android")]
        if let Some(text) = crate::platform::take_shared_text() {
            if let Some(link) = crate::mobile::MobileDeepLink::parse_shared(&text) {
                tracing::info!(?link, "android: applied shared deep link");
                self.apply_deep_link(link);
            } else {
                tracing::warn!("android: shared text had no location or kiosk link");
                self.app.set_notice(Some(format!("Shared text: {text}")));
            }
        }
        if Self::is_compact(ctx) && self.shell.selected_place.is_none() {
            if let Some(place) = self
                .app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .selected_place
                .clone()
            {
                self.shell.selected_place = Some(place);
            }
        }
    }

    /// Screenshot mode: captures the window once the first frames have settled, then closes.
    /// Returns true when this frame must stop.
    pub(super) fn capture_screenshot(&mut self, ctx: &egui::Context) -> bool {
        // Screenshot mode: request a real window capture once the first
        // frames have settled, then write it and close.
        if self.app.screenshot_mode() && !self.app.screenshot_taken() {
            self.app.increment_screenshot_counter();
            let frame = self.app.screenshot_counter();
            if frame == 121 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                ctx.request_repaint();
            } else if frame > 121 {
                let captured = ctx.input(|input| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Screenshot { image, .. } => Some(Arc::clone(image)),
                        _ => None,
                    })
                });
                if let Some(image) = captured {
                    if let Some(path) = self.app.screenshot_path().clone() {
                        let mut rgba = Vec::with_capacity(image.pixels.len().saturating_mul(4));
                        for pixel in &image.pixels {
                            rgba.extend_from_slice(&pixel.to_array());
                        }
                        if let Some(buffer) = image::RgbaImage::from_raw(
                            image.size[0] as u32,
                            image.size[1] as u32,
                            rgba,
                        ) {
                            let _ = buffer.save(&path);
                        }
                    }
                    self.app.set_screenshot_taken(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return true;
                }
                if frame > 400 {
                    // A backend without readback support must not hang CI.
                    self.app.set_screenshot_taken(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return true;
                }
                ctx.request_repaint();
            }
        }

        false
    }

    /// Navigation drawer, phone tab bar and the sheet input gate, drawn before the central panel.
    pub(super) fn draw_chrome(&mut self, ctx: &egui::Context, compact: bool, auth_screen: bool) {
        if self.shell.nav_open {
            self.draw_nav_drawer(ctx, compact);
        }

        if compact && !auth_screen && !self.shell.nav_open {
            // Android 15 draws edge-to-edge; the bar reserves room for the
            // gesture navigation bar below its tabs.
            let unread = self
                .app
                .data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .unread_messages;
            if let Some(screen) = phone_tabs::draw_tab_bar(ctx, &self.app.current_screen(), unread)
            {
                self.app.set_screen(screen);
            }
        }

        if self.sheet_gate_active(ctx) {
            draw_sheet_input_gate(ctx);
        }
    }

    /// The central panel: header, update banner, toolbar and the active screen.
    pub(super) fn draw_central_panel(&mut self, ctx: &egui::Context, compact: bool) {
        let on_map = self.app.current_screen() == CurrentScreen::Map;
        let panel = if compact {
            egui::CentralPanel::default().frame(
                egui::Frame::NONE
                    .fill(theme::bg_col())
                    .inner_margin(central_margin(compact, on_map)),
            )
        } else {
            egui::CentralPanel::default()
        };
        self.draw_side_nav(ctx);
        self.draw_spot_pick_banner(ctx);
        self.draw_online_map_prompt(ctx);
        self.draw_wifi_prompt(ctx);
        panel.show(ctx, |ui| {
            self.draw_header_bar(ui, ctx);
            self.draw_update_banner(ui);
            // The People tab holds Friends and Sharing; the switch moves
            // between them without a bottom tab of its own.
            if matches!(
                self.app.current_screen(),
                CurrentScreen::Friends | CurrentScreen::Sharing
            ) {
                let current = self.app.current_screen();
                if let Some(screen) = phone_tabs::draw_people_switch(ui, &current) {
                    self.app.set_screen(screen);
                }
            }
            let screen = self.app.current_screen();
            // The map, the admin tables and the kiosk board use the whole width.
            if compact
                || matches!(
                    screen,
                    CurrentScreen::Map | CurrentScreen::Admin | CurrentScreen::Kiosk
                )
            {
                self.draw_current_screen(ui, ctx);
            } else {
                // Wide windows: keep text at a readable length instead of
                // stretching every card across the whole screen.
                let full = ui.max_rect();
                let width = full.width().min(READING_COLUMN);
                let column = egui::Rect::from_x_y_ranges(
                    full.center().x - width / 2.0..=full.center().x + width / 2.0,
                    full.y_range(),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    self.draw_current_screen(ui, ctx);
                });
            }
        });
    }

    /// The screen the person is on, drawn into the space under the header.
    fn draw_current_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.app.current_screen() {
            CurrentScreen::Map => {
                self.draw_map_screen(ui, ctx);
            }
            CurrentScreen::Today => {
                if self.app.is_signed_in() {
                    self.draw_today_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Today");
                }
            }
            CurrentScreen::Messages => {
                if self.app.is_signed_in() {
                    self.draw_messages_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Messages");
                }
            }
            CurrentScreen::Login => self.draw_login_form(ui, ctx),
            CurrentScreen::Register => self.draw_register(ui, ctx),
            CurrentScreen::Places => self.draw_places_screen(ui, ctx),
            CurrentScreen::Bookmarks => self.draw_bookmarks_screen(ui, ctx),
            CurrentScreen::Trips => {
                if self.app.is_signed_in() {
                    self.draw_trips_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Trips");
                }
            }
            CurrentScreen::Emergency => {
                if self.app.is_signed_in() {
                    self.draw_emergency_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Emergency");
                }
            }
            CurrentScreen::Profile => {
                if self.app.is_signed_in() {
                    self.draw_profile_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Profile");
                }
            }
            CurrentScreen::About => self.draw_about_screen(ui, ctx),
            CurrentScreen::Friends => {
                if self.app.is_signed_in() {
                    self.draw_friends_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Friends");
                }
            }
            CurrentScreen::Sharing => {
                if self.app.is_signed_in() {
                    self.draw_sharing_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Sharing");
                }
            }
            CurrentScreen::Admin => {
                if self.app.is_signed_in() {
                    self.draw_admin_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Admin");
                }
            }
            CurrentScreen::Kiosk => {
                self.draw_kiosk_screen(ui, ctx);
            }
            CurrentScreen::ChangePassword => {
                if self.app.is_signed_in() {
                    self.draw_change_password_screen(ui, ctx);
                } else {
                    self.draw_sign_in_required(ui, ctx, "Change Password");
                }
            }
        }
    }

    /// Dialogs drawn last: share sheet, recovery code, crash and update dialogs, and the focus guard.
    pub(super) fn draw_overlays(&mut self, ctx: &egui::Context) {
        self.draw_share_sheet(ctx);
        self.draw_recovery_code(ctx);
        self.draw_crash_dialog(ctx);
        self.draw_update_dialog(ctx);
        let gate_active = self.sheet_gate_active(ctx);
        sheet_focus_guard(ctx, gate_active, &mut self.shell.sheet_focus_guard);

        // Request repaint for animation/screenshot
        if self.app.screenshot_mode() && !self.app.screenshot_taken() {
            ctx.request_repaint();
        }
    }
}
