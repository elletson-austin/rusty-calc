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
use rusty_calc::editor::{SLOT_NAME, fit_name, line_name, plus_name};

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

/// The editor's lines, as the file writes them (4 spaces per indent).
fn lines(harness: &Harness<'static, CalcApp>) -> Vec<String> {
    let doc = harness.state().session.doc();
    doc.entries().iter().map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text)).collect()
}

/// What line `number`'s text box shows.
fn line_box(harness: &Harness<'static, CalcApp>, number: usize) -> Option<String> {
    harness.get_by_role_and_label(Role::TextInput, &line_name(number)).value()
}

/// Click into the empty line after the last one and type `text`.
fn type_new_line(harness: &mut Harness<'static, CalcApp>, text: &str) {
    harness.get_by_label(SLOT_NAME).click();
    harness.run();
    harness.get_by_label(SLOT_NAME).type_text(text);
    harness.run();
    harness.run(); // the cursor moves into the new line
}

fn press(harness: &mut Harness<'static, CalcApp>, key: Key) {
    harness.key_press(key);
    harness.run();
    harness.run();
}

#[test]
fn starts_with_a_welcome() {
    let mut harness = harness();
    harness.run();
    assert_eq!(log_texts(&harness), [WELCOME]);
}

#[test]
fn typed_equation_is_plotted_and_echoed() {
    let mut harness = harness();
    type_command(&mut harness, "z = x*y");
    assert_eq!(plot_texts(&harness), ["z = x*y"]);
    assert_eq!(log_texts(&harness)[1..], ["> z = x*y", "Plotted z = x*y (surface)"]);
    assert_eq!(line_box(&harness, 1).as_deref(), Some("plot z = x*y"), "its line in the editor");
}

#[test]
fn typed_list_is_a_parametric_curve() {
    let mut harness = harness();
    type_command(&mut harness, "(cos(t), sin(t), t/4)");
    assert_eq!(
        log_texts(&harness)[1..],
        ["> (cos(t), sin(t), t/4)", "Plotted (cos(t), sin(t), t/4) (parametric)"]
    );
    assert_eq!(line_box(&harness, 1).as_deref(), Some("plot (cos(t), sin(t), t/4)"));
}

// ---- the log, under the command bar ----

#[test]
fn the_log_is_hidden_until_the_bar_is_pulled_up() {
    let mut harness = harness();
    harness.run();
    assert!(harness.query_by_label(WELCOME).is_none(), "minimized under the command bar");
    let bar = harness.get_by_label(rusty_calc::command_bar::NAME).rect();
    let edge = egui::pos2(bar.center().x, bar.top() - 4.0);
    harness.drag_at(edge);
    harness.run();
    for step in 1..=5 {
        harness.hover_at(edge - egui::vec2(0.0, 40.0 * step as f32));
        harness.run();
    }
    harness.drop_at(edge - egui::vec2(0.0, 200.0));
    harness.run();
    harness.get_by_label(WELCOME); // on screen now, under the bar
    assert!(harness.get_by_label(WELCOME).rect().top() > bar.top() - 200.0);
}

// ---- the editor ----

#[test]
fn typing_in_the_empty_line_adds_a_line_and_plots_it() {
    let mut harness = harness();
    type_new_line(&mut harness, "plot y = sin(x)");
    assert_eq!(lines(&harness), ["plot y = sin(x)"]);
    assert_eq!(plot_texts(&harness), ["y = sin(x)"]);
    harness.get_by_label("Hide plot y = sin(x)"); // its dot
}

