//! Admin console + password screen.
//!
//! The web console has four modules (`admin/overview.js`, `users.js`,
//! `audit.js`, `diagnostics.js`); this screen mirrors them in one tabbed view.
use super::theme;
use super::{PendingAction, PinpointAppUI};
use eframe::egui::{self, RichText};
use serde_json::Value;

impl PinpointAppUI {
    pub fn draw_admin_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Admin Console");
        ui.add_space(4.0);
        theme::caption(ui, "Accounts, audit trail and diagnostics");
        ui.add_space(10.0);

        let (is_admin, my_id) = {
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
            (is_admin, data.user.as_ref().map(|u| u.id))
        };

        // Server-side authorization is authoritative; this is a fail-closed
        // UI hint, matching the web console's hidden Admin tab.
        if !is_admin {
            theme::card(ui, |ui| {
                ui.colored_label(
                    theme::danger_col(),
                    "Access denied: Admin or Administrator role required.",
                );
            });
            return;
        }

        if !self.admin.loaded {
            self.admin.loaded = true;
            self.spawn_action(PendingAction::AdminLoadOverview, ctx);
            self.spawn_action(PendingAction::AdminLoadUsers, ctx);
            self.spawn_action(PendingAction::AdminLoadAudit, ctx);
            self.spawn_action(PendingAction::AdminLoadDiagnostics { status: None }, ctx);
        }

        ui.horizontal_wrapped(|ui| {
            for (id, label) in [
                ("overview", "Overview"),
                ("users", "Users"),
                ("audit", "Audit"),
                ("diagnostics", "Diagnostics"),
            ] {
                if ui.selectable_label(self.admin.tab == id, label).clicked() {
                    self.admin.tab = id.to_string();
                }
            }
        });
        ui.separator();

