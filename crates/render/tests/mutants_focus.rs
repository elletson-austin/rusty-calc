//! Hover focus: the distances, ties, caps and edges that `focus.rs` promises (O8j).

use document::{ObjectId, Plane, Plot};
use mathcore::{Definitions, parse_equation, parse_ode_with, parse_parametric_with, parse_solution_with};
use render::focus::{
    LevelLines, Mark, MarkKind, contour_under_cursor, curve_under_cursor, focus_marks,
};

const XY: Plane = Plane::Xy;
const H: (f64, f64) = (-5.0, 5.0);
const V: (f64, f64) = (-6.0, 6.0);

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), [1.0, 0.0, 0.0]).unwrap()
}

fn path(text: &str) -> Plot {
    let curve = parse_parametric_with(text, &Definitions::default()).expect(text);
    Plot::parametric(curve, [1.0, 0.0, 0.0]).unwrap()
}

fn solution(system: &str, from: &str) -> Plot {
    let defs = Definitions::default();
    let system = parse_ode_with(system, &defs).unwrap();
    Plot::solution(parse_solution_with(&system, from, &defs).unwrap(), [1.0, 0.0, 0.0]).unwrap()
}

/// Two ids, in order.
fn ids() -> (ObjectId, ObjectId) {
    let mut doc = document::Document::default();
    for text in ["y = x", "y = 2x"] {
        doc = document::actions::add_plot(&doc, text, None).doc;
    }
    let ids: Vec<ObjectId> = doc.plots().map(|(id, _)| id).collect();
    (ids[0], ids[1])
}

