//! Hover focus in 2D: the curve under the cursor, and its marks.

use document::{ObjectId, Plane, Plot};
use mathcore::parse_equation;
use render::focus::{MAX_MARKS_PER_KIND, MarkKind, curve_under_cursor, focus_marks};

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), [1.0, 0.0, 0.0]).unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

const XY: Plane = Plane::Xy;
const H: (f64, f64) = (-5.0, 5.0);
const V: (f64, f64) = (-6.0, 6.0);

#[test]
fn a_parabola_has_zeros_a_minimum_and_crossings() {
    let parabola = graph("y = x^2 - 4");
    let line = graph("y = x");
    let marks = focus_marks(&parabola, [&line], XY, H, V);
    let of = |kind| marks.iter().filter(|m| m.kind == kind).map(|m| m.point).collect::<Vec<_>>();
    let zeros = of(MarkKind::Zero);
    assert_eq!(zeros.len(), 2);
    assert!(near(zeros[0].0, -2.0) && near(zeros[0].1, 0.0) && near(zeros[1].0, 2.0));
    let minima = of(MarkKind::Minimum);
    assert_eq!(minima.len(), 1);
    assert!(near(minima[0].0, 0.0) && near(minima[0].1, -4.0), "{minima:?}");
    assert!(of(MarkKind::Maximum).is_empty());
    let crossings = of(MarkKind::Crossing);
    let root = (1.0 + 17.0_f64.sqrt()) / 2.0;
    assert_eq!(crossings.len(), 2);
    assert!(near(crossings[1].0, root) && near(crossings[1].1, root), "{crossings:?}");
    assert!(marks.iter().any(|m| m.label == "min (0, -4)"), "{marks:?}");
}

#[test]
fn a_curve_in_y_has_its_marks_on_the_other_axis() {
    // x = y^2 - 4: the input is y, so a zero of the curve is at (0, ±2) and its minimum of x
    // at (-4, 0)
    let sideways = graph("x = y^2 - 4");
    let marks = focus_marks(&sideways, [], XY, H, V);
    let zeros: Vec<_> = marks.iter().filter(|m| m.kind == MarkKind::Zero).map(|m| m.point).collect();
    assert_eq!(zeros.len(), 2);
    assert!(zeros.iter().all(|p| near(p.0, 0.0) && near(p.1.abs(), 2.0)), "{zeros:?}");
    let min = marks.iter().find(|m| m.kind == MarkKind::Minimum).expect("a minimum");
    assert!(near(min.point.0, -4.0) && near(min.point.1, 0.0));
}

#[test]
fn marks_are_inside_the_view_and_capped() {
    // sin x has a zero every π: over ±100 far more than the cap
    let sine = graph("y = sin(x)");
    let marks = focus_marks(&sine, [], XY, (-100.0, 100.0), (-1.5, 1.5));
    for kind in [MarkKind::Zero, MarkKind::Maximum, MarkKind::Minimum] {
        assert!(marks.iter().filter(|m| m.kind == kind).count() <= MAX_MARKS_PER_KIND);
    }
    let marks = focus_marks(&sine, [], XY, (0.0, 4.0), (-1.5, 1.5));
    assert!(marks.iter().all(|m| (0.0..=4.0).contains(&m.point.0)));
    // an extremum above the view is not marked
    let marks = focus_marks(&graph("y = 10 - x^2"), [], XY, H, (-6.0, 6.0));
    assert!(marks.iter().all(|m| m.kind != MarkKind::Maximum));
}

#[test]
fn an_inflection_is_not_an_extremum_and_a_copy_is_not_a_crossing() {
    let cubic = graph("y = x^3");
    let marks = focus_marks(&cubic, [&graph("y = x^3")], XY, H, (-200.0, 200.0));
    assert!(
        marks.iter().all(|m| !matches!(m.kind, MarkKind::Maximum | MarkKind::Minimum | MarkKind::Crossing))
    );
    assert!(marks.iter().any(|m| m.kind == MarkKind::Zero));
}

#[test]
fn a_constant_is_crossed_but_has_no_zeros() {
    let marks = focus_marks(&graph("y = 3"), [&graph("y = x")], XY, H, V);
    assert_eq!(marks.len(), 1);
    assert!(near(marks[0].point.0, 3.0) && near(marks[0].point.1, 3.0));
}

