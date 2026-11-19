//! Vertex counts match the Python version, so both make the same drawing decisions:
//! where curves break at asymptotes and undefined points, which surface triangles are
//! dropped, how many contour segments are traced, and where grid lines fall.
//!
//! The expected numbers come from running the Python version's `plot_mesh` and
//! `grid_mesh` on the same plots (a Python mesh's row is one vertex).

use document::{Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{Mesh, Region, grid_mesh, plot_mesh};

fn vertex_count(plot: &Plot, region: Region) -> usize {
    match plot_mesh(plot, region) {
        None => 0,
        Some(Mesh::Lines(v)) => v.len(),
        Some(Mesh::Triangles(v)) => v.len(),
    }
}

#[test]
fn plot_meshes_match_the_python_version() {
    let in_plane = |plane, h, v| Region::Plane { plane, h_range: h, v_range: v };
    let cases = [
        ("graph", "y = x^2", Region::ThreeD, 998),
        ("graph", "tan(x)", in_plane(Plane::Xy, (-30.0, 30.0), (-25.0, 25.0)), 958),
        ("graph", "1/x", in_plane(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0)), 996),
        ("graph", "sqrt(x)", Region::ThreeD, 498),
        ("graph", "y = 1/sin(x)", in_plane(Plane::Xy, (-20.0, 20.0), (-5.0, 5.0)), 972),
        ("graph", "x = y^2", in_plane(Plane::Xy, (-5.0, 5.0), (-2.0, 2.0)), 998),
        ("graph", "z = sin(x)*cos(y)", Region::ThreeD, 58806),
        ("graph", "z = sqrt(x*y)", Region::ThreeD, 28812),
        ("graph", "z = log(x^2 - y^2)", Region::ThreeD, 28017),
        ("contour", "z = x^2 + y^2", Region::ThreeD, 4752),
        ("contour", "z = sin(x)*cos(y)", Region::ThreeD, 18734),
        ("contour", "z = x*y", in_plane(Plane::Xy, (-3.0, 3.0), (-2.0, 2.0)), 2836),
        ("contour", "x = y*z", in_plane(Plane::Yz, (-4.0, 4.0), (-3.0, 3.0)), 2836),
    ];
    for (kind, text, region, python_count) in cases {
        let eq = parse_equation(text).unwrap();
        let color = [1.0, 0.0, 0.0];
        let plot = match kind {
            "graph" => Plot::graph(eq, color),
            _ => Plot::new(eq, color, PlotKind::Contour { interval: None }).unwrap(),
        };
        assert_eq!(vertex_count(&plot, region), python_count, "{kind} {text}");
    }
}

#[test]
fn grids_match_the_python_version() {
    // (plane, h range, v range, vertices, h labels: count, first, last, v labels: count, first, last)
    let cases = [
        (Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), 44, (3, -10.0, 10.0), (3, -10.0, 10.0)),
        (Plane::Xz, (-3.3, 7.1), (0.2, 0.9), 448, (42, -3.25, 7.0), (3, 0.25, 0.75)),
        (Plane::Yz, (-1000.0, 2500.0), (-50.0, 50.0), 724, (71, -1000.0, 2500.0), (3, -50.0, 50.0)),
    ];
    for (plane, h, v, vertices, h_labels, v_labels) in cases {
        let (mesh, labels) = grid_mesh(plane, h, v, 5);
        assert_eq!(mesh.len(), vertices, "{plane:?}");
        for (actual, (count, first, last)) in [(&labels.h, h_labels), (&labels.v, v_labels)] {
            assert_eq!(actual.len(), count, "{plane:?}");
            assert!((actual[0] - first).abs() < 1e-9 && (actual[count - 1] - last).abs() < 1e-9, "{plane:?}");
        }
    }
}
