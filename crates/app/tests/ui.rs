//! The app driven like a user would: typing, clicking, keyboard shortcuts.
//! egui_kittest runs the real UI code without a window or GPU.

mod common;

use common::type_command;

use document::{Level, PlotKind, ViewMode};
use eframe::egui::{self, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use render::Camera;
use render::Projection;
use rusty_calc::CalcApp;
use rusty_calc::app::{Tab, WELCOME};
use rusty_calc::panels::NEW_PLOT_NAME;

fn harness() -> Harness<'static, CalcApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(|ui, app: &mut CalcApp| app.show(ui), CalcApp::default())
}

fn plot_texts(harness: &Harness<'static, CalcApp>) -> Vec<String> {
    harness.state().session.doc().plots().map(|(_, p)| p.text().to_string()).collect()
}

fn log_texts(harness: &Harness<'static, CalcApp>) -> Vec<String> {
    harness.state().session.log().iter().map(|m| m.text.clone()).collect()
}

#[test]
fn starts_with_a_welcome() {
    let mut harness = harness();
    harness.run();
    assert_eq!(log_texts(&harness), [WELCOME]);
    harness.get_by_label(WELCOME); // and it's on screen
}

#[test]
fn typed_equation_is_plotted_and_echoed() {
    let mut harness = harness();
    type_command(&mut harness, "z = x*y");
    assert_eq!(plot_texts(&harness), ["z = x*y"]);
    assert_eq!(log_texts(&harness)[1..], ["> z = x*y", "Plotted z = x*y (surface)"]);
    let row = harness.get_by_role_and_label(Role::TextInput, "Equation");
    assert_eq!(row.value().as_deref(), Some("z = x*y")); // its row in the plot list
}

#[test]
fn typed_list_is_a_parametric_curve() {
    let mut harness = harness();
    type_command(&mut harness, "(cos(t), sin(t), t/4)");
    assert_eq!(
        log_texts(&harness)[1..],
        ["> (cos(t), sin(t), t/4)", "Plotted (cos(t), sin(t), t/4) (parametric)"]
    );
    let row = harness.get_by_role_and_label(Role::TextInput, "Equation");
    assert_eq!(row.value().as_deref(), Some("(cos(t), sin(t), t/4)"));
    harness.get_by_label("parametric"); // its kind, on the row
}

#[test]
fn command_bar_keeps_focus_and_clears_after_enter() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, "x^3"); // no extra click needed in between
    assert_eq!(plot_texts(&harness), ["x^2", "x^3"]);
}

#[test]
fn up_arrow_recalls_the_last_command() {
    let mut harness = harness();
    type_command(&mut harness, "show diff(x^2, x)");
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let shown: Vec<String> = log_texts(&harness).into_iter().filter(|t| t.starts_with("diff")).collect();
    assert_eq!(shown, ["diff(x^2, x) = 2*x", "diff(x^2, x) = 2*x"]);
}

#[test]
fn errors_show_in_the_log() {
    let mut harness = harness();
    type_command(&mut harness, "y = (");
    let last = harness.state().session.log().last().unwrap();
    assert_eq!(last.level, Level::Error);
    harness.get_by_label(&last.text.clone());
}

#[test]
fn add_button_plots_from_the_panel() {
    let mut harness = harness();
    harness.get_by_label(NEW_PLOT_NAME).click();
    harness.run();
    harness.get_by_label(NEW_PLOT_NAME).type_text("y = sin(x)");
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    assert_eq!(plot_texts(&harness), ["y = sin(x)"]);
}

#[test]
fn remove_button_removes_the_plot() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    harness.get_by_label("Remove x^2").click();
    harness.run();
    assert!(plot_texts(&harness).is_empty());
}

#[test]
fn editing_a_row_changes_the_plot() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    let id = harness.state().session.doc().plots().next().unwrap().0;
    harness.get_by_role_and_label(Role::TextInput, "Equation").click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_role_and_label(Role::TextInput, "Equation").type_text("x*y");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let doc = harness.state().session.doc();
    assert_eq!(doc.plot(id).unwrap().text(), "x*y");
    assert_eq!(doc.plot(id).unwrap().kind(), PlotKind::Surface); // same id, now a surface
}

