//! Ported from test_meshes.py. ("Every plot kind has a builder" is now checked by the
//! compiler: `plot_mesh` matches on `PlotKind` exhaustively.)

use document::{Color, Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::meshes::CURVE_SAMPLES;
use render::{
    DEFAULT_BOUNDS, Label, LineVertex, Mesh, Place, Region, Shape, axes_mesh, grid_mesh, plot_mesh,
};

const RED: Color = [1.0, 0.0, 0.0];
/// The walls nearest a camera in front of the box, at +x, +y (as the default camera is).
const FRONT: render::NearWalls = render::NearWalls { x_high: true, y_high: true };

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), RED).unwrap()
}

fn contour(text: &str, interval: Option<f64>) -> Plot {
    Plot::new(parse_equation(text).unwrap(), RED, PlotKind::Contour { interval, bold: None }).unwrap()
}

fn plane(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

fn lines(mesh: Option<Mesh>) -> Vec<LineVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Lines(vertices), .. }) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn axes_are_colored_x_red_y_green_z_blue() {
    let Shape::Lines(vertices) = axes_mesh(DEFAULT_BOUNDS, FRONT).shape else { panic!("axes are lines") };
    assert_eq!(vertices[..30].len(), 6 + 24, "3 axes, then the box's 12 edges (then tick marks)");
    assert_eq!(vertices[1], LineVertex { position: [10.0, 0.0, 0.0], color: [1.0, 0.0, 0.0], width: 1.0 });
    assert_eq!(vertices[5], LineVertex { position: [0.0, 0.0, 10.0], color: [0.0, 0.0, 1.0], width: 1.0 });
}

/// The values of a grid's labels placed at `place`, read back from their anchors.
fn label_values(labels: &[Label], place: Place, axis: usize) -> Vec<f64> {
    labels.iter().filter(|l| l.place == place).map(|l| l.anchor[axis]).collect()
}

fn grid(plane: Plane, h: (f64, f64), v: (f64, f64), size: (f64, f64)) -> Mesh {
    grid_mesh(plane, h, v, size)
}

#[test]
fn grid_numbers_are_at_every_whole_number_along_the_axes() {
    // 600 points for 20 units: 30 points each, room for "-10"; the unit step is 1
    let mesh = grid(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), (600.0, 600.0));
    let h = label_values(&mesh.labels, Place::AxisH, 0);
    let whole: Vec<f64> = (-10..=10).filter(|v| *v != 0).map(f64::from).collect();
    assert_eq!(h, whole, "zero is written once, by the vertical axis");
    let v = label_values(&mesh.labels, Place::AxisV, 1);
    assert_eq!(v, (-10..=10).map(f64::from).collect::<Vec<_>>());
    // anchored on the axis lines, in the plane
    assert!(mesh.labels.iter().all(|l| l.anchor[2] == 0.0));
    assert!(mesh.labels.iter().filter(|l| l.place == Place::AxisH).all(|l| l.anchor[1] == 0.0));
    assert!(mesh.labels.iter().filter(|l| l.place == Place::AxisV).all(|l| l.anchor[0] == 0.0));
}

#[test]
fn crowded_numbers_step_to_the_major_lines() {
    // the same view in 300 points: 15 points a unit, no room; every 5th (the major lines)
    let mesh = grid(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), (300.0, 300.0));
    assert_eq!(label_values(&mesh.labels, Place::AxisH, 0), [-10.0, -5.0, 5.0, 10.0]);
    // ... and in 100 points, every 10th
    let mesh = grid(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0), (100.0, 100.0));
    assert_eq!(label_values(&mesh.labels, Place::AxisH, 0), [-10.0, 10.0]);
}

#[test]
fn numbers_are_never_closer_than_their_width() {
    // any zoom: the points between neighbours is at least the digits' width
    for (lo, hi, size) in [(-3.7, 8.2, 580.0), (0.0, 1.0, 300.0), (-4e5, 7e5, 700.0), (-50.0, 50.0, 400.0)] {
        let mesh = grid(Plane::Xy, (lo, hi), (-1.0, 1.0), (size, size));
        let values = label_values(&mesh.labels, Place::AxisH, 0);
        for pair in values.windows(2) {
            let room = (pair[1] - pair[0]) / (hi - lo) * size;
            let widest = mesh.labels.iter().map(|l| l.text.chars().count()).max().unwrap();
            assert!(room >= widest as f64 * 6.5, "{lo}..{hi}: {room} points for {widest} digits");
        }
    }
}

#[test]
fn grid_numbers_follow_the_planes_axes() {
    // xz: h is x (index 0), v is z (index 2)
    let mesh = grid(Plane::Xz, (3.0, 7.0), (-2.0, 2.0), (600.0, 600.0));
    assert!(!label_values(&mesh.labels, Place::AxisH, 0).is_empty());
    assert!(!label_values(&mesh.labels, Place::AxisV, 2).is_empty());
    for label in &mesh.labels {
        assert_eq!(label.anchor[1], 0.0, "in the plane");
    }
    // yz: the horizontal axis is z (index 2), the vertical y
    let mesh = grid(Plane::Yz, (-2.0, 2.0), (-2.0, 2.0), (600.0, 600.0));
    assert!(label_values(&mesh.labels, Place::AxisH, 2).iter().all(|v| *v != 0.0));
    assert!(label_values(&mesh.labels, Place::AxisV, 1).contains(&0.0));
}

#[test]
fn curves_are_wider_in_2d() {
    // 2.5 points in a 2D view (the view draws a width of 1 as 2 points), a plain line in 3D
    let widths = |mesh: Mesh| -> Vec<f32> {
        let Shape::Lines(vertices) = mesh.shape else { panic!("a curve is lines") };
        vertices.iter().map(|v| v.width).collect()
    };
    let flat = plot_mesh(&graph("y = x^2/4"), plane(Plane::Xy, (-4.0, 4.0), (-1.0, 5.0))).unwrap();
    assert!(widths(flat).iter().all(|w| *w == render::meshes::CURVE_WIDTH_2D));
    let solid = plot_mesh(&graph("y = x^2/4"), Region::ThreeD(DEFAULT_BOUNDS)).unwrap();
    assert!(widths(solid).iter().all(|w| *w == 1.0));
}

#[test]
fn grid_numbers_are_tidy() {
    let mesh = grid(Plane::Xy, (0.0, 1.0), (0.0, 1.0), (600.0, 600.0));
    let texts: Vec<_> = mesh.labels.iter().filter(|l| l.place == Place::AxisH).map(|l| &l.text).collect();
    // no 0.30000000000000004-style noise, and every one of them a short number
    assert!(texts.iter().all(|t| t.len() <= 4), "{texts:?}");
    assert!(texts.contains(&&"0.5".to_string()), "{texts:?}");
}

#[test]
fn a_curve_in_2d_is_not_named_on_the_curve() {
    // its name is a row of the legend (legend.rs), not a label at its last vertex
    let mesh = plot_mesh(&graph("y = x^2/4"), plane(Plane::Xy, (-4.0, 4.0), (-1.0, 5.0))).unwrap();
    assert_eq!(mesh.labels, []);
}

#[test]
fn a_contour_in_2d_has_no_name_label_either() {
    let mesh =
        plot_mesh(&contour("z = x^2 + y^2", None), plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))).unwrap();
    // (each level's value on its curve is there: see the level label tests)
    assert!(mesh.labels.iter().all(|l| l.place != Place::AboveLeft));
}

#[test]
fn nothing_is_labelled_in_3d() {
    // as in the Python version: plot names appear only in 2D views
    for plot in [graph("y = x^2"), graph("z = x*y"), contour("z = x^2 + y^2", None)] {
        let mesh = plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).unwrap();
        assert!(mesh.labels.is_empty(), "{}", plot.text());
    }
    // (the 3D axes have their names and tick numbers: see the axis tick tests)
}

#[test]
fn grid_lines_span_the_visible_range() {
    let Shape::Grid(vertices) = grid_mesh(Plane::Xz, (0.0, 4.0), (-1.0, 1.0), (600.0, 600.0)).shape else {
        panic!("grid")
    };
    // xz: horizontal axis x (index 0), vertical axis z (index 2); y stays 0
    assert!(vertices.iter().all(|v| v.position[1] == 0.0));
    assert!(vertices.iter().any(|v| v.position[0] == 4.0));
    assert!(vertices.iter().any(|v| v.position[2] == -1.0));
    assert_eq!(vertices.len() % 2, 0);
}

