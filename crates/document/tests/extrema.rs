//! Constrained extrema in the document (docs/design/constrained-extrema.md): the
//! `extrema(f, g = c)` command, and the `extrema on` line under a surface.

use document::actions::{Subplot, add_subplot, insert_line, subplot_choices};
use document::reading::Item;
use document::{Document, Level, PlotKind, Session};

/// The info messages `command` printed, in order.
fn printed(session: &Session, command: &str) -> Vec<String> {
    let mut session = session.clone();
    let before = session.log().len();
    session.run_command(command);
    session.log()[before..].iter().filter(|m| m.level == Level::Info).map(|m| m.text.clone()).collect()
}

#[test]
fn extrema_prints_a_line_per_point_with_lambda() {
    let s = Session::default();
    assert_eq!(
        printed(&s, "extrema(x + y, x^2 + y^2 = 1)"),
        [
            "extrema on x^2 + y^2 = 1, exact (isolation):",
            "(x, y) = (-sqrt(2)/2, -sqrt(2)/2), z = -sqrt(2), λ = -sqrt(2)/2: min",
            "(x, y) = (sqrt(2)/2, sqrt(2)/2), z = sqrt(2), λ = sqrt(2)/2: max",
        ]
    );
}

#[test]
fn a_constraint_with_no_exact_method_falls_through_to_the_numeric_search() {
    let lines = printed(&Session::default(), "extrema(x + y, sin(x) + sin(y) = 1)");
    assert!(lines[0].starts_with("extrema on sin(x) + sin(y) = 1 found in -10 ≤ x ≤ 10"), "{lines:?}");
    assert!(lines[0].ends_with("approximate:"), "{lines:?}");
    assert!(lines[1].contains(" ≈ "), "{lines:?}");
}

#[test]
fn exact_extrema_of_the_textbook_cases() {
    let s = Session::default();
    // x²y on x² + y² = 3: max 2 at (±√2, 1), min −2 at (±√2, −1), and (0, ±√3) with z = 0
    let lines = printed(&s, "extrema(x^2*y, x^2 + y^2 = 3)");
    assert_eq!(lines[0], "extrema on x^2 + y^2 = 3, exact (isolation and resultants):");
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert!(lines.contains(&"(x, y) = (sqrt(2), 1), z = 2, λ = 1: max".to_string()), "{lines:?}");
    assert!(lines.contains(&"(x, y) = (-sqrt(2), -1), z = -2, λ = -1: min".to_string()), "{lines:?}");
    assert_eq!(printed(&s, "extrema(x^2 + y^2, x + y = 1)")[1], "(x, y) = (0.5, 0.5), z = 0.5, λ = 1: min");
}

#[test]
fn a_family_of_exact_extrema_lists_each_outcome() {
    // y on y + sin x = 0: the extrema of −sin x, at x = π/2 + π·m
    let lines = printed(&Session::default(), "extrema(y + 0*x, y + sin(x) = 0)");
    assert_eq!(lines[0], "extrema on y + sin(x) = 0, exact (isolation), infinitely many:");
    assert!(lines[1].contains("{m in Z}") && lines[1].contains(": min, or ") && lines[1].contains(": max"));
}

#[test]
fn a_function_name_and_an_equation_work_too() {
    let mut s = Session::default();
    s.run_command("f(x, y) = x*y");
    let lines = printed(&s, "extrema(f, x^2 + y^2 = 2)");
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.ends_with(": max")).count(), 2);
    assert_eq!(lines.iter().filter(|l| l.ends_with(": min")).count(), 2);
    assert!(lines[1].starts_with("(x, y) = (-1, -1), z = 1, λ = 0.5"), "{lines:?}");
    assert_eq!(printed(&s, "extrema(z = x*y, x^2 + y^2 = 2)"), lines);
}

#[test]
fn a_singular_point_of_the_constraint_is_listed_apart() {
    let lines = printed(&Session::default(), "extrema(x + y, y^2 = x^3)");
    assert!(
        lines
            .iter()
            .any(|l| l == "(x, y) = (0, 0), z = 0: singular point of the constraint (its gradient is 0)"),
        "{lines:?}"
    );
}

#[test]
fn nothing_found_says_so() {
    assert_eq!(
        printed(&Session::default(), "extrema(x + y, x^2 + y^2 = -1)"),
        ["no extrema on x^2 + y^2 = -1, exact (isolation)"]
    );
}

#[test]
fn extrema_refuses_bad_calls_without_changing_anything() {
    let mut s = Session::default();
    for bad in [
        "extrema(x^2, x = 1)",
        "extrema()",
        "extrema(x + y)",
        "extrema(x + y, x^2 + y^2)",
        "extrema(x + y, z = 1)",
        "extrema(nothing, x = 1)",
        "extrema(x + y, x^2 + y^2 = 1",
    ] {
        let before = s.log().len();
        s.run_command(bad);
        assert!(s.log()[before..].iter().any(|m| m.level == Level::Error), "{bad}");
    }
    assert!(s.doc().entries().is_empty());
}