#[test]
fn a_bad_edit_puts_the_old_text_back() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    harness.get_by_role_and_label(Role::TextInput, "Equation").click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_role_and_label(Role::TextInput, "Equation").type_text("x^");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(plot_texts(&harness), ["x^2"]);
    let row = harness.get_by_role_and_label(Role::TextInput, "Equation");
    assert_eq!(row.value().as_deref(), Some("x^2")); // the row shows the plot's real text again
}

#[test]
fn a_command_updates_the_row() {
    let mut harness = harness();
    type_command(&mut harness, "contour x*y");
    type_command(&mut harness, "contour x*y every 5");
    harness.get_by_value("5"); // the interval box follows the document
}

#[test]
fn view_buttons_switch_views() {
    let mut harness = harness();
    harness.state_mut().tab = Tab::View;
    harness.run();
    harness.get_by_label("XZ").click();
    harness.run();
    assert!(matches!(harness.state().session.doc().view().mode, ViewMode::Plane(_)));
    harness.get_by_label("3D").click();
    harness.run();
    assert_eq!(harness.state().session.doc().view().mode, ViewMode::ThreeD);
}

#[test]
fn ctrl_z_undoes_when_no_text_box_has_focus() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, "x^3");
    harness.state_mut().tab = Tab::View; // somewhere without a focused text box
    harness.run();
    harness.get_by_label("3D").click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(plot_texts(&harness), ["x^2"]);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    harness.run();
    assert_eq!(plot_texts(&harness), ["x^2", "x^3"]);
}

#[test]
fn ctrl_z_in_the_command_bar_is_left_to_the_text_box() {
    let mut harness = harness();
    type_command(&mut harness, "x^2"); // the command bar still has focus
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(plot_texts(&harness), ["x^2"]); // not undone
}

#[test]
fn undo_command() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, "undo");
    assert!(plot_texts(&harness).is_empty());
}

// ---- the viewport's controls (no GPU needed: input works without drawing) ----

/// A point inside the viewport.
const IN_VIEW: egui::Pos2 = egui::pos2(800.0, 380.0);

fn camera(harness: &Harness<'static, CalcApp>) -> Camera {
    harness.state().viewport.camera()
}

fn drag(harness: &mut Harness<'static, CalcApp>, by: egui::Vec2) {
    harness.drag_at(IN_VIEW);
    harness.run();
    for step in 1..=5 {
        harness.hover_at(IN_VIEW + by * (step as f32 / 5.0));
        harness.run();
    }
    harness.drop_at(IN_VIEW + by);
    harness.run();
}

fn scroll(harness: &mut Harness<'static, CalcApp>, notches: f32) {
    harness.hover_at(IN_VIEW);
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, notches),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn dragging_in_3d_orbits_the_camera() {
    let mut harness = harness();
    harness.run();
    let Camera::ThreeD(before) = camera(&harness) else { panic!("starts in 3D") };
    drag(&mut harness, egui::vec2(60.0, 0.0));
    let Camera::ThreeD(after) = camera(&harness) else { panic!("still 3D") };
    assert!(after.yaw < before.yaw, "dragging right spins the scene: yaw {} → {}", before.yaw, after.yaw);
    assert_eq!(after.distance, before.distance);
}

#[test]
fn scrolling_up_zooms_in() {
    let mut harness = harness();
    scroll(&mut harness, 1.0);
    let Camera::ThreeD(camera) = camera(&harness) else { panic!("3D") };
    assert!(camera.distance < render::Camera3D::default().distance, "distance {}", camera.distance);
}

#[test]
fn dragging_a_2d_view_with_fixed_ranges_hands_control_back() {
    let mut harness = harness();
    for line in ["view xy", "range x 0 10", "range y 0 4"] {
        type_command(&mut harness, line);
    }
    assert!(harness.state().session.doc().view().fixed_ranges().is_some());
    drag(&mut harness, egui::vec2(40.0, 0.0));
    assert_eq!(harness.state().session.doc().view().fixed_ranges(), None);
    assert!(log_texts(&harness).contains(&"Back to automatic ranges.".to_string()));
    let Camera::Flat(camera) = camera(&harness) else { panic!("2D") };
    assert!(camera.center.x < 5.0, "the plane moved with the mouse: center x {}", camera.center.x);
}

#[test]
fn tab_over_the_view_toggles_the_projection() {
    let mut harness = harness();
    harness.hover_at(IN_VIEW);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    let Camera::ThreeD(camera) = camera(&harness) else { panic!("3D") };
    assert_eq!(camera.projection, Projection::Orthographic);
}