#[test]
fn enter_and_tab_write_a_formula_and_the_lines_that_draw_it() {
    let mut harness = harness();
    type_new_line(&mut harness, "z = x*y");
    assert!(plot_texts(&harness).is_empty(), "a formula alone draws nothing");
    press(&mut harness, Key::Enter);
    press(&mut harness, Key::Tab);
    harness.get_by_label(&line_name(2)).type_text("plot");
    harness.run();
    press(&mut harness, Key::Enter); // the new line keeps the indent
    harness.get_by_label(&line_name(3)).type_text("contour 5");
    harness.run();
    assert_eq!(lines(&harness), ["z = x*y", "    plot", "    contour 5"]);
    let kinds: Vec<PlotKind> = harness.state().session.doc().plots().map(|(_, p)| p.kind()).collect();
    assert_eq!(
        kinds,
        [PlotKind::Surface { colormap: false }, PlotKind::Contour { interval: Some(5.0), bold: None }]
    );
}

#[test]
fn enter_at_startup_adds_blank_lines_and_typing_goes_below_them() {
    // the program just started: Enter in the empty slot makes a new line, as in a text
    // editor (it used to do nothing there), and the cursor stays in the slot below it
    let mut harness = harness();
    press(&mut harness, Key::Enter);
    assert_eq!(lines(&harness), [""]);
    press(&mut harness, Key::Enter);
    assert_eq!(lines(&harness), ["", ""]);
    harness.get_by_label(SLOT_NAME).type_text("a = 2");
    harness.run();
    harness.run();
    assert_eq!(lines(&harness), ["", "", "a = 2"]);
}

#[test]
fn tab_at_startup_starts_an_indented_line_like_any_line() {
    // line 1 is nothing special: Tab indents it, with or without a click first
    let mut harness = harness();
    press(&mut harness, Key::Tab);
    assert_eq!(lines(&harness), ["    "]);
    harness.get_by_label(&line_name(1)).type_text("plot");
    harness.run();
    assert_eq!(lines(&harness), ["    plot"]);

    let mut harness = self::harness();
    type_new_line(&mut harness, "z = x*y");
    harness.get_by_label(SLOT_NAME).click();
    harness.run();
    press(&mut harness, Key::Tab);
    assert_eq!(lines(&harness), ["z = x*y", "    "]);
    harness.get_by_label(&line_name(2)).type_text("contour");
    harness.run();
    assert_eq!(lines(&harness), ["z = x*y", "    contour"]);
}

#[test]
fn backspace_on_an_empty_line_removes_it() {
    let mut harness = harness();
    type_new_line(&mut harness, "plot y = x");
    press(&mut harness, Key::Enter);
    assert_eq!(lines(&harness), ["plot y = x", ""]);
    press(&mut harness, Key::Backspace);
    assert_eq!(lines(&harness), ["plot y = x"]);
}

#[test]
fn editing_a_line_changes_the_plot_as_you_type_and_is_one_undo_step() {
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    let id = harness.state().session.doc().plots().next().unwrap().0;
    harness.get_by_label(&line_name(1)).click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label(&line_name(1)).type_text("plot x*");
    harness.run();
    assert!(harness.state().session.doc().plot(id).is_none(), "half typed: an error, drawing nothing");
    harness.get_by_label(&line_name(1)).type_text("y");
    harness.run();
    let doc = harness.state().session.doc();
    assert_eq!(
        doc.plot(id).unwrap().kind(),
        PlotKind::Surface { colormap: false },
        "same line, now a surface"
    );
    // Ctrl+Z in the editor is the document's undo, and the whole edit is one step
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(lines(&harness), ["plot x^2"]);
}

