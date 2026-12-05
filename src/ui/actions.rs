//! Background work for `PendingAction`s. `run` is the exhaustive router: a new
//! action does not compile until it is routed here. The arms are the bodies that
//! `spawn_action` used to run inline; domain modules take them over one at a time.
mod account;

mod social;

mod today;

mod geo;

use super::PendingAction;
use crate::app::PinpointApp;
use std::sync::Mutex;

/// Runs one action on the runtime. `note_saved` and `restore_draft` are the two
/// hand-off slots the screens read after the action finishes.
pub(super) async fn run(
    app: &PinpointApp,
    note_saved: &Mutex<Option<(String, String)>>,
    restore_draft: &Mutex<Option<String>>,
    action: PendingAction,
) {
    match action {
        PendingAction::Login {
            email,
            password,
            totp,
        } => account::login(app, email, password, totp).await,
        PendingAction::Register {
            email,
            password,
            full_name,
        } => account::register(app, email, password, full_name).await,
        PendingAction::Logout => account::logout(app).await,
        PendingAction::RestorePersistedSession => account::restore_persisted_session(app).await,
        PendingAction::AnonymousSignIn => account::anonymous_sign_in(app).await,
        PendingAction::RecoverAnonymous { code } => account::recover_anonymous(app, code).await,
        PendingAction::SendFriendRequest { handle } => {
            social::send_friend_request(app, handle).await
        }
        PendingAction::RespondFriendship { id, action } => {
            social::respond_friendship(app, id, action).await
        }
        PendingAction::CreateShare {
            friendship_id,
            direction,
            precision,
        } => social::create_share(app, friendship_id, direction, precision).await,
        PendingAction::ToggleShare {
            share_id,
            is_active,
        } => social::toggle_share(app, share_id, is_active).await,
        PendingAction::ChangePassword {
            current,
            new_password,
            confirm,
        } => account::change_password(app, current, new_password, confirm).await,
        PendingAction::PublishLocation { lat, lon, accuracy } => {
            today::publish_location(app, lat, lon, accuracy).await
        }
        PendingAction::CreateNote {
            latitude,
            longitude,
            label,
            message,
        } => today::create_note(app, note_saved, latitude, longitude, label, message).await,
        PendingAction::DeleteNote { id } => today::delete_note(app, id).await,
        PendingAction::RefreshToday => today::refresh_today(app).await,
        PendingAction::SearchPlaces { query } => geo::search_places(app, query).await,
        PendingAction::DeleteShare { share_id } => social::delete_share(app, share_id).await,
        PendingAction::CreateShareEx {
            friendship_id,
            direction,
            precision,
            duration_hours,
        } => {
            social::create_share_ex(app, friendship_id, direction, precision, duration_hours).await
        }
        PendingAction::DeleteFriendship { id } => social::delete_friendship(app, id).await,
        PendingAction::SaveShare {
            friendship_id,
            share_id,
            enabled,
            precision,
            duration_hours,
            label,
        } => {
            social::save_share(
                app,
                friendship_id,
                share_id,
                enabled,
                precision,
                duration_hours,
                label,
            )
            .await
        }
        PendingAction::CreateCheckIn {
            lat,
            lon,
            note,
            kind,
        } => today::create_check_in(app, lat, lon, note, kind).await,
        PendingAction::TriggerEmergency { lat, lon } => {
            today::trigger_emergency(app, lat, lon).await
        }
        PendingAction::Route { from, to, mode } => geo::route(app, from, to, mode).await,
        PendingAction::PlanRoute {
            from,
            to,
            mode,
            via,
            avoid,
        } => geo::plan_route(app, from, to, mode, via, avoid).await,
        PendingAction::Poi { lat, lon, category } => geo::poi(app, lat, lon, category).await,
        PendingAction::Reverse { lat, lon } => geo::reverse(app, lat, lon).await,
        PendingAction::UpdateProfile { full_name } => account::update_profile(app, full_name).await,
        PendingAction::PublishGpsLocation => today::publish_gps_location(app).await,
        PendingAction::Locate => today::locate(app).await,
        PendingAction::RefreshMessages => {
            let _ = app.refresh_messages().await;
        }
        PendingAction::LoadMessageThread { friend_id } => {
            let _ = app.load_message_thread(friend_id).await;
        }
        PendingAction::SendMessage { friend_id, text } => {
            if let Err(error) = app.send_message(friend_id, text.clone()).await {
                app.set_error(Some(format!("Could not send: {error}")));
                // The composer clears on submit; keep the text so a
                // transient failure does not lose the message.
                *restore_draft.lock().unwrap() = Some(text);
            }
        }
        PendingAction::ExportGpx { name } => geo::export_gpx(app, name).await,
        PendingAction::DownloadTilePack {
            center_lat,
            center_lon,
            zoom,
        } => geo::download_tile_pack(app, center_lat, center_lon, zoom).await,
        PendingAction::RefreshAll => today::refresh_all(app).await,
        PendingAction::CheckForUpdates => {
            {
                app.data().lock().unwrap().update_status = crate::update::UpdateStatus::Checking;
            }
            let next = match crate::update::check_latest().await {
                Ok(Some(latest)) => {
                    let current = crate::update::current_version().to_string();
                    if crate::update::is_newer(&current, &latest.tag) {
                        crate::update::UpdateStatus::Available { current, latest }
                    } else {
                        crate::update::UpdateStatus::UpToDate { current }
                    }
                }
                Ok(None) => crate::update::UpdateStatus::NoReleases,
                Err(_) => crate::update::UpdateStatus::Error(
                    "Could not reach github.com. Check your connection and try again.".to_string(),
                ),
            };
            app.data().lock().unwrap().update_status = next;
        }
        PendingAction::RefreshSessions => account::refresh_sessions(app).await,
        PendingAction::RevokeSession { id, current } => {
            account::revoke_session(app, id, current).await
        }
        PendingAction::LogoutAll => account::logout_all(app).await,
        PendingAction::DeleteAccount { confirm, password } => {
            account::delete_account(app, confirm, password).await
        }
        PendingAction::SubmitDiagnostic { category, message } => {
            match app.submit_diagnostic(category, message).await {
                Ok(id) => app.set_notice(Some(format!("Report #{id} sent. Thank you."))),
                Err(e) => app.set_error(Some(e.to_string())),
            }
        }
        PendingAction::KioskResolveToken { token } => {
            let backend_url = app.backend().backend_url().to_string();
            let routes = crate::webapp::kiosk::KioskRestRoutes::default();
            if let Ok(adapter) =
                crate::webapp::kiosk_rest::RestKioskAdapter::new(&backend_url, routes)
            {
                use crate::webapp::kiosk::KioskBackend;
                match adapter.resolve_share_token(&token).await {
                    Ok(view) => {
                        app.set_notice(Some("Share token resolved.".into()));
                        app.data().lock().unwrap().kiosk_resolved = Some(view);
                    }
                    Err(e) => app.set_error(Some(format!("Failed to resolve token: {e}"))),
                }
            }
        }
        PendingAction::KioskSubmitCheckIn { request } => {
            let backend_url = app.backend().backend_url().to_string();
            let routes = crate::webapp::kiosk::KioskRestRoutes::default();
            if let Ok(adapter) =
                crate::webapp::kiosk_rest::RestKioskAdapter::new(&backend_url, routes)
            {
                use crate::webapp::kiosk::KioskBackend;
                match adapter.submit_check_in(request).await {
                    Ok(()) => {
                        app.set_notice(Some("Check-in submitted successfully.".into()));
                    }
                    Err(e) => app.set_error(Some(format!("Check-in failed: {e}"))),
                }
            }
        }
        PendingAction::AdminLoadOverview => {
            let _ = app.admin_load_overview().await;
        }
        PendingAction::AdminLoadUsers => {
            let _ = app.admin_load_users().await;
        }
        PendingAction::AdminLoadAudit => {
            let _ = app.admin_load_audit().await;
        }
        PendingAction::AdminLoadDiagnostics { status } => {
            let _ = app.admin_load_diagnostics(status).await;
        }
        PendingAction::AdminUpdateUser {
            id,
            role,
            is_active,
            must_change_password,
        } => {
            let mut body = serde_json::json!({});
            if let Some(role) = role {
                body["role"] = serde_json::Value::String(role);
            }
            if let Some(active) = is_active {
                body["is_active"] = serde_json::Value::Bool(active);
            }
            if let Some(flag) = must_change_password {
                body["must_change_password"] = serde_json::Value::Bool(flag);
            }
            let _ = app.admin_update_user(id, body).await;
        }
        PendingAction::AdminDeleteUser { id } => {
            let _ = app.admin_delete_user(id).await;
        }
        PendingAction::AdminResetPassword {
            id,
            password,
            reset_mfa,
        } => match app.admin_reset_password(id, password, reset_mfa).await {
            Ok(()) => app.set_notice(Some(
                "Temporary password issued. Share it securely.".to_string(),
            )),
            Err(error) => app.set_error(Some(error.to_string())),
        },
        PendingAction::AdminCreateUser {
            email,
            full_name,
            role,
            password,
        } => match app
            .admin_create_user(email, full_name, role, password)
            .await
        {
            Ok(()) => app.set_notice(Some(
                "User created. Share the temporary password securely.".to_string(),
            )),
            Err(error) => app.set_error(Some(error.to_string())),
        },
        PendingAction::AdminUpdateReport { id, status } => {
            let _ = app.admin_update_report(id, status).await;
        }
    }
}