// ---- stress ----

#[test]
fn tiny_and_odd_window_sizes_dont_crash() {
    for (width, height) in [(1.0, 1.0), (100.0, 80.0), (319.0, 200.0), (321.5, 99.5), (2000.0, 60.0)] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, height))
            .build_ui_state(|ui, app: &mut CalcApp| app.show(ui), CalcApp::default());
        harness.run();
        harness.state_mut().session.run_command("view xy");
        harness.state_mut().session.run_command("y = x^2");
        harness.run();
    }
}

#[test]
fn a_flooded_log_stays_bounded() {
    let mut harness = harness();
    for _ in 0..(document::MAX_LOG + 500) {
        harness.state_mut().session.run_command("show 1 + 1");
    }
    harness.run();
    assert_eq!(harness.state().session.log().len(), document::MAX_LOG);
    assert_eq!(harness.state().session.log().last().unwrap().text, "1 + 1 = 2");
}

#[test]
fn tab_over_the_view_keeps_keyboard_focus_out_of_text_boxes() {
    let mut harness = harness();
    harness.hover_at(IN_VIEW);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        !harness.ctx.egui_wants_keyboard_input(),
        "Tab moved focus into a widget: WASD would stop working"
    );
}

#[test]
fn clicking_the_view_takes_focus_from_the_command_bar() {
    let mut harness = harness();
    type_command(&mut harness, "x^2"); // the command bar keeps focus after Enter
    assert!(harness.ctx.egui_wants_keyboard_input());
    drag(&mut harness, egui::vec2(10.0, 0.0));
    assert!(!harness.ctx.egui_wants_keyboard_input(), "WASD would type into the command bar");
}

#[test]
fn a_range_in_2d_doesnt_carry_into_3d() {
    // Python roadmap Step 3b's regression test
    let mut harness = harness();
    for line in ["view xy", "range x -5 5", "view 3d"] {
        type_command(&mut harness, line);
    }
    let Camera::ThreeD(camera) = camera(&harness) else { panic!("3D") };
    assert_eq!(camera.distance, render::Camera3D::default().distance);
}

#[test]
fn each_plane_keeps_its_own_camera() {
    let mut harness = harness();
    type_command(&mut harness, "view xy");
    drag(&mut harness, egui::vec2(-80.0, 40.0));
    let Camera::Flat(xy) = camera(&harness) else { panic!("2D") };
    type_command(&mut harness, "view yz");
    let Camera::Flat(yz) = camera(&harness) else { panic!("2D") };
    assert_eq!(yz, render::Camera2D::new(document::Plane::Yz), "a fresh plane starts from its default");
    scroll(&mut harness, -3.0);
    type_command(&mut harness, "view xy");
    assert_eq!(camera(&harness), Camera::Flat(xy));
}

#[test]
fn scrolling_in_2d_zooms_toward_the_cursor() {
    let mut harness = harness();
    type_command(&mut harness, "view xy");
    let rect = harness.state().viewport.rect().expect("drawn");
    let under_cursor = |camera: Camera| {
        let Camera::Flat(c) = camera else { panic!("2D") };
        let size = (f64::from(rect.width()), f64::from(rect.height()));
        let (h, v) = c.visible_ranges(size.0, size.1);
        let pixel = IN_VIEW - rect.min;
        render::plane_point((f64::from(pixel.x), f64::from(pixel.y)), size, h, v)
    };
    let before = under_cursor(camera(&harness));
    scroll(&mut harness, 2.0);
    let after = under_cursor(camera(&harness));
    assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3, "{before:?} → {after:?}");
    let Camera::Flat(c) = camera(&harness) else { panic!("2D") };
    assert!(c.distance < 50.0, "zoomed in");
}

#[test]
fn coming_back_to_3d_restores_the_view_you_left() {
    let mut harness = harness();
    drag(&mut harness, egui::vec2(60.0, 20.0)); // orbit
    scroll(&mut harness, 2.0); // zoom in
    let Camera::ThreeD(left) = camera(&harness) else { panic!("3D") };
    type_command(&mut harness, "view xy");
    scroll(&mut harness, -5.0); // zoom way out in 2D
    drag(&mut harness, egui::vec2(-80.0, 40.0)); // and pan
    type_command(&mut harness, "view 3d");
    assert_eq!(camera(&harness), Camera::ThreeD(left));
}

