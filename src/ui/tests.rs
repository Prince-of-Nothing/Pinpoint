use super::drawer_state::DrawerChanges;
use super::layout::{DRAWER_OVERLAY_MAX_WIDTH, WIDE_LAYOUT_MIN_WIDTH};
use super::map::{
    draw_mobile_map_search, draw_place_sheet_view, draw_publish_sheet_view, PlaceSheetAction,
    PublishSheetAction, SEARCH_INPUT_ID,
};
use super::route::{RoutePlan, RoutePoint, RouteSheetData};
use super::share_sheet::{ShareSheet, ShareSheetAction, ShareSheetOutcome};
use super::sheet_gate::gate_consumes_scroll;
use super::{
    compact_nav_height, draw_sheet_input_gate, drawer_changes, drawer_overlays_map, egui,
    escape_dismisses, is_wide_width, overlay_click_dismisses, sheet_click_dismisses,
    sheet_focus_guard, sheet_input_blocked, CurrentScreen, Lang, PendingAction, PinpointAppUI,
};

#[test]
fn drawer_breakpoint_switches_to_the_side_panel() {
    assert!(!is_wide_width(WIDE_LAYOUT_MIN_WIDTH - 1.0));
    assert!(is_wide_width(WIDE_LAYOUT_MIN_WIDTH));
}

#[test]
fn publish_shortcut_opens_the_sheet_only_when_compact() {
    assert_eq!(
        drawer_changes(None, None, true, false, false),
        DrawerChanges {
            screen: Some(CurrentScreen::Map),
            publish_open: Some(false),
            close: true,
            ..Default::default()
        }
    );
    assert_eq!(
        drawer_changes(None, None, true, false, true).publish_open,
        Some(true)
    );
}

#[test]
fn escape_closes_the_update_dialog_when_nothing_is_above_it() {
    assert!(escape_dismisses(true, false));
    assert!(!escape_dismisses(false, false));
}

#[test]
fn crash_dialog_escape_blocks_on_the_update_dialog() {
    assert!(escape_dismisses(true, false));
    assert!(!escape_dismisses(true, true));
    assert!(!escape_dismisses(false, true));
}

#[test]
fn drawer_overlays_below_1100() {
    assert!(drawer_overlays_map(DRAWER_OVERLAY_MAX_WIDTH - 1.0));
    assert!(!drawer_overlays_map(DRAWER_OVERLAY_MAX_WIDTH));
}

#[test]
fn overlay_click_dismisses_only_left_of_the_panel() {
    let panel_left = 520.0;
    assert!(overlay_click_dismisses(
        Some(egui::pos2(100.0, 300.0)),
        panel_left
    ));
    assert!(!overlay_click_dismisses(
        Some(egui::pos2(panel_left, 300.0)),
        panel_left
    ));
    assert!(!overlay_click_dismisses(
        Some(egui::pos2(800.0, 300.0)),
        panel_left
    ));
    assert!(!overlay_click_dismisses(None, panel_left));
}

#[test]
fn sheet_click_dismisses_only_above_the_bottom_sheet() {
    assert_eq!(compact_nav_height(300.0), 320.0);
    assert_eq!(compact_nav_height(1000.0), 520.0);
    let panel_top = 720.0 - compact_nav_height(720.0);
    assert_eq!(panel_top, 200.0);
    assert!(sheet_click_dismisses(
        Some(egui::pos2(10.0, panel_top - 1.0)),
        panel_top
    ));
    assert!(!sheet_click_dismisses(
        Some(egui::pos2(10.0, panel_top)),
        panel_top
    ));
    assert!(!sheet_click_dismisses(
        Some(egui::pos2(10.0, 700.0)),
        panel_top
    ));
    assert!(!sheet_click_dismisses(None, panel_top));
}

#[test]
fn sheet_input_gate_blocks_any_open_sheet() {
    assert!(!sheet_input_blocked(false, false, false, false));
    assert!(sheet_input_blocked(true, false, false, false));
    assert!(sheet_input_blocked(false, true, false, false));
    assert!(sheet_input_blocked(false, false, true, false));
    assert!(sheet_input_blocked(false, false, false, true));
}

#[test]
fn modal_gate_consumes_scroll_only_over_the_background() {
    assert!(!gate_consumes_scroll(false, true));
    assert!(!gate_consumes_scroll(true, false));
    assert!(gate_consumes_scroll(true, true));
}

