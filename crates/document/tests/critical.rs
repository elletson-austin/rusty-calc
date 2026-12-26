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

/// A surface no exact method solves (x occurs twice inside a sine): the numeric search.
const HARD: &str = "x^2 + y^2 - 2x + sin(x*y)/10";

#[test]
fn critical_prints_a_line_per_point_and_says_how_it_was_found() {
    let s = run(&["f(x, y) = x^3 - 3x + y^2"]);
    let lines = printed(&s, "critical(f)");
    assert_eq!(
        lines,
        [
            "critical points, exact (isolation):",
            "(x, y) = (-1, 0), z = 2: saddle",
            "(x, y) = (1, 0), z = -2: min",
        ]
    );
}

#[test]
fn exact_points_by_resultants_and_isolation() {
    let s = Session::default();
    assert_eq!(
        printed(&s, "critical(x^3 - 3x*y + y^3)"),
        [
            "critical points, exact (isolation):",
            "(x, y) = (0, 0), z = 0: saddle",
            "(x, y) = (1, 1), z = -1: min"
        ]
    );
    let lines = printed(&s, "critical(x^3*y + x*y^3 - x*y)");
    assert_eq!(lines[0], "critical points, exact (isolation and resultants):");
    assert!(lines.contains(&"(x, y) = (0.5, -0.5), z = 0.125: max".to_string()), "{lines:?}");
    assert_eq!(lines.len(), 10);
}

#[test]
fn a_family_says_so_and_does_not_list_within_a_range() {
    let lines = printed(&Session::default(), "critical(sin(x)*sin(y))");
    assert_eq!(
        lines,
        [
            "critical points, exact (isolation), infinitely many:",
            "(x, y) = (pi*m, pi*k) {k, m in Z}, z = 0: saddle",
            "(x, y) = (pi/2 + pi*m, pi/2 + pi*k) {k, m in Z}, z = 1: max, or z = -1: min",
        ]
    );
}

#[test]
fn no_critical_points_is_an_exact_answer_too() {
    assert_eq!(printed(&Session::default(), "critical(x + y)"), ["no critical points, exact"]);
    // 1/(x² + y²) has its only stationary point where it isn't defined
    assert_eq!(
        printed(&Session::default(), "critical(1/(x^2 + y^2))"),
        ["no critical points, exact (isolation)"]
    );
}

#[test]
fn a_curve_of_critical_points_falls_to_the_numeric_search() {
    let lines = printed(&Session::default(), "critical(x^2*y^2)");
    // both axes: said, not listed (it was the points the seeds landed on)
    let why = "can't tell: the critical points form a curve: z ≈ 0 all along it, in -10 ≤ x ≤ 10";
    assert!(lines.len() == 1 && lines[0].starts_with(why), "{lines:?}");
}

