//! Background work for `PendingAction`s. `run` is the exhaustive router: a new
//! action does not compile until it is routed here. The arms are the bodies that
//! `spawn_action` used to run inline; domain modules take them over one at a time.
use super::PendingAction;
use crate::app::{LocateOutcome, PinpointApp};
use crate::osm::OsmClient;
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
        } => {
            let _ = app.login(email, password, totp).await;
        }
        PendingAction::Register {
            email,
            password,
            full_name,
        } => {
            let _ = app.register(email, password, full_name).await;
        }
        PendingAction::Logout => {
            let _ = app.logout().await;
        }
        PendingAction::RestorePersistedSession => {
            let _ = app.restore_persisted_session().await;
        }
        PendingAction::AnonymousSignIn => {
            let device = format!("Pinpoint {}", crate::platform::Platform::current().label());
            if let Ok(code) = app.sign_in_anonymous(device).await {
                app.data().lock().unwrap().recovery_code = Some(code);
            }
        }
        PendingAction::RecoverAnonymous { code } => {
            if let Ok(new_code) = app.recover_anonymous(code).await {
                app.data().lock().unwrap().recovery_code = Some(new_code);
            }
        }
        PendingAction::SendFriendRequest { handle } => {
            let _ = app.send_friend_request(handle).await;
        }
        PendingAction::RespondFriendship { id, action } => {
            let _ = app.respond_friendship(id, action).await;
        }
        PendingAction::CreateShare {
            friendship_id,
            direction,
            precision,
        } => {
            let _ = app.create_share(friendship_id, direction, precision).await;
        }
        PendingAction::ToggleShare {
            share_id,
            is_active,
        } => {
            let _ = app
                .update_share(share_id, Some(is_active), None, None, None)
                .await;
        }
        PendingAction::ChangePassword {
            current,
            new_password,
            confirm,
        } => {
            let _ = app.change_password(current, new_password, confirm).await;
        }
        PendingAction::PublishLocation { lat, lon, accuracy } => {
            let _ = app.publish_location(lat, lon, accuracy).await;
        }
        PendingAction::CreateNote {
            latitude,
            longitude,
            label,
            message,
        } => {
            match app
                .create_place_note(latitude, longitude, label.clone(), message.clone())
                .await
            {
                Ok(_) => {
                    *note_saved.lock().unwrap() = Some((label, message));
                    app.set_notice(Some("Note saved.".to_string()));
                }
                Err(e) => app.set_error(Some(e.to_string())),
            }
        }
        PendingAction::DeleteNote { id } => match app.delete_place_note(id).await {
            Ok(()) => app.set_notice(Some("Note deleted.".to_string())),
            Err(e) => app.set_error(Some(e.to_string())),
        },
        PendingAction::RefreshToday => {
            app.set_loading(true);
            let result = app.refresh_today().await;
            app.set_loading(false);
            match result {
                Ok(()) => app.set_notice(Some("Today refreshed.".to_string())),
                Err(e) => app.set_error(Some(e.to_string())),
            }
        }
        PendingAction::SearchPlaces { query } => {
            let v = crate::security::validation::validate_search_query(&query);
            if !v.is_valid() {
                app.set_error(Some(v.errors.join("; ")));
                return;
            }
            let (lat, lon) = {
                let d = app.data();
                let d = d.lock().unwrap();
                (d.map_center_lat, d.map_center_lon)
            };
            match app.map_search(&query, Some(lat), Some(lon), 8).await {
                Ok(results) => {
                    let data = app.data();
                    let mut d = data.lock().unwrap();
                    d.search_results = results;
                    d.search_error = None;
                }
                Err(e) => {
                    // The server cannot be reached: answer from the place index
                    // installed on this device, so search still works offline.
                    let local = crate::offline_search::search_installed(&query, 8).map(|hits| {
                        crate::offline_search::to_search_places(&hits, Some((lat, lon)))
                    });
                    match local {
                        Ok(results) if !results.is_empty() => {
                            {
                                let data = app.data();
                                let mut d = data.lock().unwrap();
                                d.search_results = results;
                                d.search_error = None;
                            }
                            app.set_notice(Some(
                                "The server cannot be reached, so these places come from the offline index on this device."
                                    .to_string(),
                            ));
                        }
                        _ => {
                            app.data().lock().unwrap().search_error = Some(e.to_string());
                        }
                    }
                }
            }
        }
        PendingAction::DeleteShare { share_id } => {
            let _ = app.delete_share(share_id).await;
        }
        PendingAction::CreateShareEx {
            friendship_id,
            direction,
            precision,
            duration_hours,
        } => {
            let _ = app
                .create_share_with_expiry(friendship_id, direction, precision, duration_hours, None)
                .await;
        }
        PendingAction::DeleteFriendship { id } => {
            let _ = app.delete_friendship(id).await;
        }
        PendingAction::SaveShare {
            friendship_id,
            share_id,
            enabled,
            precision,
            duration_hours,
            label,
        } => {
            if let Some(share_id) = share_id {
                let _ = app
                    .update_share(
                        share_id,
                        Some(enabled),
                        Some(precision),
                        duration_hours,
                        Some(label),
                    )
                    .await;
            } else if enabled {
                let expiry = duration_hours.filter(|hours| *hours > 0);
                let label = if label.trim().is_empty() {
                    None
                } else {
                    Some(label)
                };
                let _ = app
                    .create_share_with_expiry(
                        friendship_id,
                        "to_friend".to_string(),
                        precision,
                        expiry,
                        label,
                    )
                    .await;
            }
        }
        PendingAction::CreateCheckIn {
            lat,
            lon,
            note,
            kind,
        } => {
            let _ = app.create_check_in(lat, lon, note, kind).await;
        }
        PendingAction::TriggerEmergency { lat, lon } => {
            let _ = app.trigger_emergency(lat, lon).await;
        }
        PendingAction::Route { from, to, mode } => {
            match app.map_route(from, to, &mode, &[], &[], true).await {
                Ok(routes) => match routes.into_iter().next() {
                    Some(route) => {
                        let mins = (route.duration_s / 60.0) as i64;
                        app.set_notice(Some(format!(
                            "Route: {:.2} km, ~{} min.",
                            route.distance_m / 1000.0,
                            mins
                        )));
                        app.data().lock().unwrap().last_route = Some(route);
                    }
                    None => app.set_error(Some("No route found.".to_string())),
                },
                Err(e) => app.set_error(Some(e.to_string())),
            }
        }
        PendingAction::PlanRoute {
            from,
            to,
            mode,
            via,
            avoid,
        } => {
            let result = app.map_route(from, to, &mode, &via, &avoid, true).await;
            let data = app.data();
            let mut d = data.lock().unwrap();
            match result {
                Ok(routes) => {
                    d.route_results = routes;
                    d.route_error = None;
                }
                Err(e) => {
                    d.route_error = Some(e.to_string());
                }
            }
            d.route_result_seq = d.route_result_seq.wrapping_add(1);
        }
        PendingAction::Poi { lat, lon, category } => {
            if let Ok(client) = OsmClient::new() {
                match client.pois(lat, lon, &category).await {
                    Ok(pois) => {
                        let count = pois.len();
                        app.data().lock().unwrap().poi_results = pois;
                        app.set_notice(Some(format!(
                            "Found {} {} place(s) nearby",
                            count, category
                        )));
                    }
                    Err(e) => app.set_error(Some(e.to_string())),
                }
            }
        }
        PendingAction::Reverse { lat, lon } => match app.map_reverse(lat, lon).await {
            Ok(place) => {
                app.set_notice(Some(format!("Address: {}", place.display_name)));
                app.data().lock().unwrap().selected_place = Some(place);
            }
            Err(e) => app.set_error(Some(e.to_string())),
        },
        PendingAction::UpdateProfile { full_name } => {
            let _ = app.update_profile(full_name).await;
        }
        PendingAction::PublishGpsLocation => {
            let _ = app.publish_my_location().await;
        }
        PendingAction::Locate => {
            let outcome = app
                .locate_me(|| {
                    app.set_notice(Some("Getting your location...".to_string()));
                })
                .await;
            match outcome {
                LocateOutcome::PermissionDenied => {
                    app.set_notice(Some(
                        "Allow location access in system settings, then tap Locate again."
                            .to_string(),
                    ));
                }
                LocateOutcome::Located {
                    latitude,
                    longitude,
                } => {
                    app.set_notice(Some(format!("Located: {latitude:.5}, {longitude:.5}")));
                }
                LocateOutcome::NoFix => app.set_error(Some(
                    "No location fix yet. Check that device Location is on, then try again."
                        .to_string(),
                )),
            }
        }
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
        PendingAction::ExportGpx { name } => {
            let route = app.data().lock().unwrap().last_route.clone();
            match route {
                Some(route) => match crate::osm::export_route_gpx(&route, &name) {
                    Ok(path) => app.set_notice(Some(format!("GPX exported to {}", path.display()))),
                    Err(e) => app.set_error(Some(format!("GPX export failed: {e}"))),
                },
                None => app.set_error(Some("No route to export.".to_string())),
            }
        }
        PendingAction::DownloadTilePack {
            center_lat,
            center_lon,
            zoom,
        } => {
            let delta = 0.02;
            let z = zoom.clamp(10, 15);
            let triples = crate::tilepacks::area_pack_tiles(center_lat, center_lon, zoom, delta);
            let backend_url = app.backend().backend_url().to_string();
            let (ok, skipped, failed) =
                crate::tilepacks::download_pack(&triples, None, Some(&backend_url)).await;
            app.set_notice(Some(format!(
                "Offline tile pack (z{}–z{}): {ok} downloaded, {skipped} cached, {failed} failed.",
                z.saturating_sub(1),
                (z + 1).min(18)
            )));
        }
        PendingAction::RefreshAll => {
            let _ = app.refresh_all().await;
            let _ = app.refresh_my_location().await;
            let _ = app.refresh_check_ins().await;
            let _ = app.refresh_emergencies().await;
            let _ = app.refresh_users().await;
        }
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
        PendingAction::RefreshSessions => {
            let _ = app.refresh_sessions().await;
        }
        PendingAction::RevokeSession { id, current } => {
            if current {
                let _ = app.logout().await;
            } else {
                let _ = app.revoke_session(id).await;
            }
        }
        PendingAction::LogoutAll => {
            let _ = app.logout_all().await;
        }
        PendingAction::DeleteAccount { confirm, password } => {
            if let Err(error) = app.delete_my_account(confirm, password).await {
                app.set_error(Some(error.to_string()));
            }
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