fn pointer_press(pos: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn pointer_release(pos: egui::Pos2) -> Vec<egui::Event> {
    vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

fn pointer_wheel(pos: egui::Pos2, delta_y: f32) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, delta_y),
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn modal_gate_blocks_background_click_scroll_and_tab() {
    use std::cell::Cell;
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let background_clicks = Rc::new(Cell::new(0));
    let sheet_clicks = Rc::new(Cell::new(0));
    let background_scroll = Rc::new(Cell::new(0.0_f32));
    let sheet_scroll = Rc::new(Cell::new(0.0_f32));
    let background_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let background_id = Rc::new(Cell::new(None::<egui::Id>));
    let sheet_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let sheet_hovered = Rc::new(Cell::new(false));
    let focus_guard = Rc::new(std::cell::RefCell::new(None::<egui::Id>));

    let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.add(egui::Button::new("background"));
                background_rect.set(Some(response.rect));
                background_id.set(Some(response.id));
                if response.clicked() {
                    background_clicks.set(background_clicks.get() + 1);
                }
                background_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
            });
            egui::Area::new(egui::Id::new("test_sheet"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(0.0, 250.0))
                .show(ctx, |ui| {
                    ui.set_width(400.0);
                    let response = ui.add(egui::Button::new("sheet"));
                    sheet_rect.set(Some(response.rect));
                    sheet_hovered.set(response.hovered());
                    if response.clicked() {
                        sheet_clicks.set(sheet_clicks.get() + 1);
                    }
                    sheet_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
                });
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let bg = background_rect.get().expect("background rect");
    let sheet = sheet_rect.get().expect("sheet rect");
    let background_id = background_id.get().expect("background id");

    frame(&ctx, pointer_press(bg.center()));
    frame(&ctx, pointer_release(bg.center()));
    assert_eq!(background_clicks.get(), 0, "background click is blocked");
    assert_eq!(sheet_clicks.get(), 0);

    frame(&ctx, vec![egui::Event::PointerMoved(sheet.center())]);
    assert!(sheet_hovered.get(), "sheet hover");
    frame(&ctx, pointer_press(sheet.center()));
    frame(&ctx, pointer_release(sheet.center()));
    assert_eq!(sheet_clicks.get(), 1, "sheet click still works");

    frame(&ctx, pointer_wheel(bg.center(), 20.0));
    assert_eq!(background_scroll.get(), 0.0, "background scroll is blocked");

    frame(&ctx, pointer_wheel(sheet.center(), 20.0));
    assert_ne!(sheet_scroll.get(), 0.0, "sheet scroll still works");

    for _ in 0..2 {
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(&ctx, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(background_id),
        "Tab does not focus the page behind the sheet"
    );
}

#[test]
fn real_share_sheet_blocks_the_page_and_takes_label_focus() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let friendship = crate::models::Friendship {
        id: 7,
        requester_id: 1,
        receiver_id: 2,
        requester_name: "Alice".into(),
        receiver_name: "Bob".into(),
        status: "accepted".into(),
        created_at: None,
        responded_at: None,
    };
    let mut sheet = ShareSheet::for_friendship(&friendship, Some(1), &[]);
    let ctx = egui::Context::default();
    let background_clicks = Rc::new(Cell::new(0));
    let background_scroll = Rc::new(Cell::new(0.0_f32));
    let background_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let background_id = Rc::new(Cell::new(None::<egui::Id>));
    let label_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let label_id = egui::Id::new("share_label");
    let close_id = Rc::new(Cell::new(None::<egui::Id>));
    let outcome = Rc::new(Cell::new(None::<ShareSheetOutcome>));
    let focus_guard = Rc::new(RefCell::new(None::<egui::Id>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.add(egui::Button::new("background"));
                background_rect.set(Some(response.rect));
                background_id.set(Some(response.id));
                if response.clicked() {
                    background_clicks.set(background_clicks.get() + 1);
                }
                background_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
            });
            let drawn = PinpointAppUI::draw_share_sheet_view(ctx, &mut sheet, true);
            close_id.set(drawn.close_id);
            outcome.set(Some(drawn));
            if let Some(response) = ctx.read_response(label_id) {
                label_rect.set(Some(response.rect));
            }
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let bg = background_rect.get().expect("background rect");
    let label = label_rect.get().expect("share label rect");
    let background_id = background_id.get().expect("background id");
    let close_id = close_id.get().expect("share close id");

    frame(&ctx, pointer_press(bg.center()));
    frame(&ctx, pointer_release(bg.center()));
    assert_eq!(background_clicks.get(), 0, "background click is blocked");

    frame(&ctx, vec![egui::Event::PointerMoved(label.center())]);
    frame(&ctx, pointer_press(label.center()));
    frame(&ctx, pointer_release(label.center()));
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(label_id),
        "the real share label takes focus"
    );

    for _ in 0..2 {
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(&ctx, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(background_id),
        "Tab does not focus the page behind the sheet"
    );
    assert_eq!(
        outcome.get().map(|outcome| outcome.action),
        Some(ShareSheetAction::None)
    );
    frame(&ctx, pointer_wheel(bg.center(), 20.0));
    assert_eq!(background_scroll.get(), 0.0, "background scroll is blocked");

    let mut focus_reached_close = ctx.memory(|memory| memory.focused()) == Some(close_id);
    for _ in 0..24 {
        if focus_reached_close {
            break;
        }
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        focus_reached_close = ctx.memory(|memory| memory.focused()) == Some(close_id);
    }
    assert!(focus_reached_close, "Tab reaches the share close control");
    assert_eq!(
        outcome.get().map(|outcome| outcome.action),
        Some(ShareSheetAction::None)
    );
}