#[test]
fn the_extrema_line_goes_under_a_surface_and_reads_as_a_plot() {
    let mut doc = Document::default();
    for text in ["z = x + y", "    extrema on x^2 + y^2 = 1"] {
        let indent = u8::from(text.starts_with(' '));
        doc = insert_line(&doc, usize::MAX, indent, text.trim_start()).doc;
    }
    let ids: Vec<_> = doc.entries().iter().map(|e| e.id).collect();
    let Item::Plot(plot) = &doc.reading_of(ids[1]).unwrap().item else { panic!("a plot") };
    assert_eq!(plot.kind(), PlotKind::Extrema);
    assert_eq!(plot.text(), "z = x + y");
    assert_eq!(plot.label(), "extrema x^2 + y^2 = 1");
    assert_eq!(doc.reading_of(ids[1]).unwrap().warning, None);
}

#[test]
fn the_extrema_line_needs_a_constraint_with_an_equals_sign() {
    for line in ["extrema", "extrema on", "extrema on x^2 + y^2", "extrema x^2 + y^2 = 1"] {
        let mut doc = insert_line(&Document::default(), usize::MAX, 0, "z = x + y").doc;
        doc = insert_line(&doc, usize::MAX, 1, line).doc;
        let id = doc.entries()[1].id;
        assert!(matches!(doc.reading_of(id).unwrap().item, Item::Error(_)), "{line}");
    }
}

#[test]
fn the_row_offers_it_only_for_a_surface() {
    let mut doc = Document::default();
    let surface = insert_line(&doc, usize::MAX, 0, "z = x*y");
    doc = surface.doc;
    let curve = insert_line(&doc, usize::MAX, 0, "y = x^2");
    doc = curve.doc;
    assert!(subplot_choices(&doc, surface.value).contains(&Subplot::Extrema));
    assert!(!subplot_choices(&doc, curve.value).contains(&Subplot::Extrema));
    let added = add_subplot(&doc, surface.value, Subplot::Extrema, [document::DEFAULT_RANGE; 3]);
    let id = added.value.expect("added");
    // R3d5 (the user's answer (D)): the search's guards on the line, the box's ranges
    assert_eq!(added.doc.line(id).unwrap().text, "extrema on x^2 + y^2 = 1 {-10 <= x <= 10}{-10 <= y <= 10}");
    assert_eq!(Subplot::Extrema.name(), "extrema");
}

#[test]
fn a_surface_over_other_axes_gets_a_constraint_over_them() {
    let mut doc = Document::default();
    let surface = insert_line(&doc, usize::MAX, 0, "x = y*z");
    doc = surface.doc;
    let added = add_subplot(&doc, surface.value, Subplot::Extrema, [document::DEFAULT_RANGE; 3]);
    let id = added.value.expect("added");
    assert_eq!(added.doc.line(id).unwrap().text, "extrema on y^2 + z^2 = 1 {-10 <= y <= 10}{-10 <= z <= 10}");
}

#[test]
fn a_constraint_in_the_wrong_variables_is_an_error_on_the_line() {
    let mut doc = insert_line(&Document::default(), usize::MAX, 0, "z = x*y").doc;
    doc = insert_line(&doc, usize::MAX, 1, "extrema on y^2 + z^2 = 1").doc;
    let id = doc.entries()[1].id;
    assert!(matches!(doc.reading_of(id).unwrap().item, Item::Error(ref m) if m.contains("uses z")));
}

#[test]
fn a_search_too_slow_to_run_is_refused() {
    let heavy = format!(
        "z = {}",
        (1..=12).map(|k| format!("sin({k}*x*y)*cos(x + {k}*y)")).collect::<Vec<_>>().join(" + ")
    );
    let mut doc = insert_line(&Document::default(), usize::MAX, 0, &heavy).doc;
    doc = insert_line(&doc, usize::MAX, 1, "extrema on x^2 + y^2 = 1").doc;
    let id = doc.entries()[1].id;
    assert!(matches!(doc.reading_of(id).unwrap().item, Item::Error(ref m) if m.contains("too slow")));
}

#[test]
fn extrema_answers_three_variables() {
    let printed = |command: &str| -> Vec<String> {
        let mut session = document::Session::default();
        session.run_command(command);
        session.log().iter().filter(|m| m.level == document::Level::Info).map(|m| m.text.clone()).collect()
    };
    let lines = printed("extrema(x + y + z, x^2 + y^2 + z^2 = 1)");
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].starts_with("extrema on x^2 + y^2 + z^2 = 1, exact"), "{lines:?}");
    assert!(lines[1].ends_with(": min") && lines[2].ends_with(": max"), "{lines:?}");
    // f in two variables, a constraint in three
    assert_eq!(printed("extrema(x + y, x^2 + y^2 + z^2 = 1)").len(), 3);
    assert_eq!(
        printed("extrema(x^2 + y^2 + z^2, x*y*z = 0)").first().map(|l| l.starts_with("extrema")),
        Some(true)
    );
}

#[test]
fn a_long_point_its_value_and_lambda_have_decimals_beside_them() {
    let session = Session::default();
    let lines = printed(&session, "extrema(y*(x^4/4 - 3*x^2/2 + x) + y^2, y = 1)");
    assert_eq!(
        lines[1],
        "(x, y) = (2*cos(8*pi/9), 1) ≈ (-1.87939, 1), z = 4*cos(8*pi/9)^4 - 6*cos(8*pi/9)^2 + 2*cos(8*pi/9) + 1 ≈ -3.05861, λ = 2*(2*sin(8*pi/9)^4 - sin(8*pi/9)^2 + cos(8*pi/9)) ≈ -2.05861: min"
    );
}
