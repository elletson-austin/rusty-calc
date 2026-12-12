//! Parametric curves in the document (Python roadmap Step 4f): typing them, editing them,
//! definitions they use, removing them, and saving them.

use document::actions;
use document::commands;
use document::script::{load_script, to_script};
use document::{Document, Level, ObjectId, Outcome, Plot, PlotKind};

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

#[test]
fn typing_a_list_plots_a_parametric_curve() {
    let outcome = commands::run(&Document::default(), "(cos(t), sin(t), t/4)");
    assert_eq!(texts(&outcome), ["Plotted (cos(t), sin(t), t/4) (parametric)"]);
    let (_, plot) = only_plot(&outcome.doc);
    assert_eq!(plot.kind(), PlotKind::Parametric);
    assert_eq!(plot.equation(), None);
    let curve = plot.parametric_curve().unwrap();
    assert_eq!(curve.components.len(), 3);
    assert_eq!(plot.label(), "(cos(t), sin(t), t/4)");

    let doc = run(&["plot (t, t^2) for t from -1 to 1 color #ff0000"]);
    let (_, plot) = only_plot(&doc);
    assert_eq!(plot.parametric_curve().unwrap().t_range, (-1.0, 1.0));
    assert_eq!(plot.color(), document::rgb(0xff, 0, 0));
}

#[test]
fn bad_curves_are_refused() {
    let outcome = commands::run(&Document::default(), "(x, t)");
    assert_eq!(
        errors(&outcome),
        ["Can't plot '(x, t)': A parametric curve's only variable is t; the x component uses x"]
    );
    assert_eq!(outcome.doc, Document::default());
    let outcome = commands::run(&Document::default(), "contour (cos(t), sin(t))");
    assert_eq!(errors(&outcome).len(), 1, "a contour needs an equation");
}

#[test]
fn the_same_curve_twice_is_a_note() {
    let doc = run(&["(cos(t), sin(t))"]);
    let outcome = commands::run(&doc, "(cos(t), sin(t))");
    assert_eq!(texts(&outcome), ["'(cos(t), sin(t))' is already plotted as a parametric."]);
    assert_eq!(outcome.doc, doc);
}

#[test]
fn editing_turns_curves_and_parametric_curves_into_each_other() {
    let doc = run(&["y = x^2"]);
    let (id, _) = only_plot(&doc);
    let doc = actions::edit_plot(&doc, id, "(t, t^2)").doc;
    assert_eq!(doc.plot(id).unwrap().kind(), PlotKind::Parametric);
    let doc = actions::edit_plot(&doc, id, "z = x*y").doc;
    assert_eq!(doc.plot(id).unwrap().kind(), PlotKind::Surface { colormap: false });
}

#[test]
fn definitions_change_the_curve_and_cant_break_it() {
    let doc = run(&["r = 2", "k = 3", "(r*cos(t), r*sin(t)) for t from 0 to k"]);
    let point = |doc: &Document| only_plot(doc).1.parametric_curve().unwrap().point(0.0);
    assert_eq!(point(&doc), [2.0, 0.0, 0.0]);

    let doc = commands::run(&doc, "r = 5").doc;
    assert_eq!(point(&doc), [5.0, 0.0, 0.0], "the curve follows r");
    let doc = commands::run(&doc, "k = 4").doc;
    assert_eq!(only_plot(&doc).1.parametric_curve().unwrap().t_range, (0.0, 4.0), "and its range follows k");

    let outcome = commands::run(&doc, "remove r");
    assert_eq!(outcome.doc, doc);
    assert!(
        errors(&outcome)[0].starts_with("Can't remove r: used by (r*cos(t), r*sin(t))"),
        "{:?}",
        texts(&outcome)
    );
    let outcome = commands::run(&doc, "k = -1");
    assert!(errors(&outcome)[0].contains("smaller number to a larger one"), "{:?}", texts(&outcome));
}

#[test]
fn t_cant_be_defined_and_to_is_reserved() {
    let doc = Document::default();
    assert_eq!(
        errors(&commands::run(&doc, "t = 2")),
        ["Can't define 't = 2': 't' is a variable, so it can't be defined"]
    );
    assert_eq!(errors(&commands::run(&doc, "to = 2")), ["'to' is a command word, so it can't be defined."]);
}

#[test]
fn removing_by_text_or_kind() {
    let doc = run(&["(cos(t), sin(t))"]);
    let outcome = commands::run(&doc, "remove (cos(t), sin(t))");
    assert_eq!(texts(&outcome), ["Removed (cos(t), sin(t)) (parametric)"]);
    assert_eq!(outcome.doc.plots().count(), 0);
    assert_eq!(commands::run(&doc, "remove parametric (cos(t), sin(t))").doc.plots().count(), 0);
}