#[test]
fn curve_vertex_layout() {
    let vertices = lines(plot_mesh(&graph("y = 2x"), Region::ThreeD(DEFAULT_BOUNDS)));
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
fn a_function_called_with_a_number_is_drawn_in_2d() {
    // f(a, c) = a - c; y = f(x, 2) is the line y = x - 2, drawn in the xy view
    let def = mathcore::parse_definition("f(a, c) = a - c").unwrap();
    let defs = mathcore::Definitions::new(&[def]).unwrap();
    let plot = Plot::graph(mathcore::parse_equation_with("y = f(x, 2)", &defs).unwrap(), RED).unwrap();
    let vertices = lines(plot_mesh(&plot, plane(Plane::Xy, (-5.0, 5.0), (-10.0, 10.0))));
    assert!(!vertices.is_empty());
    for v in &vertices {
        assert!(close(v.position[1], v.position[0] - 2.0, 1e-4), "{:?} is on y = x - 2", v.position);
    }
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
    let vertices = lines(plot_mesh(&graph("sqrt(x)"), Region::ThreeD(DEFAULT_BOUNDS)));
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
    let Some(Mesh { shape: Shape::Triangles(vertices), .. }) =
        plot_mesh(&graph("z = x*y"), Region::ThreeD(DEFAULT_BOUNDS))
    else {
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
    let Some(Mesh { shape: Shape::Triangles(vertices), .. }) =
        plot_mesh(&graph("z = sqrt(x*y)"), Region::ThreeD(DEFAULT_BOUNDS))
    else {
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
    // values 0..200 over ±10, in a box tall enough to show them all
    let tall = Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]);
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", Some(25.0)), tall));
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
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", None), Region::ThreeD(DEFAULT_BOUNDS)));
    let mut levels: Vec<f32> = vertices.iter().map(|v| v.position[2]).collect();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    assert!(levels.len() >= 5);
}

#[test]
fn meshes_are_deterministic() {
    let surface = graph("z = sin(x)*cos(y)");
    assert_eq!(
        plot_mesh(&surface, Region::ThreeD(DEFAULT_BOUNDS)),
        plot_mesh(&surface, Region::ThreeD(DEFAULT_BOUNDS))
    );
}

// ---- parametric curves ----------------------------------------------------------------

fn parametric(text: &str) -> Plot {
    let curve = mathcore::parse_parametric_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::parametric(curve, RED).unwrap()
}

#[test]
fn a_helix_in_3d() {
    let vertices = lines(plot_mesh(&parametric("(cos(t), sin(t), t/4)"), Region::ThreeD(DEFAULT_BOUNDS)));
    assert_eq!(vertices.len(), 2 * (CURVE_SAMPLES - 1), "one unbroken line");
    assert_eq!(vertices[0].position, [1.0, 0.0, 0.0]);
    let last = vertices.last().unwrap().position;
    assert!(
        close(last[0], 1.0, 1e-6)
            && close(last[1], 0.0, 1e-6)
            && close(last[2], std::f32::consts::FRAC_PI_2, 1e-6)
    );
    for v in &vertices {
        let [x, y, _] = v.position;
        assert!(close(x * x + y * y, 1.0, 1e-5), "on the unit cylinder: {v:?}");
    }
}

#[test]
fn a_flat_curve_shows_in_its_plane_only() {
    let circle = parametric("(cos(t), sin(t))");
    let xy = plot_mesh(&circle, plane(Plane::Xy, (-0.5, 0.5), (-0.5, 0.5))).unwrap();
    assert_eq!(xy.vertex_count(), 2 * (CURVE_SAMPLES - 1), "the whole curve, not just what's visible");
    assert!(xy.labels.is_empty(), "named in the legend, not labelled");
    assert_eq!(plot_mesh(&circle, plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))), None);

    let in_xz = parametric("(cos(t), 0, sin(t))");
    assert!(plot_mesh(&in_xz, plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))).is_some());
    assert_eq!(plot_mesh(&in_xz, plane(Plane::Xy, (-1.0, 1.0), (-1.0, 1.0))), None);

    let helix = parametric("(cos(t), sin(t), t/4)");
    for p in [Plane::Xy, Plane::Xz, Plane::Yz] {
        assert_eq!(plot_mesh(&helix, plane(p, (-1.0, 1.0), (-1.0, 1.0))), None, "3D only");
    }
}

#[test]
fn parametric_curves_break_at_asymptotes() {
    // tan(t) has asymptotes at π/2 and 3π/2
    let vertices = lines(plot_mesh(&parametric("(t, tan(t))"), Region::ThreeD(DEFAULT_BOUNDS)));
    // steep pieces beside an asymptote stay (they're the curve), but none jumps across it
    for s in vertices.chunks(2) {
        let (a, b) = (s[0].position[1], s[1].position[1]);
        assert!(!(a > 10.0 && b < -10.0), "a segment crosses an asymptote: {s:?}");
    }
    assert!(vertices.len() >= 2 * (CURVE_SAMPLES - 4), "only those segments are left out");
}

#[test]
fn a_coarse_spiral_stays_unbroken() {
    // 16 turns in 500 samples: big segments, turning at every extreme, but no asymptotes
    let vertices = lines(plot_mesh(
        &parametric("(t*cos(t), t*sin(t)) for t from 0 to 32*pi"),
        Region::ThreeD(DEFAULT_BOUNDS),
    ));
    assert_eq!(vertices.len(), 2 * (CURVE_SAMPLES - 1));
}

#[test]
fn undefined_parts_are_left_out() {
    let vertices =
        lines(plot_mesh(&parametric("(t, sqrt(t)) for t from -1 to 1"), Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(vertices.iter().all(|v| v.position[0] >= 0.0));
    assert_eq!(plot_mesh(&parametric("(sqrt(-1), t)"), Region::ThreeD(DEFAULT_BOUNDS)), None);
}

#[test]
fn gamma_breaks_at_its_poles() {
    // poles at 0, −1, −2, …: between them Γ flips sign, and no segment may join the two
    let vertices = lines(plot_mesh(&graph("y = gamma(x)"), plane(Plane::Xy, (-4.5, 4.5), (-10.0, 10.0))));
    for s in vertices.chunks(2) {
        let (a, b) = (s[0].position, s[1].position);
        let crosses_a_pole = a[0] <= 0.0 && (a[0].floor() - b[0].floor()).abs() >= 1.0;
        assert!(!crosses_a_pole, "a segment crosses a pole: {s:?}");
    }
    assert!(vertices.len() > 2 * (CURVE_SAMPLES - 30), "most of the curve is drawn: {}", vertices.len());
}

// ---- the 3D box ------------------------------------------------------------------------

fn box_region(bounds: [(f64, f64); 3]) -> Region {
    Region::ThreeD(bounds)
}

#[test]
fn surfaces_are_sampled_over_the_box() {
    let region = box_region([(0.0, 2.0), (-1.0, 1.0), (-10.0, 10.0)]);
    let Some(Mesh { shape: Shape::Triangles(vertices), .. }) = plot_mesh(&graph("z = x*y"), region) else {
        panic!("a surface");
    };
    let xs = vertices.iter().map(|v| v.position[0]);
    let ys = vertices.iter().map(|v| v.position[1]);
    assert_eq!(xs.clone().fold(f32::INFINITY, f32::min), 0.0);
    assert_eq!(xs.fold(f32::NEG_INFINITY, f32::max), 2.0);
    assert_eq!(ys.clone().fold(f32::INFINITY, f32::min), -1.0);
    assert_eq!(ys.fold(f32::NEG_INFINITY, f32::max), 1.0);
    // x = y*z has inputs y and z: it spans those axes' walls
    let Some(Mesh { shape: Shape::Triangles(vertices), .. }) =
        plot_mesh(&graph("x = y*z"), box_region([(-1.0, 1.0), (0.0, 3.0), (5.0, 6.0)]))
    else {
        panic!("a surface");
    };
    assert!(
        vertices.iter().all(|v| (0.0..=3.0).contains(&v.position[1]) && (5.0..=6.0).contains(&v.position[2]))
    );
}

#[test]
fn curves_run_across_the_box() {
    let vertices =
        lines(plot_mesh(&graph("y = x^2"), box_region([(-3.0, 1.0), (-10.0, 10.0), (-10.0, 10.0)])));
    assert_eq!(vertices.first().unwrap().position[0], -3.0);
    assert_eq!(vertices.last().unwrap().position[0], 1.0);
    // y = 3 has no input: it runs along x, the first other axis
    let vertices = lines(plot_mesh(&graph("y = 3"), box_region([(4.0, 8.0), (-10.0, 10.0), (-10.0, 10.0)])));
    assert_eq!((vertices.first().unwrap().position[0], vertices.last().unwrap().position[0]), (4.0, 8.0));
}

#[test]
fn contour_levels_are_picked_inside_the_box_height() {
    // values 0..200 over ±10, but the box shows z from -10 to 10: ~10 levels in there
    let region = box_region([(-10.0, 10.0), (-10.0, 10.0), (-10.0, 10.0)]);
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", None), region));
    let mut heights: Vec<f32> = vertices.iter().map(|v| v.position[2]).collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    assert_eq!(heights, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    // a taller box spreads them out
    let tall = box_region([(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]);
    let vertices = lines(plot_mesh(&contour("z = x^2 + y^2", None), tall));
    assert!(vertices.iter().any(|v| v.position[2] > 100.0));
}

#[test]
fn axes_span_the_box_and_its_edges_are_outlined() {
    let bounds = [(-2.0, 4.0), (-10.0, 10.0), (0.0, 200.0)];
    let Shape::Lines(vertices) = axes_mesh(bounds, FRONT).shape else { panic!("axes are lines") };
    let (axes, edges) = vertices[..30].split_at(6);
    assert_eq!(axes[0].position, [-2.0, 0.0, 0.0]);
    assert_eq!(axes[1].position, [4.0, 0.0, 0.0]);
    assert_eq!(axes[5].position, [0.0, 0.0, 200.0]);
    assert_eq!(edges.len(), 2 * 12, "the box's 12 edges");
    for v in edges {
        let p = v.position;
        let on_wall = |i: usize| p[i] == bounds[i].0 as f32 || p[i] == bounds[i].1 as f32;
        assert!(on_wall(0) && on_wall(1) && on_wall(2), "each corner is on three walls: {p:?}");
    }
}

// ---- tangent planes --------------------------------------------------------------------

fn tangent(text: &str) -> Plot {
    let t = mathcore::parse_tangent_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::tangent(t, RED).unwrap()
}

#[test]
fn a_tangent_plane_is_the_whole_plane_with_a_dot() {
    // drawn as any surface (R3d3): across the box, every vertex on the plane
    let plot = tangent("z = x^2 + y^2 at (1, 2)");
    let Some(Mesh { shape: Shape::Triangles(vertices), labels, .. }) =
        plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS))
    else {
        panic!("a surface")
    };
    // every vertex is on z = 5 + 2(x - 1) + 4(y - 2)
    for v in &vertices {
        let [x, y, z] = v.position.map(f64::from);
        assert!((z - (5.0 + 2.0 * (x - 1.0) + 4.0 * (y - 2.0))).abs() < 1e-4, "{v:?}");
    }
    let xs = |vertices: &[render::SurfaceVertex]| {
        let xs = vertices.iter().map(|v| v.position[0]);
        (xs.clone().fold(f32::INFINITY, f32::min), xs.fold(f32::NEG_INFINITY, f32::max))
    };
    assert_eq!(xs(&vertices), (-10.0, 10.0), "the whole plane");
    // the dot at the point of contact: the handle of its point
    assert_eq!(labels.len(), 1);
    assert_eq!((labels[0].anchor, labels[0].place), ([1.0, 2.0, 5.0], Place::Dot));
    // its line's guards make it the patch it was (decision 4)
    let guards = mathcore::parse_restrictions("{-3 <= x <= 5}{-2 <= y <= 6}", &Default::default()).unwrap();
    let patch = plot.with_restriction(guards).unwrap();
    let Some(Mesh { shape: Shape::Triangles(vertices), labels, .. }) =
        plot_mesh(&patch, Region::ThreeD(DEFAULT_BOUNDS))
    else {
        panic!("a patch")
    };
    let (lo, hi) = xs(&vertices);
    assert!((lo + 3.0).abs() < 1e-4 && (hi - 5.0).abs() < 1e-4, "{lo} to {hi}");
    assert_eq!(labels.len(), 1, "the dot is inside");
}

#[test]
fn the_dot_is_left_out_when_the_point_is_outside_the_box() {
    // z = 5 at (1, 2), above a box whose lid is at z = 4
    let low = Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (-10.0, 4.0)]);
    let mesh = plot_mesh(&tangent("z = x^2 + y^2 at (1, 2)"), low).unwrap();
    assert!(mesh.labels.is_empty());
}

