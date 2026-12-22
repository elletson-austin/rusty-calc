//! Tangent planes in the document: `tangent <surface> at (a, b)`, the `tangent()`
//! function through `show`, sliders moving the point, editing, removing, saving.

use document::commands;
use document::script::{load_script, to_script};
use document::{Document, Level, ObjectId, Outcome, Plot, PlotKind, Session};

fn run(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let outcome = commands::run(&doc, line);
        let errors = errors(&outcome);
        assert!(errors.is_empty(), "{line}: {errors:?}");
        outcome.doc
    })
}

fn errors<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.clone()).collect()
}

fn texts<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().map(|m| m.text.clone()).collect()
}

fn only_plot(doc: &Document) -> (ObjectId, &Plot) {
    let plots: Vec<(ObjectId, &Plot)> = doc.plots().collect();
    let [plot] = plots[..] else { panic!("one plot, not {}", plots.len()) };
    plot
}

fn plane_text(doc: &Document) -> String {
    only_plot(doc).1.tangent_plane().expect("a tangent plane").plane.text.clone()
}

#[test]
fn typing_tangent_plots_the_plane() {
    let outcome = commands::run(&Document::default(), "tangent z = x^2 + y^2 at (1, 2)");
    assert_eq!(texts(&outcome), ["Plotted z = x^2 + y^2 at (1, 2) (tangent)"]);
    let (_, plot) = only_plot(&outcome.doc);
    assert_eq!(plot.kind(), PlotKind::Surface { colormap: false }, "drawn as any surface (R3d3)");
    assert_eq!(plot.label(), "tangent z = x^2 + y^2 at (1, 2)");
    assert_eq!(plot.equation(), None, "a tangent plane isn't drawn from an equation typed");
    assert_eq!(plot.function().map(|f| f.text.as_str()), Some("z = 5 + 2*(x - 1) + 4*(y - 2)"));
    assert_eq!(plane_text(&outcome.doc), "z = 5 + 2*(x - 1) + 4*(y - 2)");
}

#[test]
fn bad_tangents_are_refused() {
    for (line, message) in [
        ("tangent", "Usage: tangent <surface> at (a, b)"),
        ("tangent z = x^2 + y^2", "tangent z = x^2 + y^2 at (1, 2)"),
        ("tangent y = x^2 at (1, 2)", "tangent needs a point of ℝ; 'y = x^2' is ℝ → ℝ, the point is ℝ²"),
        ("tangent z = sqrt(x^2 + y^2) at (0, 0)", "isn't differentiable at (0, 0)"),
    ] {
        let outcome = commands::run(&Document::default(), line);
        assert_eq!(outcome.doc, Document::default(), "{line} changed nothing");
        assert!(errors(&outcome).iter().any(|e| e.contains(message)), "{line}: {:?}", texts(&outcome));
    }
}

#[test]
fn the_point_follows_definitions_and_cant_be_slid_to_a_kink() {
    let doc = run(&["a = 1", "b = 2", "tangent z = x^2 + y^2 at (a, b)"]);
    assert_eq!(plane_text(&doc), "z = 5 + 2*(x - 1) + 4*(y - 2)");
    let doc = commands::run(&doc, "a = 0").doc;
    assert_eq!(plane_text(&doc), "z = 4 + 4*(y - 2)", "the plane follows a");

    // a slider drag through the cone's tip, where there's no tangent plane, skips it
    let mut session = Session::new();
    for line in ["a = 1", "tangent z = sqrt(x^2 + y^2) + 1 at (a, 0)"] {
        session.run_command(line);
    }
    let (id, _) = session.doc().definition_named("a").unwrap();
    let drag = session.begin_gesture();
    for value in [0.5, 0.0, -0.5] {
        session.apply_in(drag, |doc| document::actions::slide(doc, id, value));
    }
    let point = only_plot(session.doc()).1.tangent_plane().unwrap().point.clone();
    assert_eq!(point, [-0.5, 0.0], "past the tip, it carries on");
    session.undo();
    assert_eq!(only_plot(session.doc()).1.tangent_plane().unwrap().point, [1.0, 0.0], "one undo step");
}

