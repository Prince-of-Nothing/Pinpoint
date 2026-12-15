//! Interactive Slippy map canvas for friend locations, offline tile packs,
//! and ODbL-compliant OpenStreetMap hand-off.

use crate::models::{AppData, FriendLocation};
use crate::tilepacks::{cached_tile_path, latlon_to_world_px, world_px_to_latlon, TILE_SIZE};
use crate::ui::theme;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Canonical OpenStreetMap copyright / ODbL attribution URL.
pub const OSM_COPYRIGHT_URL: &str = "https://www.openstreetmap.org/copyright";

/// Default Moldova-first map center (Chișinău).
pub const DEFAULT_CENTER_LAT: f64 = 47.0105;
pub const DEFAULT_CENTER_LON: f64 = 28.8638;
pub const DEFAULT_ZOOM: u8 = 13;

/// Web Mercator metres per screen pixel at `lat` and `zoom`.
fn meters_per_pixel(lat: f64, zoom: u8) -> f64 {
    156_543.033_92 * lat.to_radians().cos() / 2f64.powi(zoom as i32)
}

/// Pick a round metric scale that fits in `max_px`: `(metres, bar_px)`.
///
/// Uses the 1-2-5 series so the bar reads like a printed map. Returns `None`
/// for an invalid latitude/zoom or a non-positive width.
pub fn scale_bar_for(lat: f64, zoom: u8, max_px: f32) -> Option<(f64, f32)> {
    if !(-85.0..=85.0).contains(&lat) || max_px <= 0.0 {
        return None;
    }
    let mpp = meters_per_pixel(lat, zoom);
    if !mpp.is_finite() || mpp <= 0.0 {
        return None;
    }
    let target = mpp * max_px as f64;
    let base = 10f64.powf(target.log10().floor());
    let mut meters = base;
    for factor in [1.0, 2.0, 5.0] {
        let candidate = factor * base;
        if candidate <= target {
            meters = candidate;
        }
    }
    Some((meters, (meters / mpp) as f32))
}

/// Human label for a scale-bar distance (`500 m`, `2 km`, `0.5 m`).
pub fn format_scale_meters(meters: f64) -> String {
    if meters >= 1000.0 {
        format!("{:.0} km", meters / 1000.0)
    } else if meters >= 1.0 {
        format!("{meters:.0} m")
    } else {
        format!("{meters:.1} m")
    }
}

/// Ensure `state` has a valid Slippy viewport (`z` in `2..=18`, center initialized).
pub fn ensure_viewport(state: &mut AppData) {
    if state.map_zoom == 0 {
        state.map_zoom = DEFAULT_ZOOM;
        // Keep an explicitly set centre (deep link, kiosk, bookmark). Only
        // seed demo/default coordinates when the centre is still unset.
        if state.map_center_lat == 0.0 && state.map_center_lon == 0.0 {
            if let Some(first) = state.locations.first() {
                state.map_center_lat = first.latitude;
                state.map_center_lon = first.longitude;
            } else {
                state.map_center_lat = DEFAULT_CENTER_LAT;
                state.map_center_lon = DEFAULT_CENTER_LON;
            }
        }
    }
    state.map_zoom = state.map_zoom.clamp(2, 18);
    if !state.map_zoom_frac.is_finite() {
        state.map_zoom_frac = 0.0;
    }
    state.map_zoom_frac = state.map_zoom_frac.clamp(-0.5, 0.5);
    if state.map_zoom == 18 {
        state.map_zoom_frac = state.map_zoom_frac.min(0.0);
    }
    if state.map_zoom == 2 {
        state.map_zoom_frac = state.map_zoom_frac.max(0.0);
    }
    state.map_center_lat = state.map_center_lat.clamp(-85.0, 85.0);
    state.map_center_lon = state.map_center_lon.clamp(-180.0, 180.0);
}

/// Project `(lat, lon)` onto `map_rect` given `(center_lat, center_lon, zoom)`.
pub fn project_to_rect(
    lat: f64,
    lon: f64,
    center_lat: f64,
    center_lon: f64,
    zoom: u8,
    map_rect: Rect,
) -> Pos2 {
    let (cx, cy) = latlon_to_world_px(center_lat, center_lon, zoom);
    let (px, py) = latlon_to_world_px(lat, lon, zoom);
    let center = map_rect.center();
    Pos2::new(center.x + (px - cx) as f32, center.y + (py - cy) as f32)
}

/// Convert a screen position inside the map canvas back to `(lat, lon)`.
/// Used for tap-to-inspect and tap-to-set-destination.
pub fn screen_to_latlon(
    map_rect: Rect,
    center_lat: f64,
    center_lon: f64,
    zoom: u8,
    pos: Pos2,
) -> (f64, f64) {
    let (cx, cy) = latlon_to_world_px(center_lat, center_lon, zoom);
    let wx = cx + (pos.x - map_rect.center().x) as f64;
    let wy = cy + (pos.y - map_rect.center().y) as f64;
    world_px_to_latlon(wx, wy, zoom)
}