#[test]
fn critical_takes_an_expression_or_an_equation_and_uses_the_views_range() {
    let s = run(&["range x 0 5", "range y -1 1"]);
    // the view is 3D here: the ranges above are the 2D ones (view xy), so use the box's
    let s = run_in(&s, &["view xy", "range x 0 5", "range y -1 1"]);
    let lines = printed(&s, &format!("critical({HARD})"));
    assert_eq!(lines[0], "all the critical points in 0 ≤ x ≤ 5, -1 ≤ y ≤ 1, approximate:");
    assert!(lines[1].starts_with("(x, y) ≈ (1.0"), "{lines:?}");
    assert!(lines[1].ends_with(": min"), "{lines:?}");
    assert_eq!(lines.len(), 2);
    // an exact answer is over the whole plane, not the view's range
    assert_eq!(printed(&s, "critical(z = 1 - x^2 - y^2)").last().unwrap(), "(x, y) = (0, 0), z = 1: max");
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
    assert_eq!(lines.last().unwrap(), "(x, y) = (0, 0), z = 0: test fails");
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
    let added = add_subplot(&doc, surface.value, Subplot::Critical, [document::DEFAULT_RANGE; 3]);
    let id = added.value.expect("added");
    // R3d5 (the user's answer (D)): the search's guards on the line, the box's ranges
    assert_eq!(added.doc.line(id).unwrap().text, "critical points {-10 <= x <= 10}{-10 <= y <= 10}");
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

#[test]
fn the_search_guards_are_the_ranges_of_the_view_showing() {
    // the user (2026-12-12): "+" writes the ranges shown when it's clicked (a 2D view's,
    // the 3D box's), rounded out to short numbers, once, as text
    let surface = insert_line(&Document::default(), usize::MAX, 0, "z = x*y");
    let shown = [(-13.27, 12.84), (-4.2, 4.6), (-10.0, 10.0)];
    let added = add_subplot(&surface.doc, surface.value, Subplot::Critical, shown);
    let id = added.value.expect("added");
    assert_eq!(added.doc.line(id).unwrap().text, "critical points {-14 <= x <= 13}{-4.2 <= y <= 4.6}");
    // a surface in other axes: y = f(x, z) searches x and z
    let other = insert_line(&Document::default(), usize::MAX, 0, "y = x*z");
    let shown = [(0.0, 1.5), (-10.0, 10.0), (-0.25, 0.25)];
    let added = add_subplot(&other.doc, other.value, Subplot::Critical, shown);
    let id = added.value.expect("added");
    assert_eq!(added.doc.line(id).unwrap().text, "critical points {0 <= x <= 1.5}{-0.25 <= z <= 0.25}");
}

#[test]
fn critical_answers_a_function_of_three_variables() {
    let s = run(&["f(x, y, z) = x^2 + y^2 + z^2 - 2x*y*z"]);
    let lines = printed(&s, "critical(f)");
    assert_eq!(lines[0], "critical points, exact (isolation):");
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert!(lines.contains(&"(x, y, z) = (0, 0, 0), f = 0: min".to_string()), "{lines:?}");
    assert!(lines.contains(&"(x, y, z) = (1, 1, 1), f = 1: saddle".to_string()), "{lines:?}");
    // the parameters in another order keep their meaning; an expression is named f
    let s = run(&["g(z, y, x) = x^2 + y^2 - z^2 - 2z"]);
    assert_eq!(printed(&s, "critical(g)")[1], "(x, y, z) = (0, 0, -1), g = 1: saddle");
    assert_eq!(printed(&s, "critical(x^2 + y^2 + z^2)")[1], "(x, y, z) = (0, 0, 0), f = 0: min");
    // no exact method: the search over the view's box, said to be approximate
    let lines = printed(&s, "critical(x^2 + y^2 + z^2 - 2z + sin(x*z)/10)");
    assert!(lines[0].ends_with("-10 ≤ z ≤ 10, approximate:"), "{lines:?}");
    assert!(lines[1].starts_with("(x, y, z) ≈ ("), "{lines:?}");
}

#[test]
fn a_long_point_and_its_value_have_decimals_beside_them() {
    let session = run(&[]);
    let lines = printed(&session, "critical(x^4/4 - 3*x^2/2 + x + y^2)");
    assert_eq!(
        lines[1],
        "(x, y) = (2*cos(8*pi/9), 0) ≈ (-1.87939, 0), z = 4*cos(8*pi/9)^4 - 6*cos(8*pi/9)^2 + 2*cos(8*pi/9) ≈ -4.05861: min"
    );
    // a fraction beside a long coordinate is a decimal too; a short coordinate or value none
    let lines = printed(&session, "critical(x^3/3 - 2^(1/3)*x + y^2/2 - y/3)");
    assert_eq!(
        lines[1],
        "(x, y) = (-sqrt(2^(1/3)), 1/3), z = -sqrt(2^(1/3))^3/3 + sqrt(2^(1/3))*2^(1/3) - 1/18 ≈ 0.887253: saddle"
    );
    let lines = printed(&session, "critical(x^4/4 - 3*x^2/2 + x + y^2/2 - y/3 + z^2)");
    assert!(
        lines[1].starts_with("(x, y, z) = (2*cos(8*pi/9), 1/3, 0) ≈ (-1.87939, 0.333333, 0), f = "),
        "{}",
        lines[1]
    );
}

/// A family's members to draw are chosen from the view or the box, however far out.
#[test]
fn a_family_far_from_the_origin_shows_its_points() {
    let surface = mathcore::parse_equation("z = sin(x)*sin(y)").unwrap();
    let search = mathcore::CriticalSurface::new(&surface).unwrap();
    let found = search.exact().unwrap().into_found().unwrap();
    let (drawn, cut) = search.exact_in_window(&found, (1000.0, 1010.0), (-10.0, 10.0)).unwrap();
    // x = πm (319…321) with y = πk (−3…3), and x = π/2 + πm (318…320) with y = π/2 + πk (−3…2)
    assert_eq!((drawn.len(), cut), (3 * 7 + 3 * 6, false));
    assert!(drawn.iter().all(|p| (1000.0..=1010.0).contains(&p.at[0])), "{drawn:?}");
    // so far out that there are more than are shown
    let (drawn, cut) = search.exact_in_window(&found, (0.0, 1e9), (-10.0, 10.0)).unwrap();
    assert_eq!((drawn.len(), cut), (mathcore::MAX_WINDOW_POINTS, true));
}

#[test]
fn a_search_says_all_or_none_only_when_it_is_proven() {
    let s = run_in(&Session::default(), &["view xy"]);
    let lines = printed(&s, "critical(sin(x)*cos(y) + x/3)");
    assert_eq!(lines[0], "all the critical points in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:");
    assert_eq!(lines.len(), 85);
    let s = run_in(&s, &["range x 3 5", "range y 3 5"]);
    assert_eq!(printed(&s, &format!("critical({HARD})")), ["no critical points in 3 ≤ x ≤ 5, 3 ≤ y ≤ 5"]);
    // not proven: what was found, then why no more is said
    let s = run_in(&Session::default(), &["view xy"]);
    let lines = printed(&s, "critical(sin(x*y) + x/5)");
    assert_eq!(lines[0], "critical points found in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:");
    assert_eq!(
        lines.last().unwrap(),
        "not proven to be all the critical points: too many boxes would be needed to prove it"
    );
}
