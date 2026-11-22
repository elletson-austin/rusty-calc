//! Typed commands, through a Session (ported from test_app.py).

use document::{Level, Plane, PlotKind, SceneObject, Session, ViewMode};
use mathcore::Axis;

fn run(lines: &[&str]) -> Session {
    let mut session = Session::new();
    for line in lines {
        session.run_command(line);
    }
    session
}

fn last_error(session: &Session) -> &str {
    let error = session.log().iter().rev().find(|m| m.level == Level::Error);
    &error.expect("an error message").text
}

fn texts(session: &Session) -> Vec<String> {
    session.doc().plots().map(|(_, p)| p.text().to_string()).collect()
}

fn kinds(session: &Session) -> Vec<PlotKind> {
    session.doc().plots().map(|(_, p)| p.kind()).collect()
}

#[test]
fn plot_command() {
    assert_eq!(texts(&run(&["plot z = sin(x)*cos(y)"])), ["z = sin(x)*cos(y)"]);
    assert_eq!(last_error(&run(&["plot"])), "Usage: plot <equation>");
}

#[test]
fn bare_equation_is_plotted() {
    assert_eq!(texts(&run(&["y = x^2"])), ["y = x^2"]);
}

#[test]
fn command_names_ignore_case() {
    assert_eq!(texts(&run(&["PLOT x^2"])), ["x^2"]);
}

#[test]
fn blank_line_does_nothing() {
    let session = run(&["   "]);
    assert!(session.log().is_empty() && !session.can_undo());
}

#[test]
fn remove_command() {
    assert!(texts(&run(&["x^2", "remove x^2"])).is_empty());
    assert_eq!(last_error(&run(&["remove y^3"])), "No plot 'y^3'");
}

#[test]
fn contour_command() {
    assert_eq!(kinds(&run(&["contour z = x^2 + y^2"])), [PlotKind::Contour { interval: None }]);
}

#[test]
fn contour_every_command() {
    let mut session = run(&["contour z = x^2 + y^2 every 5"]);
    assert_eq!(kinds(&session), [PlotKind::Contour { interval: Some(5.0) }]);
    session.run_command("contour z = x^2 + y^2 every 0.5");
    assert_eq!(kinds(&session), [PlotKind::Contour { interval: Some(0.5) }]);
    session.run_command("contour z = x^2 + y^2 every auto");
    assert_eq!(kinds(&session), [PlotKind::Contour { interval: None }]);
    session.run_command("contour z = x^2 + y^2 every lots");
    assert!(last_error(&session).contains("isn't a number"));
}

#[test]
fn remove_needs_a_kind_when_ambiguous() {
    let mut session = run(&["x*y", "contour x*y", "remove x*y"]);
    assert_eq!(
        last_error(&session),
        "'x*y' is plotted more than one way. Use 'remove surface x*y' or 'remove contour x*y'."
    );
    session.run_command("remove contour x*y");
    assert_eq!(kinds(&session), [PlotKind::Surface]);
}

#[test]
fn view_commands() {
    let mut session = run(&["view xy"]);
    assert_eq!(session.doc().view().mode, ViewMode::Plane(Plane::Xy));
    session.run_command("view 2d yz");
    assert_eq!(session.doc().view().mode, ViewMode::Plane(Plane::Yz));
    session.run_command("view 3d");
    assert_eq!(session.doc().view().mode, ViewMode::ThreeD);
    session.run_command("view 2d");
    assert_eq!(session.doc().view().mode, ViewMode::Plane(Plane::Xy));
    session.run_command("view sideways");
    assert_eq!(last_error(&session), "Unknown view 'sideways'. Use 3d, xy, xz, or yz.");
}

#[test]
fn range_command() {
    let mut session = run(&["view xy", "range x -5 5"]);
    assert_eq!(session.doc().view().range_of(Axis::X), Some((-5.0, 5.0)));
    session.run_command("range x five 5");
    assert!(last_error(&session).starts_with("Usage: range"));
    session.run_command("range q 1 2");
    assert_eq!(last_error(&session), "Unknown axis 'q'. Use x, y, or z.");
    session.run_command("range auto");
    assert_eq!(session.doc().view().range_of(Axis::X), None);
}