/// Try to load or retrieve a cached tile texture from disk (`tiles/{z}/{x}/{y}.png`).
fn load_tile_texture(
    ctx: &egui::Context,
    z: u8,
    x: u32,
    y: u32,
    dark: bool,
) -> Option<TextureHandle> {
    let id = egui::Id::new(("pinpoint_tile_tex", z, x, y, dark));
    if let Some(handle) = ctx.data_mut(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(handle);
    }
    let path = cached_tile_path(z, x, y)?;
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    // Dark mode matches the web's `.tiles-dark`: invert, rotate hue by 180°
    // (restoring road/water/park hues), dim and soften contrast. Light mode
    // keeps the clean OSM raster (Organic/Magic-Earth-like).
    let img = if dark {
        let mut img = img;
        for pixel in img.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = [255 - r, 255 - g, 255 - b, a];
        }
        let img = image::imageops::huerotate(&img, 180);
        let img = image::imageops::brighten(&img, -20);
        image::imageops::contrast(&img, -5.0)
    } else {
        img
    };
    let size = [img.width() as usize, img.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let handle = ctx.load_texture(
        format!("tile_{z}_{x}_{y}_{}", if dark { "dark" } else { "light" }),
        color_img,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// A tile by zoom level, column and row.
type TileKey = (u8, u32, u32);

/// Tiles fetched at once: enough to fill a view quickly, few enough to be polite.
const MAX_TILES_IN_FLIGHT: usize = 6;
/// How long a tile that could not be fetched is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(20);

/// Fetch one missing tile through the Pinpoint backend, then repaint.
/// Deduplicates in-flight requests across frames.
fn prefetch_tile(ctx: &egui::Context, backend_url: &str, z: u8, x: u32, y: u32) {
    static PENDING: OnceLock<Mutex<HashSet<(u8, u32, u32)>>> = OnceLock::new();
    static FAILED: OnceLock<Mutex<HashMap<TileKey, Instant>>> = OnceLock::new();
    let failed = FAILED.get_or_init(|| Mutex::new(HashMap::new()));
    if failed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&(z, x, y))
        .is_some_and(|at| at.elapsed() < RETRY_AFTER)
    {
        return;
    }
    let pending = PENDING.get_or_init(|| Mutex::new(HashSet::new()));
    {
        let mut set = pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if set.len() >= MAX_TILES_IN_FLIGHT || !set.insert((z, x, y)) {
            return;
        }
    }
    let base = backend_url.trim_end_matches('/').to_string();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        if let Ok(rt) = rt {
            let (_, _, missed) = rt.block_on(crate::tilepacks::download_pack(
                &[(z as u32, x, y)],
                None,
                Some(&base),
            ));
            if missed > 0 {
                failed
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert((z, x, y), Instant::now());
            }
        }
        let pending = PENDING.get_or_init(|| Mutex::new(HashSet::new()));
        pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&(z, x, y));
        ctx.request_repaint();
    });
}

/// Scroll distance, in points, that zooms by one whole level (about two wheel notches).
const SCROLL_POINTS_PER_LEVEL: f64 = 90.0;

/// How much the tiles of level `map_zoom` are stretched to show the zoom in between levels.
fn tile_scale(state: &AppData) -> f64 {
    2f64.powf(f64::from(state.map_zoom_frac))
}

/// Project `(lat, lon)` onto `map_rect` in the current view.
fn project(state: &AppData, map_rect: Rect, lat: f64, lon: f64) -> Pos2 {
    let (cx, cy) = latlon_to_world_px(state.map_center_lat, state.map_center_lon, state.map_zoom);
    let (px, py) = latlon_to_world_px(lat, lon, state.map_zoom);
    let scale = tile_scale(state);
    let center = map_rect.center();
    Pos2::new(
        center.x + ((px - cx) * scale) as f32,
        center.y + ((py - cy) * scale) as f32,
    )
}

/// The place under screen position `pos` in the current view.
fn unproject(state: &AppData, map_rect: Rect, pos: Pos2) -> (f64, f64) {
    let (cx, cy) = latlon_to_world_px(state.map_center_lat, state.map_center_lon, state.map_zoom);
    let scale = tile_scale(state);
    world_px_to_latlon(
        cx + f64::from(pos.x - map_rect.center().x) / scale,
        cy + f64::from(pos.y - map_rect.center().y) / scale,
        state.map_zoom,
    )
}

/// Zoom by `levels` (fractions allowed) keeping the place under `anchor` where it is.
pub fn zoom_at(state: &mut AppData, map_rect: Rect, anchor: Pos2, levels: f64) {
    let (lat, lon) = unproject(state, map_rect, anchor);
    let zoom =
        (f64::from(state.map_zoom) + f64::from(state.map_zoom_frac) + levels).clamp(2.0, 18.0);
    state.map_zoom = zoom.round() as u8;
    state.map_zoom_frac = (zoom - zoom.round()) as f32;
    let scale = tile_scale(state);
    let (px, py) = latlon_to_world_px(lat, lon, state.map_zoom);
    let (lat, lon) = world_px_to_latlon(
        px - f64::from(anchor.x - map_rect.center().x) / scale,
        py - f64::from(anchor.y - map_rect.center().y) / scale,
        state.map_zoom,
    );
    state.map_center_lat = lat.clamp(-85.0, 85.0);
    state.map_center_lon = lon.clamp(-180.0, 180.0);
}

/// Stand in for a tile that has not arrived with what is cached: a stretched piece of a
/// wider tile, or the four closer ones. Keeps the map filled while zooming.
fn draw_cached_stand_in(
    painter: &egui::Painter,
    (z, x, y): (u8, u32, u32),
    rect: Rect,
    dark: bool,
) -> bool {
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    for k in 1..=6u8.min(z) {
        if let Some(tex) = load_tile_texture(painter.ctx(), z - k, x >> k, y >> k, dark) {
            let parts = 1u32 << k;
            let size = 1.0 / parts as f32;
            let corner = Pos2::new((x % parts) as f32 * size, (y % parts) as f32 * size);
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_size(corner, Vec2::splat(size)),
                Color32::WHITE,
            );
            return true;
        }
    }
    let mut drawn = false;
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        if let Some(tex) = load_tile_texture(painter.ctx(), z + 1, x * 2 + dx, y * 2 + dy, dark) {
            let half = rect.size() / 2.0;
            let corner = rect.min + Vec2::new(dx as f32 * half.x, dy as f32 * half.y);
            painter.image(
                tex.id(),
                Rect::from_min_size(corner, half),
                whole,
                Color32::WHITE,
            );
            drawn = true;
        }
    }
    drawn
}