#[test]
fn the_curve_under_the_cursor() {
    let mut doc = document::Document::default();
    for text in ["y = x^2/4", "x = y^2/4"] {
        doc = document::actions::add_plot(&doc, text, None).doc;
    }
    let ids: Vec<ObjectId> = doc.plots().map(|(id, _)| id).collect();
    let all = || doc.plots();
    let pixel = (0.05, 0.05); // 20 points a unit
    // on y = x^2/4 at x = 2 (y = 1)
    assert_eq!(curve_under_cursor(all(), XY, (2.0, 1.1), pixel), Some(ids[0]));
    // on x = y^2/4 at y = 2 (x = 1)
    assert_eq!(curve_under_cursor(all(), XY, (1.1, 2.0), pixel), Some(ids[1]));
    // far from both
    assert_eq!(curve_under_cursor(all(), XY, (-3.0, -3.0), pixel), None);
    // a steep part is caught from the side: y = x^2/4 at x = 20 (y = 100) has slope 10
    assert_eq!(curve_under_cursor(all(), XY, (19.7, 100.0), pixel), Some(ids[0]));
}

fn parametric(text: &str) -> Plot {
    let curve = mathcore::parse_parametric_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::parametric(curve, [1.0, 0.0, 0.0]).unwrap()
}

fn marked(marks: &[render::focus::Mark], kind: MarkKind) -> Vec<(f64, f64)> {
    marks.iter().filter(|m| m.kind == kind).map(|m| m.point).collect()
}

#[test]
fn a_circle_is_marked_where_it_turns_along_each_axis() {
    // the unit circle: its four extremes are also where it crosses the axes
    let marks = focus_marks(&parametric("(cos(t), sin(t))"), [], XY, H, V);
    let has = |kind, label: &str, x: f64, y: f64| {
        marked(&marks, kind).iter().any(|p| near(p.0, x) && near(p.1, y))
            && marks.iter().any(|m| m.label == label)
    };
    assert!(has(MarkKind::Maximum, "max x (1, 0)", 1.0, 0.0), "{marks:?}");
    assert!(has(MarkKind::Minimum, "min x (-1, 0)", -1.0, 0.0), "{marks:?}");
    assert!(has(MarkKind::Maximum, "max y (0, 1)", 0.0, 1.0), "{marks:?}");
    assert!(has(MarkKind::Minimum, "min y (0, -1)", 0.0, -1.0), "{marks:?}");
    assert_eq!(marks.len(), 4, "a crossing at an extremum is that extremum: {marks:?}");
}

#[test]
fn a_parametric_curve_is_marked_where_it_crosses_the_axes() {
    // (t, t^2 - 1) for t from -2 to 2: crosses the x axis at (±1, 0); its y axis crossing
    // (0, -1) is also its minimum along y; it never turns along x
    let marks = focus_marks(&parametric("(t, t^2 - 1) for t from -2 to 2"), [], XY, H, V);
    let zeros = marked(&marks, MarkKind::Zero);
    assert_eq!(zeros.len(), 2, "{marks:?}");
    assert!(zeros.iter().all(|p| near(p.0.abs(), 1.0) && near(p.1, 0.0)), "{zeros:?}");
    let minima = marked(&marks, MarkKind::Minimum);
    assert!(minima.len() == 1 && near(minima[0].0, 0.0) && near(minima[0].1, -1.0), "{minima:?}");
    assert!(marked(&marks, MarkKind::Maximum).is_empty(), "an open end is not a maximum: {marks:?}");
}

#[test]
fn only_marks_inside_the_view_and_a_flat_curve_in_the_plane() {
    let circle = parametric("(cos(t), sin(t))");
    let marks = focus_marks(&circle, [], XY, (-0.5, 5.0), (-0.5, 5.0));
    assert!(marks.iter().all(|m| m.point.0 >= -0.5 && m.point.1 >= -0.5), "{marks:?}");
    // a curve out of the plane (a helix in xy) is not focusable
    let helix = parametric("(cos(t), sin(t), t/4)");
    assert!(focus_marks(&helix, [], XY, H, V).is_empty());
    // a circle in the xz plane has its four marks there
    let flat_xz = parametric("(cos(t), 0, sin(t))");
    assert_eq!(focus_marks(&flat_xz, [], Plane::Xz, H, V).len(), 4);
}

#[test]
fn a_parametric_curve_is_the_one_under_the_cursor() {
    let mut doc = document::Document::default();
    doc = document::actions::add_plot(&doc, "(2*cos(t), 2*sin(t))", None).doc;
    doc = document::actions::add_plot(&doc, "y = x", None).doc;
    let ids: Vec<ObjectId> = doc.plots().map(|(id, _)| id).collect();
    let pixel = (0.05, 0.05);
    // on the circle at (0, 2); the line y = x is far from there
    assert_eq!(curve_under_cursor(doc.plots(), XY, (0.0, 2.1), pixel), Some(ids[0]));
    assert_eq!(curve_under_cursor(doc.plots(), XY, (0.0, -2.05), pixel), Some(ids[0]));
    // inside the circle, away from both
    assert_eq!(curve_under_cursor(doc.plots(), XY, (0.5, -1.0), pixel), None);
    // the line is still found
    assert_eq!(curve_under_cursor(doc.plots(), XY, (-3.0, -3.05), pixel), Some(ids[1]));
}
