//! Vertex counts match the Python version, so both make the same drawing decisions:
//! where curves break at asymptotes and undefined points, which surface triangles are
//! dropped, how many contour segments are traced, and where grid lines fall.
//!
//! The expected numbers come from running the Python version's `plot_mesh` and
//! `grid_mesh` on the same plots (a Python mesh's row is one vertex).

use document::{Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{DEFAULT_BOUNDS, Place, Region, grid_mesh, plot_mesh};

fn vertex_count(plot: &Plot, region: Region) -> usize {
    plot_mesh(plot, region).map_or(0, |mesh| mesh.vertex_count())
}

#[test]
fn plot_meshes_match_the_python_version() {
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
        // Python picked levels from all the values (0..200); a box that tall picks the same
        // ones (the default box, z within ±10, picks levels 1..9 instead)
        ("contour", "z = x^2 + y^2", Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]), 4752),
        ("contour", "z = sin(x)*cos(y)", Region::ThreeD(DEFAULT_BOUNDS), 18734),
        ("contour", "z = x*y", in_plane(Plane::Xy, (-3.0, 3.0), (-2.0, 2.0)), 2836),
        ("contour", "x = y*z", in_plane(Plane::Yz, (-4.0, 4.0), (-3.0, 3.0)), 2836),
    ];
    for (kind, text, region, python_count) in cases {
        let eq = parse_equation(text).unwrap();
        let color = [1.0, 0.0, 0.0];
        let plot = match kind {
            "graph" => Plot::graph(eq, color).unwrap(),
            _ => Plot::new(eq, color, PlotKind::Contour { interval: None }).unwrap(),
        };
        assert_eq!(vertex_count(&plot, region), python_count, "{kind} {text}");
    }
}

#[test]
fn grids_differ_from_the_python_version_on_purpose() {
    // Python drew one spacing with every 5th line major (44, 448 and 724 vertices; 3, 42 and 71
    // labels). The three-level grey graph paper (docs/design/view-2d.md, 2026-12-04) differs on
    // purpose: these are the Rust numbers (docs/python-differences.md).
    // (plane, h range, v range, vertices, h labels: count, first, last, v labels: count, first, last)
    let cases = [
        (Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), 404, (5, -10.0, 10.0), (5, -10.0, 10.0)),
        (Plane::Xz, (-3.3, 7.1), (0.2, 0.9), 562, (4, -2.5, 5.0), (8, 0.2, 0.9)),
        (Plane::Yz, (-1000.0, 2500.0), (-50.0, 50.0), 380, (4, -1000.0, 2000.0), (5, -50.0, 50.0)),
    ];
    for (plane, h, v, vertices, h_labels, v_labels) in cases {
        let mesh = grid_mesh(plane, h, v);
        assert_eq!(mesh.vertex_count(), vertices, "{plane:?}");
        let (h_axis, v_axis, _) = plane.axes();
        let values = |place, axis: mathcore::Axis| -> Vec<f64> {
            mesh.labels.iter().filter(|l| l.place == place).map(|l| l.anchor[axis.index()]).collect()
        };
        let (h_values, v_values) = (values(Place::BottomEdge, h_axis), values(Place::LeftEdge, v_axis));
        for (actual, (count, first, last)) in [(&h_values, h_labels), (&v_values, v_labels)] {
            assert_eq!(actual.len(), count, "{plane:?}");
            assert!((actual[0] - first).abs() < 1e-9 && (actual[count - 1] - last).abs() < 1e-9, "{plane:?}");
        }
    }
}

/// The hover readout says the same as the Python version: the same rounding of the cursor,
/// significant digits, "undefined", and dot positions. `parity/readout_python.txt` comes from
/// `parity/readout_cases.py`, which uses the same plots and cases as this test.
#[test]
#[expect(clippy::approx_constant, reason = "a cursor just off -π, the same case as the Python side")]
fn readout_matches_the_python_version() {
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
        Plot::new(parse_equation("z = x^2 + y^2").unwrap(), color, PlotKind::Contour { interval: None })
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
    let python: Vec<&str> = include_str!("parity/readout_python.txt").lines().collect();
    assert_eq!(python.len(), cases.len());

    // Where Rust means to differ (docs/python-differences.md): Python's entry, then Rust's.
    // ∫₀ˣ cos t dt is exact now (C3), sin(x): at x = 1234 the 64-point numeric integral
    // over [0, 1234] gave 48.21, but sin(1234) = 0.60193 (the `1000sin(x)` plot says 601.93)
    const KNOWN_DIFFERENCES: [(&str, &str); 1] = [(
        "y = integrate(cos(t), t, 0, x):  y = 48.21 @(1234.0, 48.209640869460785)",
        "y = integrate(cos(t), t, 0, x):  y = 0.60193 @(1234.0, 0.6019276547624974)",
    )];
    for ((plane, point, step), python_line) in cases.into_iter().zip(python) {
        let rust = render::readout(&plots, plane, point, step);
        let entries: Vec<&str> = python_line
            .split(" | ")
            .map(|entry| KNOWN_DIFFERENCES.iter().find(|(p, _)| *p == entry).map_or(entry, |(_, r)| r))
            .collect();
        assert_eq!(rust.len(), entries.len(), "{python_line}");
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
                (Some((rh, rv)), Some((ph, pv))) => {
                    let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 + 1e-9 * b.abs();
                    assert!(
                        close(rh, ph) && close(rv, pv),
                        "{}: dot at ({rh}, {rv}) vs ({ph}, {pv})",
                        line.text
                    );
                }
                (r, p) => panic!("{}: dot {r:?} vs {p:?}", line.text),
            }
        }
    }
}