#[test]
fn a_tangent_plane_has_no_flat_picture() {
    let flat = plane(Plane::Xy, (-5.0, 5.0), (-5.0, 5.0));
    assert_eq!(plot_mesh(&tangent("z = x^2 + y^2 at (1, 2)"), flat), None);
}

#[test]
fn a_point_is_a_dot_and_nothing_else() {
    let list = mathcore::parse_parametric_with("(1, 2, 3)", &mathcore::Definitions::default()).unwrap();
    let point = Plot::point(list, RED).unwrap();
    let Some(Mesh { shape: Shape::Lines(vertices), labels, .. }) =
        plot_mesh(&point, Region::ThreeD(DEFAULT_BOUNDS))
    else {
        panic!("a dot")
    };
    assert!(vertices.is_empty());
    assert_eq!((labels[0].anchor, labels[0].place), ([1.0, 2.0, 3.0], Place::Dot));
    assert_eq!(plot_mesh(&point, plane(Plane::Xy, (-5.0, 5.0), (-5.0, 5.0))), None, "it doesn't lie in xy");
}

#[test]
fn a_tangent_line_crosses_the_view_where_its_curve_shows() {
    let line = tangent("y = x^2 at 1");
    // in xy: across the visible x range, on y = 1 + 2(x - 1), with the dot at (1, 1)
    let Some(Mesh { shape: Shape::Lines(vertices), labels, .. }) =
        plot_mesh(&line, plane(Plane::Xy, (-4.0, 6.0), (-5.0, 5.0)))
    else {
        panic!("a line")
    };
    // drawn as any curve (R3d3): sampled across the view, every point on the line
    for v in &vertices {
        let [x, y, _] = v.position.map(f64::from);
        assert!((y - (2.0 * x - 1.0)).abs() < 1e-4, "{v:?}");
    }
    let xs: Vec<f32> = vertices.iter().map(|v| v.position[0]).collect();
    assert_eq!((xs[0], xs[xs.len() - 1]), (-4.0, 6.0));
    assert!(labels.iter().any(|l| l.place == Place::Dot && l.anchor == [1.0, 1.0, 0.0]));
    // not in xz, where y = x^2 isn't drawn
    assert_eq!(plot_mesh(&line, plane(Plane::Xz, (-4.0, 6.0), (-5.0, 5.0))), None);
    // in 3D, across the box
    let vertices = lines(plot_mesh(&line, Region::ThreeD(DEFAULT_BOUNDS)));
    assert_eq!((vertices[0].position[0], vertices[vertices.len() - 1].position[0]), (-10.0, 10.0));
}

// ---- gradient fields ----

fn gradient(text: &str, normed: bool) -> Plot {
    Plot::gradient(parse_equation(text).unwrap(), normed, RED).unwrap()
}

/// Each arrow's shaft: (tail, tip), as (x, y) pairs (the shaft, then 2 head strokes).
fn shafts(vertices: &[LineVertex]) -> Vec<([f32; 2], [f32; 2])> {
    vertices
        .chunks(6)
        .map(|arrow| {
            ([arrow[0].position[0], arrow[0].position[1]], [arrow[1].position[0], arrow[1].position[1]])
        })
        .collect()
}

#[test]
fn gradient_arrows_point_uphill_across_the_contours() {
    // ∇(x² + y²) = (2x, 2y): every arrow points straight away from the origin
    let region = plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0));
    let Some(Mesh { shape: Shape::Lines(vertices), labels, .. }) =
        plot_mesh(&gradient("z = x^2 + y^2", false), region)
    else {
        panic!("arrows")
    };
    assert!(labels.is_empty(), "a field of arrows isn't named at an end");
    let arrows = shafts(&vertices);
    // at (k + ½)·0.5 along each axis (0.5: the round step near 6/15), 12 × 12; none is the
    // origin, where ∇f = 0
    assert_eq!(arrows.len(), 12 * 12);
    for ([tx, ty], [hx, hy]) in &arrows {
        let (dx, dy) = (hx - tx, hy - ty);
        let cross = tx * dy - ty * dx; // parallel to (x, y) …
        let dot = tx * dx + ty * dy; // … and away from the origin
        assert!(cross.abs() < 1e-4 && dot > 0.0, "({tx}, {ty}) → ({dx}, {dy})");
    }
    // scaled: the steepest (the corners) is 0.9 of a grid space (0.5) long, the rest shorter
    let lengths: Vec<f32> = arrows.iter().map(|(t, h)| (h[0] - t[0]).hypot(h[1] - t[1])).collect();
    let longest = lengths.iter().copied().fold(0.0, f32::max);
    assert!((longest - 0.9 * 0.5).abs() < 1e-5, "{longest}");
    assert!(lengths.iter().any(|l| *l < longest / 5.0), "near the bottom, short arrows");
}

#[test]
fn normed_arrows_are_all_one_length() {
    let region = plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0));
    let vertices = lines(plot_mesh(&gradient("z = x^2 + y^2", true), region));
    for (t, h) in shafts(&vertices) {
        let length = (h[0] - t[0]).hypot(h[1] - t[1]);
        assert!((length - 0.8 * 0.5).abs() < 1e-5, "{length}");
    }
}

#[test]
fn gradient_arrows_lie_on_z_0_in_3d_and_only_in_their_plane() {
    let vertices = lines(plot_mesh(&gradient("z = x*y", false), Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(vertices.iter().all(|v| v.position[2] == 0.0), "on z = 0 (R3d5)");
    assert_eq!(plot_mesh(&gradient("z = x*y", false), plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))), None);
    // where ∇f is undefined, no arrow: sqrt(x) has none for x < 0
    let vertices =
        lines(plot_mesh(&gradient("z = sqrt(x) + y", false), plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))));
    assert!(vertices.iter().all(|v| v.position[0] >= 0.0));
}

// ---- hessdet (M5; R3d: D drawn as any function's contours) ----

fn hessdet(text: &str, interval: Option<f64>) -> Plot {
    bold_hessdet(text, interval, None)
}

fn bold_hessdet(text: &str, interval: Option<f64>, bold: Option<f64>) -> Plot {
    let h = mathcore::parse_hessdet_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::hessdet(h, RED, interval, bold).unwrap()
}