#[test]
fn a_rows_plus_shows_on_hover_and_adds_a_way_to_draw_it() {
    let mut harness = harness();
    type_new_line(&mut harness, "a = 2");
    press(&mut harness, Key::Enter);
    harness.get_by_label(&line_name(2)).type_text("z = x^2 + a*y^2");
    harness.run();
    // the cursor is in line 2: its "+" shows, and only a formula row has one
    assert!(harness.query_by_label(&plus_name(1)).is_none(), "a definition has no +");
    harness.get_by_label(&plus_name(2)).click();
    harness.run();
    let menu: Vec<String> = ["plot", "contour", "gradient", "tangent"]
        .into_iter()
        .filter(|way| harness.query_by_label(way).is_some())
        .map(String::from)
        .collect();
    assert_eq!(menu, ["plot", "contour", "gradient", "tangent"]);
    harness.get_by_label("tangent").click();
    harness.run();
    harness.run(); // the cursor moves into the new line
    // with its guards (R3d3), which typing the point leaves as written
    let guards = "{-4 <= x <= 4}{-4 <= y <= 4}";
    assert_eq!(lines(&harness), ["a = 2", "z = x^2 + a*y^2", &format!("    tangent at (0, 0) {guards}")]);
    // the point is selected: typing replaces it
    harness.get_by_label(&line_name(3)).type_text("1, 2");
    harness.run();
    assert_eq!(lines(&harness)[2], format!("    tangent at (1, 2) {guards}"));
    assert_eq!(plot_texts(&harness), ["z = x^2 + a*y^2 at (1, 2)"]);
}

#[test]
fn the_plus_hides_when_the_row_has_neither_mouse_nor_cursor() {
    let mut harness = harness();
    type_command(&mut harness, "y = x^2"); // the command bar keeps the keyboard
    harness.hover_at(egui::pos2(900.0, 400.0)); // over the viewport
    harness.run();
    assert!(harness.query_by_label(&plus_name(1)).is_none());
    let row = harness.get_by_label(&line_name(1)).rect();
    harness.hover_at(row.center());
    harness.run();
    harness.get_by_label(&plus_name(1)).click();
    harness.run();
    // a shorthand row already plots itself: only its tangent is left
    assert!(harness.query_by_label("plot").is_none());
    harness.get_by_label("tangent").click();
    harness.run();
    assert_eq!(lines(&harness), ["plot y = x^2", "    tangent at 0"]);
}

#[test]
fn hovering_a_row_with_a_plus_doesnt_widen_the_sidebar() {
    let mut harness = harness();
    type_command(&mut harness, "z = x*y");
    let edge = || harness.get_by_label(rusty_calc::command_bar::NAME).rect().left();
    let before = edge();
    let row = harness.get_by_label(&line_name(1)).rect();
    for _ in 0..20 {
        harness.hover_at(row.center());
        harness.run();
    }
    harness.get_by_label(&plus_name(1)); // shown
    let after = harness.get_by_label(rusty_calc::command_bar::NAME).rect().left();
    assert_eq!(after, before, "the sidebar's edge stays put while the + shows");
}

#[test]
fn clicking_a_display_puts_the_cursor_in_its_row() {
    let mut harness = harness();
    type_command(&mut harness, "a = 2");
    type_command(&mut harness, "f(x) = 1/(1 + x^2)");
    type_command(&mut harness, "y = f(x)"); // the command bar has the keyboard
    assert!(!harness.get_by_label(&line_name(2)).is_focused());
    // the display column is right of the row's text box
    let row = harness.get_by_label(&line_name(2)).rect();
    let spot = egui::pos2(rusty_calc::app::SIDEBAR_WIDTH - 40.0, row.center().y);
    harness.hover_at(spot);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: spot,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
    harness.run();
    assert!(harness.get_by_label(&line_name(2)).is_focused(), "the click on line 2's display focused it");
}

#[test]
fn a_line_with_an_error_shows_it_in_the_display_column_once() {
    let mut harness = harness();
    type_new_line(&mut harness, "z = f(x, q)");
    let doc = harness.state().session.doc();
    let id = doc.entries()[0].id;
    let document::reading::Item::Error(message) = &doc.reading_of(id).unwrap().item else {
        panic!("an error")
    };
    let message = message.clone();
    // in the column beside the line, with its icon, and not repeated under it
    harness.get_by_label(&format!("⚠ {message}"));
}

#[test]
fn a_command_shows_up_in_its_line() {
    let mut harness = harness();
    type_command(&mut harness, "contour x*y");
    type_command(&mut harness, "contour x*y every 5");
    assert_eq!(line_box(&harness, 1).as_deref(), Some("contour x*y every 5"));
}

