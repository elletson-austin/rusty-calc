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
