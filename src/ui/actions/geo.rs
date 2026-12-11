//! Action bodies for geo. Each function is one `PendingAction` arm moved
//! verbatim from `actions::run`, which now calls these.
use crate::app::PinpointApp;
use crate::osm::OsmClient;

pub(super) async fn search_places(app: &PinpointApp, query: String) {
    let v = crate::security::validation::validate_search_query(&query);
    if !v.is_valid() {
        app.set_error(Some(v.errors.join("; ")));
        return;
    }
    let (lat, lon) = {
        let d = app.data();
        let d = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (d.map_center_lat, d.map_center_lon)
    };
    match app.map_search(&query, Some(lat), Some(lon), 8).await {
        Ok(results) => {
            let data = app.data();
            let mut d = data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            d.search_results = results;
            d.search_error = None;
        }
        Err(e) => {
            // The server cannot be reached: answer from the place index
            // installed on this device, so search still works offline.
            let local = crate::offline_search::search_installed(&query, 8)
                .map(|hits| crate::offline_search::to_search_places(&hits, Some((lat, lon))));
            match local {
                Ok(results) if !results.is_empty() => {
                    {
                        let data = app.data();
                        let mut d = data
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        d.search_results = results;
                        d.search_error = None;
                    }
                    app.set_notice(Some(
                        "The server cannot be reached, so these places come from the offline index on this device."
                            .to_string(),
                    ));
                }
                _ => {
                    app.data()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .search_error = Some(e.to_string());
                }
            }
        }
    }
}

pub(super) async fn route(app: &PinpointApp, from: (f64, f64), to: (f64, f64), mode: String) {
    match app.map_route(from, to, &mode, &[], &[], true).await {
        Ok(routes) => match routes.into_iter().next() {
            Some(route) => {
                let mins = (route.duration_s / 60.0) as i64;
                app.set_notice(Some(format!(
                    "Route: {:.2} km, ~{} min.",
                    route.distance_m / 1000.0,
                    mins
                )));
                app.data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .last_route = Some(route);
            }
            None => app.set_error(Some("No route found.".to_string())),
        },
        Err(e) => app.set_error(Some(e.to_string())),
    }
}

pub(super) async fn plan_route(
    app: &PinpointApp,
    from: (f64, f64),
    to: (f64, f64),
    mode: String,
    via: Vec<(f64, f64)>,
    avoid: Vec<String>,
) {
    let result = app.map_route(from, to, &mode, &via, &avoid, true).await;
    let data = app.data();
    let mut d = data
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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

pub(super) async fn poi(app: &PinpointApp, lat: f64, lon: f64, category: String) {
    if let Ok(client) = OsmClient::new() {
        match client.pois(lat, lon, &category).await {
            Ok(pois) => {
                let count = pois.len();
                app.data()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .poi_results = pois;
                app.set_notice(Some(format!(
                    "Found {} {} place(s) nearby",
                    count, category
                )));
            }
            Err(e) => app.set_error(Some(e.to_string())),
        }
    }
}

pub(super) async fn reverse(app: &PinpointApp, lat: f64, lon: f64) {
    match app.map_reverse(lat, lon).await {
        Ok(place) => {
            app.set_notice(Some(format!("Address: {}", place.display_name)));
            app.data()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .selected_place = Some(place);
        }
        Err(e) => app.set_error(Some(e.to_string())),
    }
}

pub(super) async fn export_gpx(app: &PinpointApp, name: String) {
    let route = app
        .data()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .last_route
        .clone();
    match route {
        Some(route) => match crate::osm::export_route_gpx(&route, &name) {
            Ok(path) => app.set_notice(Some(format!("GPX exported to {}", path.display()))),
            Err(e) => app.set_error(Some(format!("GPX export failed: {e}"))),
        },
        None => app.set_error(Some("No route to export.".to_string())),
    }
}

pub(super) async fn download_tile_pack(
    app: &PinpointApp,
    center_lat: f64,
    center_lon: f64,
    zoom: u8,
) {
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