#[test]
fn real_share_sheet_save_and_stop_return_their_actions() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let friendship = crate::models::Friendship {
        id: 7,
        requester_id: 1,
        receiver_id: 2,
        requester_name: "Alice".into(),
        receiver_name: "Bob".into(),
        status: "accepted".into(),
        created_at: None,
        responded_at: None,
    };
    let existing = crate::models::LocationShare {
        id: 9,
        friendship_id: 7,
        owner_id: 1,
        direction: "to_friend".into(),
        precision_level: "approximate".into(),
        is_active: true,
        last_location_update_at: None,
        expires_at: None,
        label: None,
    };
    let mut sheet = ShareSheet::for_friendship(&friendship, Some(1), &[existing]);
    assert_eq!(sheet.share_id, Some(9), "the stop control must be enabled");
    let ctx = egui::Context::default();
    let save_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let stop_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let outcome = Rc::new(Cell::new(None::<ShareSheetOutcome>));
    let focus_guard = Rc::new(RefCell::new(None::<egui::Id>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            let drawn = PinpointAppUI::draw_share_sheet_view(ctx, &mut sheet, true);
            if let Some(response) = drawn.save_id.and_then(|id| ctx.read_response(id)) {
                save_rect.set(Some(response.rect));
            }
            if let Some(response) = drawn.stop_id.and_then(|id| ctx.read_response(id)) {
                stop_rect.set(Some(response.rect));
            }
            outcome.set(Some(drawn));
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let save = save_rect.get().expect("share save rect");
    let stop = stop_rect.get().expect("share stop rect");

    frame(&ctx, vec![egui::Event::PointerMoved(save.center())]);
    frame(&ctx, pointer_press(save.center()));
    frame(&ctx, pointer_release(save.center()));
    assert_eq!(
        outcome.get().map(|outcome| outcome.action),
        Some(ShareSheetAction::Save)
    );

    frame(&ctx, vec![egui::Event::PointerMoved(stop.center())]);
    frame(&ctx, pointer_press(stop.center()));
    frame(&ctx, pointer_release(stop.center()));
    assert_eq!(
        outcome.get().map(|outcome| outcome.action),
        Some(ShareSheetAction::Stop)
    );
}

#[test]
fn real_route_sheet_blocks_the_page_and_focuses_close() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut plan = RoutePlan {
        origin: Some(RoutePoint::new(47.0, 28.8, "A")),
        destination: Some(RoutePoint::new(47.1, 28.9, "B")),
        ..Default::default()
    };
    plan.show();
    let background_clicks = Rc::new(Cell::new(0));
    let background_scroll = Rc::new(Cell::new(0.0_f32));
    let background_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let background_id = Rc::new(Cell::new(None::<egui::Id>));
    let close_id = Rc::new(Cell::new(None::<egui::Id>));
    let focus_guard = Rc::new(RefCell::new(None::<egui::Id>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.add(egui::Button::new("background"));
                background_rect.set(Some(response.rect));
                background_id.set(Some(response.id));
                if response.clicked() {
                    background_clicks.set(background_clicks.get() + 1);
                }
                background_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
            });
            let outcome = PinpointAppUI::draw_route_sheet_view(
                ctx,
                &mut plan,
                true,
                0.0,
                RouteSheetData {
                    map_center: (47.0, 28.8),
                    my_location: None,
                    selected_place: None,
                    navigation_status: None,
                },
            );
            close_id.set(outcome.close_id);
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let bg = background_rect.get().expect("background rect");
    let background_id = background_id.get().expect("background id");
    let close_id = close_id.get().expect("route close id");
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(close_id),
        "the route close control takes focus"
    );

    frame(&ctx, pointer_press(bg.center()));
    frame(&ctx, pointer_release(bg.center()));
    assert_eq!(background_clicks.get(), 0, "background click is blocked");

    frame(&ctx, pointer_wheel(bg.center(), 20.0));
    assert_eq!(background_scroll.get(), 0.0, "background scroll is blocked");

    for _ in 0..2 {
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(&ctx, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(background_id),
        "Tab does not focus the page behind the route sheet"
    );
}

