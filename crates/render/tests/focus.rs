//! Hover focus in 2D: the curve under the cursor, and its marks.

use document::PlotKind;
use document::{ObjectId, Plane, Plot};
use mathcore::parse_equation;
use render::focus::{MAX_MARKS_PER_KIND, MarkKind, contour_under_cursor, curve_under_cursor, focus_marks};
use render::{Region, Shape, focus_mesh, level_lines};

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

fn solution(system: &str, from: &str) -> Plot {
    let defs = mathcore::Definitions::default();
    let system = mathcore::parse_ode_with(system, &defs).unwrap();
    Plot::solution(mathcore::parse_solution_with(&system, from, &defs).unwrap(), [1.0, 0.0, 0.0]).unwrap()
}

/// Some plot's id (the tests give plots their own, outside a document).
fn an_id() -> ObjectId {
    let doc = document::actions::add_plot(&document::Document::default(), "y = x", None).doc;
    doc.plots().next().map(|(id, _)| id).unwrap()
}

const PLANE: Region = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };

fn lines_of(mesh: Option<render::Mesh>) -> Vec<render::LineVertex> {
    match mesh {
        Some(render::Mesh { shape: Shape::Lines(vertices), .. }) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

#[test]
fn an_ode_solution_is_the_one_under_the_cursor() {
    // the oscillator from (1, 0) is the unit circle
    let circle = solution("x' = y, y' = -x", "(1, 0)");
    let (id, pixel) = (an_id(), (0.02, 0.02));
    assert_eq!(curve_under_cursor([(id, &circle)], XY, (0.0, 1.05), pixel), Some(id));
    assert_eq!(curve_under_cursor([(id, &circle)], XY, (-1.0, 0.04), pixel), Some(id));
    // inside the circle, and in a plane it is not drawn in
    assert_eq!(curve_under_cursor([(id, &circle)], XY, (0.0, 0.0), pixel), None);
    assert_eq!(curve_under_cursor([(id, &circle)], Plane::Xz, (0.0, 1.0), pixel), None);
    // a three-variable system is 3D only
    let helix = solution("x' = -y, y' = x, z' = 1", "(1, 0, 0)");
    assert_eq!(curve_under_cursor([(id, &helix)], XY, (1.0, 0.0), pixel), None);
    // one equation: y' = y from (0, 1) is e^t
    let growth = solution("y' = y", "(0, 1)");
    assert_eq!(curve_under_cursor([(id, &growth)], XY, (1.0, std::f64::consts::E + 0.02), pixel), Some(id));
    // no marks; its focus is its own line, brighter and wider
    assert!(focus_marks(&circle, [], XY, H, V).is_empty());
    let (focused, plain) =
        (lines_of(focus_mesh(&circle, PLANE, None)), lines_of(render::plot_mesh(&circle, PLANE)));
    assert_eq!(focused.len(), plain.len());
    assert!(focused[0].width > plain[0].width && focused[0].color[1] > plain[0].color[1]);
}

fn contour(text: &str) -> Plot {
    Plot::new(
        parse_equation(text).unwrap(),
        [0.0, 0.0, 1.0],
        PlotKind::Contour { interval: Some(1.0), bold: None },
    )
    .unwrap()
}

#[test]
fn a_contour_is_the_one_under_the_cursor_near_a_level_line() {
    // z = x^2 + y^2 every 1: circles of radius 1, sqrt 2, sqrt 3, ... around the origin
    let bowl = contour("z = x^2 + y^2");
    let (id, pixel) = (an_id(), (0.02, 0.02));
    let lines = level_lines(&bowl, PLANE);
    assert!(!lines.is_empty());
    // the level under the cursor is found, with its value: the radius-1 circle is z = 1,
    // the radius-sqrt(2) one z = 2
    assert_eq!(contour_under_cursor([(id, &lines)], (1.0, 0.05), pixel), Some((id, 1.0)));
    assert_eq!(contour_under_cursor([(id, &lines)], (0.0, 1.41), pixel), Some((id, 2.0)));
    // between the radius-1 and radius-sqrt(2) circles, far from both at this scale
    assert_eq!(contour_under_cursor([(id, &lines)], (1.2, 0.0), pixel), None);
    // its focus is that one level line only (the user, 2026-12-11), brighter and wider: every
    // point of it is at radius 1
    let focused = lines_of(focus_mesh(&bowl, PLANE, Some(1.0)));
    let plain = lines_of(render::plot_mesh(&bowl, PLANE));
    assert!(!focused.is_empty() && focused.len() < plain.len() / 4, "{} of {}", focused.len(), plain.len());
    assert!(focused.iter().all(|v| (v.position[0].hypot(v.position[1]) - 1.0).abs() < 0.02));
    assert!(focused[0].width > plain[0].width && focused[0].color[0] > plain[0].color[0]);
    // a level that isn't drawn has no focus
    assert!(focus_mesh(&bowl, PLANE, Some(1.5)).is_none());
    // nothing for a contour in 3D, or a graph
    assert!(level_lines(&bowl, Region::ThreeD(render::DEFAULT_BOUNDS)).is_empty());
    assert!(level_lines(&graph("y = x"), PLANE).is_empty());
}

/// A parametric curve `(x(t), y(t))`, with its range if the text has one.
fn path(text: &str) -> Plot {
    let curve = mathcore::parse_parametric_with(text, &mathcore::Definitions::default());
    Plot::parametric(curve.expect(text), [0.0, 0.0, 1.0]).unwrap()
}

/// The crossings marked on `target` with `other`, sorted by x then y.
fn crossings(target: &Plot, other: &Plot, plane: Plane) -> Vec<(f64, f64)> {
    let marks = focus_marks(target, [other], plane, H, V);
    let mut points = marked(&marks, MarkKind::Crossing);
    let rough = |x: f64| (x * 1e6).round();
    points.sort_by(|a, b| rough(a.0).total_cmp(&rough(b.0)).then(rough(a.1).total_cmp(&rough(b.1))));
    points
}

/// Both ways round, the crossings are these.
fn cross_at(a: &Plot, b: &Plot, plane: Plane, expected: &[(f64, f64)]) {
    for (target, other) in [(a, b), (b, a)] {
        let got = crossings(target, other, plane);
        assert_eq!(got.len(), expected.len(), "{} on {}: {got:?}", other.label(), target.label());
        for (g, e) in got.iter().zip(expected) {
            assert!(near(g.0, e.0) && near(g.1, e.1), "{} on {}: {got:?}", other.label(), target.label());
        }
    }
}

#[test]
fn graphs_of_different_directions_cross() {
    // y = x^3 and its mirror (the origin is each one's zero, so it keeps that mark)
    cross_at(&graph("y = x^3"), &graph("x = y^3"), XY, &[(-1.0, -1.0), (1.0, 1.0)]);
    cross_at(&graph("y = x"), &graph("x = y^2/4"), XY, &[(4.0, 4.0)]);
    // a constant in each direction
    cross_at(&graph("y = 3"), &graph("x = -2"), XY, &[(-2.0, 3.0)]);
    // another plane, other names: z of x against x of z
    cross_at(&graph("z = x"), &graph("x = z^2/4"), Plane::Xz, &[(4.0, 4.0)]);
    // the same curve written the other way round runs along it: nothing to mark
    cross_at(&graph("y = x^3"), &graph("x = cbrt(y)"), XY, &[]);
    // across a pole there is no crossing: 1/x meets x = y only twice
    cross_at(&graph("y = 1/x"), &graph("x = y"), XY, &[(-1.0, -1.0), (1.0, 1.0)]);
}

#[test]
fn parametric_curves_cross_graphs() {
    let circle = path("(2cos(t), 2sin(t))");
    let r = std::f64::consts::SQRT_2;
    cross_at(&circle, &graph("y = x"), XY, &[(-r, -r), (r, r)]);
    let h = 3.0_f64.sqrt();
    cross_at(&circle, &graph("x = 1"), XY, &[(1.0, -h), (1.0, h)]);
    // a touch counts (on the circle that point is its max y, and keeps that mark)
    let touch = crossings(&graph("y = 2"), &circle, XY);
    assert!(touch.len() == 1 && near(touch[0].0, 0.0) && near(touch[0].1, 2.0), "{touch:?}");
    assert!(crossings(&circle, &graph("y = 2"), XY).is_empty());
    cross_at(&circle, &graph("y = 5"), XY, &[]);
}

#[test]
fn parametric_curves_cross_each_other() {
    let circle = path("(2cos(t), 2sin(t))");
    let h = 3.0_f64.sqrt();
    cross_at(&circle, &path("(2 + 2cos(t), 2sin(t))"), XY, &[(1.0, -h), (1.0, h)]);
    cross_at(&circle, &path("(t, 1) for t from -5 to 5"), XY, &[(-h, 1.0), (h, 1.0)]);
    // the same circle, however it is walked: nothing to mark
    cross_at(&circle, &path("(2cos(t), 2sin(t))"), XY, &[]);
    cross_at(&circle, &path("(2cos(t + 0.3), 2sin(t + 0.3))"), XY, &[]);
    cross_at(&circle, &path("(2cos(t), -2sin(t))"), XY, &[]);
    // the chord across a pole is not a crossing
    cross_at(
        &path("(t, 1/t) for t from -5 to 5"),
        &path("(t, 0.1t) for t from -5 to 5"),
        XY,
        &[(-10.0_f64.sqrt(), -10.0_f64.sqrt() / 10.0), (10.0_f64.sqrt(), 10.0_f64.sqrt() / 10.0)],
    );
}

#[test]
fn crossings_with_each_other_curve_are_capped() {
    let circle = path("(4cos(t), 4sin(t))");
    let marks = focus_marks(&circle, [&graph("y = sin(20x)")], XY, H, V);
    assert!(marked(&marks, MarkKind::Crossing).len() <= MAX_MARKS_PER_KIND);
}
