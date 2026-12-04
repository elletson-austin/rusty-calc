//! Critical points in the document (docs/design/critical-points.md): the `critical(f)`
//! command, and the `critical points` line under a surface.

use document::actions::{Subplot, add_subplot, insert_line, subplot_choices};
use document::reading::Item;
use document::{Document, Level, PlotKind, Session};

fn run(lines: &[&str]) -> Session {
    let mut session = Session::default();
    for line in lines {
        session.run_command(line);
    }
    session
}

/// The info messages `critical(…)` printed, in order.
fn printed(session: &Session, command: &str) -> Vec<String> {
    let mut session = session.clone();
    let before = session.log().len();
    session.run_command(command);
    session.log()[before..].iter().filter(|m| m.level == Level::Info).map(|m| m.text.clone()).collect()
}

#[test]
fn critical_prints_a_line_per_point_and_says_the_range() {
    let s = run(&["f(x, y) = x^3 - 3x + y^2"]);
    let lines = printed(&s, "critical(f)");
    assert_eq!(
        lines,
        [
            "critical points in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:",
            "(x, y) ≈ (-1, 0), z ≈ 2: saddle",
            "(x, y) ≈ (1, 0), z ≈ -2: min",
        ]
    );
}

#[test]
fn critical_takes_an_expression_or_an_equation_and_uses_the_views_range() {
    let s = run(&["range x 0 5", "range y -1 1"]);
    // the view is 3D here: the ranges above are the 2D ones (view xy), so use the box's
    let s = run_in(&s, &["view xy", "range x 0 5", "range y -1 1"]);
    assert_eq!(
        printed(&s, "critical(x^3 - 3x + y^2)"),
        ["critical points in 0 ≤ x ≤ 5, -1 ≤ y ≤ 1, approximate:", "(x, y) ≈ (1, 0), z ≈ -2: min"]
    );
    assert_eq!(printed(&s, "critical(z = 1 - x^2 - y^2)").last().unwrap(), "(x, y) ≈ (0, 0), z ≈ 1: max");
    assert_eq!(
        printed(&s, "critical(x + y)"),
        ["no critical points found in 0 ≤ x ≤ 5, -1 ≤ y ≤ 1, approximate"]
    );
}

fn run_in(session: &Session, lines: &[&str]) -> Session {
    let mut session = session.clone();
    for line in lines {
        session.run_command(line);
    }
    session
}

#[test]
fn a_point_the_test_cannot_classify_says_so() {
    let lines = printed(&Session::default(), "critical(x^4 + y^4)");
    assert_eq!(lines.last().unwrap(), "(x, y) ≈ (0, 0), z ≈ 0: test fails");
}

#[test]
fn critical_refuses_what_is_not_a_surface_without_changing_anything() {
    let mut s = Session::default();
    for bad in
        ["critical(x^2)", "critical()", "critical(x^2 + y^2, 3)", "critical(nothing)", "critical(x^2 + y^2"]
    {
        let before = s.log().len();
        s.run_command(bad);
        assert!(s.log()[before..].iter().any(|m| m.level == Level::Error), "{bad}");
    }
    assert!(s.doc().entries().is_empty());
}

#[test]
fn the_critical_points_line_goes_under_a_surface_and_reads_as_a_plot() {
    let mut doc = Document::default();
    for text in ["z = x^2 - y^2", "    critical points"] {
        let indent = u8::from(text.starts_with(' '));
        doc = insert_line(&doc, usize::MAX, indent, text.trim_start()).doc;
    }
    let ids: Vec<_> = doc.entries().iter().map(|e| e.id).collect();
    let Item::Plot(plot) = &doc.reading_of(ids[1]).unwrap().item else { panic!("a plot") };
    assert_eq!(plot.kind(), PlotKind::Critical);
    assert_eq!(plot.text(), "z = x^2 - y^2");
    assert_eq!(doc.reading_of(ids[1]).unwrap().warning, None);
}

#[test]
fn the_row_offers_it_only_for_a_surface() {
    let mut doc = Document::default();
    let surface = insert_line(&doc, usize::MAX, 0, "z = x*y");
    doc = surface.doc;
    let curve = insert_line(&doc, usize::MAX, 0, "y = x^2");
    doc = curve.doc;
    assert!(subplot_choices(&doc, surface.value).contains(&Subplot::Critical));
    assert!(!subplot_choices(&doc, curve.value).contains(&Subplot::Critical));
    let added = add_subplot(&doc, surface.value, Subplot::Critical);
    let id = added.value.expect("added");
    assert_eq!(added.doc.line(id).unwrap().text, "critical points");
    assert_eq!(Subplot::Critical.name(), "critical points");
}

#[test]
fn a_search_too_slow_to_run_is_refused() {
    let heavy = format!(
        "z = {}",
        (1..=12).map(|k| format!("sin({k}*x*y)*cos(x + {k}*y)")).collect::<Vec<_>>().join(" + ")
    );
    let mut doc = Document::default();
    doc = insert_line(&doc, usize::MAX, 0, &heavy).doc;
    let id = doc.entries()[0].id;
    let out = insert_line(&doc, usize::MAX, 1, "critical points");
    let _ = id;
    let reading = out.doc.reading_of(out.value).unwrap();
    assert!(matches!(reading.item, Item::Error(ref m) if m.contains("too slow")), "{:?}", reading.item);
}
