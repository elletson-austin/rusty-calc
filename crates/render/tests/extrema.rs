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
fn a_cusp_is_labelled_singular() {
    let plot = extrema("z = x + y", "y^2 = x^3");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let mesh = plot_mesh(&plot, xy).expect("a mesh");
    assert!(words(&mesh.labels).contains(&"singular".to_string()));
}