#[test]
fn range_works_in_3d() {
    let session = run(&["range z 0 200"]);
    assert_eq!(session.doc().view().bounds()[2], (0.0, 200.0));
    assert_eq!(last_error(&run(&["range q 1 2"])), "Unknown axis 'q'. Use x, y, or z.");
}

#[test]
fn simulation_commands() {
    let mut session = run(&["add lorenz"]);
    assert!(matches!(session.doc().entries()[0].object, SceneObject::Lorenz(_)));
    session.run_command("remove lorenz");
    assert!(session.doc().entries().is_empty());
    session.run_command("add sandwich");
    assert_eq!(last_error(&session), "Usage: add lorenz   (to plot, use: plot <equation>)");
}

#[test]
fn clear_command() {
    assert!(run(&["x", "add lorenz", "clear"]).doc().entries().is_empty());
}

#[test]
fn show_command() {
    let session = run(&["show diff(x^2*y, x)"]);
    assert_eq!(session.log()[0].text, "diff(x^2*y, x) = 2*x*y");
    assert!(!session.can_undo()); // show changes nothing
}

#[test]
fn help_lists_commands() {
    let session = run(&["help"]);
    assert!(session.log()[0].text.contains("plot <equation>"));
}

// ---- plots are matched by meaning, not exact text ----

fn last_message(session: &Session) -> &str {
    &session.log().last().expect("a message").text
}

#[test]
fn remove_by_meaning() {
    for (plotted, removed) in [
        ("y=x^2", "remove y = x^2"),
        ("y = x^2", "remove x^2"),
        ("x^2", "remove y=(x^2)"),
        ("z = x*y", "remove xy"),
        ("(cos(t),sin(t))", "remove (cos(t), sin(t)) for t from 0 to 2*pi"),
        ("y = 5!", "remove y = factorial(5)"),
    ] {
        let session = run(&[plotted, removed]);
        assert_eq!(texts(&session), Vec::<String>::new(), "{plotted}, then {removed}");
        assert!(
            last_message(&session).starts_with(&format!("Removed {plotted} (")),
            "{}",
            last_message(&session)
        );
    }
    let session = run(&["y = x + 1", "remove y = 1 + x"]);
    assert_eq!(last_error(&session), "No plot 'y = 1 + x'", "equal values, different expressions");
}

#[test]
fn the_same_plot_written_differently_is_already_plotted() {
    let session = run(&["y=x^2", "y = x^2", "plot x^2 color #ff0000"]);
    assert_eq!(texts(&session), ["y=x^2"]);
    assert_eq!(last_message(&session), "'y=x^2' is already plotted as a curve.", "named as it's listed");
}

#[test]
fn a_contour_written_differently_changes_its_interval() {
    let session = run(&["contour z=x^2+y^2", "contour x^2 + y^2 every 5"]);
    assert_eq!(kinds(&session), [PlotKind::Contour { interval: Some(5.0) }]);
}

#[test]
fn editing_a_row_into_a_copy_is_refused() {
    // one plot per meaning and kind, however it got there: otherwise a save and open
    // would quietly drop the copy
    let session = run(&["y = x", "y = x^2"]);
    let doc = session.doc();
    let (first, _) = doc.plots().next().unwrap();
    let outcome = document::actions::edit_plot(doc, first, "y=x^2");
    assert_eq!(outcome.doc, *doc, "nothing changed");
    let texts: Vec<&str> = outcome.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["'y = x^2' is already plotted as a curve."]);
    // a row can still be re-typed as itself, written differently
    let (second, _) = doc.plots().nth(1).unwrap();
    let outcome = document::actions::edit_plot(doc, second, "y=x^2");
    assert_eq!(outcome.doc.plot(second).unwrap().text(), "y=x^2");
}
