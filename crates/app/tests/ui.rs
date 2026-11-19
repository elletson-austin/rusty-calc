//! The app driven like a user would: typing, clicking, keyboard shortcuts.
//! egui_kittest runs the real UI code without a window or GPU.

use document::{Level, PlotKind, ViewMode};
use eframe::egui::{self, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use render::Projection;
use rusty_calc::CalcApp;
use rusty_calc::app::{Tab, WELCOME};
use rusty_calc::command_bar::NAME as COMMAND;
use rusty_calc::panels::NEW_PLOT_NAME;
use rusty_calc::viewport::Camera;

fn harness() -> Harness<'static, CalcApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(|ui, app: &mut CalcApp| app.show(ui), CalcApp::default())
}

/// Type a line into the command bar and press Enter.
fn type_command(harness: &mut Harness<'static, CalcApp>, line: &str) {
    harness.get_by_label(COMMAND).click();
    harness.run();
    harness.get_by_label(COMMAND).type_text(line);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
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

/// The real app (through eframe, with the GPU) at 1280×800.
fn gpu_harness() -> Harness<'static, CalcApp> {
    Harness::builder().with_size(egui::vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| CalcApp::new(cc))
}

fn save(harness: &mut Harness<'static, CalcApp>, name: &str) {
    harness.run();
    let image = harness.render().expect("rendering needs a GPU");
    let path = format!("{}/tests/output/{name}.png", env!("CARGO_MANIFEST_DIR"));
    image.save(path).expect("tests/output is writable");
}

/// Render the window to `tests/output/*.png` to look at it: 3D and 2D views with plots,
/// the hover readout, and each sidebar tab.
/// Needs a GPU, so it only runs when asked: `cargo test -p rusty-calc --test ui -- --ignored`
#[test]
#[ignore = "renders with the GPU; run with --ignored"]
fn render_window_screenshots() {
    let mut harness = gpu_harness();
    assert!(harness.state().viewport.has_gpu());
    for line in ["z = sin(x)*cos(y)", "contour z = x^2 + y^2 every 25", "y = 2sin(x)", "y = ("] {
        type_command(&mut harness, line);
    }
    save(&mut harness, "3d");

    for line in ["view xy", "y = x^2/4", "tan(x)", "contour z = x*y every 4"] {
        type_command(&mut harness, line);
    }
    harness.hover_at(egui::pos2(900.0, 300.0)); // over the view: the readout appears
    save(&mut harness, "2d_xy");

    for (tab, name) in [(Tab::Simulations, "tab_simulations"), (Tab::View, "tab_view")] {
        harness.state_mut().tab = tab;
        save(&mut harness, name);
    }

    // a 1.5× display (the second monitor), with fixed ranges
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_pixels_per_point(1.5)
        .wgpu()
        .build_eframe(|cc| CalcApp::new(cc));
    for line in
        ["view xy", "range x -6 6", "range y -4 4", "y = x^2/4", "tan(x)", "contour z = x^2 + y^2 every 4"]
    {
        type_command(&mut harness, line);
    }
    harness.hover_at(egui::pos2(950.0, 250.0));
    save(&mut harness, "2d_ranges_1.5x");
}

// ---- the viewport's controls (no GPU needed: input works without drawing) ----

/// A point inside the viewport.
const IN_VIEW: egui::Pos2 = egui::pos2(800.0, 380.0);

fn camera(harness: &Harness<'static, CalcApp>) -> Camera {
    harness.state().viewport.camera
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
    assert!(camera.distance < 40.0, "distance {}", camera.distance);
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
