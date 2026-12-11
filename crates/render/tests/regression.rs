//! Regression tests for the drawing decisions: vertex counts of meshes (where curves break
//! at asymptotes and undefined points, which surface triangles are dropped, how many contour
//! segments are traced, where grid lines fall) and the hover readout's text.
//!
//! These began as a comparison with the old Python version, retired on 2026-12-04
//! (docs/design/organization.md, O8i). The numbers now hold what Rust draws today; a change
//! to them is a decision, not an accident.

use document::{Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{DEFAULT_BOUNDS, Place, Region, grid_mesh, plot_mesh};

/// A mesh's vertices: a 2D contour's are its level lines (the filled bands: `band_vertex_counts`).
fn vertex_count(plot: &Plot, region: Region) -> usize {
    let flat_contour =
        matches!(plot.kind(), PlotKind::Contour { .. }) && matches!(region, Region::Plane { .. });
    let mesh = if flat_contour { render::contour_lines_mesh(plot, region) } else { plot_mesh(plot, region) };
    mesh.map_or(0, |mesh| mesh.vertex_count())
}

/// The filled bands of 2D contours: triangles cut from the 120 x 120 grid (decided 2026-12-05,
/// view-2d.md, "Filled contours as built").
#[test]
fn band_vertex_counts() {
    let cases = [
        ("z = x*y", Plane::Xy, (-3.0, 3.0), (-2.0, 2.0), 99390),
        ("x = y*z", Plane::Yz, (-4.0, 4.0), (-3.0, 3.0), 99390),
    ];
    for (text, plane, h_range, v_range, expected) in cases {
        let eq = parse_equation(text).unwrap();
        let plot = Plot::new(eq, [1.0, 0.0, 0.0], PlotKind::Contour { interval: None, bold: None }).unwrap();
        let mesh = plot_mesh(&plot, Region::Plane { plane, h_range, v_range }).expect("bands");
        assert_eq!(mesh.vertex_count(), expected, "{text}");
    }
}

#[test]
fn plot_mesh_vertex_counts() {
    let in_plane = |plane, h, v| Region::Plane { plane, h_range: h, v_range: v };
    let cases = [
        ("graph", "y = x^2", Region::ThreeD(DEFAULT_BOUNDS), 998),
        ("graph", "tan(x)", in_plane(Plane::Xy, (-30.0, 30.0), (-25.0, 25.0)), 958),
        ("graph", "1/x", in_plane(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0)), 996),
        ("graph", "sqrt(x)", Region::ThreeD(DEFAULT_BOUNDS), 498),
        ("graph", "y = 1/sin(x)", in_plane(Plane::Xy, (-20.0, 20.0), (-5.0, 5.0)), 972),
        ("graph", "x = y^2", in_plane(Plane::Xy, (-5.0, 5.0), (-2.0, 2.0)), 998),
        ("graph", "z = sin(x)*cos(y)", Region::ThreeD(DEFAULT_BOUNDS), 58806),
        ("graph", "z = sqrt(x*y)", Region::ThreeD(DEFAULT_BOUNDS), 28812),
        ("graph", "z = log(x^2 - y^2)", Region::ThreeD(DEFAULT_BOUNDS), 28017),
        // levels are picked from all the values (0..200); a box that tall picks the levels
        // the cases were first made with (the default box, z within ±10, picks 1..9 instead)
        ("contour", "z = x^2 + y^2", Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]), 4752),
        ("contour", "z = sin(x)*cos(y)", Region::ThreeD(DEFAULT_BOUNDS), 18734),
        ("contour", "z = x*y", in_plane(Plane::Xy, (-3.0, 3.0), (-2.0, 2.0)), 2836),
        ("contour", "x = y*z", in_plane(Plane::Yz, (-4.0, 4.0), (-3.0, 3.0)), 2836),
    ];
    for (kind, text, region, expected_count) in cases {
        let eq = parse_equation(text).unwrap();
        let color = [1.0, 0.0, 0.0];
        let plot = match kind {
            "graph" => Plot::graph(eq, color).unwrap(),
            _ => Plot::new(eq, color, PlotKind::Contour { interval: None, bold: None }).unwrap(),
        };
        assert_eq!(vertex_count(&plot, region), expected_count, "{kind} {text}");
    }
}

