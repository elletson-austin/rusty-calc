//! Ported from test_meshes.py. ("Every plot kind has a builder" is now checked by the
//! compiler: `plot_mesh` matches on `PlotKind` exhaustively.)

use document::{Color, Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::meshes::CURVE_SAMPLES;
use render::{LineVertex, Mesh, Region, axes_mesh, grid_mesh, plot_mesh};

const RED: Color = [1.0, 0.0, 0.0];

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), RED).unwrap()
}

fn contour(text: &str, interval: Option<f64>) -> Plot {
    Plot::new(parse_equation(text).unwrap(), RED, PlotKind::Contour { interval }).unwrap()
}

fn plane(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

fn lines(mesh: Option<Mesh>) -> Vec<LineVertex> {
    match mesh {
        Some(Mesh::Lines(vertices)) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn axes_are_colored_x_red_y_green_z_blue() {
    let Mesh::Lines(vertices) = axes_mesh(10.0) else { panic!("axes are lines") };
    assert_eq!(vertices.len(), 6);
    assert_eq!(vertices[1], LineVertex { position: [10.0, 0.0, 0.0], color: [1.0, 0.0, 0.0] });
    assert_eq!(vertices[5], LineVertex { position: [0.0, 0.0, 10.0], color: [0.0, 0.0, 1.0] });
}

#[test]
fn grid_labels_are_major_lines_only() {
    let (_, labels) = grid_mesh(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), 5);
    assert_eq!(labels.h, [-10.0, 0.0, 10.0]); // spacing 2, major every 5th line
}

#[test]
fn grid_lines_span_the_visible_range() {
    let (vertices, _) = grid_mesh(Plane::Xz, (0.0, 4.0), (-1.0, 1.0), 5);
    // xz: horizontal axis x (index 0), vertical axis z (index 2); y stays 0
    assert!(vertices.iter().all(|v| v.position[1] == 0.0));
    assert!(vertices.iter().any(|v| v.position[0] == 4.0));
    assert!(vertices.iter().any(|v| v.position[2] == -1.0));
    assert_eq!(vertices.len() % 2, 0);
}

#[test]
fn curve_vertex_layout() {
    let vertices = lines(plot_mesh(&graph("y = 2x"), Region::ThreeD));
    for v in &vertices {
        assert!(close(v.position[1], 2.0 * v.position[0], 1e-4), "{v:?}");
        assert_eq!(v.color, RED);
    }
}

#[test]
fn curve_in_2d_uses_visible_range() {
    let vertices = lines(plot_mesh(&graph("y = x"), plane(Plane::Xy, (0.0, 100.0), (0.0, 100.0))));
    let xs: Vec<f32> = vertices.iter().map(|v| v.position[0]).collect();
    assert!(close(xs.iter().copied().fold(f32::INFINITY, f32::min), 0.0, 1e-4));
    assert!(close(xs.iter().copied().fold(f32::NEG_INFINITY, f32::max), 100.0, 1e-4));
}

#[test]
fn curve_not_in_plane_is_hidden() {
    let small = ((-1.0, 1.0), (-1.0, 1.0));
    assert_eq!(plot_mesh(&graph("z = x"), plane(Plane::Xy, small.0, small.1)), None);
    assert!(plot_mesh(&graph("z = x"), plane(Plane::Xz, small.0, small.1)).is_some());
}

#[test]
fn sideways_curve_in_plane() {
    // x = y^2 in the xy plane: input y runs along the vertical axis
    let vertices = lines(plot_mesh(&graph("x = y^2"), plane(Plane::Xy, (-5.0, 5.0), (-2.0, 2.0))));
    let lowest = vertices.iter().map(|v| v.position[1]).fold(f32::INFINITY, f32::min);
    assert!(close(lowest, -2.0, 1e-5));
}

#[test]
fn constant_lies_along_the_plane() {
    // yz: the horizontal axis is z
    let vertices = lines(plot_mesh(&graph("y = 3"), plane(Plane::Yz, (-1.0, 1.0), (-5.0, 5.0))));
    assert!(vertices.iter().all(|v| v.position[1] == 3.0));
    let zs: Vec<f32> = vertices.iter().map(|v| v.position[2]).collect();
    let spread = zs.iter().copied().fold(f32::NEG_INFINITY, f32::max)
        - zs.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(close(spread, 2.0, 1e-5));
}

#[test]
fn undefined_points_break_the_curve() {
    let vertices = lines(plot_mesh(&graph("sqrt(x)"), Region::ThreeD));
    assert!(vertices.iter().all(|v| v.position[0] >= 0.0));
}

/// Segments of a line mesh, as (start x, end x).
fn x_spans(vertices: &[LineVertex]) -> Vec<(f32, f32)> {
    vertices.chunks(2).map(|s| (s[0].position[0], s[1].position[0])).collect()
}

#[test]
fn asymptote_jump_is_not_drawn() {
    let vertices = lines(plot_mesh(&graph("1/x"), plane(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0))));
    assert!(!x_spans(&vertices).iter().any(|(x0, x1)| *x0 < 0.0 && *x1 > 0.0));
}

#[test]
fn tan_asymptotes_are_not_drawn() {
    let vertices = lines(plot_mesh(&graph("tan(x)"), plane(Plane::Xy, (-30.0, 30.0), (-25.0, 25.0))));
    let pi = std::f64::consts::PI;
    for (x0, x1) in x_spans(&vertices) {
        // an asymptote at (k + 1/2)π must not lie strictly inside a drawn segment
        let k = (f64::from(x0) / pi - 0.5).floor();
        let asymptote = (k + 1.5) * pi;
        assert!(!(f64::from(x0) < asymptote && asymptote < f64::from(x1)), "segment {x0}..{x1}");
    }
}

#[test]
fn steep_but_continuous_curve_is_kept() {
    let vertices = lines(plot_mesh(&graph("y = 50x"), plane(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0))));
    assert_eq!(vertices.len(), 2 * (CURVE_SAMPLES - 1)); // every segment drawn
}