#[test]
fn a_hessdet_is_ds_level_curves_with_the_bold_level_its_line_says() {
    // z = x³ - 3x (+ y²): D = 6x·2 - 0 = 12x, so its levels are vertical lines x = c/12,
    // and D = 0 is the y axis: bold when the line says `bold 0`, and only then
    let region = plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0));
    let vertices = lines(plot_mesh(&bold_hessdet("z = x^3 - 3x + y^2", Some(6.0), Some(0.0)), region));
    assert!(vertices.iter().all(|v| v.position[2] == 0.0), "flat in the plane");
    let bold: Vec<&LineVertex> = vertices.iter().filter(|v| v.width == render::BOLD).collect();
    assert!(!bold.is_empty(), "D = 0 is drawn");
    assert!(bold.iter().all(|v| v.position[0].abs() < 1e-3), "the bold line is x = 0");
    for v in vertices.iter().filter(|v| v.width != render::BOLD) {
        // the others are at D = ±6, ±12, …: x = ±0.5, ±1, …
        let level = 12.0 * v.position[0];
        assert!((level / 6.0 - (level / 6.0).round()).abs() < 1e-3 && level.abs() > 1.0, "{level}");
    }
    // a bare hessdet bolds nothing
    let plain = hessdet("z = x^3 - 3x + y^2", Some(6.0));
    assert!(lines(plot_mesh(&plain, region)).iter().all(|v| v.width != render::BOLD));
}

#[test]
fn a_bold_level_between_the_levels_is_drawn_too() {
    // D = 12x every 6, bold 3: x = 1/4, not one of the levels, drawn bold among them
    let region = plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0));
    let vertices = lines(plot_mesh(&bold_hessdet("z = x^3 - 3x + y^2", Some(6.0), Some(3.0)), region));
    let bold: Vec<&LineVertex> = vertices.iter().filter(|v| v.width == render::BOLD).collect();
    assert!(!bold.is_empty() && bold.iter().all(|v| (v.position[0] - 0.25).abs() < 1e-3));
    // in 3D, at its height, like the others
    let vertices = lines(plot_mesh(
        &bold_hessdet("z = x^3 - 3x + y^2", Some(6.0), Some(3.0)),
        Region::ThreeD(DEFAULT_BOUNDS),
    ));
    let bold: Vec<&LineVertex> = vertices.iter().filter(|v| v.width == render::BOLD).collect();
    assert!(!bold.is_empty() && bold.iter().all(|v| v.position[2] == 3.0));
}

#[test]
fn in_3d_a_hessdets_levels_float_at_their_heights_like_a_contours() {
    // D = 12x: each level c at height c, only those within the box's height (R3d: no floor
    // of its own; a hessdet is D's contours)
    let vertices =
        lines(plot_mesh(&hessdet("z = x^3 - 3x + y^2", Some(6.0)), Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(!vertices.is_empty());
    for v in &vertices {
        assert!((v.position[2] - 12.0 * v.position[0]).abs() < 1e-3, "{v:?}");
        assert!(v.position[2].abs() <= 10.0);
    }
    // only in the plane of its inputs
    assert_eq!(plot_mesh(&hessdet("z = x*y + x^3", None), plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))), None);
}

#[test]
fn a_constant_hessdet_draws_nothing() {
    // D = 4 everywhere: no level curves
    assert_eq!(plot_mesh(&hessdet("z = x^2 + y^2", None), plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))), None);
}

// ---- colour by height (M6a) ----

fn triangles_of(mesh: Option<Mesh>) -> Vec<render::SurfaceVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Triangles(vertices), .. }) => vertices,
        other => panic!("expected triangles, got {other:?}"),
    }
}

/// Perceived brightness (Rec. 709 luma).
fn luma([r, g, b]: Color) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[test]
fn the_ramp_runs_from_dark_blue_to_yellow_and_gets_brighter() {
    let [r, g, b] = render::height_color(0.0);
    assert!(b > r && b > g && luma([r, g, b]) < 0.2, "dark blue at the bottom: {:?}", [r, g, b]);
    let [r, g, b] = render::height_color(1.0);
    assert!(r > 0.9 && g > 0.8 && b < 0.3, "yellow at the top: {:?}", [r, g, b]);
    // brighter all the way up, so height reads even in grey
    let lumas: Vec<f32> = (0..=100).map(|i| luma(render::height_color(i as f64 / 100.0))).collect();
    assert!(lumas.windows(2).all(|w| w[1] > w[0]), "{lumas:?}");
    // outside 0..1 (a surface beyond the box's walls, clipped anyway) and NaN: the ends
    assert_eq!(render::height_color(-3.0), render::height_color(0.0));
    assert_eq!(render::height_color(7.0), render::height_color(1.0));
    assert_eq!(render::height_color(f64::NAN), render::height_color(0.0));
}

#[test]
fn a_colormapped_surface_is_coloured_by_height_in_the_box() {
    // z = x (+ 0y, to make it a surface) across the default box: its height runs -10..10,
    // the box's own height
    let eq = parse_equation("z = x + 0*y").unwrap();
    let plot = Plot::new(eq.clone(), RED, PlotKind::Surface { colormap: true }).unwrap();
    let vertices = triangles_of(plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)));
    for v in &vertices {
        let t = (f64::from(v.position[2]) + 10.0) / 20.0;
        let expected = render::height_color(t);
        assert!(v.color.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-5), "{v:?}");
    }
    // the plain surface is all one colour
    let plain = Plot::new(eq, RED, PlotKind::Surface { colormap: false }).unwrap();
    assert!(triangles_of(plot_mesh(&plain, Region::ThreeD(DEFAULT_BOUNDS))).iter().all(|v| v.color == RED));
}

// ---- contour level labels (M6b) ----

fn level_labels(mesh: &Mesh) -> Vec<&Label> {
    mesh.labels.iter().filter(|l| l.place == Place::OnLine).collect()
}

#[test]
fn contour_levels_are_labelled_on_their_curves_in_2d() {
    let region = plane(Plane::Xy, (-4.0, 4.0), (-4.0, 4.0));
    // levels every 1 up to 32, each labelled where there's room, in the plot's colour
    let mesh = plot_mesh(&contour("z = x^2 + y^2", Some(1.0)), region).unwrap();
    let labels = level_labels(&mesh);
    assert!(!labels.is_empty(), "{labels:?}");
    let mut seen = Vec::new();
    for label in &labels {
        let level: f64 = label.text.parse().unwrap();
        assert!(level > 0.0 && level.fract() == 0.0, "a level's value: {}", label.text);
        assert!(!seen.contains(&level), "each level once");
        seen.push(level);
        let [x, y, z] = label.anchor;
        assert!(((x * x + y * y) - level).abs() < 0.1 * level, "on its curve: {label:?}");
        assert!(x.abs() < 3.7 && y.abs() < 3.7 && z == 0.0, "inside the view, flat: {label:?}");
        assert_eq!(label.color, RED, "the plot's colour");
    }
    // not crowded: every two are well apart (a twelfth of the region: about an eighth of the
    // view, which is two thirds of the sampling window)
    for (i, a) in labels.iter().enumerate() {
        for b in &labels[i + 1..] {
            let d = (a.anchor[0] - b.anchor[0]).hypot(a.anchor[1] - b.anchor[1]);
            assert!(d >= 8.0 / 12.0, "{a:?} and {b:?} are {d} apart");
        }
    }
    assert_eq!(mesh.note, None);
}

#[test]
fn contour_levels_arent_labelled_in_3d() {
    let mesh = plot_mesh(&contour("z = x^2 + y^2", Some(2.0)), Region::ThreeD(DEFAULT_BOUNDS)).unwrap();
    assert!(level_labels(&mesh).is_empty());
}

#[test]
fn a_hessdets_levels_are_labelled_too_the_bold_one_included() {
    // D = 12x: vertical lines x = level/12
    let plot = bold_hessdet("z = x^3 - 3x + y^2", Some(12.0), Some(0.0));
    let mesh = plot_mesh(&plot, plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))).unwrap();
    let texts: Vec<&str> = level_labels(&mesh).iter().map(|l| l.text.as_str()).collect();
    assert!(texts.contains(&"0"), "{texts:?}");
    for label in level_labels(&mesh) {
        let level: f64 = label.text.parse().unwrap();
        assert!((label.anchor[0] * 12.0 - level).abs() < 0.2, "{label:?}");
    }
}

#[test]
fn a_widened_interval_is_noted() {
    let region = plane(Plane::Xy, (-4.0, 4.0), (-4.0, 4.0));
    // 0..32 every 0.01 would be 3200 levels: widened to stay within 50
    let mesh = plot_mesh(&contour("z = x^2 + y^2", Some(0.01)), region).unwrap();
    let note = mesh.note.expect("a note");
    assert!(
        note.starts_with("every 0.01 is too fine here: drawn every ")
            && note.ends_with(" (at most 50 levels)"),
        "{note}"
    );
    assert_eq!(
        plot_mesh(&contour("z = x^2 + y^2", None), region).unwrap().note,
        None,
        "auto is never widened"
    );
    let mesh = plot_mesh(&hessdet("z = x^3 - 3x*y^2", Some(0.5)), region).unwrap();
    assert!(mesh.note.is_some(), "a hessdet's levels too");
}