#[test]
fn grid_vertex_counts_and_labels() {
    // The three-level grey graph paper (docs/design/view-2d.md, 2026-12-04): 404, 562 and
    // 380 vertices.
    // (plane, h range, v range, vertices, h labels: count, first, last, v labels: count, first, last)
    let cases = [
        (Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), 404, (20, -10.0, 10.0), (21, -10.0, 10.0)),
        (Plane::Xz, (-3.3, 7.1), (0.2, 0.9), 562, (3, -2.5, 5.0), (8, 0.2, 0.9)),
        (Plane::Yz, (-1000.0, 2500.0), (-50.0, 50.0), 380, (3, -1000.0, 2000.0), (21, -50.0, 50.0)),
    ];
    for (plane, h, v, vertices, h_labels, v_labels) in cases {
        let mesh = grid_mesh(plane, h, v, (600.0, 600.0));
        assert_eq!(mesh.vertex_count(), vertices, "{plane:?}");
        let (h_axis, v_axis, _) = plane.axes();
        let values = |place, axis: mathcore::Axis| -> Vec<f64> {
            mesh.labels.iter().filter(|l| l.place == place).map(|l| l.anchor[axis.index()]).collect()
        };
        let (h_values, v_values) = (values(Place::AxisH, h_axis), values(Place::AxisV, v_axis));
        for (actual, (count, first, last)) in [(&h_values, h_labels), (&v_values, v_labels)] {
            assert_eq!(actual.len(), count, "{plane:?}: {actual:?}");
            assert!((actual[0] - first).abs() < 1e-9 && (actual[count - 1] - last).abs() < 1e-9, "{plane:?}");
        }
    }
}

/// The hover readout: the rounding of the cursor, significant digits, "undefined", and dot
/// positions. `regression/readout_expected.txt` holds one line per case below, its entries
/// separated by " | "; an entry is "text" or "text @(h, v)" for a dot. The integral's
/// entry at x = 1234 is exact (C3): sin(1234) = 0.60193, as the `1000sin(x)` plot says.
#[test]
#[expect(clippy::approx_constant, reason = "a cursor just off -π")]
fn readout_text_and_dots() {
    let color = [1.0, 0.0, 0.0];
    let mut plots: Vec<Plot> = [
        "y = x^2",
        "x = y^2",
        "y = 1/x",
        "z = x/y",
        "y = integrate(cos(t), t, 0, x)",
        "x = y - 10z",
        "y = 1000sin(x)",
        "y = 3",
    ]
    .iter()
    .map(|t| Plot::graph(parse_equation(t).unwrap(), color).unwrap())
    .collect();
    plots.push(
        Plot::new(
            parse_equation("z = x^2 + y^2").unwrap(),
            color,
            PlotKind::Contour { interval: None, bold: None },
        )
        .unwrap(),
    );
    let cases = [
        (Plane::Xy, (1.23456, -0.5), 0.01),
        (Plane::Xy, (0.0, 0.0), 1.0),
        (Plane::Yz, (1.0, 3.0), 1.0),
        (Plane::Xz, (2.5, -1.5), 0.001),
        (Plane::Xy, (1234.5, -0.4), 5.0),
        (Plane::Xy, (-3.14159, 2.0), 1e-5),
        (Plane::Xy, (0.30000000000000004, 1e-7), 0.1),
        (Plane::Yz, (-0.04, 7.777777), 0.003),
    ];
    let expected: Vec<&str> = include_str!("regression/readout_expected.txt").lines().collect();
    assert_eq!(expected.len(), cases.len());

    for ((plane, point, step), expected_line) in cases.into_iter().zip(expected) {
        let rust = render::readout(&plots, plane, point, step);
        let entries: Vec<&str> = expected_line.split(" | ").collect();
        assert_eq!(rust.len(), entries.len(), "{expected_line}");
        for (line, entry) in rust.iter().zip(entries) {
            // "text" or "text @(h, v)"
            let (text, marker) = match entry.rsplit_once(" @(") {
                Some((text, rest)) => {
                    let (h, v) = rest.trim_end_matches(')').split_once(", ").expect("@(h, v)");
                    (text, Some((h.parse::<f64>().unwrap(), v.parse::<f64>().unwrap())))
                }
                None => (entry, None),
            };
            assert_eq!(line.text, text);
            match (line.marker, marker) {
                (None, None) => {}
                (Some((rh, rv)), Some((eh, ev))) => {
                    let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 + 1e-9 * b.abs();
                    assert!(
                        close(rh, eh) && close(rv, ev),
                        "{}: dot at ({rh}, {rv}) vs ({eh}, {ev})",
                        line.text
                    );
                }
                (r, e) => panic!("{}: dot {r:?} vs {e:?}", line.text),
            }
        }
    }
}