// ---- the Definitions tab (Python roadmap Step 4d) ----

fn definition_text(harness: &Harness<'static, CalcApp>, name: &str) -> Option<String> {
    harness.state().session.doc().definition_named(name).map(|(_, d)| d.to_string())
}

fn open_definitions(harness: &mut Harness<'static, CalcApp>) {
    harness.state_mut().tab = Tab::Definitions;
    harness.run();
}

#[test]
fn defining_from_the_definitions_tab() {
    let mut harness = harness();
    open_definitions(&mut harness);
    harness.get_by_label(rusty_calc::definitions_panel::NEW_DEFINITION_NAME).click();
    harness.run();
    harness.get_by_label(rusty_calc::definitions_panel::NEW_DEFINITION_NAME).type_text("k = 3");
    harness.run();
    harness.get_by_label("Define").click();
    harness.run();
    assert_eq!(definition_text(&harness, "k").as_deref(), Some("k = 3"));
    // a constant set to a number gets a slider
    let _ = harness.get_by_label("Slider k");
}

#[test]
fn dragging_a_slider_moves_the_plot_and_is_one_undo_step() {
    // Python roadmap Step 4's done-when check: a = 2, y = a*x, drag a's slider, undo
    let mut harness = harness();
    type_command(&mut harness, "a = 2");
    type_command(&mut harness, "y = a*x");
    open_definitions(&mut harness);
    let logged = harness.state().session.log().len();
    let rail = harness.get_by_label("Slider a").rect();
    let (start, end) =
        (rail.left_center() + egui::vec2(20.0, 0.0), rail.left_center() + egui::vec2(90.0, 0.0));
    harness.drag_at(start);
    harness.run();
    for step in 1..=6 {
        harness.hover_at(start + (end - start) * (step as f32 / 6.0));
        harness.run();
    }
    harness.drop_at(end);
    harness.run();

    let after = definition_text(&harness, "a").expect("a is still defined");
    assert_ne!(after, "a = 2", "the drag moved the slider");
    let a_value: f64 = after.trim_start_matches("a = ").parse().unwrap();
    assert!((2.0..=10.0).contains(&a_value), "dragging stays within the slider's range: {after}");
    let plot = harness.state().session.doc().plots().next().unwrap().1.clone();
    let a: f64 = after.trim_start_matches("a = ").parse().unwrap();
    assert_eq!(plot.equation().expect("an equation plot").eval(&[1.0]), a, "the plot follows the slider");
    let new: Vec<String> = log_texts(&harness)[logged..].to_vec();
    assert_eq!(new, std::slice::from_ref(&after), "one message for the whole drag");

    // (the command bar still has focus from typing, so Ctrl+Z would undo its text instead)
    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(definition_text(&harness, "a").as_deref(), Some("a = 2"), "one undo undoes the whole drag");
    assert_eq!(plot_texts(&harness), ["y = a*x"]);
}

#[test]
fn removing_a_definition_from_its_row() {
    let mut harness = harness();
    type_command(&mut harness, "b = 1");
    open_definitions(&mut harness);
    harness.get_by_label("Remove b").click();
    harness.run();
    assert_eq!(definition_text(&harness, "b"), None);
}

// ---- the View tab's range boxes follow the view: the 3D box in 3D ----

/// Type `value` into the number box named `name` (a DragValue edits as text once clicked).
fn enter_number(harness: &mut Harness<'static, CalcApp>, name: &str, value: &str) {
    harness.get_by_label(name).click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label(name).type_text(value);
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn the_view_tab_sets_the_3d_box_in_3d() {
    let mut harness = harness();
    harness.state_mut().tab = Tab::View;
    harness.run();
    harness.get_by_label("3D box");
    enter_number(&mut harness, "Z min", "0");
    enter_number(&mut harness, "Z max", "200");
    harness.get_by_label("Set Z").click();
    harness.run();
    let view = harness.state().session.doc().view().clone();
    assert_eq!(view.bounds()[2], (0.0, 200.0), "{:?}", log_texts(&harness));
    assert_eq!(view.range_of(mathcore::Axis::Z), None, "the box's, not a 2D range");
    harness.get_by_label("Reset Box").click();
    harness.run();
    assert_eq!(harness.state().session.doc().view().bounds()[2], (-10.0, 10.0));
}

#[test]
fn the_box_fields_show_the_walls_however_they_were_set() {
    let mut harness = harness();
    harness.state_mut().tab = Tab::View;
    let z_max = |harness: &Harness<'static, CalcApp>| {
        use egui_kittest::kittest::NodeT;
        harness.get_by_label("Z max").accesskit_node().numeric_value()
    };
    type_command(&mut harness, "range z 0 200");
    assert_eq!(z_max(&harness), Some(200.0));
    type_command(&mut harness, "undo");
    assert_eq!(z_max(&harness), Some(10.0), "back to the default box");
}