#[test]
fn the_function_through_show() {
    let outcome = commands::run(&Document::default(), "show tangent(x^2 + y^2, 1, 2)");
    // simplified like any result: terms collected (the tangent row itself keeps point-slope form)
    assert_eq!(texts(&outcome), ["tangent(x^2 + y^2, 1, 2) = 2*x + 4*y - 5"]);
    let doc = run(&["y = tangent(sin(x), 0)"]);
    assert_eq!(only_plot(&doc).1.kind(), PlotKind::Curve, "a tangent line is an ordinary curve");
}

#[test]
fn editing_removing_and_saving() {
    let doc = run(&["k = 1", "tangent z = x*y at (k, 3) color #ff8800"]);
    let (id, _) = only_plot(&doc);
    let doc = document::actions::edit_plot(&doc, id, "z = x*y at (2, 3)").doc;
    assert_eq!(plane_text(&doc), "z = 6 + 3*(x - 2) + 2*(y - 3)");
    let edited = document::actions::edit_plot(&doc, id, "z = x*y");
    assert_eq!(edited.doc, doc, "a tangent plane stays one: it needs its point");

    let script = to_script(&doc);
    // the command wrote guards around (k, 3); editing the point leaves them as written
    let line = "tangent z = x*y at (2, 3) {k - 4 <= x <= k + 4}{-1 <= y <= 7} color #ff8800";
    assert!(script.contains(line), "{script}");
    let loaded = load_script(&Document::default(), &script);
    assert!(errors(&loaded).is_empty(), "{:?}", texts(&loaded));
    assert_eq!(to_script(&loaded.doc), script);

    let removed = commands::run(&doc, "remove tangent z = x*y at (2,3)");
    assert_eq!(texts(&removed), ["Removed z = x*y at (2, 3) (tangent)"]);
}

// ---- dragging the point ----

#[test]
fn moving_the_point_rewrites_numbers() {
    let doc = run(&["tangent z = x^2 + y^2 at (1, 2)"]);
    let (id, _) = only_plot(&doc);
    let outcome = document::actions::move_tangent_point(&doc, id, &[3.0, -0.5]);
    assert!(errors(&outcome).is_empty(), "{:?}", texts(&outcome));
    assert_eq!(only_plot(&outcome.doc).1.text(), "z = x^2 + y^2 at (3, -0.5)");
    assert_eq!(plane_text(&outcome.doc), "z = 9.25 + 6*(x - 3) - (y + 0.5)");
}

#[test]
fn moving_the_point_slides_its_constants() {
    // `a` and `b` stay in the text, and their sliders move
    let doc = run(&["a = 1", "b = 2", "tangent z = x^2 + y^2 at (a, b)"]);
    let (id, _) = doc.plots().next().unwrap();
    let doc = document::actions::move_tangent_point(&doc, id, &[3.0, 4.0]).doc;
    assert_eq!(doc.plot(id).unwrap().text(), "z = x^2 + y^2 at (a, b)");
    assert_eq!(doc.definition_named("a").unwrap().1.number(), Some(3.0));
    assert_eq!(doc.definition_named("b").unwrap().1.number(), Some(4.0));
    assert_eq!(doc.plot(id).unwrap().tangent_plane().unwrap().point, [3.0, 4.0]);
    // a mix of the two
    let doc = run(&["a = 1", "tangent z = x*y at (a, 5)"]);
    let (id, _) = doc.plots().next().unwrap();
    let doc = document::actions::move_tangent_point(&doc, id, &[2.0, 6.0]).doc;
    assert_eq!(doc.plot(id).unwrap().text(), "z = x*y at (a, 6)");
    assert_eq!(doc.definition_named("a").unwrap().1.number(), Some(2.0));
}