#[test]
fn saved_and_opened() {
    let doc = run(&["k = 3", "(cos(t), sin(t), t/4) for t from 0 to k*pi", "(t, t)"]);
    let script = to_script(&doc);
    assert!(script.contains("plot (cos(t), sin(t), t/4) for t from 0 to k*pi color #"), "{script}");
    let loaded = load_script(&Document::default(), &script);
    assert!(errors(&loaded).is_empty(), "{:?}", texts(&loaded));
    assert_eq!(to_script(&loaded.doc), script);
    let kinds: Vec<PlotKind> = loaded.doc.plots().map(|(_, p)| p.kind()).collect();
    assert_eq!(kinds, [PlotKind::Parametric, PlotKind::Parametric]);
}

#[test]
fn dragging_a_slider_through_values_the_range_refuses() {
    // k is the end of t's range: k ≤ 0 is refused mid-drag, and the drag carries on after
    let mut session = document::Session::new();
    session.run_command("k = 3");
    session.run_command("(cos(t), sin(t)) for t from 0 to k");
    let (id, _) = session.doc().definition_named("k").unwrap();
    let end = |s: &document::Session| only_plot(s.doc()).1.parametric_curve().unwrap().t_range.1;

    let drag = session.begin_gesture();
    for value in [2.0, 0.5, -1.0, 0.0, 1.5] {
        session.apply_in(drag, |doc| actions::slide(doc, id, value));
        let expected = if value > 0.0 { value } else { 0.5 }; // refused: stays where it was
        assert_eq!(end(&session), expected, "after sliding to {value}");
    }
    session.undo();
    assert_eq!(end(&session), 3.0, "one undo restores the start of the drag");
}

// ---- parametric surfaces (R3f, decision 6) ----

#[test]
fn a_list_in_u_and_v_plots_a_surface() {
    let outcome = commands::run(&Document::default(), "(cos(u)*sin(v), sin(u)*sin(v), cos(v))");
    assert_eq!(texts(&outcome), ["Plotted (cos(u)*sin(v), sin(u)*sin(v), cos(v)) (surface)"]);
    let (_, plot) = only_plot(&outcome.doc);
    assert_eq!(plot.kind(), PlotKind::Surface { colormap: false });
    assert_eq!(plot.function(), None, "no z = f(x, y)");
    let surface = plot.parametric_surface_of().expect("a parametric surface");
    assert_eq!(surface.v_range, (0.0, std::f64::consts::TAU));
    // coloured by height, and saved and opened as typed
    let doc = run(&["(u, v, u*v) for u from -1 to 1, v from -1 to 1 colormap"]);
    let script = to_script(&doc);
    let loaded = load_script(&Document::default(), &script);
    assert!(errors(&loaded).is_empty(), "{:?}", texts(&loaded));
    assert_eq!(to_script(&loaded.doc), script);
    assert_eq!(only_plot(&loaded.doc).1.kind(), PlotKind::Surface { colormap: true });
}

#[test]
fn a_surface_draws_as_a_surface_and_nothing_else() {
    let lines = |texts: &[&str]| {
        texts.iter().fold(Document::default(), |doc, text| {
            let indent = u8::from(text.starts_with("    "));
            actions::insert_line(&doc, usize::MAX, indent, text.trim()).doc
        })
    };
    let doc = lines(&["(u, v, u*v)", "    plot colormap", "    contour"]);
    let ids: Vec<ObjectId> = doc.entries().iter().map(|e| e.id).collect();
    let item = |i: usize| doc.reading_of(ids[i]).unwrap().item.clone();
    assert!(
        matches!(item(1), document::reading::Item::Plot(p) if p.kind() == PlotKind::Surface { colormap: true })
    );
    let document::reading::Item::Error(message) = item(2) else { panic!("contour is refused") };
    assert_eq!(
        message,
        "contour draws a function ℝ² → ℝ; line 1 is ℝ² → ℝ³. It draws as: plot, plot colormap"
    );
    // its ranges are its own: no restriction
    let doc = lines(&["(u, v, u*v)", "    plot {x >= 0}"]);
    let reading = doc.reading_of(doc.entries()[1].id).unwrap();
    let document::reading::Item::Error(message) = &reading.item else { panic!("refused: {reading:?}") };
    assert!(message.contains("a parametric surface has its u and v ranges"), "{message}");
}
