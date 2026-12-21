//! Points: `(1, 2, 3)` or `(x, y)` typed as a list with no t, and moving them.

use document::actions::move_point;
use document::commands;
use document::{Document, Level, Outcome, PlotKind, Session};

fn run(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let outcome = commands::run(&doc, line);
        assert!(errors(&outcome).is_empty(), "{line}: {:?}", errors(&outcome));
        outcome.doc
    })
}

fn errors<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.clone()).collect()
}

fn texts<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().map(|m| m.text.clone()).collect()
}

#[test]
fn a_list_without_t_is_a_point() {
    let outcome = commands::run(&Document::default(), "(1, 2, 3)");
    assert_eq!(texts(&outcome), ["Plotted (1, 2, 3) (point)"]);
    let (_, plot) = outcome.doc.plots().next().unwrap();
    assert_eq!(plot.kind(), PlotKind::Point);
    assert_eq!(plot.position(), Some([1.0, 2.0, 3.0]));
    let doc = run(&["(1, 2)"]);
    assert_eq!(doc.plots().next().unwrap().1.position(), Some([1.0, 2.0, 0.0]), "in the xy plane");
    // with t, it's still a curve
    let doc = run(&["(t, 2)"]);
    assert_eq!(doc.plots().next().unwrap().1.kind(), PlotKind::Parametric);
}

#[test]
fn moving_a_point() {
    let doc = run(&["(1, 2, 3)"]);
    let (id, _) = doc.plots().next().unwrap();
    let outcome = move_point(&doc, id, [4.0, -1.5, 3.0]);
    assert_eq!(texts(&outcome), ["Moved (1, 2, 3) to (4, -1.5, 3)"]);
    assert_eq!(outcome.doc.plot(id).unwrap().text(), "(4, -1.5, 3)");
    // a point typed with two coordinates stays in the xy plane
    let doc = run(&["(1, 2)"]);
    let (id, _) = doc.plots().next().unwrap();
    let doc = move_point(&doc, id, [5.0, 6.0, 7.0]).doc;
    assert_eq!(doc.plot(id).unwrap().text(), "(5, 6)");
    assert_eq!(doc.plot(id).unwrap().position(), Some([5.0, 6.0, 0.0]));
}

#[test]
fn moving_a_point_slides_its_constants() {
    let doc = run(&["a = 1", "h = 2", "(a, 0, h)"]);
    let (id, _) = doc.plots().next().unwrap();
    let doc = move_point(&doc, id, [3.0, 4.0, 5.0]).doc;
    assert_eq!(doc.plot(id).unwrap().text(), "(a, 4, h)");
    assert_eq!(doc.definition_named("a").unwrap().1.number(), Some(3.0));
    assert_eq!(doc.definition_named("h").unwrap().1.number(), Some(5.0));
    let doc = run(&["a = 1", "(2a, 0)"]);
    let (id, _) = doc.plots().next().unwrap();
    let outcome = move_point(&doc, id, [3.0, 1.0, 0.0]);
    assert_eq!(
        errors(&outcome),
        ["Can't drag this point: its x is '2a'. Write a number or a constant there to drag it."]
    );
}

#[test]
fn a_drag_is_one_undo_step_and_saved_as_typed() {
    let mut session = Session::new();
    session.run_command("(1, 2, 3) color #ff0000");
    let (id, _) = session.doc().plots().next().unwrap();
    let drag = session.begin_gesture();
    for p in [[1.5, 2.0, 3.0], [2.0, 2.5, 3.5]] {
        session.apply_in(drag, |doc| move_point(doc, id, p));
    }
    let script = document::to_script(session.doc());
    assert!(script.contains("plot (2, 2.5, 3.5) color #ff0000"), "{script}");
    session.undo();
    assert_eq!(session.doc().plot(id).unwrap().position(), Some([1.0, 2.0, 3.0]));
}

/// A drag that would slide a constant past what it may be is refused with the slider's
/// reason, and nothing moves.
#[test]
fn a_drag_too_far_says_why() {
    let doc = run(&["a = 1", "(a, 0)"]);
    let (id, _) = doc.plots().next().unwrap();
    let outcome = move_point(&doc, id, [2e30, 1.0, 0.0]);
    assert_eq!(errors(&outcome), ["a must be a number within ±1e+30."]);
    assert_eq!(outcome.doc, doc);
}