#[test]
fn a_point_written_as_an_expression_cant_be_dragged() {
    let doc = run(&["a = 1", "tangent z = x*y at (2*a, 1)"]);
    let (id, _) = doc.plots().next().unwrap();
    let outcome = document::actions::move_tangent_point(&doc, id, &[3.0, 1.0]);
    assert_eq!(outcome.doc, doc);
    assert_eq!(
        errors(&outcome),
        ["Can't drag this point: its x is '2*a'. Write a number or a constant there to drag it."]
    );
}

#[test]
fn dragging_where_there_is_no_tangent_is_refused() {
    let doc = run(&["tangent z = sqrt(x^2 + y^2) + 1 at (1, 0)"]);
    let (id, _) = only_plot(&doc);
    let outcome = document::actions::move_tangent_point(&doc, id, &[0.0, 0.0]);
    assert_eq!(outcome.doc, doc, "the cone's tip has no tangent plane");
    assert_eq!(errors(&outcome).len(), 1);
}

#[test]
fn a_drag_is_one_undo_step() {
    let mut session = Session::new();
    session.run_command("tangent z = x^2 + y^2 at (1, 2)");
    let (id, _) = only_plot(session.doc());
    let drag = session.begin_gesture();
    for p in [[1.5, 2.0], [2.0, 1.0], [2.5, 0.5]] {
        session.apply_in(drag, |doc| document::actions::move_tangent_point(doc, id, &p));
    }
    assert_eq!(only_plot(session.doc()).1.tangent_plane().unwrap().point, [2.5, 0.5]);
    session.undo();
    assert_eq!(only_plot(session.doc()).1.tangent_plane().unwrap().point, [1.0, 2.0]);
}

// ---- tangent lines ----

#[test]
fn a_tangent_line_on_a_curve() {
    let outcome = commands::run(&Document::default(), "tangent y = x^2 at 1");
    assert_eq!(texts(&outcome), ["Plotted y = x^2 at 1 (tangent)"]);
    assert_eq!(plane_text(&outcome.doc), "y = 1 + 2*(x - 1)");
    // moving it keeps the way the point was written: `at 3`, or `at (3)`
    let (id, _) = only_plot(&outcome.doc);
    let moved = document::actions::move_tangent_point(&outcome.doc, id, &[3.0]).doc;
    assert_eq!(only_plot(&moved).1.text(), "y = x^2 at 3");
    assert_eq!(plane_text(&moved), "y = 9 + 6*(x - 3)");
    let doc = run(&["tangent y = x^2 at (1)"]);
    let (id, _) = only_plot(&doc);
    let moved = document::actions::move_tangent_point(&doc, id, &[-2.0]).doc;
    assert_eq!(only_plot(&moved).1.text(), "y = x^2 at (-2)");
    // and with a constant, its slider moves
    let doc = run(&["a = 1", "tangent y = sin(x) at a"]);
    let (id, _) = doc.plots().next().unwrap();
    let doc = document::actions::move_tangent_point(&doc, id, &[0.0]).doc;
    assert_eq!(doc.definition_named("a").unwrap().1.number(), Some(0.0));
    assert_eq!(doc.plot(id).unwrap().tangent_plane().unwrap().plane.text, "y = x");
}

// ---- guards (R3d3, decision 4: the whole plane, the patch written on the line) ----

fn line_text(doc: &Document, id: ObjectId) -> String {
    doc.line(id).expect("a line").text.clone()
}

#[test]
fn the_command_writes_guards_around_the_point() {
    let doc = run(&["tangent z = x^2 + y^2 at (1, 2)"]);
    let (id, plot) = only_plot(&doc);
    let guards = "{-3 <= x <= 5}{-2 <= y <= 6}";
    assert_eq!(line_text(&doc, id), format!("tangent z = x^2 + y^2 at (1, 2) {guards}"));
    assert_eq!(plot.restriction().text(), guards);
    assert_eq!(document::TANGENT_GUARD, 4.0);
    // a coordinate written as a constant: the guards follow its slider
    let doc = run(&["a = 1", "tangent z = x*y at (a, 2)"]);
    let (id, _) = doc.plots().next().unwrap();
    assert!(line_text(&doc, id).ends_with("{a - 4 <= x <= a + 4}{-2 <= y <= 6}"), "{}", line_text(&doc, id));
    // in the surface's own inputs
    let doc = run(&["tangent x = y*z at (1, 2)"]);
    let (id, _) = only_plot(&doc);
    assert!(line_text(&doc, id).ends_with("{-3 <= y <= 5}{-2 <= z <= 6}"), "{}", line_text(&doc, id));
    // a tangent line gets none: it's drawn across the view
    let doc = run(&["tangent y = x^2 at 1"]);
    let (id, plot) = only_plot(&doc);
    assert_eq!(line_text(&doc, id), "tangent y = x^2 at 1");
    assert!(plot.restriction().is_empty());
}