#[test]
fn real_route_sheet_actions_return_their_actions() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let mut plan = RoutePlan {
        origin: Some(RoutePoint::new(47.0, 28.8, "A")),
        destination: Some(RoutePoint::new(47.1, 28.9, "B")),
        routes: vec![crate::osm::Route {
            points: vec![(47.0, 28.8), (47.1, 28.9)],
            distance_m: 1200.0,
            duration_s: 300.0,
            steps: Vec::new(),
            summary: "Test route".into(),
            legs: Vec::new(),
        }],
        ..Default::default()
    };
    plan.show();
    let ctx = egui::Context::default();
    let route_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let navigate_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let share_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let kml_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let geojson_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let clear_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let outcome = Rc::new(RefCell::new(None::<super::route::RouteSheetOutcome>));

    let rect_of = |ctx: &egui::Context, id: Option<egui::Id>| {
        id.and_then(|id| ctx.read_response(id))
            .map(|response| response.rect)
    };

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            let data = RouteSheetData {
                map_center: (47.0, 28.8),
                my_location: None,
                selected_place: None,
                navigation_status: None,
            };
            let drawn = PinpointAppUI::draw_route_sheet_view(ctx, &mut plan, false, 0.0, data);
            route_rect.set(rect_of(ctx, drawn.plan_id));
            navigate_rect.set(rect_of(ctx, drawn.navigate_id));
            share_rect.set(rect_of(ctx, drawn.share_id));
            kml_rect.set(rect_of(ctx, drawn.kml_id));
            geojson_rect.set(rect_of(ctx, drawn.geojson_id));
            clear_rect.set(rect_of(ctx, drawn.clear_id));
            outcome.borrow_mut().replace(drawn);
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let route = route_rect.get().expect("route button rect");
    let navigate = navigate_rect.get().expect("navigate button rect");
    let share = share_rect.get().expect("share button rect");
    let kml = kml_rect.get().expect("kml button rect");
    let geojson = geojson_rect.get().expect("geojson button rect");
    let clear = clear_rect.get().expect("clear button rect");

    let mut click = |pos: egui::Pos2| {
        frame(&ctx, vec![egui::Event::PointerMoved(pos)]);
        frame(&ctx, pointer_press(pos));
        frame(&ctx, pointer_release(pos));
    };

    click(route.center());
    assert!(outcome.borrow().as_ref().expect("route outcome").plan);

    click(navigate.center());
    assert!(
        outcome
            .borrow()
            .as_ref()
            .expect("navigate outcome")
            .navigate
    );

    click(share.center());
    assert!(outcome.borrow().as_ref().expect("share outcome").copy_share);

    click(kml.center());
    assert!(outcome.borrow().as_ref().expect("kml outcome").copy_kml);

    click(geojson.center());
    assert!(
        outcome
            .borrow()
            .as_ref()
            .expect("geojson outcome")
            .copy_geojson
    );

    click(clear.center());
    assert!(outcome.borrow().as_ref().expect("clear outcome").clear);
}

#[test]
fn real_place_sheet_blocks_the_page_and_focuses_close() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let place = crate::osm::SearchPlace {
        display_name: "Test place, Chișinău".into(),
        short_name: "Test place".into(),
        latitude: 47.01,
        longitude: 28.86,
        category: "test".into(),
        place_type: "test".into(),
        distance_m: None,
    };
    let ctx = egui::Context::default();
    let background_clicks = Rc::new(Cell::new(0));
    let background_scroll = Rc::new(Cell::new(0.0_f32));
    let background_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let background_id = Rc::new(Cell::new(None::<egui::Id>));
    let close_id = Rc::new(Cell::new(None::<egui::Id>));
    let focus_once = Rc::new(Cell::new(true));
    let action = Rc::new(RefCell::new(None::<PlaceSheetAction>));
    let focus_guard = Rc::new(RefCell::new(None::<egui::Id>));

    let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.add(egui::Button::new("background"));
                background_rect.set(Some(response.rect));
                background_id.set(Some(response.id));
                if response.clicked() {
                    background_clicks.set(background_clicks.get() + 1);
                }
                background_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
            });
            let focus = focus_once.get();
            focus_once.set(false);
            let outcome = draw_place_sheet_view(ctx, &place, 120.0, 500.0, focus);
            close_id.set(outcome.close_id);
            action.borrow_mut().replace(outcome.action);
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let bg = background_rect.get().expect("background rect");
    let background_id = background_id.get().expect("background id");
    let close_id = close_id.get().expect("place close id");
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(close_id),
        "the place close control takes focus"
    );

    frame(&ctx, pointer_press(bg.center()));
    frame(&ctx, pointer_release(bg.center()));
    assert_eq!(background_clicks.get(), 0, "background click is blocked");

    frame(&ctx, pointer_wheel(bg.center(), 20.0));
    assert_eq!(background_scroll.get(), 0.0, "background scroll is blocked");

    for _ in 0..2 {
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(&ctx, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(background_id),
        "Tab does not focus the page behind the place sheet"
    );
    assert_eq!(action.borrow().clone(), Some(PlaceSheetAction::None));
}

