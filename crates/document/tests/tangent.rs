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
    assert_eq!(plot.kind(), PlotKind::Tangent);
    assert_eq!(plot.label(), "tangent z = x^2 + y^2 at (1, 2)");
    assert_eq!(plot.equation(), None, "a tangent plane isn't drawn from one equation");
    assert_eq!(plane_text(&outcome.doc), "z = 5 + 2*(x - 1) + 4*(y - 2)");
}

#[test]
fn bad_tangents_are_refused() {
    for (line, message) in [
        ("tangent", "Usage: tangent <surface> at (a, b)"),
        ("tangent z = x^2 + y^2", "tangent z = x^2 + y^2 at (1, 2)"),
        ("tangent y = x^2 at (1, 2)", "needs a surface"),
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
    let point = only_plot(session.doc()).1.tangent_plane().unwrap().point;
    assert_eq!(point, [-0.5, 0.0], "past the tip, it carries on");
    session.undo();
    assert_eq!(only_plot(session.doc()).1.tangent_plane().unwrap().point, [1.0, 0.0], "one undo step");
}

#[test]
fn the_function_through_show() {
    let outcome = commands::run(&Document::default(), "show tangent(x^2 + y^2, 1, 2)");
    assert_eq!(texts(&outcome), ["tangent(x^2 + y^2, 1, 2) = 5 + 2*(x - 1) + 4*(y - 2)"]);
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
    assert!(script.contains("tangent z = x*y at (2, 3) color #ff8800"), "{script}");
    let loaded = load_script(&Document::default(), &script);
    assert!(errors(&loaded).is_empty(), "{:?}", texts(&loaded));
    assert_eq!(to_script(&loaded.doc), script);

    let removed = commands::run(&doc, "remove tangent z = x*y at (2,3)");
    assert_eq!(texts(&removed), ["Removed z = x*y at (2, 3) (tangent)"]);
}