        match self.admin.tab.as_str() {
            "users" => self.draw_admin_users(ui, ctx, my_id),
            "audit" => self.draw_admin_audit(ui),
            "diagnostics" => self.draw_admin_diagnostics(ui, ctx),
            _ => self.draw_admin_overview(ui, ctx),
        }
    }

    fn draw_admin_overview(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let overview = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.admin_overview.clone()
        };
        ui.horizontal(|ui| {
            theme::card_title(ui, "Deployment overview");
            if ui.button("Refresh").clicked() {
                self.spawn_action(PendingAction::AdminLoadOverview, ctx);
            }
        });
        match overview {
            Some(value) => {
                if let Some(version) = value["version"].as_str() {
                    ui.label(format!(
                        "Pinpoint {version} · in-memory view when no database is configured."
                    ));
                }
                ui.horizontal_wrapped(|ui| {
                    for (key, label) in [
                        ("users", "Users"),
                        ("active_users", "Active users"),
                        ("sessions", "Sessions"),
                        ("friendships", "Friendships"),
                        ("shares", "Shares"),
                        ("diagnostics", "Open reports"),
                        ("audit_events", "Audit events"),
                    ] {
                        egui::Frame::new()
                            .fill(theme::panel_col())
                            .stroke(egui::Stroke::new(1.0_f32, theme::border_col()))
                            .corner_radius(egui::CornerRadius::same(crate::ui::tokens::radius::MD))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(value[key].as_i64().unwrap_or(0).to_string())
                                            .size(crate::ui::tokens::type_scale::TITLE)
                                            .strong(),
                                    );
                                    ui.label(
                                        RichText::new(label)
                                            .size(crate::ui::tokens::type_scale::CAPTION),
                                    );
                                });
                            });
                    }
                });
            }
            None => {
                ui.label("Loading overview…");
            }
        }
    }

    fn draw_admin_users(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, my_id: Option<i64>) {
        let users = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.admin_users.clone()
        };
        egui::CollapsingHeader::new("Create user")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    theme::labelled_field(ui, "Email", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.admin.new_email)
                                .margin(crate::ui::theme::FIELD_MARGIN)
                                .hint_text("name@example.com")
                                .char_limit(254)
                                .desired_width(200.0),
                        )
                    });
                    ui.label("Full name");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.admin.new_name)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .char_limit(100)
                            .desired_width(180.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Role");
                    egui::ComboBox::from_id_salt("admin_new_role")
                        .selected_text(&self.admin.new_role)
                        .show_ui(ui, |ui| {
                            for candidate in ["resident", "admin", "administrator"] {
                                ui.selectable_value(
                                    &mut self.admin.new_role,
                                    candidate.to_string(),
                                    candidate,
                                );
                            }
                        });
                    ui.label("Temporary password");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.admin.new_password)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .char_limit(128)
                            .desired_width(180.0),
                    );
                });
                let can_create = self.admin.new_email.contains('@')
                    && !self.admin.new_name.trim().is_empty()
                    && self.admin.new_password.chars().count() >= 8;
                if ui
                    .add_enabled(can_create, egui::Button::new("Create user"))
                    .clicked()
                {
                    let email = self.admin.new_email.trim().to_string();
                    let full_name = self.admin.new_name.trim().to_string();
                    let role = self.admin.new_role.clone();
                    let password = std::mem::take(&mut self.admin.new_password);
                    self.spawn_action(
                        PendingAction::AdminCreateUser {
                            email,
                            full_name,
                            role,
                            password,
                        },
                        ctx,
                    );
                }
                ui.label(
                    RichText::new("The user must change this temporary password at first sign-in.")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::muted_col()),
                );
            });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            theme::labelled_field(ui, "Filter users", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.admin.search_query)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .hint_text("email, name or role")
                        .desired_width(260.0),
                )
            });
            if ui.button("Refresh").clicked() {
                self.spawn_action(PendingAction::AdminLoadUsers, ctx);
            }
        });
        ui.horizontal_wrapped(|ui| {
            theme::labelled_field(ui, "Temporary password for resets", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.admin.reset_password)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .char_limit(128)
                        .desired_width(220.0),
                )
            });
            ui.checkbox(&mut self.admin.reset_mfa, "Also clear MFA");
        });
        ui.label(
            RichText::new(
                "A reset revokes the account's sessions and forces a password change at next sign-in.",
            )
            .size(crate::ui::tokens::type_scale::CAPTION)
            .color(theme::muted_col()),
        );
        ui.add_space(4.0);
        let needle = self.admin.search_query.trim().to_lowercase();
        let rows: Vec<&Value> = users
            .iter()
            .filter(|user| {
                if needle.is_empty() {
                    return true;
                }
                ["email", "full_name", "role", "username"]
                    .iter()
                    .any(|key| {
                        user[*key]
                            .as_str()
                            .map(|v| v.to_lowercase().contains(&needle))
                            .unwrap_or(false)
                    })
            })
            .collect();
        if rows.is_empty() {
            ui.label("No matching users.");
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(440.0)
            .show(ui, |ui| {
                for user in rows {
                    let id = user["id"].as_i64().unwrap_or(0);
                    let email = user["email"].as_str().unwrap_or("");
                    let name = user["full_name"].as_str().unwrap_or("");
                    let username = user["username"].as_str().unwrap_or("");
                    let auth = user["auth_method"].as_str().unwrap_or("email");
                    let mut role = user["role"].as_str().unwrap_or("resident").to_string();
                    let mut active = user["is_active"].as_bool().unwrap_or(false);
                    let is_self = my_id == Some(id);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("#{id} {name}"));
                        ui.label(
                            RichText::new(format!("{email} · @{username} · {auth}"))
                                .size(crate::ui::tokens::type_scale::CAPTION),
                        );
                        if user["must_change_password"].as_bool().unwrap_or(false) {
                            ui.label(
                                RichText::new("must change password")
                                    .size(crate::ui::tokens::type_scale::CAPTION)
                                    .color(theme::accent_col()),
                            );
                        }
                        if user["mfa_enabled"].as_bool().unwrap_or(false) {
                            ui.label(
                                RichText::new("MFA")
                                    .size(crate::ui::tokens::type_scale::CAPTION)
                                    .color(theme::success_col()),
                            );
                        }
                        egui::ComboBox::from_id_salt(("admin_role", id))
                            .selected_text(&role)
                            .show_ui(ui, |ui| {
                                for candidate in ["resident", "admin", "administrator"] {
                                    ui.selectable_value(
                                        &mut role,
                                        candidate.to_string(),
                                        candidate,
                                    );
                                }
                            });
                        if !is_self && role != user["role"].as_str().unwrap_or("resident") {
                            self.spawn_action(
                                PendingAction::AdminUpdateUser {
                                    id,
                                    role: Some(role.clone()),
                                    is_active: None,
                                    must_change_password: None,
                                },
                                ctx,
                            );
                        }
                        if ui.checkbox(&mut active, "Active").changed() && !is_self {
                            self.spawn_action(
                                PendingAction::AdminUpdateUser {
                                    id,
                                    role: None,
                                    is_active: Some(active),
                                    must_change_password: None,
                                },
                                ctx,
                            );
                        }
                        if !is_self {
                            let flagged = user["must_change_password"].as_bool().unwrap_or(false);
                            let label = if flagged {
                                "Clear rotation"
                            } else {
                                "Require rotation"
                            };
                            if ui.button(label).clicked() {
                                self.spawn_action(
                                    PendingAction::AdminUpdateUser {
                                        id,
                                        role: None,
                                        is_active: None,
                                        must_change_password: Some(!flagged),
                                    },
                                    ctx,
                                );
                            }
                        }
                        if !is_self && ui.button("Delete").clicked() {
                            self.spawn_action(PendingAction::AdminDeleteUser { id }, ctx);
                        }
                        let reset_ready = self.admin.reset_password.trim().chars().count() >= 8;
                        if !is_self
                            && ui
                                .add_enabled(reset_ready, egui::Button::new("Reset password"))
                                .clicked()
                        {
                            let reset_mfa = self.admin.reset_mfa;
                            let temporary = std::mem::take(&mut self.admin.reset_password);
                            self.spawn_action(
                                PendingAction::AdminResetPassword {
                                    id,
                                    password: temporary,
                                    reset_mfa,
                                },
                                ctx,
                            );
                        }
                    });
                    ui.separator();
                }
            });
    }

    fn draw_admin_audit(&mut self, ui: &mut egui::Ui) {
        let entries = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.admin_audit.clone()
        };
        ui.label(RichText::new(format!("Audit events ({})", entries.len())).strong());
        if entries.is_empty() {
            ui.label("No audit events loaded.");
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(460.0)
            .show(ui, |ui| {
                for entry in &entries {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "#{} @{} {} → {}",
                            entry.id, entry.actor_username, entry.action, entry.target
                        ));
                        if let Some(detail) = &entry.detail {
                            ui.label(
                                RichText::new(detail).size(crate::ui::tokens::type_scale::CAPTION),
                            );
                        }
                        ui.label(
                            RichText::new(&entry.created_at)
                                .size(crate::ui::tokens::type_scale::CAPTION),
                        );
                    });
                    ui.separator();
                }
            });
    }

    fn draw_admin_diagnostics(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (reports, open, total) = {
            let data = self.app.data();
            let data = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                data.admin_reports.clone(),
                data.admin_report_open,
                data.admin_report_total,
            )
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{open} open · {total} matching"));
            let mut filter = self.admin.diag_filter.clone();
            egui::ComboBox::from_id_salt("admin_diag_status")
                .selected_text(if filter.is_empty() {
                    "All statuses"
                } else {
                    &filter
                })
                .show_ui(ui, |ui| {
                    for status in ["", "open", "triaged", "closed"] {
                        let label = if status.is_empty() {
                            "All statuses"
                        } else {
                            status
                        };
                        ui.selectable_value(&mut filter, status.to_string(), label);
                    }
                });
            if filter != self.admin.diag_filter {
                self.admin.diag_filter = filter.clone();
                self.spawn_action(
                    PendingAction::AdminLoadDiagnostics {
                        status: if filter.is_empty() {
                            None
                        } else {
                            Some(filter)
                        },
                    },
                    ctx,
                );
            }
            if ui.button("Refresh").clicked() {
                self.spawn_action(
                    PendingAction::AdminLoadDiagnostics {
                        status: if self.admin.diag_filter.is_empty() {
                            None
                        } else {
                            Some(self.admin.diag_filter.clone())
                        },
                    },
                    ctx,
                );
            }
        });
        if reports.is_empty() {
            ui.label("No reports.");
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(460.0)
            .show(ui, |ui| {
                for report in &reports {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "#{} {} · @{} · {}",
                            report.id,
                            report.category,
                            report.username.clone().unwrap_or_default(),
                            report.created_at
                        ));
                        let mut status = report.status.clone();
                        egui::ComboBox::from_id_salt(("admin_report_status", report.id))
                            .selected_text(&status)
                            .show_ui(ui, |ui| {
                                for candidate in ["open", "triaged", "closed"] {
                                    ui.selectable_value(
                                        &mut status,
                                        candidate.to_string(),
                                        candidate,
                                    );
                                }
                            });
                        if status != report.status {
                            self.spawn_action(
                                PendingAction::AdminUpdateReport {
                                    id: report.id,
                                    status,
                                },
                                ctx,
                            );
                        }
                    });
                    ui.label(
                        RichText::new(&report.message).size(crate::ui::tokens::type_scale::CAPTION),
                    );
                    ui.separator();
                }
            });
    }

    pub fn draw_change_password_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (forced, admin_reset) = {
            let binding = self.app.data();
            let data = binding
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                data.must_change_password,
                data.user.as_ref().is_some_and(|u| u.admin_reset_pending),
            )
        };

        ui.heading("Change Password");
        ui.add_space(8.0);

        if forced {
            ui.label("Your administrator requires a password change before continuing.");
            if admin_reset {
                ui.label(
                    "An administrator set this temporary password. Choose your own now; this notice ends when you do.",
                );
            }
            ui.add_space(8.0);
        }

        theme::card(ui, |ui| {
            if !forced {
                ui.add_space(4.0);
                theme::labelled_field(ui, "Current password", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.account.password_current)
                            .margin(crate::ui::theme::FIELD_MARGIN)
                            .password(true)
                            .char_limit(128)
                            .desired_width(250.0),
                    )
                });
                ui.add_space(8.0);
            }
            ui.add_space(4.0);
            theme::labelled_field(ui, "New password", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.account.password_new)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .char_limit(128)
                        .desired_width(250.0),
                )
            });
            ui.add_space(8.0);
            theme::labelled_field(ui, "Confirm new password", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.account.password_confirm)
                        .margin(crate::ui::theme::FIELD_MARGIN)
                        .password(true)
                        .char_limit(128)
                        .desired_width(250.0),
                )
            });
            ui.add_space(16.0);
            if theme::primary_button(ui, "Update Password").clicked() {
                let current = self.account.password_current.trim().to_string();
                let new_password = self.account.password_new.clone();
                let confirm = self.account.password_confirm.clone();

                // Same rules as the server: count characters, not UTF-8 bytes,
                // so an emoji password is not rejected after a round trip.
                let check = crate::security::validation::validate_password_change_form(
                    &current,
                    &new_password,
                    &confirm,
                    forced,
                );

                if !check.is_valid() {
                    self.app.set_error(Some(check.errors.join("; ")));
                } else {
                    self.account.password_current.clear();
                    self.account.password_new.clear();
                    self.account.password_confirm.clear();
                    self.spawn_action(
                        PendingAction::ChangePassword {
                            current: if forced { None } else { Some(current) },
                            new_password,
                            confirm,
                        },
                        ctx,
                    );
                }
            }
        });
    }
}