#[test]
fn real_mobile_map_search_submits_and_opens_account() {
    use std::cell::Cell;
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut query = String::new();
    let input_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let outcome = Rc::new(Cell::new(None::<super::map::MobileMapSearchOutcome>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(360.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let drawn = draw_mobile_map_search(
                ctx,
                &mut query,
                360.0,
                28.0,
                true,
                Some("Ada Lovelace"),
                Lang::En,
            );
            if let Some(response) = ctx.read_response(egui::Id::new(SEARCH_INPUT_ID)) {
                input_rect.set(Some(response.rect));
            }
            outcome.set(Some(drawn));
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let input = input_rect.get().expect("map search rect");
    frame(&ctx, vec![egui::Event::PointerMoved(input.center())]);
    frame(&ctx, pointer_press(input.center()));
    frame(&ctx, pointer_release(input.center()));
    frame(&ctx, vec![egui::Event::Text("Cafe".into())]);

    let search_id = outcome
        .get()
        .expect("search outcome")
        .search_id
        .expect("search id");
    let search = ctx
        .read_response(search_id)
        .expect("search button rect")
        .rect;
    frame(&ctx, vec![egui::Event::PointerMoved(search.center())]);
    frame(&ctx, pointer_press(search.center()));
    frame(&ctx, pointer_release(search.center()));
    assert!(outcome.get().expect("search outcome").submit);

    let account_id = outcome
        .get()
        .expect("search outcome")
        .account_id
        .expect("account id");
    let account = ctx.read_response(account_id).expect("account rect").rect;
    frame(&ctx, vec![egui::Event::PointerMoved(account.center())]);
    frame(&ctx, pointer_press(account.center()));
    frame(&ctx, pointer_release(account.center()));
    assert!(outcome.get().expect("search outcome").account_clicked);
    assert_eq!(query, "Cafe");
}

#[test]
fn real_place_sheet_actions_return_their_actions() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let place = crate::osm::SearchPlace {
        display_name: "Test place, Chișinău".into(),
        short_name: "Test place".into(),
        latitude: 47.01,
        longitude: 28.86,
        category: "test".into(),
        place_type: "test".into(),
        distance_m: None,
    };
    let ctx = egui::Context::default();
    let directions_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let save_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let copy_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let share_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let set_origin_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let external_rects = Rc::new(RefCell::new([None::<egui::Rect>; 4]));
    let outcome = Rc::new(RefCell::new(None::<super::map::PlaceSheetOutcome>));

    let rect_of = |ctx: &egui::Context, id: Option<egui::Id>| {
        id.and_then(|id| ctx.read_response(id))
            .map(|response| response.rect)
    };

    let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            let drawn = draw_place_sheet_view(ctx, &place, 120.0, 500.0, false);
            directions_rect.set(rect_of(ctx, drawn.directions_id));
            save_rect.set(rect_of(ctx, drawn.save_id));
            copy_rect.set(rect_of(ctx, drawn.copy_id));
            share_rect.set(rect_of(ctx, drawn.share_id));
            set_origin_rect.set(rect_of(ctx, drawn.set_origin_id));
            for (slot, id) in external_rects
                .borrow_mut()
                .iter_mut()
                .zip(drawn.external_ids)
            {
                *slot = rect_of(ctx, id);
            }
            outcome.borrow_mut().replace(drawn);
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let directions = directions_rect.get().expect("directions button rect");
    let save = save_rect.get().expect("save button rect");
    let copy = copy_rect.get().expect("copy button rect");
    let share = share_rect.get().expect("share button rect");
    let set_origin = set_origin_rect.get().expect("set origin button rect");
    let external = *external_rects.borrow();

    let click = |pos: egui::Pos2| {
        frame(&ctx, vec![egui::Event::PointerMoved(pos)]);
        frame(&ctx, pointer_press(pos));
        frame(&ctx, pointer_release(pos));
    };

    click(directions.center());
    assert_eq!(
        outcome
            .borrow()
            .as_ref()
            .expect("directions outcome")
            .action,
        PlaceSheetAction::Directions
    );

    click(save.center());
    assert_eq!(
        outcome.borrow().as_ref().expect("save outcome").action,
        PlaceSheetAction::Save
    );

    click(copy.center());
    assert_eq!(
        outcome.borrow().as_ref().expect("copy outcome").action,
        PlaceSheetAction::Copy
    );

    click(set_origin.center());
    assert_eq!(
        outcome
            .borrow()
            .as_ref()
            .expect("set origin outcome")
            .action,
        PlaceSheetAction::SetOrigin
    );

    for ((label, url), rect) in super::map::place_external_urls(&place)
        .into_iter()
        .zip(external)
    {
        let rect = rect.unwrap_or_else(|| panic!("{label} button rect"));
        click(rect.center());
        assert_eq!(
            outcome.borrow().as_ref().expect("external outcome").action,
            PlaceSheetAction::OpenUrl(url),
            "{label} button"
        );
    }

    click(share.center());
    let outcome = outcome.borrow();
    match &outcome.as_ref().expect("share outcome").action {
        PlaceSheetAction::Share(url) => {
            assert!(url.starts_with("geo:47.010000,28.860000"), "{url}");
        }
        other => panic!("expected Share, got {other:?}"),
    }
}

#[test]
fn place_sheet_effects_write_the_bookmark_copy_and_share_text() {
    use super::map::{place_copy_text, place_share_url, save_place_bookmark};

    let place = crate::osm::SearchPlace {
        display_name: "Test place, Chișinău".into(),
        short_name: "Test place".into(),
        latitude: 47.01,
        longitude: 28.86,
        category: "test".into(),
        place_type: "test".into(),
        distance_m: None,
    };
    assert_eq!(place_copy_text(&place), "Test place (47.01000, 28.86000)");
    assert_eq!(
        place_share_url(&place),
        "geo:47.010000,28.860000?q=Test%20place"
    );

    let dir = std::env::temp_dir().join(format!("pinpoint-place-effects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let store = crate::bookmarks::BookmarkStore::new(Some(dir.clone()));
    let bookmark = save_place_bookmark(&store, &place);
    assert_eq!(bookmark.name, "Test place");
    assert_eq!(bookmark.latitude, 47.01);
    assert_eq!(bookmark.longitude, 28.86);
    let saved = store.list();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "Test place");
    let _ = std::fs::remove_dir_all(&dir);

    let ctx = egui::Context::default();
    super::crash_dialog::copy_to_clipboard(&ctx, &place_copy_text(&place))
        .expect("copy to clipboard");
    let copied = ctx.output(|output| {
        output.commands.iter().find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    });
    assert_eq!(copied.as_deref(), Some("Test place (47.01000, 28.86000)"));
}

#[test]
fn publish_effect_data_and_gps_steps_are_validated() {
    use super::map::{gps_publish_step, parse_publish_fix, GpsPublishStep, PublishFix};

    assert_eq!(
        parse_publish_fix("47.01", "28.86"),
        Some(PublishFix {
            lat: 47.01,
            lon: 28.86,
            accuracy: 10.0,
        })
    );
    assert!(parse_publish_fix(" 90 ", "-180 ").is_some());
    assert!(parse_publish_fix("91", "0").is_none());
    assert!(parse_publish_fix("0", "181").is_none());
    assert!(parse_publish_fix("north", "28.86").is_none());

    use crate::platform::LocationPermission;
    assert_eq!(
        gps_publish_step(LocationPermission::Granted),
        GpsPublishStep::Request
    );
    assert_eq!(
        gps_publish_step(LocationPermission::Requested),
        GpsPublishStep::Waiting
    );
    assert_eq!(
        gps_publish_step(LocationPermission::Unsupported),
        GpsPublishStep::Unavailable
    );
}

#[test]
fn place_external_urls_are_exact() {
    use super::map::place_external_urls;

    let place = crate::osm::SearchPlace {
        display_name: "Test place, Chișinău".into(),
        short_name: "Test place".into(),
        latitude: 47.01,
        longitude: 28.86,
        category: "test".into(),
        place_type: "test".into(),
        distance_m: None,
    };
    assert_eq!(
        place_external_urls(&place),
        [
            (
                "OSM",
                "https://www.openstreetmap.org/?mlat=47.0100&mlon=28.8600#map=15/47.0100/28.8600"
                    .to_string()
            ),
            (
                "Google",
                "https://www.google.com/maps/search/?api=1&query=47.0100,28.8600".to_string()
            ),
            (
                "Organic",
                "https://omaps.app/map?v=1&ll=47.0100,28.8600&n=Test%20place".to_string()
            ),
            (
                "Magic Earth",
                "magicearth://?show_on_map&lat=47.0100&lon=28.8600&name=Test%20place".to_string()
            ),
        ]
    );
}

#[test]
fn publish_sheet_dispatch_produces_pending_actions_and_notices() {
    use super::map::publish_sheet_dispatch;
    use crate::platform::LocationPermission;

    let publish = publish_sheet_dispatch(PublishSheetAction::Publish, "47.01", "28.86", || {
        LocationPermission::Granted
    });
    assert_eq!(
        publish.pending,
        Some(PendingAction::PublishLocation {
            lat: 47.01,
            lon: 28.86,
            accuracy: 10.0,
        })
    );
    assert!(publish.close);
    assert!(publish.error.is_none());

    let invalid = publish_sheet_dispatch(PublishSheetAction::Publish, "91", "0", || unreachable!());
    assert!(invalid.pending.is_none());
    assert_eq!(
        invalid.error.as_deref(),
        Some("Enter a valid latitude (-90..90) and longitude (-180..180)")
    );
    assert!(!invalid.close);

    let gps = publish_sheet_dispatch(PublishSheetAction::Gps, "", "", || {
        LocationPermission::Granted
    });
    assert_eq!(gps.pending, Some(PendingAction::PublishGpsLocation));
    assert!(!gps.close);

    let waiting = publish_sheet_dispatch(PublishSheetAction::Gps, "", "", || {
        LocationPermission::Requested
    });
    assert!(waiting.pending.is_none());
    assert!(waiting.notice.is_some());

    let unavailable = publish_sheet_dispatch(PublishSheetAction::Gps, "", "", || {
        LocationPermission::Unsupported
    });
    assert!(unavailable.error.is_some());

    let close = publish_sheet_dispatch(PublishSheetAction::Close, "", "", || unreachable!());
    assert!(close.close);
}

#[test]
fn place_sheet_dispatch_produces_effects_and_notices() {
    use super::map::{place_sheet_dispatch, PlaceDispatch};

    let place = crate::osm::SearchPlace {
        display_name: "Test place, Chișinău".into(),
        short_name: "Test place".into(),
        latitude: 47.01,
        longitude: 28.86,
        category: "test".into(),
        place_type: "test".into(),
        distance_m: None,
    };
    let dir = std::env::temp_dir().join(format!("pinpoint-place-dispatch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let store = crate::bookmarks::BookmarkStore::new(Some(dir.clone()));

    let none = place_sheet_dispatch(PlaceSheetAction::None, &place, &store);
    assert_eq!(none, PlaceDispatch::default());

    let save = place_sheet_dispatch(PlaceSheetAction::Save, &place, &store);
    let bookmark = save.save_bookmark.as_ref().expect("saved bookmark");
    assert_eq!(bookmark.name, "Test place");
    assert_eq!(save.notice.as_deref(), Some("Saved Test place"));
    assert!(save.copy_text.is_none() && save.share_text.is_none());
    assert_eq!(store.list().len(), 1);

    let copy = place_sheet_dispatch(PlaceSheetAction::Copy, &place, &store);
    assert_eq!(
        copy.copy_text.as_deref(),
        Some("Test place (47.01000, 28.86000)")
    );
    assert_eq!(copy.notice.as_deref(), Some("Place copied."));
    assert!(copy.save_bookmark.is_none() && copy.share_text.is_none());

    let share = place_sheet_dispatch(
        PlaceSheetAction::Share("geo:47.010000,28.860000?q=Test%20place".into()),
        &place,
        &store,
    );
    assert_eq!(
        share.share_text.as_deref(),
        Some("geo:47.010000,28.860000?q=Test%20place")
    );
    assert!(share.save_bookmark.is_none() && share.copy_text.is_none());

    let origin = place_sheet_dispatch(PlaceSheetAction::SetOrigin, &place, &store);
    assert!(origin.set_origin && !origin.directions);
    assert!(!origin.close && origin.open_url.is_none());

    let directions = place_sheet_dispatch(PlaceSheetAction::Directions, &place, &store);
    assert!(directions.directions && !directions.set_origin);

    let open = place_sheet_dispatch(
        PlaceSheetAction::OpenUrl("https://example.test".into()),
        &place,
        &store,
    );
    assert_eq!(open.open_url.as_deref(), Some("https://example.test"));

    let close = place_sheet_dispatch(PlaceSheetAction::Close, &place, &store);
    assert!(close.close);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_publish_sheet_blocks_the_page_and_focuses_close() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut lat = String::new();
    let mut lon = String::new();
    let background_clicks = Rc::new(Cell::new(0));
    let background_scroll = Rc::new(Cell::new(0.0_f32));
    let background_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let background_id = Rc::new(Cell::new(None::<egui::Id>));
    let close_id = Rc::new(Cell::new(None::<egui::Id>));
    let focus_once = Rc::new(Cell::new(true));
    let action = Rc::new(RefCell::new(None::<PublishSheetAction>));
    let focus_guard = Rc::new(RefCell::new(None::<egui::Id>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.add(egui::Button::new("background"));
                background_rect.set(Some(response.rect));
                background_id.set(Some(response.id));
                if response.clicked() {
                    background_clicks.set(background_clicks.get() + 1);
                }
                background_scroll.set(ui.input(|input| input.raw_scroll_delta.y));
            });
            let focus = focus_once.get();
            focus_once.set(false);
            let outcome = draw_publish_sheet_view(
                ctx,
                crate::i18n::Lang::system(),
                &mut lat,
                &mut lon,
                500.0,
                focus,
            );
            close_id.set(outcome.close_id);
            action.borrow_mut().replace(outcome.action);
            sheet_focus_guard(ctx, true, &mut focus_guard.borrow_mut());
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let bg = background_rect.get().expect("background rect");
    let background_id = background_id.get().expect("background id");
    let close_id = close_id.get().expect("publish close id");
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        Some(close_id),
        "the publish close control takes focus"
    );

    frame(&ctx, pointer_press(bg.center()));
    frame(&ctx, pointer_release(bg.center()));
    assert_eq!(background_clicks.get(), 0, "background click is blocked");

    frame(&ctx, pointer_wheel(bg.center(), 20.0));
    assert_eq!(background_scroll.get(), 0.0, "background scroll is blocked");

    for _ in 0..2 {
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(&ctx, Vec::new());
    assert_ne!(
        ctx.memory(|memory| memory.focused()),
        Some(background_id),
        "Tab does not focus the page behind the publish sheet"
    );
    assert_eq!(action.borrow().clone(), Some(PublishSheetAction::None));
}

#[test]
fn real_publish_sheet_actions_return_their_actions() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut lat = String::new();
    let mut lon = String::new();
    let publish_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let gps_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let action = Rc::new(RefCell::new(None::<PublishSheetAction>));

    let rect_of = |ctx: &egui::Context, id: Option<egui::Id>| {
        id.and_then(|id| ctx.read_response(id))
            .map(|response| response.rect)
    };

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_sheet_input_gate(ctx);
            let drawn = draw_publish_sheet_view(
                ctx,
                crate::i18n::Lang::system(),
                &mut lat,
                &mut lon,
                500.0,
                false,
            );
            publish_rect.set(rect_of(ctx, drawn.publish_id));
            gps_rect.set(rect_of(ctx, drawn.gps_id));
            action.borrow_mut().replace(drawn.action);
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let publish = publish_rect.get().expect("publish button rect");
    let gps = gps_rect.get().expect("gps button rect");

    let mut click = |pos: egui::Pos2| {
        frame(&ctx, vec![egui::Event::PointerMoved(pos)]);
        frame(&ctx, pointer_press(pos));
        frame(&ctx, pointer_release(pos));
    };

    click(publish.center());
    assert_eq!(action.borrow().clone(), Some(PublishSheetAction::Publish));

    click(gps.center());
    assert_eq!(action.borrow().clone(), Some(PublishSheetAction::Gps));
}

#[test]
fn real_publish_sheet_manual_entry_returns_the_fix() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut lat = String::new();
    let mut lon = String::new();
    let lat_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let lon_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let publish_rect = Rc::new(Cell::new(None::<egui::Rect>));
    let action = Rc::new(RefCell::new(None::<PublishSheetAction>));

    let mut frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let drawn = draw_publish_sheet_view(
                ctx,
                crate::i18n::Lang::system(),
                &mut lat,
                &mut lon,
                500.0,
                false,
            );
            lat_rect.set(
                ctx.read_response(egui::Id::new("publish_lat"))
                    .map(|response| response.rect),
            );
            lon_rect.set(
                ctx.read_response(egui::Id::new("publish_lon"))
                    .map(|response| response.rect),
            );
            publish_rect.set(
                drawn
                    .publish_id
                    .and_then(|id| ctx.read_response(id))
                    .map(|response| response.rect),
            );
            action.borrow_mut().replace(drawn.action);
        });
    };

    frame(&ctx, Vec::new());
    frame(&ctx, Vec::new());
    let lat_field = lat_rect.get().expect("latitude rect");
    let lon_field = lon_rect.get().expect("longitude rect");
    let publish_button = publish_rect.get().expect("publish rect");

    frame(&ctx, vec![egui::Event::PointerMoved(lat_field.center())]);
    frame(&ctx, pointer_press(lat_field.center()));
    frame(&ctx, pointer_release(lat_field.center()));
    frame(&ctx, vec![egui::Event::Text("47.01".into())]);

    frame(&ctx, vec![egui::Event::PointerMoved(lon_field.center())]);
    frame(&ctx, pointer_press(lon_field.center()));
    frame(&ctx, pointer_release(lon_field.center()));
    frame(&ctx, vec![egui::Event::Text("28.86".into())]);
    frame(
        &ctx,
        vec![egui::Event::PointerMoved(publish_button.center())],
    );
    frame(&ctx, pointer_press(publish_button.center()));
    frame(&ctx, pointer_release(publish_button.center()));
    assert_eq!(lat, "47.01");
    assert_eq!(lon, "28.86");
    assert_eq!(action.borrow().clone(), Some(PublishSheetAction::Publish));

    let dispatch =
        super::map::publish_sheet_dispatch(PublishSheetAction::Publish, &lat, &lon, || {
            unreachable!("manual publish does not ask for GPS permission")
        });
    assert_eq!(
        dispatch.pending,
        Some(PendingAction::PublishLocation {
            lat: 47.01,
            lon: 28.86,
            accuracy: 10.0,
        })
    );
}