/// Return the bookmark whose projected pin is within `radius` screen points of
/// `pos`. Used to turn a tap into the place sheet instead of a reverse geocode.
pub fn bookmark_hit(
    state: &AppData,
    map_rect: Rect,
    pos: Pos2,
    radius: f32,
) -> Option<(String, f64, f64)> {
    state
        .map_bookmark_pins
        .iter()
        .find_map(|(name, latitude, longitude)| {
            let pin = project(state, map_rect, *latitude, *longitude);
            (pin.distance(pos) <= radius).then(|| (name.clone(), *latitude, *longitude))
        })
}

/// Render an interactive Slippy tile canvas showing friend locations and
/// cached tiles at the default 320 pt height.
pub fn render_map(ui: &mut Ui, state: &mut AppData) {
    render_map_sized(ui, state, 320.0);
}

/// Same as [`render_map`] but with an explicit canvas height (mobile layout)
/// and optional live tile prefetch through the Pinpoint backend.
pub fn render_map_sized(ui: &mut Ui, state: &mut AppData, height: f32) {
    render_map_with(ui, state, height, None, false, false, false);
}

pub fn render_map_with(
    ui: &mut Ui,
    state: &mut AppData,
    height: f32,
    backend_url: Option<&str>,
    online: bool,
    minimal: bool,
    blocked: bool,
) {
    ensure_viewport(state);
    let compact = ui.available_width() < 520.0;

    // Collect all locations to display (friends + own location when available).
    let mut all_locations: Vec<FriendLocation> = state.locations.clone();
    if let Some(me) = &state.my_location {
        let mut own = me.clone();
        own.user_name = format!("Me ({})", own.user_name);
        all_locations.push(own);
    }

    let frame = if minimal {
        egui::Frame::NONE
    } else {
        egui::Frame::group(ui.style())
    };
    frame.show(ui, |ui| {
        if !minimal {
            ui.horizontal_wrapped(|ui| {
                if !compact {
                    ui.label(
                        RichText::new("Map")
                            .size(crate::ui::tokens::type_scale::BODY_LG)
                            .strong(),
                    );
                    ui.add_space(8.0);
                }
                if ui.button("−").clicked() && state.map_zoom > 2 {
                    state.map_zoom -= 1;
                }
                ui.label(
                    RichText::new(format!("z{}", state.map_zoom))
                        .monospace()
                        .size(crate::ui::tokens::type_scale::CAPTION),
                );
                if ui.button("+").clicked() && state.map_zoom < 18 {
                    state.map_zoom += 1;
                }
                if !compact && ui.button("Reset view").clicked() {
                    state.map_center_lat = DEFAULT_CENTER_LAT;
                    state.map_center_lon = DEFAULT_CENTER_LON;
                    state.map_zoom = DEFAULT_ZOOM;
                    state.map_zoom_frac = 0.0;
                }
                if !all_locations.is_empty() && ui.button("Fit pins").clicked() {
                    let sum_lat: f64 = all_locations.iter().map(|l| l.latitude).sum();
                    let sum_lon: f64 = all_locations.iter().map(|l| l.longitude).sum();
                    let n = all_locations.len() as f64;
                    state.map_center_lat = sum_lat / n;
                    state.map_center_lon = sum_lon / n;
                }
            });
            ui.add_space(6.0);
        }

        // Allocate interactive canvas
        let avail_width = if minimal {
            ui.available_width()
        } else {
            (ui.available_width() - 8.0).max(240.0)
        };
        let canvas_size = Vec2::new(avail_width, height.max(160.0));
        let sense = if blocked {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };
        let (map_rect, response) = ui.allocate_exact_size(canvas_size, sense);

        if response.double_clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                zoom_at(state, map_rect, pos, 1.0);
            }
        } else if response.clicked() && ui.input(|i| i.multi_touch()).is_none() {
            if let Some(pos) = response.interact_pointer_pos() {
                let (lat, lon) = unproject(state, map_rect, pos);
                if state.measure_mode {
                    state.measure_points.push((lat, lon));
                } else if let Some(bookmark) = bookmark_hit(state, map_rect, pos, 20.0) {
                    state.map_bookmark_click = Some(bookmark);
                } else {
                    state.map_click = Some((lat, lon));
                }
            }
        }

        // Right-click actions for the point under the pointer. The UI consumes
        // `map_menu_action` after the map card (route panel, note composer, …).
        let menu_point = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .map(|pos| unproject(state, map_rect, pos));
        response.context_menu(|ui| {
            let Some((lat, lon)) = menu_point else {
                ui.close();
                return;
            };
            ui.label(
                RichText::new(format!("{lat:.5}, {lon:.5}"))
                    .size(crate::ui::tokens::type_scale::CAPTION)
                    .color(theme::muted_col()),
            );
            if ui.button("Directions from here").clicked() {
                state.map_menu_action =
                    Some(crate::models::MapMenuAction::DirectionsFrom(lat, lon));
                ui.close();
            }
            if ui.button("Directions to here").clicked() {
                state.map_menu_action = Some(crate::models::MapMenuAction::DirectionsTo(lat, lon));
                ui.close();
            }
            if ui.button("Measure from here").clicked() {
                state.map_menu_action = Some(crate::models::MapMenuAction::MeasureFrom(lat, lon));
                ui.close();
            }
            if ui.button("Add note here").clicked() {
                state.map_menu_action = Some(crate::models::MapMenuAction::AddNote(lat, lon));
                ui.close();
            }
            if ui.button("Copy coordinates").clicked() {
                state.map_menu_action =
                    Some(crate::models::MapMenuAction::CopyCoordinates(lat, lon));
                ui.close();
            }
        });

        // Drag-to-pan in Web Mercator pixel space. Skip it during a pinch:
        // winit maps the first finger to the pointer, which would otherwise
        // pan the map while the user is only zooming.
        if response.dragged() && ui.input(|i| i.multi_touch()).is_none() {
            let delta = response.drag_delta() / tile_scale(state) as f32;
            let (cx, cy) =
                latlon_to_world_px(state.map_center_lat, state.map_center_lon, state.map_zoom);
            let (new_lat, new_lon) =
                world_px_to_latlon(cx - delta.x as f64, cy - delta.y as f64, state.map_zoom);
            state.map_center_lat = new_lat;
            state.map_center_lon = new_lon;
        }

        // Wheel, touchpad and pinch zoom smoothly towards the pointer.
        if !blocked {
            let (scroll, pinch, anchor) = ui.input(|i| {
                let touch = i.multi_touch().map(|touch| touch.center_pos);
                (
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                    touch.or_else(|| i.pointer.hover_pos()),
                )
            });
            let touching = anchor.is_some_and(|pos| map_rect.contains(pos));
            if touching && (response.hovered() || pinch != 1.0) {
                let levels =
                    f64::from(scroll) / SCROLL_POINTS_PER_LEVEL + f64::from(pinch.max(0.01)).log2();
                if levels != 0.0 {
                    zoom_at(state, map_rect, anchor.unwrap_or(map_rect.center()), levels);
                    // The map used the wheel; nothing behind it scrolls too.
                    ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
                }
            }
        }

        let painter = ui.painter_at(map_rect);
        painter.rect_filled(map_rect, 4.0, theme::bg_col());

        // Draw visible 256×256 Slippy tiles
        let z = state.map_zoom;
        let label_size = state.map_label_size.unwrap_or(12.0).clamp(10.0, 18.0);
        let icon_size = state.map_icon_size.unwrap_or(26.0).clamp(18.0, 40.0);
        let pin_radius = icon_size * 0.27;
        let max_tile = (1u32 << z).saturating_sub(1);
        let (cx, cy) = latlon_to_world_px(state.map_center_lat, state.map_center_lon, z);
        let scale = tile_scale(state);
        let view_width = map_rect.width() as f64 / scale;
        let view_height = map_rect.height() as f64 / scale;
        let top_left_world_x = cx - view_width / 2.0;
        let top_left_world_y = cy - view_height / 2.0;
        let start_tx = (top_left_world_x / TILE_SIZE).floor() as i64;
        let start_ty = (top_left_world_y / TILE_SIZE).floor() as i64;
        let end_tx = ((top_left_world_x + view_width) / TILE_SIZE).floor() as i64;
        let end_ty = ((top_left_world_y + view_height) / TILE_SIZE).floor() as i64;

        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                if tx < 0 || ty < 0 || tx > max_tile as i64 || ty > max_tile as i64 {
                    continue;
                }
                let utx = tx as u32;
                let uty = ty as u32;
                let screen_x =
                    map_rect.left() + ((tx as f64 * TILE_SIZE - top_left_world_x) * scale) as f32;
                let screen_y =
                    map_rect.top() + ((ty as f64 * TILE_SIZE - top_left_world_y) * scale) as f32;
                let tile_rect = Rect::from_min_size(
                    Pos2::new(screen_x, screen_y),
                    Vec2::splat((TILE_SIZE * scale) as f32),
                );

                if let Some(tex) = load_tile_texture(ui.ctx(), z, utx, uty, state.map_dark) {
                    painter.image(
                        tex.id(),
                        tile_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    if online {
                        if let Some(base) = backend_url {
                            prefetch_tile(ui.ctx(), base, z, utx, uty);
                        }
                    }
                    if !draw_cached_stand_in(&painter, (z, utx, uty), tile_rect, state.map_dark) {
                        painter.rect_stroke(
                            tile_rect,
                            0.0_f32,
                            Stroke::new(1.0_f32, theme::border_col()),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }

        // Route line (A → stops → B), drawn under the pins.
        if let Some(route) = &state.last_route {
            let points: Vec<Pos2> = route
                .points
                .iter()
                .map(|(lat, lon)| project(state, map_rect, *lat, *lon))
                .collect();
            if points.len() > 1 {
                painter.add(egui::Shape::line(
                    points.clone(),
                    Stroke::new(8.0_f32, theme::bg_col()),
                ));
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(4.0_f32, theme::accent_col()),
                ));
            }
            for (index, (lat, lon)) in route.points.iter().enumerate() {
                let is_endpoint = index == 0 || index + 1 == route.points.len();
                if !is_endpoint {
                    continue;
                }
                let p = project(state, map_rect, *lat, *lon);
                if !map_rect.expand(20.0).contains(p) {
                    continue;
                }
                let label = if index == 0 { "A" } else { "B" };
                let color = if index == 0 {
                    theme::accent_col()
                } else {
                    theme::danger_col()
                };
                painter.circle_filled(p, 12.0, color);
                painter.circle_stroke(p, 12.0, Stroke::new(2.0_f32, theme::bg_col()));
                painter.text(
                    p,
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(crate::ui::tokens::type_scale::CAPTION),
                    theme::accent_ink_col(),
                );
            }
        }

        // Routes friends are showing me: line, destination and arrival time.
        let me = state.user.as_ref().map(|user| user.id);
        for route in state.shared_routes.iter().filter(|r| Some(r.user_id) != me) {
            let points: Vec<Pos2> = route
                .path
                .iter()
                .map(|(lat, lon)| project(state, map_rect, *lat, *lon))
                .collect();
            if points.len() > 1 {
                painter.add(egui::Shape::line(
                    points.clone(),
                    Stroke::new(7.0_f32, theme::bg_col()),
                ));
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(3.5_f32, theme::success_col()),
                ));
            }
            let end = project(
                state,
                map_rect,
                route.destination_lat,
                route.destination_lon,
            );
            if !map_rect.expand(40.0).contains(end) {
                continue;
            }
            painter.circle_filled(end, pin_radius * 0.8, theme::success_col());
            painter.circle_stroke(end, pin_radius * 0.8, Stroke::new(2.0_f32, theme::bg_col()));
            let galley = painter.layout_no_wrap(
                shared_route_label(state, route),
                egui::FontId::proportional(label_size),
                Color32::WHITE,
            );
            let top_left = end + Vec2::new(-galley.size().x / 2.0, icon_size * 0.4);
            painter.rect_filled(
                Rect::from_min_size(top_left, galley.size()).expand(3.0),
                4.0,
                Color32::from_black_alpha(170),
            );
            painter.galley(top_left, galley, Color32::WHITE);
        }

        // Private daily trail (owner-only), under the pins.
        if state.history.len() > 1 {
            let points: Vec<Pos2> = state
                .history
                .iter()
                .map(|point| project(state, map_rect, point.latitude, point.longitude))
                .collect();
            painter.add(egui::Shape::line(
                points.clone(),
                Stroke::new(7.0_f32, theme::bg_col()),
            ));
            painter.add(egui::Shape::line(
                points,
                Stroke::new(3.5_f32, theme::accent_col().gamma_multiply(0.8)),
            ));
        }

        // Selected search/reverse-geocode place (web `.marker.center`).
        if let Some(place) = &state.selected_place {
            let p = project(state, map_rect, place.latitude, place.longitude);
            if map_rect.expand(40.0).contains(p) {
                let accent = theme::accent_col();
                painter.circle_stroke(p, icon_size * 0.54, Stroke::new(2.5_f32, accent));
                painter.circle_filled(p, pin_radius * 0.7, accent);
                painter.text(
                    p + Vec2::new(0.0, -(icon_size * 0.7)),
                    egui::Align2::CENTER_BOTTOM,
                    &place.short_name,
                    egui::FontId::proportional(label_size),
                    accent,
                );
            }
        }

        // Saved places (on-device bookmarks), drawn under friend pins.
        let saved_color = theme::muted_col();
        for (name, latitude, longitude) in &state.map_bookmark_pins {
            // The selected-place marker draws this bookmark already.
            if state.selected_place.as_ref().is_some_and(|place| {
                (place.latitude - *latitude).abs() < 1e-9
                    && (place.longitude - *longitude).abs() < 1e-9
            }) {
                continue;
            }
            let pin_pos = project(state, map_rect, *latitude, *longitude);
            if !map_rect.expand(24.0).contains(pin_pos) {
                continue;
            }
            painter.circle_filled(pin_pos, pin_radius * 0.8, saved_color);
            painter.circle_stroke(
                pin_pos,
                pin_radius * 0.8,
                Stroke::new(2.0_f32, theme::text_col()),
            );
            painter.text(
                pin_pos + Vec2::new(0.0, -(icon_size * 0.5)),
                egui::Align2::CENTER_BOTTOM,
                name,
                egui::FontId::proportional(label_size * 0.95),
                Color32::WHITE,
            );
        }

        // Draw pins for each location
        let now = chrono::Utc::now().timestamp();
        for loc in &all_locations {
            let pin_pos = project(state, map_rect, loc.latitude, loc.longitude);
            if !map_rect.expand(24.0).contains(pin_pos) {
                continue;
            }
            let (pin_color, ring_radius) = match loc.precision_level.as_str() {
                "exact" => (theme::success_col(), pin_radius + 5.0),
                "approximate" => (theme::accent_col(), pin_radius + 15.0),
                "city_only" => (theme::danger_col(), pin_radius + 27.0),
                _ => (theme::muted_col(), pin_radius + 7.0),
            };
            let pin_color = pin_color.gamma_multiply(pin_opacity(&loc.updated_at, now));
            painter.circle_stroke(
                pin_pos,
                ring_radius,
                Stroke::new(1.5_f32, pin_color.gamma_multiply(0.55)),
            );
            painter.circle_filled(pin_pos, pin_radius, pin_color);
            painter.circle_stroke(pin_pos, pin_radius, Stroke::new(2.0_f32, theme::bg_col()));

            let label_pos = pin_pos + Vec2::new(0.0, -(icon_size * 0.46));
            let galley = painter.layout_no_wrap(
                loc.user_name.clone(),
                egui::FontId::proportional(label_size),
                Color32::WHITE,
            );
            let text_top_left = label_pos - Vec2::new(galley.size().x / 2.0, galley.size().y);
            painter.rect_filled(
                Rect::from_min_size(text_top_left, galley.size()).expand(3.0),
                4.0,
                Color32::from_black_alpha(170),
            );
            painter.galley(text_top_left, galley, Color32::WHITE);
        }

        // Distance measure: solid accent polyline with numbered points.
        if state.measure_mode && !state.measure_points.is_empty() {
            let points: Vec<Pos2> = state
                .measure_points
                .iter()
                .map(|(lat, lon)| project(state, map_rect, *lat, *lon))
                .collect();
            for pair in points.windows(2) {
                painter.line_segment(
                    [pair[0], pair[1]],
                    Stroke::new(3.0_f32, theme::accent_col()),
                );
            }
            for (index, point) in points.iter().enumerate() {
                painter.circle_filled(*point, 9.0, theme::accent_col());
                painter.text(
                    *point,
                    egui::Align2::CENTER_CENTER,
                    (index + 1).to_string(),
                    egui::FontId::proportional(crate::ui::tokens::type_scale::CAPTION),
                    theme::bg_col(),
                );
            }
        }

        // Metric scale bar (1-2-5 series) in the map's lower-left corner.
        let stretch = tile_scale(state) as f32;
        if let Some((meters, level_px)) = scale_bar_for(state.map_center_lat, z, 90.0 / stretch) {
            let bar_px = level_px * stretch;
            let x0 = map_rect.left() + 12.0;
            let y = map_rect.bottom() - 14.0;
            let x1 = x0 + bar_px;
            let ink = Color32::WHITE;
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(x0 - 4.0, y - 18.0), Pos2::new(x1 + 4.0, y + 6.0)),
                3.0,
                Color32::from_black_alpha(150),
            );
            painter.line_segment(
                [Pos2::new(x0, y), Pos2::new(x1, y)],
                Stroke::new(2.0_f32, ink),
            );
            painter.line_segment(
                [Pos2::new(x0, y - 4.0), Pos2::new(x0, y + 4.0)],
                Stroke::new(2.0_f32, ink),
            );
            painter.line_segment(
                [Pos2::new(x1, y - 4.0), Pos2::new(x1, y + 4.0)],
                Stroke::new(2.0_f32, ink),
            );
            painter.text(
                Pos2::new(x0, y - 6.0),
                egui::Align2::LEFT_BOTTOM,
                format_scale_meters(meters),
                egui::FontId::proportional(crate::ui::tokens::type_scale::CAPTION),
                ink,
            );
        }

        painter.rect_stroke(
            map_rect,
            4.0_f32,
            Stroke::new(1.0_f32, theme::border_col()),
            egui::StrokeKind::Inside,
        );

        ui.add_space(6.0);

        if !minimal {
            // Legend
            ui.horizontal_wrapped(|ui| {
                if !compact {
                    ui.label(
                        RichText::new("Legend:")
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .strong(),
                    );
                }
                ui.label(
                    RichText::new("● Exact")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::success_col()),
                );
                ui.label(
                    RichText::new("● Approximate")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::accent_col()),
                );
                ui.label(
                    RichText::new("● City-only")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::danger_col()),
                );
                ui.label(
                    RichText::new("● Saved")
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(theme::muted_col()),
                );
                if !compact {
                    ui.label(
                        RichText::new("Drag to pan, scroll to zoom")
                            .size(crate::ui::tokens::type_scale::CAPTION)
                            .color(theme::muted_col()),
                    );
                }
            });

            // Map provider buttons (OSM data, ODbL; see docs/OSM_POLICY.md)
            draw_map_links(ui, &all_locations);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Map data © OpenStreetMap contributors (ODbL)")
                    .size(crate::ui::tokens::type_scale::CAPTION)
                    .color(theme::muted_col()),
            );
            ui.hyperlink_to(
                RichText::new("Copyright and licence").size(crate::ui::tokens::type_scale::CAPTION),
                OSM_COPYRIGHT_URL,
            )
            .on_hover_text(OSM_COPYRIGHT_URL);
        });
    });

    ui.add_space(10.0);

    if !minimal {
        if all_locations.is_empty() {
            crate::ui::theme::card(ui, |ui| {
                ui.label(
                    RichText::new("No friend locations shared yet")
                        .size(crate::ui::tokens::type_scale::LABEL),
                );
            });
        } else if compact {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    draw_location_list(ui, &all_locations, &mut state.map_bookmark_pins)
                });
        } else {
            draw_location_list(ui, &all_locations, &mut state.map_bookmark_pins);
        }
    }
}