#[test]
fn pasting_several_lines_adds_them() {
    let mut harness = harness();
    harness.get_by_label(SLOT_NAME).click();
    harness.run();
    harness.event(egui::Event::Paste("z = x*y\n    plot\n    contour 2".to_string()));
    harness.run();
    harness.run();
    assert_eq!(lines(&harness), ["z = x*y", "    plot", "    contour 2"]);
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
fn errors_go_to_the_log() {
    let mut harness = harness();
    type_command(&mut harness, "y = (");
    let last = harness.state().session.log().last().unwrap();
    assert_eq!(last.level, Level::Error);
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

/// Hold `key` over the view for a few frames, as a user would: the view clicked first (the
/// command bar has the keyboard at the start), the pointer over it.
fn hold(harness: &mut Harness<'static, CalcApp>, key: Key) {
    harness.hover_at(IN_VIEW);
    harness.run();
    harness.drag_at(IN_VIEW); // a click: press and release in place
    harness.run();
    harness.drop_at(IN_VIEW);
    harness.run();
    harness.key_down(key);
    for _ in 0..10 {
        harness.hover_at(IN_VIEW);
        harness.step();
    }
    harness.key_up(key);
    harness.run();
}

#[test]
fn wasd_moves_the_camera_in_3d_and_2d() {
    let mut harness = harness();
    harness.run();
    let Camera::ThreeD(before) = camera(&harness) else { panic!("starts in 3D") };
    hold(&mut harness, Key::W);
    let Camera::ThreeD(after) = camera(&harness) else { panic!("still 3D") };
    assert_ne!(after.center, before.center, "W moves the 3D camera");

    type_command(&mut harness, "view xy");
    let Camera::Flat(before) = camera(&harness) else { panic!("2D") };
    hold(&mut harness, Key::D);
    let Camera::Flat(after) = camera(&harness) else { panic!("still 2D") };
    assert!(
        after.center.x > before.center.x,
        "D moves the xy view right: {} → {}",
        before.center.x,
        after.center.x
    );
    hold(&mut harness, Key::W);
    let Camera::Flat(up) = camera(&harness) else { panic!("still 2D") };
    assert!(up.center.y > after.center.y, "W moves the xy view up: {} → {}", after.center.y, up.center.y);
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

// ---- the Interactive panel: sliders (Python roadmap Step 4d) ----

fn definition_text(harness: &Harness<'static, CalcApp>, name: &str) -> Option<String> {
    harness.state().session.doc().definition_named(name).map(|(_, d)| d.to_string())
}

#[test]
fn a_constant_typed_in_the_editor_gets_a_slider() {
    let mut harness = harness();
    assert!(harness.query_by_label("Interactive").is_none(), "nothing to slide yet");
    type_new_line(&mut harness, "k = 3");
    assert_eq!(definition_text(&harness, "k").as_deref(), Some("k = 3"));
    harness.get_by_label("Slider k");
}

#[test]
fn dragging_a_slider_moves_the_plot_and_is_one_undo_step() {
    // Python roadmap Step 4's done-when check: a = 2, y = a*x, drag a's slider, undo
    let mut harness = harness();
    type_command(&mut harness, "a = 2");
    type_command(&mut harness, "y = a*x");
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
fn the_lorenz_preset_writes_lines_with_sliders() {
    // Step 5e5: its controls are its constants' sliders
    let mut harness = harness();
    type_command(&mut harness, "lorenz");
    assert_eq!(lines(&harness).len(), 5);
    for name in ["sigma", "rho", "b"] {
        let _ = harness.get_by_label(&format!("Slider {name}"));
    }
    // undo takes all of it at once
    type_command(&mut harness, "undo");
    assert!(lines(&harness).is_empty());
}

#[test]
fn particles_play_pause_and_restart_without_changing_a_line() {
    // Steps 5e2, 5e5: time isn't in the document, so these change no line and add no undo step
    let mut harness = harness();
    type_command(&mut harness, "lorenz");
    let (id, _) = harness
        .state()
        .session
        .doc()
        .plots()
        .find(|(_, plot)| plot.kind() == document::PlotKind::Particles)
        .expect("the preset's particles");
    let before = harness.state().session.doc().clone();
    assert!(!harness.state().viewport.flows().is_paused(id));
    harness.get_by_label("Pause").click();
    harness.run();
    assert!(harness.state().viewport.flows().is_paused(id));
    harness.get_by_label("Play").click();
    harness.run();
    assert!(!harness.state().viewport.flows().is_paused(id));
    harness.get_by_label("Restart").click();
    harness.run();
    assert_eq!(*harness.state().session.doc(), before);
    assert_eq!(lines(&harness).len(), 5);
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
    harness.get_by_label("ⓘ z = 5 + 2*(x - 1) + 4*(y - 2)"); // under its line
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
    harness.get_by_label("Hide plot y = x^2").click();
    harness.run();
    let doc = harness.state().session.doc();
    let (id, _) = doc.plots().next().unwrap();
    assert!(doc.is_hidden(id));
    harness.get_by_label("Show plot y = x^2").click(); // the same dot, now a ring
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
fn a_hidden_plot_still_counts_as_drawn_by_its_line() {
    // hiding is the line's state: the line still reads, so lines under it still work
    let mut harness = harness();
    type_new_line(&mut harness, "z = x*y");
    press(&mut harness, Key::Enter);
    press(&mut harness, Key::Tab);
    harness.get_by_label(&line_name(2)).type_text("plot");
    harness.run();
    harness.get_by_label("Hide plot").click();
    harness.run();
    let doc = harness.state().session.doc();
    assert_eq!(doc.plots().count(), 1);
    assert_eq!(doc.visible_plots().count(), 0);
}

#[test]
fn the_plus_writes_a_searchs_guards_from_the_view_showing() {
    // the user (2026-12-12): in 2D the view's ranges, in 3D the box's, written once
    let mut harness = harness();
    type_command(&mut harness, "view xy");
    type_command(&mut harness, "range x -2 2");
    type_command(&mut harness, "range y -3 3");
    type_command(&mut harness, "range stretch");
    type_command(&mut harness, "z = x*y");
    harness.run();
    let row = harness.get_by_label(&line_name(1)).rect();
    harness.hover_at(row.center());
    harness.run();
    harness.get_by_label(&plus_name(1)).click();
    harness.run();
    harness.get_by_label("critical points").click();
    harness.run();
    assert_eq!(lines(&harness)[1], "    critical points {-2 <= x <= 2}{-3 <= y <= 3}");
    // in 3D, the box's
    type_command(&mut harness, "view 3d");
    type_command(&mut harness, "range x -5 5");
    harness.run();
    let row = harness.get_by_label(&line_name(1)).rect();
    harness.hover_at(row.center());
    harness.run();
    harness.get_by_label(&plus_name(1)).click();
    harness.run();
    harness.get_by_label("extrema").click();
    harness.run();
    assert!(lines(&harness)[2].ends_with("{-5 <= x <= 5}{-10 <= y <= 10}"), "{:?}", lines(&harness));
}

/// A grid's row has a button, where a formula's "+" is, that writes the view's ranges into
/// its corners.
#[test]
fn a_grid_rows_button_sets_its_corners_to_the_view() {
    let mut harness = harness();
    type_new_line(&mut harness, "c = grid(-2 - 2i, 2 + 2i, 50)");
    harness.run();
    assert!(harness.query_by_label(&plus_name(1)).is_none(), "a grid has no +");
    harness.get_by_label(&fit_name(1)).click();
    harness.run();
    let entries = harness.state().session.doc().entries();
    assert_eq!(entries[0].line.text, "c = grid(-10 - 10i, 10 + 10i, 50)");
}