#[test]
fn a_typed_tangent_without_guards_is_the_whole_plane() {
    let lines = [
        document::reading::Line::new(0, "z = x^2 + y^2", [1.0; 3]),
        document::reading::Line::new(1, "tangent at (1, 2)", [1.0; 3]),
    ];
    let reading = document::reading::read(&lines);
    let document::reading::Item::Plot(plot) = &reading.lines()[1].item else { panic!("a plot") };
    assert!(plot.restriction().is_empty(), "what the line says");
    assert_eq!(plot.kind(), PlotKind::Surface { colormap: false });
    assert_eq!(plot.name(), "tangent");
}

#[test]
fn dragging_a_literal_point_moves_its_guards() {
    let doc = run(&["tangent z = x^2 + y^2 at (1, 2)"]);
    let (id, _) = only_plot(&doc);
    let moved = document::actions::move_tangent_point(&doc, id, &[3.0, -0.5]).doc;
    assert_eq!(line_text(&moved, id), "tangent z = x^2 + y^2 at (3, -0.5) {-1 <= x <= 7}{-4.5 <= y <= 3.5}");
    // a group not centered on the point, or not of numbers, stays as written
    let doc = run(&["tangent z = x*y at (1, 2) {0 <= x <= 1}{-2 <= y <= 6}{z >= 0}"]);
    let (id, _) = only_plot(&doc);
    let moved = document::actions::move_tangent_point(&doc, id, &[1.5, 3.0]).doc;
    assert_eq!(line_text(&moved, id), "tangent z = x*y at (1.5, 3) {0 <= x <= 1}{-1 <= y <= 7}{z >= 0}");
    // a constant's guards follow its slider, written as they are
    let doc = run(&["a = 1", "tangent z = x*y at (a, 2)"]);
    let (id, _) = doc.plots().next().unwrap();
    let moved = document::actions::move_tangent_point(&doc, id, &[2.0, 3.0]).doc;
    assert_eq!(line_text(&moved, id), "tangent z = x*y at (a, 3) {a - 4 <= x <= a + 4}{-1 <= y <= 7}");
    assert_eq!(moved.definition_named("a").unwrap().1.number(), Some(2.0));
}

/// The display of the line `tangent` draws is that of its plane typed out.
#[test]
fn a_tangent_rows_display_is_its_plane_and_guards() {
    let written = |doc: &Document| {
        let (id, _) = only_plot(doc);
        match doc.display_of(id) {
            Some(document::display::Display::Shown(shown)) => (shown.written.clone(), shown.result.clone()),
            other => panic!("a display, not {other:?}"),
        }
    };
    let cases = [
        // a plane with the guards the line has
        (
            "tangent z = (x^2 + y^2)/8 at (2, 4) {-2 <= x <= 6}",
            "z = 2.5 + 0.5*(x - 2) + (y - 4) {-2 <= x <= 6}",
        ),
        ("tangent y = x^2 at 1", "y = 1 + 2*(x - 1)"),
        // a curve in y
        ("tangent x = y^2 at 1", "x = 1 + 2*(y - 1)"),
    ];
    for (tangent, plane) in cases {
        let doc = run(&[tangent]);
        assert_eq!(written(&doc), written(&run(&[&format!("plot {plane}")])), "{tangent}");
        assert_eq!(written(&doc).0.len(), 2, "{tangent}");
    }
}