#[test]
fn in_2d_the_fields_set_the_view_ranges() {
    let mut harness = harness();
    type_command(&mut harness, "view xy");
    harness.state_mut().tab = Tab::View;
    harness.run();
    harness.get_by_label("Range (2D)");
    assert!(harness.query_by_label("3D box").is_none());
    enter_number(&mut harness, "X min", "-2");
    enter_number(&mut harness, "X max", "3");
    harness.get_by_label("Set X").click();
    harness.run();
    let view = harness.state().session.doc().view().clone();
    assert_eq!(view.range_of(mathcore::Axis::X), Some((-2.0, 3.0)));
    assert_eq!(view.bounds()[0], (-10.0, 10.0), "the box is untouched");
}

#[test]
fn a_tangent_row_shows_its_plane() {
    let mut harness = harness();
    type_command(&mut harness, "tangent z = x^2 + y^2 at (1, 2)");
    harness.get_by_label("z = 5 + 2*(x - 1) + 4*(y - 2)"); // under its row
    harness.get_by_label("tangent"); // its kind
}

#[test]
fn the_panel_adds_a_tangent_plane() {
    let mut harness = harness();
    harness.get_by_label("Plot kind").click(); // open the menu
    harness.run();
    harness.get_by_label("tangent").click();
    harness.run();
    harness.get_by_label(NEW_PLOT_NAME).click();
    harness.run();
    harness.get_by_label(NEW_PLOT_NAME).type_text("z = x*y at (1, 2)");
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();
    assert_eq!(plot_texts(&harness), ["z = x*y at (1, 2)"]);
    harness.get_by_label("z = 2 + 2*(x - 1) + (y - 2)");
}

// ---- dragging handles in the view ----

/// Where `point` is drawn, in window points.
fn on_screen(harness: &Harness<'static, CalcApp>, point: [f64; 3]) -> egui::Pos2 {
    let state = harness.state();
    let rect = state.viewport.rect().expect("drawn");
    let plan = render::frame(
        state.session.doc(),
        camera(harness),
        f64::from(rect.width()),
        f64::from(rect.height()),
    );
    let (x, y) = plan.world_to_screen(point).expect("in front of the camera");
    rect.min + egui::vec2(x as f32, y as f32)
}

/// Press at `from`, move to `to` in steps, let go.
fn drag_from(harness: &mut Harness<'static, CalcApp>, from: egui::Pos2, to: egui::Pos2) {
    harness.drag_at(from);
    harness.run();
    for step in 1..=5 {
        harness.hover_at(from + (to - from) * (step as f32 / 5.0));
        harness.run();
    }
    harness.drop_at(to);
    harness.run();
}

#[test]
fn dragging_a_tangent_dot_moves_the_point_along_the_surface() {
    let mut harness = harness();
    type_command(&mut harness, "tangent z = (x^2 + y^2)/8 at (1, 1)");
    let before = camera(&harness);
    let dot = on_screen(&harness, [1.0, 1.0, 0.25]);
    let target = on_screen(&harness, [2.0, 4.0, 2.5]);
    drag_from(&mut harness, dot, target);

    let doc = harness.state().session.doc();
    let tangent = doc.plots().next().unwrap().1.tangent_plane().unwrap();
    let [u, v] = tangent.point[..] else { panic!("a plane's point") };
    assert!((u - 2.0).abs() < 0.05 && (v - 4.0).abs() < 0.05, "moved to ({u}, {v})");
    assert_eq!(camera(&harness), before, "the camera didn't orbit");
    // one undo step back to where it started
    type_command(&mut harness, "undo");
    let point =
        harness.state().session.doc().plots().next().unwrap().1.tangent_plane().unwrap().point.clone();
    assert_eq!(point, [1.0, 1.0]);
}