#[test]
fn real_publish_sheet_fields_keep_stable_focus_ids() {
    use std::cell::Cell;
    use std::rc::Rc;

    let ctx = egui::Context::default();
    let mut lat = String::new();
    let mut lon = String::new();
    let lat_id = egui::Id::new("publish_lat");
    let lon_id = egui::Id::new("publish_lon");
    let both_seen = Rc::new(Cell::new(false));

    let mut frame = |ctx: &egui::Context| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 700.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            draw_publish_sheet_view(
                ctx,
                crate::i18n::Lang::system(),
                &mut lat,
                &mut lon,
                500.0,
                false,
            );
            both_seen.set(
                both_seen.get()
                    || (ctx.read_response(lat_id).is_some() && ctx.read_response(lon_id).is_some()),
            );
        });
    };

    frame(&ctx);
    frame(&ctx);
    assert!(
        both_seen.get(),
        "both publish fields are addressable by their stable ids"
    );

    ctx.memory_mut(|memory| memory.request_focus(lat_id));
    frame(&ctx);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(lat_id));

    ctx.memory_mut(|memory| memory.request_focus(lon_id));
    frame(&ctx);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(lon_id));
}

#[test]
fn escape_dismisses_only_without_a_blocking_modal() {
    for (escape, blocked, expected) in [
        (true, false, true),
        (true, true, false),
        (false, false, false),
        (false, true, false),
    ] {
        assert_eq!(
            escape_dismisses(escape, blocked),
            expected,
            "escape={escape} blocked={blocked}"
        );
    }
}

#[test]
fn drawer_actions_close_the_panel_and_keep_the_screen_otherwise() {
    let chosen = drawer_changes(Some(CurrentScreen::Today), None, false, false, false);
    assert_eq!(chosen.screen, Some(CurrentScreen::Today));
    assert!(chosen.close);
    assert_eq!(chosen.publish_open, None);

    let language = drawer_changes(None, Some(Lang::En), false, false, true);
    assert_eq!(language.lang, Some(Lang::En));
    assert!(!language.close);

    let refresh = drawer_changes(None, None, false, true, false);
    assert!(refresh.refresh);
    assert!(refresh.close);
    assert_eq!(refresh.screen, None);
}