/// "Ana → Station · 14:05", for the end of a friend's route.
fn shared_route_label(state: &AppData, route: &crate::models::SharedRoute) -> String {
    let who = state
        .locations
        .iter()
        .find(|loc| loc.user_id == route.user_id)
        .map(|loc| loc.user_name.clone())
        .or_else(|| {
            state.friendships.iter().find_map(|f| {
                if f.requester_id == route.user_id {
                    Some(f.requester_name.clone())
                } else if f.receiver_id == route.user_id {
                    Some(f.receiver_name.clone())
                } else {
                    None
                }
            })
        })
        .unwrap_or_else(|| "Friend".to_string());
    match route.arrival_in(&chrono::Local) {
        Some(time) => format!("{who} → {} · {time}", route.destination_name),
        None => format!("{who} → {}", route.destination_name),
    }
}

/// "Open in" buttons shared by the map card and the desktop details column.
pub(crate) fn draw_map_links(ui: &mut Ui, locations: &[FriendLocation]) {
    let Some(first_loc) = locations.first() else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button("OpenStreetMap").clicked() {
            open_map_in_browser(ui.ctx(), first_loc, "osm");
        }
        if ui.button("Directions (OSM)").clicked() {
            open_map_in_browser(ui.ctx(), first_loc, "directions");
        }
        if ui.button("Organic Maps").clicked() {
            open_map_in_browser(ui.ctx(), first_loc, "organic");
        }
        if ui.button("Google Maps").clicked() {
            open_map_in_browser(ui.ctx(), first_loc, "google");
        }
    });
}