// ---- 3D axis names and ticks (M6c) ----

#[test]
fn the_near_walls_are_the_ones_on_the_eyes_side() {
    let near = |eye| render::near_walls(DEFAULT_BOUNDS, eye);
    assert_eq!(near([30.0, 20.0, 15.0]), render::NearWalls { x_high: true, y_high: true });
    assert_eq!(near([-30.0, 20.0, 15.0]), render::NearWalls { x_high: false, y_high: true });
    assert_eq!(near([5.0, -40.0, -3.0]), render::NearWalls { x_high: true, y_high: false });
    // measured from the box's middle, not the origin
    let off = [(10.0, 30.0), (-10.0, 10.0), (-10.0, 10.0)];
    assert!(!render::near_walls(off, [15.0, 0.0, 0.0]).x_high, "x = 15 is below the middle, 20");
}

fn ticks(mesh: &Mesh) -> Vec<&Label> {
    mesh.labels.iter().filter(|l| l.place == Place::Center && l.color == render::GRID_TEXT).collect()
}

#[test]
fn tick_numbers_run_along_the_near_bottom_edges_and_a_side_edge() {
    let mesh = axes_mesh(DEFAULT_BOUNDS, FRONT);
    let ticks = ticks(&mesh);
    // x ticks: along x, by the near (+y) wall, below the floor
    let along = |axis: usize| -> Vec<&&Label> {
        ticks.iter().filter(|l| (0..3).filter(|&i| i != axis).all(|i| l.anchor[i].abs() > 10.0)).collect()
    };
    let xs = along(0);
    let values: Vec<&str> = xs.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(values, ["-10", "-5", "0", "5", "10"]);
    for l in &xs {
        assert_eq!(l.anchor[0], l.text.parse::<f64>().unwrap(), "at its value");
        assert!(l.anchor[1] > 10.0 && l.anchor[2] < -10.0, "outside the near bottom edge: {l:?}");
    }
    let ys = along(1);
    assert_eq!(ys.len(), 5);
    assert!(ys.iter().all(|l| l.anchor[0] > 10.0 && l.anchor[2] < -10.0), "by the near (+x) wall, below");
    // z: up the side edge at the near x wall and the far y wall
    let zs = along(2);
    assert_eq!(zs.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["-10", "-5", "0", "5", "10"]);
    assert!(zs.iter().all(|l| l.anchor[0] > 10.0 && l.anchor[1] < -10.0), "{zs:?}");
}

#[test]
fn the_ticks_move_to_whichever_walls_face_the_camera() {
    let behind = axes_mesh(DEFAULT_BOUNDS, render::NearWalls { x_high: false, y_high: false });
    let xs: Vec<&Label> = ticks(&behind).into_iter().filter(|l| l.anchor[0].abs() <= 10.0).collect();
    assert!(!xs.is_empty() && xs.iter().all(|l| l.anchor[1] < -10.0), "the x ticks by the -y wall now");
}

#[test]
fn the_axes_are_named_at_their_ends_in_their_colours() {
    let mesh = axes_mesh(DEFAULT_BOUNDS, FRONT);
    let names: Vec<(&str, Color, Point3)> = mesh
        .labels
        .iter()
        .filter(|l| l.place == Place::Name)
        .map(|l| (l.text.as_str(), l.color, l.anchor))
        .collect();
    assert_eq!(names.len(), 3);
    assert_eq!((names[0].0, names[0].1), ("x", [1.0, 0.6, 0.6]), "red, lightened to read on the dark");
    assert!(names[0].2[0] > 10.0 && names[0].2[1] == 0.0, "beyond the +x end: {:?}", names[0].2);
    assert_eq!((names[1].0, names[2].0), ("y", "z"));
    assert!(names[2].2[2] > 10.0);
}

type Point3 = [f64; 3];

#[test]
fn ticks_are_tidy_and_few_for_any_box() {
    for bounds in [
        [(-2.0, 4.0), (-10.0, 10.0), (0.0, 200.0)],
        [(0.1, 0.3), (-1e-3, 1e-3), (1e6, 1e6 + 7.0)],
        [(-1e30, 1e30), (-1.0, 1.0), (-1.0, 1.0)],
    ] {
        let mesh = axes_mesh(bounds, FRONT);
        let ticks = ticks(&mesh);
        assert!(!ticks.is_empty() && ticks.len() <= 3 * 12, "{bounds:?}: {}", ticks.len());
        assert!(ticks.iter().all(|l| l.text.len() <= 8), "{ticks:?}");
        // on each axis, neighbours read differently (the z ticks of a box at 1e6 aren't all
        // "1e+06"); a tick's axis is the one its anchor is inside the box along
        for axis in 0..3 {
            let inside = |l: &&&Label| {
                (0..3).all(|i| {
                    let within = bounds[i].0 <= l.anchor[i] && l.anchor[i] <= bounds[i].1;
                    within == (i == axis)
                })
            };
            let mut texts: Vec<&str> = ticks.iter().filter(inside).map(|l| l.text.as_str()).collect();
            let count = texts.len();
            texts.sort_unstable();
            texts.dedup();
            assert_eq!(texts.len(), count, "{bounds:?}, axis {axis}: {texts:?}");
        }
    }
}

#[test]
fn tick_numbers_of_whole_tens_read_plainly() {
    // 60 to one digit is 6e+01 (seen in 5e2's screenshots): ticks spaced 10 or more still
    // print every digit of a number below a million, as %g does
    let mesh = axes_mesh([(-60.0, 60.0), (0.0, 200.0), (-2e7, 2e7)], FRONT);
    let texts: Vec<&str> = ticks(&mesh).iter().map(|l| l.text.as_str()).collect();
    for plain in ["-60", "-40", "0", "40", "60", "50", "200"] {
        assert!(texts.contains(&plain), "{plain} in {texts:?}");
    }
    assert!(texts.contains(&"2e+07"), "a big one stays short: {texts:?}");
}

// ---- regions: the piece inside, and the outline (M6d-3) ----

/// `text` read as the editor reads line 2 of `[row, drawing]`: the plot it draws.
fn drawn(row: &str, drawing: &str) -> Plot {
    let mut doc = document::Document::default();
    for (indent, text) in [(0, row), (1, drawing)] {
        doc = document::actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    let id = doc.entries()[1].id;
    doc.plot(id).unwrap_or_else(|| panic!("{:?}", doc.reading_of(id))).clone()
}

#[test]
fn a_restricted_curve_is_cut_exactly_at_the_region() {
    let plot = drawn("y = x^2", "plot {0 <= x <= 2}");
    let vertices = lines(plot_mesh(&plot, plane(Plane::Xy, (-4.0, 4.0), (-1.0, 16.0))));
    let xs: Vec<f32> = vertices.iter().map(|v| v.position[0]).collect();
    let (lo, hi) = xs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    assert!(lo.abs() < 1e-4 && (hi - 2.0).abs() < 1e-4, "from 0 to 2: {lo}..{hi}");
}

#[test]
fn a_restricted_surface_has_a_clean_edge() {
    let plot = drawn("z = x*y", "plot {x^2 + y^2 <= 1}");
    let vertices = triangles_of(plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)));
    let r = |v: &render::SurfaceVertex| v.position[0].hypot(v.position[1]);
    assert!(vertices.iter().all(|v| r(v) <= 1.0 + 1e-3), "inside the disk");
    assert!(
        vertices.iter().filter(|v| r(v) > 0.999).count() > 20,
        "triangles cut on the circle, not stepped"
    );
    assert_eq!(vertices.len() % 3, 0);
}

#[test]
fn a_restriction_can_use_the_output() {
    let plot = drawn("z = x*y", "plot {z >= 0}");
    let vertices = triangles_of(plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(vertices.iter().all(|v| v.position[2] >= -1e-3), "above the floor z = 0 only");
}

#[test]
fn restricted_contours_and_arrows_stay_inside() {
    let region = plane(Plane::Xy, (-4.0, 4.0), (-4.0, 4.0));
    let plot = drawn("z = x^2 + y^2", "contour every 2 {y >= 0}");
    let mesh = plot_mesh(&plot, region).unwrap();
    let Shape::Lines(vertices) = &mesh.shape else { panic!() };
    assert!(vertices.iter().all(|v| v.position[1] >= -1e-4));
    assert!(mesh.labels.iter().all(|l| l.anchor[1] >= 0.0), "labels too");
    // arrows whole, each kept by where its tail is
    let arrows = lines(plot_mesh(&drawn("z = x^2 + y^2", "gradient {x > 0}"), region));
    assert_eq!(arrows.len() % 6, 0, "whole arrows");
    assert!(arrows.chunks(6).all(|a| a[0].position[0] >= 0.0), "x > 0 is drawn closed, as x >= 0");
    assert!(!arrows.is_empty());
}

#[test]
fn the_outline_is_the_regions_edge_on_the_floor() {
    let plot = drawn("z = x*y", "plot {x^2 + y^2 <= 1}");
    let outline = lines(render::outline_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(outline.iter().all(|v| v.position[2] == -10.0), "on the floor");
    assert!(outline.iter().all(|v| (v.position[0].hypot(v.position[1]) - 1.0).abs() < 0.05), "on the circle");
    assert!(outline.iter().all(|v| v.color == plot.color()));
    // flat in 2D; none for an unrestricted plot or a curve
    let flat = lines(render::outline_mesh(&plot, plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))));
    assert!(flat.iter().all(|v| v.position[2] == 0.0));
    assert_eq!(render::outline_mesh(&drawn("z = x*y", "plot"), Region::ThreeD(DEFAULT_BOUNDS)), None);
    assert_eq!(render::outline_mesh(&drawn("y = x^2", "plot {x > 0}"), Region::ThreeD(DEFAULT_BOUNDS)), None);
}