#[test]
fn surface_mesh() {
    let Some(Mesh::Triangles(vertices)) = plot_mesh(&graph("z = x*y"), Region::ThreeD) else {
        panic!("a surface is triangles");
    };
    assert_eq!(vertices.len() % 3, 0);
    for v in &vertices {
        let [a, b, c] = v.normal;
        assert!(close((a * a + b * b + c * c).sqrt(), 1.0, 1e-5));
        assert!(close(v.position[2], v.position[0] * v.position[1], 1e-3));
    }
}

#[test]
fn surface_skips_undefined_triangles() {
    let Some(Mesh::Triangles(vertices)) = plot_mesh(&graph("z = sqrt(x*y)"), Region::ThreeD) else {
        panic!("a surface is triangles");
    };
    assert!(vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite())));
}

#[test]
fn surfaces_are_hidden_in_2d() {
    assert_eq!(plot_mesh(&graph("z = x*y"), plane(Plane::Xy, (-1.0, 1.0), (-1.0, 1.0))), None);
}

#[test]
fn contour_in_3d_floats_at_each_level() {
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", Some(25.0)), Region::ThreeD)); // values 0..200 over ±10
    let mut levels: Vec<f32> = vertices.iter().map(|v| v.position[2]).collect();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    assert_eq!(levels, [25.0, 50.0, 75.0, 100.0, 125.0, 150.0, 175.0]);
    for v in vertices.iter().filter(|v| v.position[2] <= 100.0) {
        let r = v.position[0].hypot(v.position[1]);
        assert!(close(r, v.position[2].sqrt(), 0.1), "{v:?}"); // full circles
    }
}

#[test]
fn contour_in_its_plane_is_flat_and_uses_visible_range() {
    let mesh = plot_mesh(&contour("z = x^2 + y^2", Some(1.0)), plane(Plane::Xy, (-1.2, 1.2), (-1.2, 1.2)));
    let vertices = lines(mesh);
    let sqrt2 = std::f32::consts::SQRT_2;
    let mut on_unit_circle = 0;
    for v in &vertices {
        assert_eq!(v.position[2], 0.0);
        // values reach 2.88 in this range, so levels 1 and 2: circles of radius 1 and √2
        let r = v.position[0].hypot(v.position[1]);
        let nearest = if (r - 1.0).abs() < (r - sqrt2).abs() { 1.0 } else { sqrt2 };
        assert!(close(r, nearest, 0.01), "r = {r}"); // finer grid in a small range → tight circles
        on_unit_circle += usize::from((r - 1.0).abs() < 0.01);
    }
    assert!(on_unit_circle > 100);
}

#[test]
fn contour_is_hidden_in_other_planes() {
    assert_eq!(plot_mesh(&contour("z = x*y", None), plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))), None);
}

#[test]
fn contour_auto_levels() {
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", None), Region::ThreeD));
    let mut levels: Vec<f32> = vertices.iter().map(|v| v.position[2]).collect();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    assert!(levels.len() >= 5);
}

#[test]
fn meshes_are_deterministic() {
    let surface = graph("z = sin(x)*cos(y)");
    assert_eq!(plot_mesh(&surface, Region::ThreeD), plot_mesh(&surface, Region::ThreeD));
}