/// Open a map in the default browser for the given location and provider.
/// All URLs are OSM-data based (ODbL): OSM standard, OSM directions, and
/// Organic Maps (https://organicmaps.app). Reference:
/// https://wiki.openstreetmap.org/wiki/Main_Page — Magic Earth
/// (https://wiki.openstreetmap.org/wiki/Magic_Earth) is an OSM-data
/// consumer too; we link to OSM-native targets instead of proprietary
/// deep links so the desktop client stays OSM-only by default.
fn open_map_in_browser(ctx: &egui::Context, loc: &FriendLocation, provider: &str) {
    let url = match provider {
        "osm" => format!(
            "https://www.openstreetmap.org/#map=10/{:.4}/{:.4}",
            loc.latitude, loc.longitude
        ),
        "directions" => format!(
            "https://www.openstreetmap.org/directions?to={:.4}%2C{:.4}",
            loc.latitude, loc.longitude
        ),
        "organic" => {
            // Organic Maps web export format (OSM data, offline-first).
            format!(
                "https://organicmaps.app/?ll={:.4}%2C{:.4}&z=14",
                loc.latitude, loc.longitude
            )
        }
        "google" => format!(
            "https://www.google.com/maps/dir/?api=1&destination={:.4},{:.4}",
            loc.latitude, loc.longitude
        ),
        _ => return,
    };

    if let Ok(path) = which::which("xdg-open") {
        let _ = std::process::Command::new(path).arg(&url).spawn();
    } else if let Ok(path) = which::which("open") {
        let _ = std::process::Command::new(path).arg(&url).spawn();
    } else {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}

fn draw_location_list(
    ui: &mut Ui,
    locations: &[FriendLocation],
    bookmark_pins: &mut Vec<(String, f64, f64)>,
) {
    crate::ui::theme::card(ui, |ui| {
        ui.label(
            RichText::new(format!("Locations: {}", locations.len()))
                .size(crate::ui::tokens::type_scale::LABEL),
        );

        for loc in locations {
            let precision_color = match loc.precision_level.as_str() {
                "exact" => theme::success_col(),
                "approximate" => theme::accent_col(),
                _ => theme::muted_col(),
            };

            ui.horizontal(|ui| {
                ui.label(RichText::new(&loc.user_name).size(crate::ui::tokens::type_scale::LABEL));
                ui.add_space(50.0);
                ui.label(
                    RichText::new(format!("{:.4}, {:.4}", loc.latitude, loc.longitude))
                        .size(crate::ui::tokens::type_scale::CAPTION),
                );
                ui.add_space(20.0);
                ui.label(
                    RichText::new(&loc.precision_level)
                        .size(crate::ui::tokens::type_scale::CAPTION)
                        .color(precision_color),
                );
            });
            // Distance from first demo point (proxy for "near me" when no GPS).
            let anchor = (47.0105, 28.8638);
            let d = crate::models::haversine_m(anchor.0, anchor.1, loc.latitude, loc.longitude);
            let b = crate::models::bearing_deg(anchor.0, anchor.1, loc.latitude, loc.longitude);
            // Freshness badge (honest: stale/dead never shown as live).
            let now = chrono::Utc::now().timestamp();
            let fresh = crate::models::freshness_state(&loc.updated_at, now);
            let fresh_color = match fresh {
                "live" => theme::success_col(),
                "fresh" => theme::accent_col(),
                "stale" => theme::accent_col(),
                "dead" => theme::danger_col(),
                _ => theme::muted_col(),
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} {} · updated {}",
                        crate::models::format_distance(d, true),
                        crate::models::compass_label(b),
                        loc.updated_at
                    ))
                    .size(crate::ui::tokens::type_scale::CAPTION)
                    .color(theme::muted_col()),
                );
                ui.colored_label(
                    fresh_color,
                    RichText::new(format!("● {fresh}"))
                        .size(crate::ui::tokens::type_scale::CAPTION),
                );
                if ui.button("★ Save").clicked() {
                    let store = crate::bookmarks::BookmarkStore::default_location();
                    store.add(&loc.user_name, loc.latitude, loc.longitude);
                    *bookmark_pins = store.map_pins();
                }
                if ui.button("Address").clicked() {
                    // Handled by Places screen reverse lookup; here just notice.
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(5.0);
        }
    });
}