/// The solution of `system` from the `from` line's text (Step 5b).
fn solution(system: &str, from: &str) -> Plot {
    let defs = mathcore::Definitions::default();
    let system = mathcore::parse_ode_with(system, &defs).unwrap();
    Plot::solution(mathcore::parse_solution_with(&system, from, &defs).unwrap(), RED).unwrap()
}

#[test]
fn a_solution_is_drawn_step_to_step() {
    // the oscillator from (1, 0): 1000 steps on the unit circle, in 3D and in xy only
    let circle = solution("x' = y, y' = -x", "(1, 0)");
    let vertices = lines(plot_mesh(&circle, Region::ThreeD(DEFAULT_BOUNDS)));
    assert_eq!(vertices.len(), 2 * 1000);
    assert!(vertices.iter().all(|v| close(v.position[0].hypot(v.position[1]), 1.0, 1e-5)));
    assert!(plot_mesh(&circle, plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))).is_some());
    assert_eq!(plot_mesh(&circle, plane(Plane::Xz, (-2.0, 2.0), (-2.0, 2.0))), None);
    // a 3-variable system: 3D only
    let helix = solution("x' = -y, y' = x, z' = 1", "(1, 0, 0)");
    assert_eq!(plot_mesh(&helix, plane(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))), None);
    assert!(plot_mesh(&helix, Region::ThreeD(DEFAULT_BOUNDS)).is_some());
}

#[test]
fn one_equations_solution_runs_its_own_range_not_the_views() {
    // from its start, t from 0 to 10 (R3e, decision 7), whatever the view shows
    let growth = solution("y' = y", "(0, 1)");
    let vertices = lines(plot_mesh(&growth, plane(Plane::Xy, (-3.0, 2.0), (-1.0, 8.0))));
    let xs: Vec<f32> = vertices.iter().map(|v| v.position[0]).collect();
    assert!(
        close(xs[0], 0.0, 1e-4) && close(*xs.last().unwrap(), 10.0, 1e-4),
        "{} … {}",
        xs[0],
        xs.last().unwrap()
    );
    // its name, the system, is the legend's row, not a label
    let mesh = plot_mesh(&growth, plane(Plane::Xy, (-3.0, 2.0), (-1.0, 8.0))).unwrap();
    assert!(mesh.labels.is_empty());
}

// ---- ODE fields (Step 5c) ----

fn field(system: &str, kind: PlotKind) -> Plot {
    field_in(system, kind, false)
}

/// The field of `system` drawn as `kind`, in its phase plane when `phase` (5d).
fn field_in(system: &str, kind: PlotKind, phase: bool) -> Plot {
    let defs = mathcore::Definitions::default();
    let field = mathcore::plane_field(&mathcore::parse_ode_with(system, &defs).unwrap(), phase).unwrap();
    Plot::field(field, RED, kind).unwrap()
}

#[test]
fn a_systems_arrows_go_around_the_center() {
    // x' = -y, y' = x: F is (x, y) turned a quarter left, so every arrow is perpendicular
    // to its tail's position and turns counterclockwise; none at the equilibrium
    let region = plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0));
    let Some(Mesh { shape: Shape::Lines(vertices), labels, .. }) =
        plot_mesh(&field("x' = -y, y' = x", PlotKind::Arrows { normed: false }), region)
    else {
        panic!("arrows")
    };
    assert!(labels.is_empty(), "a field isn't named at an end");
    let arrows = shafts(&vertices);
    // at (k + ½)·0.2 (the round step near 6/20): 30 × 30, none at the origin
    assert_eq!(arrows.len(), 30 * 30, "the places (k + ½)·step miss the origin");
    for ([tx, ty], [hx, hy]) in &arrows {
        let (dx, dy) = (hx - tx, hy - ty);
        assert!((tx * dx + ty * dy).abs() < 1e-4, "perpendicular at ({tx}, {ty})");
        assert!(tx * dy - ty * dx > 0.0, "counterclockwise at ({tx}, {ty})");
    }
}

#[test]
fn slopes_are_one_length_along_the_slope() {
    // y' = x - y: each segment centered on its grid point, of slope x - y there
    let region = plane(Plane::Xy, (-4.0, 4.0), (-2.0, 2.0));
    let vertices = lines(plot_mesh(&field("y' = x - y", PlotKind::Slopes), region));
    // round steps near 8/20 and 4/20: 0.5 and 0.2, so 16 × 20 segments
    assert_eq!(vertices.len(), 2 * 16 * 20);
    let (du, dv) = (0.5, 0.2);
    for pair in vertices.chunks(2) {
        let ([ax, ay, az], [bx, by, _]) = (pair[0].position, pair[1].position);
        let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        let slope = (by - ay) / (bx - ax);
        assert!(close(slope, x - y, 1e-3), "slope {slope} at ({x}, {y})");
        assert_eq!(az, 0.0);
        // the same length in grid spaces, whatever each axis's range
        let cells = ((bx - ax) / du).hypot((by - ay) / dv);
        assert!(close(cells, 0.7, 1e-4), "{cells}");
    }
}

#[test]
fn a_field_is_drawn_in_xy_and_at_z_0_in_3d() {
    let slopes = field("x' = y, y' = -x", PlotKind::Slopes);
    let vertices = lines(plot_mesh(&slopes, Region::ThreeD(DEFAULT_BOUNDS)));
    assert!(vertices.iter().all(|v| v.position[2] == 0.0), "where its solutions are");
    assert_eq!(plot_mesh(&slopes, plane(Plane::Xz, (-1.0, 1.0), (-1.0, 1.0))), None);
    // where the slope isn't defined, no segment: sqrt(x) for x < 0 (the nearest centers
    // to the left are at x = -0.1, whose segments would reach past -0.2)
    let vertices = lines(plot_mesh(
        &field("y' = sqrt(x)", PlotKind::Slopes),
        plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0)),
    ));
    assert!(vertices.iter().all(|v| v.position[0] > -0.2), "none where sqrt(x) is undefined");
}

#[test]
fn a_phase_plane_shows_y_and_y_prime() {
    // Step 5d: y'' = -y from y(0) = 2, y'(0) = 0 is the circle of radius 2 in (y, y')
    let circle = solution("y'' = -y", "(0, 2, 0) phase");
    let xy = plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0));
    let vertices = lines(plot_mesh(&circle, xy));
    assert!(vertices.iter().all(|v| close(v.position[0].hypot(v.position[1]), 2.0, 1e-4)));
    // its field (y', -y) turns clockwise around the center, perpendicular to (y, y')
    let arrows =
        shafts(&lines(plot_mesh(&field_in("y'' = -y", PlotKind::Arrows { normed: false }, true), xy)));
    assert_eq!(arrows.len(), 30 * 30);
    for ([tx, ty], [hx, hy]) in &arrows {
        let (dx, dy) = (hx - tx, hy - ty);
        assert!((tx * dx + ty * dy).abs() < 1e-4 && tx * dy - ty * dx < 0.0, "at ({tx}, {ty})");
    }
}

// ---- points and vectors as values (Step 9c) --------------------------------------------

/// The named point or vector `name` drawn as `kind` (from `from`), read against `defs`.
fn shaped(defs: &[&str], name: &str, kind: PlotKind, from: Option<&str>) -> Plot {
    let list: Vec<mathcore::Definition> =
        defs.iter().map(|d| mathcore::parse_definition(d).unwrap()).collect();
    let resolved = mathcore::Definitions::new(&list).unwrap();
    Plot::shaped(name, kind, from, &resolved, RED).unwrap()
}

const XY: Region = Region::Plane { plane: Plane::Xy, h_range: (-10.0, 10.0), v_range: (-10.0, 10.0) };

#[test]
fn a_named_point_is_a_labelled_dot() {
    let plot = shaped(&["P = (2, 1)"], "P", PlotKind::Point, None);
    let mesh = plot_mesh(&plot, XY).expect("a dot in the xy view");
    assert!(mesh.labels.iter().any(|l| l.place == Place::Dot && l.anchor == [2.0, 1.0, 0.0]));
    assert!(mesh.labels.iter().any(|l| l.text == "P" && l.anchor == [2.0, 1.0, 0.0]));
}

