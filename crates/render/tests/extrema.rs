//! Constrained extrema drawn (docs/design/constrained-extrema.md): the constraint curve on
//! the surface in 3D and flat in the plane, a dot and a word per point.

use document::{Plane, Plot};
use mathcore::{Definitions, parse_equation};
use render::{DEFAULT_BOUNDS, Label, Place, Region, Shape, plot_mesh};

const COLOR: [f32; 3] = [1.0, 0.5, 0.0];

fn extrema(f: &str, constraint: &str) -> Plot {
    Plot::extrema(&parse_equation(f).unwrap(), constraint, &Definitions::default(), COLOR).unwrap()
}

fn words(labels: &[Label]) -> Vec<String> {
    labels.iter().filter(|l| l.place == Place::AboveLeft).map(|l| l.text.clone()).collect()
}

#[test]
fn in_3d_the_curve_lies_on_the_surface_and_the_dots_are_labelled() {
    let plot = extrema("z = x + y", "x^2 + y^2 = 1");
    let mesh = plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    let Shape::Lines(vertices) = &mesh.shape else { panic!("lines") };
    assert!(vertices.len() > 100);
    for v in vertices {
        let [x, y, z] = v.position;
        assert!(((x * x + y * y).sqrt() - 1.0).abs() < 0.05);
        assert!((z - (x + y)).abs() < 1e-4, "on the plane z = x + y");
    }
    assert_eq!(words(&mesh.labels), ["min", "max"]);
    let dot = mesh.labels.iter().find(|l| l.place == Place::Dot && l.anchor[0] > 0.0).unwrap();
    assert!((dot.anchor[2] - 2.0f64.sqrt()).abs() < 1e-8);
    assert_eq!(mesh.note, None);
}

#[test]
fn in_the_plane_everything_is_flat_and_a_missing_curve_says_so() {
    let plot = extrema("z = x + y", "x^2 + y^2 = 1");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    let Shape::Lines(vertices) = &mesh.shape else { panic!("lines") };
    assert!(vertices.iter().all(|v| v.position[2] == 0.0));
    assert!(mesh.labels.iter().all(|l| l.anchor[2] == 0.0));
    let xz = Region::Plane { plane: Plane::Xz, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    assert!(plot_mesh(&plot, xz).is_none());
    let none = extrema("z = x + y", "x^2 + y^2 = -1");
    let mesh = plot_mesh(&none, xy).expect("a mesh with a note");
    assert!(mesh.note.as_deref().is_some_and(|n| n.starts_with("no extrema found on x^2 + y^2 = -1")));
}

#[test]
fn exact_points_inside_the_window_are_drawn_families_enumerated() {
    // y on y + sin x = 0: extrema at x = π/2 + π·m, an exact family, drawn where in view
    let plot = extrema("z = y + 0*x", "y + sin(x) = 0");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-5.0, 5.0), v_range: (-2.0, 2.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    let mut dots: Vec<[f64; 3]> =
        mesh.labels.iter().filter(|l| l.place == Place::Dot).map(|l| l.anchor).collect();
    dots.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(dots.len(), 4, "m = -2 … 1: {dots:?}");
    let half = std::f64::consts::FRAC_PI_2;
    for (m, dot) in (-2..=1).zip(&dots) {
        assert!((dot[0] - (half + std::f64::consts::PI * f64::from(m))).abs() < 1e-12, "{dots:?}");
        assert!((dot[1] + dot[0].sin()).abs() < 1e-12);
    }
    assert_eq!(words(&mesh.labels), ["min", "max", "min", "max"]);
    assert_eq!(mesh.note, None);
    // nothing in this window: the note says so, without "approximate" (the answer is exact)
    let away = Region::Plane { plane: Plane::Xy, h_range: (0.0, 1.0), v_range: (5.0, 6.0) };
    let note = plot_mesh(&plot, away).unwrap().note.unwrap();
    assert!(
        note.starts_with("no extrema found on y + sin(x) = 0") && !note.contains("approximate"),
        "{note}"
    );
}

#[test]
fn a_constraint_with_no_exact_method_is_searched_and_marked_approximate() {
    let plot = extrema("z = x + y", "sin(x) + sin(y) = 5");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let note = plot_mesh(&plot, xy).unwrap().note.unwrap();
    assert!(note.ends_with("approximate"), "{note}");
}

#[test]
fn a_cusp_is_labelled_singular() {
    let plot = extrema("z = x + y", "y^2 = x^3");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    assert!(words(&mesh.labels).contains(&"singular".to_string()));
}

#[test]
fn extrema_take_guards_and_search_inside_them() {
    // R3d5 (the user's answer (D)): an extrema line can be guarded, and its guards bound the
    // search and the curve drawn; the half x ≥ 0 keeps the max at (√½, √½) only
    let guards =
        mathcore::parse_restrictions("{0 <= x <= 2}{-2 <= y <= 2}", &Definitions::default()).unwrap();
    let plot = extrema("z = x + y", "x^2 + y^2 = 1").with_restriction(guards).expect("extrema take guards");
    let mesh = plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).expect("a mesh");
    assert_eq!(words(&mesh.labels), ["max"]);
    let Shape::Lines(vertices) = &mesh.shape else { panic!("lines") };
    assert!(
        !vertices.is_empty() && vertices.iter().all(|v| v.position[0] >= -1e-6),
        "the curve's right half"
    );
}