/// How much of its colour a map pin keeps, by how old its location is. Live
/// and fresh pins are full strength; stale pins are dimmed and dead ones more
/// so, so the map never shows an old position as if it were current.
pub(crate) fn pin_opacity(updated_at: &str, now_unix: i64) -> f32 {
    match crate::models::freshness_state(updated_at, now_unix) {
        "live" | "fresh" => 1.0,
        "dead" => 0.3,
        _ => 0.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_viewport_initializes_defaults() {
        let mut data = AppData::default();
        ensure_viewport(&mut data);
        assert_eq!(data.map_zoom, DEFAULT_ZOOM);
        assert!((data.map_center_lat - DEFAULT_CENTER_LAT).abs() < 1e-6);
        assert!((data.map_center_lon - DEFAULT_CENTER_LON).abs() < 1e-6);
    }

    #[test]
    fn ensure_viewport_keeps_an_explicitly_set_centre() {
        let mut data = AppData {
            map_center_lat: 51.5074,
            map_center_lon: -0.1278,
            ..Default::default()
        };
        ensure_viewport(&mut data);
        assert_eq!(data.map_zoom, DEFAULT_ZOOM);
        assert!((data.map_center_lat - 51.5074).abs() < 1e-6);
        assert!((data.map_center_lon - -0.1278).abs() < 1e-6);
    }

    #[test]
    fn project_center_maps_to_rect_center() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(400.0, 300.0));
        let p = project_to_rect(47.0105, 28.8638, 47.0105, 28.8638, 13, rect);
        assert!((p.x - rect.center().x).abs() < 1e-3);
        assert!((p.y - rect.center().y).abs() < 1e-3);
    }

    #[test]
    fn copyright_url_is_odbl_compliant() {
        assert!(OSM_COPYRIGHT_URL.contains("openstreetmap.org/copyright"));
    }

    #[test]
    fn screen_to_latlon_round_trips_projected_points() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(400.0, 300.0));
        let center = (47.0105, 28.8638);
        let point = (47.0205, 28.8738);
        let p = project_to_rect(point.0, point.1, center.0, center.1, 13, rect);
        let back = screen_to_latlon(rect, center.0, center.1, 13, p);
        assert!((back.0 - point.0).abs() < 1e-6);
        assert!((back.1 - point.1).abs() < 1e-6);
    }

    #[test]
    fn zooming_keeps_the_place_under_the_pointer_and_stays_in_range() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(400.0, 300.0));
        let mut data = AppData::default();
        ensure_viewport(&mut data);
        let anchor = Pos2::new(300.0, 90.0);
        let under = unproject(&data, rect, anchor);
        for levels in [0.3, 0.4, 1.0, -2.7] {
            zoom_at(&mut data, rect, anchor, levels);
            let now = unproject(&data, rect, anchor);
            assert!((now.0 - under.0).abs() < 1e-6 && (now.1 - under.1).abs() < 1e-6);
        }
        let zoom = f64::from(data.map_zoom) + f64::from(data.map_zoom_frac);
        assert!(
            (zoom - 12.0).abs() < 1e-5,
            "13 + 0.3 + 0.4 + 1 - 2.7, got {zoom}"
        );
        zoom_at(&mut data, rect, anchor, 40.0);
        assert_eq!((data.map_zoom, data.map_zoom_frac), (18, 0.0));
        zoom_at(&mut data, rect, anchor, -40.0);
        assert_eq!((data.map_zoom, data.map_zoom_frac), (2, 0.0));
    }

    #[test]
    fn bookmark_hit_matches_projected_pin() {
        let mut data = AppData {
            map_bookmark_pins: vec![("Saved Cafe".into(), 47.03, 28.90)],
            ..Default::default()
        };
        ensure_viewport(&mut data);
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(400.0, 300.0));
        let pin = project_to_rect(
            47.03,
            28.90,
            data.map_center_lat,
            data.map_center_lon,
            data.map_zoom,
            rect,
        );
        assert_eq!(
            bookmark_hit(&data, rect, pin, 20.0),
            Some(("Saved Cafe".into(), 47.03, 28.90))
        );
        assert!(bookmark_hit(&data, rect, pin + Vec2::new(40.0, 40.0), 20.0).is_none());
    }

    #[test]
    fn scale_bar_uses_round_metric_values() {
        let (meters, px) = scale_bar_for(47.0, 13, 90.0).unwrap();
        assert_eq!(meters, 1000.0);
        assert!(px > 20.0 && px <= 90.0, "bar width {px}");
        let (high_zoom, _) = scale_bar_for(47.0, 18, 90.0).unwrap();
        assert!(high_zoom < meters);
        assert!(scale_bar_for(90.0, 13, 90.0).is_none());
        assert!(scale_bar_for(47.0, 13, 0.0).is_none());
        assert_eq!(format_scale_meters(1000.0), "1 km");
        assert_eq!(format_scale_meters(500.0), "500 m");
        assert_eq!(format_scale_meters(0.5), "0.5 m");
    }
}

#[cfg(test)]
mod pin_freshness_tests {
    use super::*;

    const NOW: i64 = 1_795_000_000;

    fn at(age_secs: i64) -> String {
        chrono::DateTime::from_timestamp(NOW - age_secs, 0)
            .unwrap()
            .to_rfc3339()
    }

    #[test]
    fn a_live_or_fresh_pin_is_drawn_at_full_strength() {
        assert_eq!(pin_opacity(&at(10), NOW), 1.0);
        assert_eq!(pin_opacity(&at(5 * 60), NOW), 1.0);
    }

    #[test]
    fn a_stale_pin_is_dimmed() {
        assert_eq!(pin_opacity(&at(20 * 60), NOW), 0.5);
    }

    #[test]
    fn a_dead_pin_is_dimmed_further() {
        assert_eq!(pin_opacity(&at(3 * 3600), NOW), 0.3);
    }

    #[test]
    fn a_pin_with_no_readable_time_is_dimmed_like_a_stale_one() {
        assert_eq!(pin_opacity("not a time", NOW), 0.5);
    }
}