#[test]
fn a_vector_is_an_arrow_of_its_own_length_from_the_origin_or_from_a_point() {
    let v = shaped(&["v = vector(3, 4)"], "v", PlotKind::Arrow, None);
    let vertices = lines(plot_mesh(&v, XY));
    assert_eq!(vertices[0].position, [0.0, 0.0, 0.0]);
    assert!(
        vertices[1].position.iter().zip([3.0, 4.0, 0.0]).all(|(a, b)| close(*a, b, 1e-4)),
        "{:?}",
        vertices[1]
    );

    let from_p = shaped(&["v = vector(3, 4)", "P = (1, 1)"], "v", PlotKind::Arrow, Some("P"));
    let vertices = lines(plot_mesh(&from_p, XY));
    assert_eq!(vertices[0].position, [1.0, 1.0, 0.0]);
    assert!(
        vertices[1].position.iter().zip([4.0, 5.0, 0.0]).all(|(a, b)| close(*a, b, 1e-4)),
        "{:?}",
        vertices[1]
    );

    // under a point, `arrow from Q` is the arrow from Q to the point
    let to_p = shaped(&["P = (3, 4)"], "P", PlotKind::Arrow, Some("(1, 1)"));
    let vertices = lines(plot_mesh(&to_p, XY));
    assert_eq!(vertices[0].position, [1.0, 1.0, 0.0]);
    assert!(vertices[1].position.iter().zip([3.0, 4.0, 0.0]).all(|(a, b)| close(*a, b, 1e-4)));
}

/// In a 2D view a field's arrows are at fixed points of the plane: dragging the view moves
/// the view, not the arrows (the user saw a gradient's arrows slide with a drag). Where two
/// views overlap, they have the same arrows, at the same places.
#[test]
fn arrows_stay_put_when_the_view_is_dragged() {
    let tails = |plot: &Plot, h: (f64, f64), v: (f64, f64)| -> Vec<[i64; 2]> {
        let region = plane(Plane::Xy, h, v);
        let mut found: Vec<[i64; 2]> = shafts(&lines(plot_mesh(plot, region)))
            .into_iter()
            // inside the part both views show
            .filter(|([x, y], _)| (-2.0..=2.6).contains(x) && (-2.0..=2.6).contains(y))
            .map(|([x, y], _)| [(x * 1000.0).round() as i64, (y * 1000.0).round() as i64])
            .collect();
        found.sort_unstable();
        found
    };
    for plot in
        [gradient("z = x^2 + y^2", false), field("x' = -y, y' = x", PlotKind::Arrows { normed: false })]
    {
        let before = tails(&plot, (-3.0, 3.0), (-3.0, 3.0));
        let dragged = tails(&plot, (-2.63, 3.37), (-2.41, 3.59));
        assert!(!before.is_empty());
        assert_eq!(before, dragged, "{}", plot.text());
    }
}

// ---- parametric surfaces (R3f): a mesh over the uv square ----

#[test]
fn a_parametric_surface_is_a_mesh_over_its_uv_square() {
    let surface =
        |text: &str| match mathcore::parse_tuple_with(text, &mathcore::Definitions::default()).unwrap() {
            mathcore::Tuple::Surface(s) => s,
            mathcore::Tuple::Curve(_) => panic!("a surface"),
        };
    let sphere =
        Plot::parametric_surface(surface("(3*cos(u)*sin(v), 3*sin(u)*sin(v), 3*cos(v))"), false, RED)
            .expect("plots");
    let vertices = triangles_of(plot_mesh(&sphere, Region::ThreeD(DEFAULT_BOUNDS)));
    let n = render::meshes::SURFACE_SAMPLES;
    assert_eq!(vertices.len(), (n - 1) * (n - 1) * 6, "two triangles per cell");
    for v in &vertices {
        let r = v.position.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!(close(r, 3.0, 1e-4), "on the sphere of radius 3: {r}");
        assert_eq!(v.color, RED);
    }
    // coloured by height: the bottom of the box to its top, as z = f(x, y) is
    let tall = Plot::parametric_surface(surface("(u, v, 2*v - 10) for v from 0 to 10"), true, RED).unwrap();
    let vertices = triangles_of(plot_mesh(&tall, Region::ThreeD(DEFAULT_BOUNDS)));
    let lowest = vertices.iter().min_by(|a, b| a.position[2].total_cmp(&b.position[2])).unwrap();
    assert_eq!(lowest.color, render::height_color(0.0));
    // no flat picture, as any surface
    assert_eq!(plot_mesh(&sphere, plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))), None);
}

/// A family's members are chosen from the window: one far out shows its dots (sin's zeros go
/// on).
#[test]
fn an_equilibria_window_far_out_shows_a_familys_members() {
    let system = mathcore::parse_ode_with("x' = sin(x), y' = y", &Default::default()).unwrap();
    let plot = document::Plot::equilibria(&system, [1.0, 0.0, 0.0]).unwrap();
    let region =
        render::Region::Plane { plane: document::Plane::Xy, h_range: (1000.0, 1010.0), v_range: (-1.0, 1.0) };
    let mesh = render::plot_mesh(&plot, region).expect("a mesh");
    // πn from 1000 to 1010: n = 319, 320, 321
    assert_eq!(mesh.labels.iter().filter(|l| l.place == render::Place::Dot).count(), 3, "{:?}", mesh.labels);
    assert_eq!(mesh.note, None);
}

/// A map over a real grid: a dot for every (point, x_k), one vertex each, the same whatever
/// the view shows, and a note counting the runs that end early.
#[test]
fn a_diagram_is_one_vertex_a_dot() {
    let lines = "r = grid(2, 3, 5)\nx -> r*x*(1 - x) {x < 0.6}\n    from 0.5 steps 10 skip 7\n";
    let doc = document::load_script(&document::Document::default(), lines).doc;
    let plot = doc.plots().next().expect("a plot").1;
    let region = |h: f64| Region::Plane { plane: Plane::Xy, h_range: (-h, h), v_range: (-h, h) };
    let mesh = plot_mesh(plot, region(10.0)).expect("a mesh");
    assert_eq!(plot_mesh(plot, region(0.1)), Some(mesh.clone()), "the GPU cuts it off");
    let Shape::Dots(dots) = &mesh.shape else { panic!("dots") };
    // r = 2 and 2.25 settle below 0.6; from r = 2.5 on x_1 passes it, and the run ends there
    assert_eq!(dots.len(), 2 * 4);
    assert!(dots.iter().all(|d| d.width == render::DIAGRAM_DOT && d.position[2] == 0.0));
    assert_eq!(dots[0].position[..2], [2.0, 0.5]);
    assert_eq!(
        mesh.note.as_deref(),
        Some("3 of 5 runs end early: the condition no longer holds, or there's no next value")
    );
    let side = Region::Plane { plane: Plane::Xz, h_range: (-1.0, 1.0), v_range: (-1.0, 1.0) };
    assert_eq!(plot_mesh(plot, side), None);
}

/// A label of `place` at (x, y) on screen (the anchors here are screen points).
fn on_screen(text: &str, x: f64, y: f64, place: render::Place) -> render::Label {
    render::Label { text: text.to_string(), anchor: [x, y, 0.0], color: [1.0; 3], place }
}

/// The boxes the names end up in, as the view writes them (7 points a character, 15 high).
fn name_boxes(labels: &[render::Label]) -> Vec<Option<(render::Corner, [f64; 4])>> {
    let all: Vec<&render::Label> = labels.iter().collect();
    let width = |l: &render::Label| 7.0 * l.text.len() as f64;
    let corners = render::label_corners(&all, |a| Some((a[0], a[1])), width, (600.0, 600.0));
    labels
        .iter()
        .zip(corners)
        .filter(|(label, _)| label.place == render::Place::AboveLeft)
        .map(|(label, corner)| {
            corner.map(|corner| {
                let width = 7.0 * label.text.len() as f64;
                let left = label.anchor[0] - if corner.is_left() { width } else { 0.0 };
                let top = label.anchor[1] + corner.down() - 7.5;
                (corner, [left, top, left + width, top + 15.0])
            })
        })
        .collect()
}