/// The distance in points from the cursor to a segment, found by ternary search on the
/// (convex) distance along it.
fn oracle(a: (f64, f64), b: (f64, f64), cursor: (f64, f64), pixel: (f64, f64)) -> f64 {
    let at = |s: f64| {
        let x = a.0 + s * (b.0 - a.0);
        let y = a.1 + s * (b.1 - a.1);
        ((x - cursor.0) / pixel.0).hypot((y - cursor.1) / pixel.1)
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..200 {
        let third = (hi - lo) / 3.0;
        if at(lo + third) < at(hi - third) {
            hi -= third;
        } else {
            lo += third;
        }
    }
    at(lo)
}

#[test]
fn a_segment_is_reached_within_eight_points_of_its_nearest_point() {
    let segments = [
        [(1.0, 2.0), (3.0, 3.0)],
        [(3.0, 3.0), (1.0, 2.0)],
        [(-2.0, 1.0), (-1.5, -2.0)],
        [(0.5, 0.5), (0.5, 0.5)],
        [(2.0, -1.0), (4.0, -1.0)],
        [(2.0, -3.0), (2.0, -1.0)],
    ];
    let pixel = (0.03, 0.07);
    let id = ids().0;
    let (mut hits, mut misses) = (0, 0);
    for segment in segments {
        let lines: LevelLines = vec![(1.0, vec![segment])];
        for i in -60..=60 {
            for j in -60..=60 {
                let cursor = (f64::from(i) * 0.083, f64::from(j) * 0.079);
                let distance = oracle(segment[0], segment[1], cursor, pixel);
                // not at the very edge, where rounding decides
                if (distance - 8.0).abs() < 1e-6 {
                    continue;
                }
                let found = contour_under_cursor([(id, &lines)], cursor, pixel).is_some();
                assert_eq!(found, distance <= 8.0, "{segment:?} from {cursor:?}: {distance}");
                if found {
                    hits += 1;
                } else {
                    misses += 1;
                }
            }
        }
    }
    assert!(hits > 100 && misses > 100);
}

#[test]
fn the_nearest_level_line_wins_and_the_first_of_two_as_near() {
    let (first, second) = ids();
    let pixel = (0.1, 0.1);
    let near: LevelLines = vec![(1.0, vec![[(0.0, 0.1), (1.0, 0.1)]])];
    let far: LevelLines = vec![(2.0, vec![[(0.0, 0.5), (1.0, 0.5)]])];
    let cursor = (0.5, 0.0);
    for (a, b, found) in [(&near, &far, (first, 1.0)), (&far, &near, (second, 1.0))] {
        assert_eq!(contour_under_cursor([(first, a), (second, b)], cursor, pixel), Some(found));
    }
    assert_eq!(contour_under_cursor([(first, &near), (second, &near)], cursor, pixel), Some((first, 1.0)));
}

#[test]
fn the_nearest_curve_wins_and_the_first_of_two_as_near() {
    let (first, second) = ids();
    let pixel = (0.1, 0.1);
    let cursor = (0.5, 0.0);
    // a graph, a parametric curve and an ODE solution, each near and far
    let pairs = [
        (graph("y = 0.1"), graph("y = 0.5")),
        (path("(t, 0.1) for t from 0 to 1"), path("(t, 0.5) for t from 0 to 1")),
        (solution("y' = 0", "(0, 0.1)"), solution("y' = 0", "(0, 0.5)")),
    ];
    for (near, far) in &pairs {
        let found = |a: &Plot, b: &Plot| curve_under_cursor([(first, a), (second, b)], XY, cursor, pixel);
        assert_eq!(found(near, far), Some(first), "{}", near.label());
        assert_eq!(found(far, near), Some(second), "{}", near.label());
        assert_eq!(found(near, near), Some(first), "{}", near.label());
    }
}

#[test]
fn a_sloped_graph_is_reached_by_its_perpendicular_distance_in_points() {
    let id = ids().0;
    let (along, across) = (0.02, 0.05);
    // y = 3x: a slope of 3 world units is 3 * 0.02 / 0.05 = 1.2 in points
    let off = |points: f64| points * across * (1.0 + 1.2_f64 * 1.2).sqrt();
    let steep = graph("y = 3x");
    let sideways = graph("x = 3y");
    for (points, found) in [(7.9, Some(id)), (8.1, None)] {
        for sign in [1.0, -1.0] {
            let cursor = (1.0, 3.0 + sign * off(points));
            assert_eq!(curve_under_cursor([(id, &steep)], XY, cursor, (along, across)), found, "{points}");
            // the same with the axes the other way round
            let cursor = (cursor.1, cursor.0);
            assert_eq!(curve_under_cursor([(id, &sideways)], XY, cursor, (across, along)), found, "{points}");
        }
    }
}

#[test]
fn a_parametric_curve_is_sampled_over_its_whole_range_and_no_further() {
    let id = ids().0;
    let line = path("(t, 0) for t from 1 to 3");
    let at = |x: f64| curve_under_cursor([(id, &line)], XY, (x, 0.0), (0.02, 0.02));
    assert_eq!(at(1.0), Some(id));
    assert_eq!(at(3.0), Some(id));
    assert_eq!(at(0.5), None);
    assert_eq!(at(3.5), None);
}

#[test]
fn restricted_and_costly_curves_are_left_alone() {
    let id = ids().0;
    let pixel = (0.05, 0.05);
    let costly = "sum(sin(k x)/k^2, k, 1, 5000)";
    let mut doc = document::Document::default();
    for text in [
        "y = 1 for x > 0".to_string(),
        "(t, 2) for t from 0 to 3, t > 1".to_string(),
        format!("y = {costly}"),
        format!("(t, {}) for t from -1 to 1", costly.replace('x', "t")),
    ] {
        doc = document::actions::add_plot(&doc, &text, None).doc;
    }
    for (_, plot) in doc.plots() {
        for x in [-0.5, 0.5, 2.0] {
            for y in [0.0, 1.0, 2.0] {
                let found = curve_under_cursor([(id, plot)], XY, (x, y), pixel);
                assert_eq!(found, None, "{} at {x} {y}", plot.label());
            }
        }
        assert!(focus_marks(plot, [], XY, H, V).is_empty(), "{}", plot.label());
    }
}

fn of(marks: &[Mark], kind: MarkKind) -> Vec<(f64, f64)> {
    marks.iter().filter(|m| m.kind == kind).map(|m| m.point).collect()
}

fn extrema(marks: &[Mark], axis: &str) -> usize {
    let (max, min) = (format!("max {axis}"), format!("min {axis}"));
    marks.iter().filter(|m| m.label.starts_with(&max) || m.label.starts_with(&min)).count()
}

#[test]
fn extrema_of_a_graph_over_an_uneven_range() {
    use std::f64::consts::PI;
    let marks = focus_marks(&graph("y = sin(x)"), [], XY, (1.0, 9.0), V);
    let maxima = of(&marks, MarkKind::Maximum);
    let minima = of(&marks, MarkKind::Minimum);
    assert_eq!((maxima.len(), minima.len()), (2, 1), "{marks:?}");
    assert!((maxima[0].0 - PI / 2.0).abs() < 1e-6 && (maxima[1].0 - 2.5 * PI).abs() < 1e-6);
    assert!((minima[0].0 - 1.5 * PI).abs() < 1e-6 && (minima[0].1 + 1.0).abs() < 1e-6);
}

#[test]
fn a_plateau_is_not_an_extremum() {
    for text in ["y = floor(x)", "y = max(x, 1)", "y = sign(x)", "y = min((x - 1)^3, 0)"] {
        let marks = focus_marks(&graph(text), [], XY, H, V);
        assert!(of(&marks, MarkKind::Maximum).is_empty(), "{text}: {marks:?}");
        assert!(of(&marks, MarkKind::Minimum).is_empty(), "{text}: {marks:?}");
    }
}

#[test]
fn each_kind_of_mark_stops_at_eight() {
    let sine = graph("y = sin(x)");
    let marks = focus_marks(&sine, [&graph("y = 0.5")], XY, (-30.0, 30.0), V);
    assert_eq!(of(&marks, MarkKind::Zero).len(), 8);
    assert_eq!(of(&marks, MarkKind::Maximum).len() + of(&marks, MarkKind::Minimum).len(), 8);
    assert_eq!(of(&marks, MarkKind::Crossing).len(), 8);
    // per component of a parametric curve, and per axis for its zeros
    let knot = path("(3cos(11t), 2sin(13t))");
    let marks = focus_marks(&knot, [], XY, H, V);
    assert_eq!(extrema(&marks, "x"), 8, "{marks:?}");
    assert_eq!(extrema(&marks, "y"), 8, "{marks:?}");
    assert!(of(&marks, MarkKind::Zero).len() <= 16);
}

#[test]
fn a_point_is_marked_once_however_large_its_coordinates() {
    // each extreme of these circles is also on an axis: four marks, not eight
    for text in ["(3cos(t), 3sin(t))", "(300cos(t), 300sin(t))"] {
        let marks = focus_marks(&path(text), [], XY, (-400.0, 400.0), (-400.0, 400.0));
        assert_eq!(marks.len(), 4, "{text}: {marks:?}");
    }
}

#[test]
fn a_closed_curve_is_marked_at_its_seam_and_an_open_one_is_not() {
    use std::f64::consts::PI;
    // the seam at (1, 0), with a range that doesn't start at 0
    let shifted = format!("(cos(t - 1), sin(t - 1)) for t from 1 to {}", 1.0 + 2.0 * PI);
    let marks = focus_marks(&path(&shifted), [], XY, H, V);
    assert!(marks.iter().any(|m| m.label == "max x (1, 0)"), "{marks:?}");
    assert_eq!(marks.len(), 4, "{marks:?}");
    // open arcs that start at an x (or a y) extreme: their ends are no extrema
    for (text, label) in [
        ("(cos(t), sin(t)) for t from 0 to 3.141592653589793", "max x (1, 0)"),
        ("(sin(t), cos(t)) for t from 0 to 3.141592653589793", "max y (0, 1)"),
        ("(cos(t), sin(t)) for t from 0 to 5.8", "max x (1, 0)"),
        ("(sin(t), cos(t)) for t from 0 to 5.8", "max y (0, 1)"),
    ] {
        let marks = focus_marks(&path(text), [], XY, H, V);
        assert!(marks.iter().all(|m| m.label != label), "{text}: {marks:?}");
    }
}