#[test]
fn dragging_away_from_a_dot_still_orbits() {
    let mut harness = harness();
    type_command(&mut harness, "tangent z = (x^2 + y^2)/8 at (1, 1)");
    let before = camera(&harness);
    drag(&mut harness, egui::vec2(60.0, 0.0)); // from the view's middle-left, nowhere near the dot
    assert_ne!(camera(&harness), before);
    let point =
        harness.state().session.doc().plots().next().unwrap().1.tangent_plane().unwrap().point.clone();
    assert_eq!(point, [1.0, 1.0]);
}

#[test]
fn clicking_a_rows_dot_hides_and_shows_the_plot() {
    let mut harness = harness();
    type_command(&mut harness, "y = x^2");
    harness.get_by_label("Hide y = x^2").click();
    harness.run();
    let doc = harness.state().session.doc();
    let (id, _) = doc.plots().next().unwrap();
    assert!(doc.is_hidden(id));
    harness.get_by_label("Show y = x^2").click(); // the same dot, now a ring
    harness.run();
    assert!(!harness.state().session.doc().is_hidden(id));
}

fn position(harness: &Harness<'static, CalcApp>) -> [f64; 3] {
    harness.state().session.doc().plots().next().unwrap().1.position().expect("a point")
}

#[test]
fn dragging_a_point_in_the_xy_view() {
    let mut harness = harness();
    type_command(&mut harness, "(1, 2)");
    type_command(&mut harness, "view xy");
    let from = on_screen(&harness, [1.0, 2.0, 0.0]);
    let to = on_screen(&harness, [-3.0, 4.0, 0.0]);
    drag_from(&mut harness, from, to);
    let [x, y, z] = position(&harness);
    assert!((x + 3.0).abs() < 0.2 && (y - 4.0).abs() < 0.2 && z == 0.0, "({x}, {y}, {z})");
    assert!(harness.state().session.doc().plots().next().unwrap().1.text().starts_with('('), "still a point");
}

#[test]
fn holding_a_point_in_3d_and_scrolling_raises_it() {
    let mut harness = harness();
    type_command(&mut harness, "(1, 2, 3)");
    let before = camera(&harness);
    let at = on_screen(&harness, [1.0, 2.0, 3.0]);
    harness.drag_at(at);
    harness.run();
    harness.hover_at(at + egui::vec2(1.0, 0.0)); // still holding it
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 2.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    harness.drop_at(at + egui::vec2(1.0, 0.0));
    harness.run();
    let [_, _, z] = position(&harness);
    assert!(z > 3.0, "raised to {z}");
    let Camera::ThreeD(after) = camera(&harness) else { panic!("3D") };
    let Camera::ThreeD(before) = before else { panic!("3D") };
    assert_eq!(after.distance, before.distance, "the wheel didn't zoom");
    type_command(&mut harness, "undo");
    assert_eq!(position(&harness), [1.0, 2.0, 3.0], "the drag and the lift are one undo step");
}

#[test]
fn dragging_a_tangent_lines_dot_along_its_curve_in_2d() {
    let mut harness = harness();
    type_command(&mut harness, "tangent y = x^2/4 at 1");
    type_command(&mut harness, "view xy");
    let from = on_screen(&harness, [1.0, 0.25, 0.0]);
    let to = on_screen(&harness, [-2.0, 1.0, 0.0]);
    drag_from(&mut harness, from, to);
    let plot = harness.state().session.doc().plots().next().unwrap().1;
    let u = plot.tangent_plane().unwrap().point[0];
    assert!((u + 2.0).abs() < 0.1, "moved to x = {u}");
    assert!(plot.text().starts_with("y = x^2/4 at "), "{}", plot.text());
}

#[test]
fn the_normed_checkbox_switches_a_gradient_field() {
    let mut harness = harness();
    type_command(&mut harness, "gradient z = x^2 + y^2");
    let normed = |harness: &Harness<'static, CalcApp>| {
        let (_, plot) = harness.state().session.doc().plots().next().unwrap();
        matches!(plot.kind(), PlotKind::Gradient { normed: true })
    };
    assert!(!normed(&harness));
    harness.get_by_label("normed").click();
    harness.run();
    assert!(normed(&harness));
    harness.get_by_label("normed").click();
    harness.run();
    assert!(!normed(&harness));
}