fn boxes_meet(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn names_of_close_points_keep_off_each_other_the_dots_and_the_numbers() {
    use render::{Corner, Place};
    let name = "linear center: can't tell";
    // two points 12 points apart on the axis at y = 300, one 6 above the first, and numbers
    let mut labels = Vec::new();
    for (x, y, text) in [(300.0, 300.0, name), (312.0, 300.0, "saddle"), (300.0, 282.0, "saddle")] {
        labels.push(on_screen("", x, y, Place::Dot));
        labels.push(on_screen(text, x, y, Place::AboveLeft));
    }
    for k in 0..12 {
        labels.push(on_screen("-10", 50.0 * f64::from(k), 300.0, Place::AxisH));
    }
    let boxes: Vec<(Corner, [f64; 4])> =
        name_boxes(&labels).into_iter().map(|b| b.expect("all three are written")).collect();
    for (i, (_, a)) in boxes.iter().enumerate() {
        assert!(boxes[..i].iter().all(|(_, b)| !boxes_meet(a, b)), "names {boxes:?}");
        for dot in labels.iter().filter(|l| l.place == Place::Dot) {
            let [x, y] = [dot.anchor[0], dot.anchor[1]];
            assert!(!boxes_meet(a, &[x - 5.0, y - 5.0, x + 5.0, y + 5.0]), "{boxes:?} on a dot");
        }
        // the numbers are under the axis, 3 to 18 points below it
        for k in 0..12 {
            let x = 50.0 * f64::from(k);
            assert!(!boxes_meet(a, &[x - 9.75, 303.0, x + 9.75, 318.0]), "{boxes:?} on a number");
        }
    }
}

#[test]
fn a_name_goes_over_a_number_before_it_is_left_out() {
    use render::{Corner, Place};
    // nothing near is clear but the corners below, which have numbers, and the far ones are
    // taken: the name is still written
    let mut labels = vec![on_screen("abc", 100.0, 100.0, Place::AboveLeft)];
    assert_eq!(name_boxes(&labels)[0].map(|b| b.0), Some(Corner::AboveLeft));
    for y in [86.0, 105.0, 116.0, 70.0, 130.0] {
        for x in [88.0, 112.0] {
            labels.insert(0, on_screen("-100000", x, y, Place::AxisH));
        }
    }
    assert!(name_boxes(&labels)[0].is_some());
}

#[test]
fn an_axis_number_stays_in_the_view() {
    use render::{Place, number_position};
    let view = (200.0, 100.0);
    let text = (20.0, 14.0);
    assert_eq!(number_position(Place::AxisH, (50.0, 40.0), text, view), Some((40.0, 43.0)));
    // the axis below the view, then off its bottom edge
    assert_eq!(number_position(Place::AxisH, (50.0, 500.0), text, view), Some((40.0, 84.0)));
    assert_eq!(number_position(Place::AxisH, (-5.0, 40.0), text, view), None);
    assert_eq!(number_position(Place::AxisV, (100.0, 40.0), text, view), Some((76.0, 33.0)));
    assert_eq!(number_position(Place::AxisV, (10.0, 40.0), text, view), Some((14.0, 33.0)));
    assert_eq!(number_position(Place::Dot, (10.0, 40.0), text, view), None);
}

/// The modulus surface of `value`, a formula of c, over the square of side 2·`half` with
/// `points` points a side.
fn modulus(half: u32, points: u32, value: &str, region: Region) -> Option<Mesh> {
    let grid =
        format!("c = grid(-{half} - {half}i, {half} + {half}i, {points})\nw = {value}\n    plot colormap\n");
    let doc = document::load_script(&document::Document::default(), &grid).doc;
    let (_, plot) = doc.visible_plots().next().expect("a coloring");
    plot_mesh(plot, region)
}

fn triangles(mesh: Option<Mesh>) -> Vec<render::SurfaceVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Triangles(vertices), .. }) => vertices,
        other => panic!("expected triangles, got {other:?}"),
    }
}

#[test]
fn a_value_over_a_grid_in_3d_is_its_modulus_colored_by_its_angle() {
    let vertices = triangles(modulus(2, 41, "c", Region::ThreeD(DEFAULT_BOUNDS)));
    assert_eq!(vertices.len(), 40 * 40 * 6);
    for v in &vertices {
        let [x, y, z] = v.position.map(f64::from);
        // the samples are the grid's own points, a tenth apart
        assert!((x * 10.0 - (x * 10.0).round()).abs() < 1e-5, "{x}");
        assert!((z - x.hypot(y)).abs() < 1e-5, "{:?}", v.position);
        if x.hypot(y) > 0.05 {
            let unit = [x / x.hypot(y), y / x.hypot(y)];
            let hue = render::pictures::domain_color(unit);
            assert!(v.color.iter().zip(hue).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", v);
        }
    }
    // no flat mesh: the xy view's picture is the GPU's
    assert!(modulus(2, 41, "c", plane(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))).is_none());
    // a grid of many points is sampled at 100 a side
    assert_eq!(triangles(modulus(2, 400, "c", Region::ThreeD(DEFAULT_BOUNDS))).len(), 99 * 99 * 6);
}

#[test]
fn a_pole_leaves_the_box_along_a_rim() {
    // |1/c| = 4 on the circle of radius 1/4; the grid's points miss the pole itself or hit it
    let bounds = [(-10.0, 10.0), (-10.0, 10.0), (0.25, 4.0)];
    for points in [40, 41] {
        let vertices = triangles(modulus(2, points, "1/c", Region::ThreeD(bounds)));
        let mut at_top = 0;
        for v in &vertices {
            let [x, y, z] = v.position.map(f64::from);
            assert!((0.25 - 1e-6..=4.0 + 1e-6).contains(&z), "{z} is outside the box");
            let r = x.hypot(y);
            // every vertex is on the surface, the cut ones too
            assert!((z * r - 1.0).abs() < 1e-3, "|w| = {z} at |c| = {r}");
            at_top += usize::from(z > 3.999);
        }
        // the rim is all the way round: many crossings, each at the ceiling
        assert!(at_top > 24, "{at_top} vertices on the ceiling, {points} points");
    }
}

#[test]
fn a_grid_outside_the_box_has_no_surface_and_says_so() {
    let bounds = [(5.0, 10.0), (-10.0, 10.0), (0.0, 10.0)];
    let mesh = modulus(2, 41, "c", Region::ThreeD(bounds)).expect("a note");
    assert!(mesh.note.expect("why").starts_with("no surface"));
}

/// Names side by side keep a few points apart, so two don't read as one.
#[test]
fn names_side_by_side_keep_a_gap() {
    use render::Place;
    // the second name's corner above and to the right would start 2 points after the first ends
    let labels =
        [on_screen("abc", 100.0, 100.0, Place::AboveLeft), on_screen("abc", 123.0, 100.0, Place::AboveLeft)];
    let boxes: Vec<[f64; 4]> = name_boxes(&labels).into_iter().map(|b| b.expect("written").1).collect();
    let apart = boxes_meet(&[boxes[0][0] - 4.0, boxes[0][1], boxes[0][2] + 4.0, boxes[0][3]], &boxes[1]);
    assert!(!apart, "{boxes:?}");
}

/// The hovered curve's marks are placed after the names, so hovering moves none, and marks
/// close together keep off each other.
#[test]
fn marks_keep_off_the_names_and_each_other_and_move_no_name() {
    use render::Place;
    let mut names = vec![on_screen("saddle", 300.0, 300.0, Place::AboveLeft)];
    names.push(on_screen("", 300.0, 300.0, Place::Dot));
    let alone = name_boxes(&names)[0];
    let mut labels: Vec<render::Label> =
        [296.0, 302.0, 308.0].map(|x| on_screen("(0.57735, -0.3849)", x, 300.0, Place::Mark)).to_vec();
    labels.extend(names);
    let all: Vec<&render::Label> = labels.iter().collect();
    let width = |l: &render::Label| 7.0 * l.text.len() as f64;
    let corners = render::label_corners(&all, |a| Some((a[0], a[1])), width, (600.0, 600.0));
    assert_eq!(corners[3], alone.map(|b| b.0));
    let boxes: Vec<[f64; 4]> = labels
        .iter()
        .zip(corners)
        .filter(|(l, _)| l.place != Place::Dot)
        .map(|(l, corner)| {
            let corner = corner.expect("room for all four");
            let w = width(l);
            let left = l.anchor[0] - if corner.is_left() { w } else { 0.0 };
            let top = l.anchor[1] + corner.down() - 7.5;
            [left, top, left + w, top + 15.0]
        })
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes[..i].iter().all(|b| !boxes_meet(a, b)), "{boxes:?}");
    }
    // at the view's right edge a mark is written to the left, inside it
    let edge = [on_screen("(1.5708, 0)", 590.0, 300.0, Place::Mark)];
    let all: Vec<&render::Label> = edge.iter().collect();
    let corners = render::label_corners(&all, |a| Some((a[0], a[1])), width, (600.0, 600.0));
    assert!(corners[0].is_some_and(render::Corner::is_left));
}

/// Panning moves every anchor alike: the same corners at every frame, so no name flickers.
#[test]
fn a_pan_keeps_every_names_corner() {
    use render::Place;
    let crowd: Vec<render::Label> = (0..30)
        .flat_map(|i| {
            let (x, y) = (200.0 + 11.3 * f64::from(i % 7), 250.0 + 9.1 * f64::from(i % 5));
            [on_screen("", x, y, Place::Dot), on_screen("linear center: can't tell", x, y, Place::AboveLeft)]
        })
        .collect();
    let corners = |dx: f64, dy: f64| {
        let all: Vec<&render::Label> = crowd.iter().collect();
        let width = |l: &render::Label| 5.15 * l.text.len() as f64;
        render::label_corners(&all, |a| Some((a[0] + dx, a[1] + dy)), width, (900.0, 700.0))
    };
    let still = corners(0.0, 0.0);
    for step in 1..60 {
        let step = f64::from(step);
        assert_eq!(corners(step * 0.7, step * -1.3), still, "after {step} frames");
    }
}

#[test]
fn a_modulus_surface_asks_for_soft_light() {
    for v in triangles(modulus(2, 11, "c^2 + 1", Region::ThreeD(DEFAULT_BOUNDS))) {
        let length = v.normal.iter().map(|n| n * n).sum::<f32>().sqrt();
        assert!((length - render::SOFT_NORMAL).abs() < 1e-5, "{length}");
    }
}
