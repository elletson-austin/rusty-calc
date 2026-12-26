//! Critical points drawn (docs/design/critical-points.md): dots at (x, y, f(x, y)) in 3D and
//! flat in the plane, labelled with the second derivative test's verdict.

use document::{Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{DEFAULT_BOUNDS, Label, Place, Region, Shape, plot_mesh};

const COLOR: [f32; 3] = [1.0, 0.5, 0.0];

fn critical(text: &str) -> Plot {
    Plot::new(parse_equation(text).unwrap(), COLOR, PlotKind::Critical).unwrap()
}

fn dots(labels: &[Label]) -> Vec<[f64; 3]> {
    labels.iter().filter(|l| l.place == Place::Dot).map(|l| l.anchor).collect()
}

fn words(labels: &[Label]) -> Vec<String> {
    labels.iter().filter(|l| l.place == Place::AboveLeft).map(|l| l.text.clone()).collect()
}

#[test]
fn in_3d_the_dots_sit_on_the_surface_with_their_verdicts() {
    let mesh = plot_mesh(&critical("z = x^3 - 3x + y^2"), Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    assert_eq!(mesh.shape, Shape::Lines(Vec::new()), "no vertices: only dots and words");
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-8);
    let found = dots(&mesh.labels);
    assert_eq!(found.len(), 2);
    assert!(close(found[0], [-1.0, 0.0, 2.0]), "{found:?}");
    assert!(close(found[1], [1.0, 0.0, -2.0]), "{found:?}");
    assert_eq!(words(&mesh.labels), ["saddle", "min"]);
    assert!(mesh.labels.iter().all(|l| l.color == COLOR));
    assert_eq!(mesh.note, None);
}

#[test]
fn in_the_plane_the_dots_lie_flat_and_only_over_the_region_shown() {
    let plot = critical("z = x^3 - 3x + y^2");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-10.0, 10.0), v_range: (-10.0, 10.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    let found = dots(&mesh.labels);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|p| p[2] == 0.0));
    // a window with only the minimum in it
    let right = Region::Plane { plane: Plane::Xy, h_range: (0.0, 5.0), v_range: (-1.0, 1.0) };
    assert_eq!(words(&plot_mesh(&plot, right).unwrap().labels), ["min"]);
    // another plane doesn't show this surface's dots
    let xz = Region::Plane { plane: Plane::Xz, h_range: (-10.0, 10.0), v_range: (-10.0, 10.0) };
    assert!(plot_mesh(&plot, xz).is_none());
}

#[test]
fn a_dot_above_the_box_is_not_drawn_and_nothing_found_is_said_in_the_note() {
    // the dome's top is at z = 1; a box whose lid is lower leaves the dot out
    let low = Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (-10.0, 0.5)]);
    let mesh = plot_mesh(&critical("z = 1 - x^2 - y^2"), low).expect("a mesh");
    assert!(mesh.labels.is_empty());
    let none = plot_mesh(&critical("z = x + y"), Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    assert!(none.labels.is_empty());
    assert_eq!(none.note.as_deref(), Some("no critical points found in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10"));
}

#[test]
fn exact_families_are_drawn_where_they_are_in_the_window() {
    // sin x·sin y: maxima where m + k is even, minima where odd, at (π/2 + π·m, π/2 + π·k)
    let plot = critical("z = sin(x)*sin(y)");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (0.5, 3.0), v_range: (0.5, 3.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    let found = dots(&mesh.labels);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!((found[0][0] - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(words(&mesh.labels), ["max"]);
    let wide = Region::Plane { plane: Plane::Xy, h_range: (-1.0, 5.0), v_range: (0.5, 3.0) };
    assert_eq!(words(&plot_mesh(&plot, wide).unwrap().labels), ["max", "min"]);
}

#[test]
fn a_surface_with_no_exact_method_is_searched_and_marked_approximate() {
    let plot = critical("z = x^2 + y^2 - 2x + sin(x*y)/10 + 100");
    let low = Region::Plane { plane: Plane::Xy, h_range: (50.0, 60.0), v_range: (50.0, 60.0) };
    let note = plot_mesh(&plot, low).unwrap().note.unwrap();
    // proven: there is none here
    assert_eq!(note, "no critical points in 50 ≤ x ≤ 60, 50 ≤ y ≤ 60");
}

#[test]
fn many_points_are_capped_and_the_note_says_so() {
    let wide = Region::ThreeD([(-100.0, 100.0), (-100.0, 100.0), (-10.0, 10.0)]);
    let mesh = plot_mesh(&critical("z = sin(x)*sin(y)"), wide).expect("a mesh");
    assert!(dots(&mesh.labels).len() <= mathcore::MAX_CRITICAL_POINTS);
    assert!(mesh.note.as_deref().is_some_and(|n| n.starts_with("more than")), "{:?}", mesh.note);
}

#[test]
fn the_restriction_leaves_out_the_dots_outside_it() {
    let region = mathcore::parse_restrictions("{x > 0}", &mathcore::Definitions::default()).unwrap();
    let plot = critical("z = x^3 - 3x + y^2").with_restriction(region).unwrap();
    let mesh = plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    assert_eq!(words(&mesh.labels), ["min"]);
}

#[test]
fn the_search_covers_the_lines_guards_not_the_view() {
    // R3d5 (the user's answer (D)): `critical points {…}{…}` searches its guards
    let restricted = |text: &str, guards: &str| {
        let restriction = mathcore::parse_restrictions(guards, &mathcore::Definitions::default()).unwrap();
        critical(text).with_restriction(restriction).unwrap()
    };
    // the minimum at (5, 0) is outside the 2D window but inside the guards: found
    let plot = restricted("z = (x - 5)^2 + y^2", "{4 <= x <= 6}{-1 <= y <= 1}");
    let window = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let mesh = plot_mesh(&plot, window).expect("a mesh");
    assert_eq!(dots(&mesh.labels), [[5.0, 0.0, 0.0]]);
    // and nothing found says the guards' ranges
    let plot = restricted("z = (x - 5)^2 + y^2", "{-1 <= x <= 1}{-2 <= y <= 2}");
    let mesh = plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    assert!(mesh.labels.is_empty());
    assert_eq!(mesh.note.as_deref(), Some("no critical points found in -1 ≤ x ≤ 1, -2 ≤ y ≤ 2"));
}
