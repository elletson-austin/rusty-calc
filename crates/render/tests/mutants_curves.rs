//! Curves, parametric curves and solutions, to the vertex (round 35, T).

use document::{Color, Plane, Plot};
use mathcore::{Axis, parse_equation};
use render::meshes::{CURVE_SAMPLES, CURVE_WIDTH_2D, curve_axis_in_plane};
use render::{LineVertex, Mesh, Region, Shape, plot_mesh};

const RED: Color = [1.0, 0.0, 0.0];

/// One sample per unit: 2·CURVE_SAMPLES − 1 samples over 0..LAST.
const LAST: f64 = (2 * CURVE_SAMPLES - 2) as f64;

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), RED).unwrap()
}

fn flat(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

fn vertices(mesh: Option<Mesh>) -> Vec<LineVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Lines(vertices), .. }) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

/// Whether the first segment (0 to 2, its midpoint at 1) is drawn.
fn first_segment(v: &[LineVertex], along: usize) -> bool {
    v.chunks(2).any(|s| s[0].position[along] == 0.0 && s[1].position[along] == 2.0)
}

/// y at 0, 1 and 2 are a, m and b; 0 after that.
fn step_curve(a: &str, m: &str, b: &str) -> String {
    format!("{{x < 0.5: {a}, x < 1.5: {m}, x < 2.5: {b}, 0}}")
}

#[test]
fn the_axis_a_curve_runs_along() {
    let cases = [
        ("y = x^2", Plane::Xy, Some(Axis::X)),
        ("x = y^2", Plane::Xy, Some(Axis::Y)),
        ("y = 3", Plane::Xy, Some(Axis::X)),
        ("x = 3", Plane::Xy, Some(Axis::Y)),
        ("z = x", Plane::Xy, None),
        ("z = x", Plane::Xz, Some(Axis::X)),
        // yz: z is horizontal, y vertical
        ("y = 3", Plane::Yz, Some(Axis::Z)),
        ("z = 2", Plane::Yz, Some(Axis::Y)),
        ("y = z", Plane::Yz, Some(Axis::Z)),
        ("y = x", Plane::Yz, None),
        ("y = x", Plane::Xz, None),
    ];
    for (text, plane, axis) in cases {
        let eq = parse_equation(text).unwrap();
        assert_eq!(curve_axis_in_plane(&eq, plane), axis, "{text} in {plane:?}");
    }
}

#[test]
fn a_curve_runs_across_the_range_of_its_own_axis() {
    let region = flat(Plane::Xy, (-5.0, 7.0), (-2.0, 3.0));
    let v = vertices(plot_mesh(&graph("y = x"), region));
    assert_eq!(v.len(), 2 * (CURVE_SAMPLES - 1));
    assert_eq!((v[0].position, v[v.len() - 1].position), ([-5.0, -5.0, 0.0], [7.0, 7.0, 0.0]));
    let v = vertices(plot_mesh(&graph("x = y"), region));
    assert_eq!((v[0].position, v[v.len() - 1].position), ([-2.0, -2.0, 0.0], [3.0, 3.0, 0.0]));
    assert!(v.iter().all(|v| v.width == CURVE_WIDTH_2D && v.color == RED));
}

#[test]
fn in_3d_a_constant_curve_runs_along_the_first_other_axis() {
    let region = Region::ThreeD([(-1.0, 1.0), (-2.0, 2.0), (-3.0, 3.0)]);
    for (text, from, to) in [
        ("y = 1", [-1.0, 1.0, 0.0], [1.0, 1.0, 0.0]),
        ("z = 1", [-1.0, 0.0, 1.0], [1.0, 0.0, 1.0]),
        ("x = 1", [1.0, -2.0, 0.0], [1.0, 2.0, 0.0]),
        ("y = z", [0.0, -3.0, -3.0], [0.0, 3.0, 3.0]),
    ] {
        let v = vertices(plot_mesh(&graph(text), region));
        assert_eq!((v[0].position, v[v.len() - 1].position), (from, to), "{text}");
        assert!(v.iter().all(|v| v.width == 1.0), "3D curves are one line wide");
    }
}

#[test]
fn a_jump_breaks_a_curve_only_past_a_twentieth_of_the_output_span() {
    // a jump of 1 with its midpoint outside the ends: 0.05·span is 0.95, then 1, then 1.05
    let plot = graph(&format!("y = {}", step_curve("0", "5", "1")));
    let drawn = |span: f64| {
        let region = flat(Plane::Xy, (0.0, LAST), (0.0, span));
        first_segment(&vertices(plot_mesh(&plot, region)), 0)
    };
    assert!(!drawn(19.0), "a jump of 1 is over 0.95");
    assert!(drawn(20.0), "exactly a twentieth is not big");
    assert!(drawn(21.0));
    // falling, the same
    let plot = graph(&format!("y = {}", step_curve("1", "5", "0")));
    let region = flat(Plane::Xy, (0.0, LAST), (0.0, 19.0));
    assert!(!first_segment(&vertices(plot_mesh(&plot, region)), 0));
}

#[test]
fn a_sideways_curve_and_a_3d_one_measure_the_jump_on_their_output() {
    let sideways = graph("x = {y < 0.5: 0, y < 1.5: 5, y < 2.5: 1, 0}");
    for (span, drawn) in [(19.0, false), (21.0, true)] {
        let region = flat(Plane::Xy, (0.0, span), (0.0, LAST));
        assert_eq!(first_segment(&vertices(plot_mesh(&sideways, region)), 1), drawn, "xy {span}");
        let plot = graph(&format!("y = {}", step_curve("0", "5", "1")));
        let region = Region::ThreeD([(0.0, LAST), (0.0, span), (0.0, 500.0)]);
        assert_eq!(first_segment(&vertices(plot_mesh(&plot, region)), 0), drawn, "3D {span}");
    }
}

#[test]
fn a_big_jump_is_kept_only_when_the_midpoint_lies_between_the_ends() {
    let region = flat(Plane::Xy, (0.0, LAST), (0.0, 20.0));
    let drawn = |a: &str, m: &str, b: &str| {
        let plot = graph(&format!("y = {}", step_curve(a, m, b)));
        first_segment(&vertices(plot_mesh(&plot, region)), 0)
    };
    for (a, m, b) in [("0", "5", "10"), ("10", "5", "0"), ("0", "0", "10"), ("0", "10", "10")] {
        assert!(drawn(a, m, b), "{a} {m} {b} goes one way");
    }
    for (a, m, b) in [("0", "12", "10"), ("5", "0", "10"), ("10", "0", "5"), ("-10", "0", "-12")] {
        assert!(!drawn(a, m, b), "{a} {m} {b} turns");
    }
    // an undefined midpoint breaks a big jump, not a small one
    assert!(!drawn("0", "sqrt(-1)", "10"));
    assert!(drawn("0", "sqrt(-1)", "0.5"));
    // an undefined end is never drawn
    assert!(!drawn("sqrt(-1)", "0", "0"));
    assert!(!drawn("0", "0", "sqrt(-1)"));
}

fn parametric(text: &str) -> Plot {
    let curve = mathcore::parse_parametric_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::parametric(curve, RED).unwrap()
}

#[test]
fn a_parametric_jump_is_measured_against_the_curves_own_extent() {
    // x = t/100 has no jumps; y steps 0, 5, 1 and later reaches `top`: its extent
    let range = format!("for t from 0 to {LAST}");
    let region = flat(Plane::Xy, (-100.0, 100.0), (-1000.0, 1000.0));
    let drawn = |low: f64, top: f64| {
        let y = format!("{{t < 0.5: 0, t < 1.5: 5, t < 2.5: 1, t < 3.5: {low}, t < 4.5: {top}, 0}}");
        let v = vertices(plot_mesh(&parametric(&format!("(t/100, {y}) {range}")), region));
        v.chunks(2).any(|s| s[0].position[0] == 0.0 && s[1].position[0] == 0.02)
    };
    assert!(!drawn(0.0, 19.0), "extent 19: a jump of 1 is over 0.95");
    assert!(drawn(0.0, 21.0), "extent 21");
    assert!(drawn(-10.0, 11.0), "extent 21, from -10 to 11");
    assert!(!drawn(-9.0, 10.0), "extent 19, from -9 to 10");
    // a sample with no value doesn't count in the extent
    assert!(!drawn(0.0, f64::from(19)) && !drawn(0.0, 5.0));
}

#[test]
fn an_undefined_sample_leaves_the_extent_alone() {
    let y = "{t < 0.5: 0, t < 1.5: 5, t < 2.5: 1, t < 3.5: sqrt(-1), t < 4.5: 21, 0}";
    let plot = parametric(&format!("(t/100, {y}) for t from 0 to {LAST}"));
    let v = vertices(plot_mesh(&plot, flat(Plane::Xy, (-100.0, 100.0), (-30.0, 30.0))));
    assert!(v.chunks(2).any(|s| s[0].position[0] == 0.0 && s[1].position[0] == 0.02));
}

#[test]
fn a_parametric_curve_shows_only_in_the_plane_it_lies_in() {
    let square = |plane| flat(plane, (-2.0, 2.0), (-2.0, 2.0));
    for (text, lies_in) in [
        ("(cos(t), sin(t))", Plane::Xy),
        ("(cos(t), 0, sin(t))", Plane::Xz),
        ("(0, cos(t), sin(t))", Plane::Yz),
    ] {
        let plot = parametric(text);
        for plane in Plane::ALL {
            assert_eq!(plot_mesh(&plot, square(plane)).is_some(), plane == lies_in, "{text} {plane:?}");
        }
        let v = vertices(plot_mesh(&plot, Region::ThreeD(render::DEFAULT_BOUNDS)));
        assert_eq!(v.len(), 2 * (CURVE_SAMPLES - 1));
        assert!(v.iter().all(|v| v.width == 1.0 && v.color == RED));
        let v = vertices(plot_mesh(&plot, square(lies_in)));
        assert!(v.iter().all(|v| v.width == CURVE_WIDTH_2D));
    }
}

fn solution(system: &str, from: &str) -> Plot {
    let system = mathcore::parse_ode_with(system, &mathcore::Definitions::default()).unwrap();
    let solution = mathcore::parse_solution_with(&system, from, &mathcore::Definitions::default()).unwrap();
    Plot::solution(solution, RED).unwrap()
}

#[test]
fn a_solution_shows_flat_only_in_xy_and_joins_its_steps() {
    let square = |plane| flat(plane, (-2.0, 2.0), (-2.0, 2.0));
    for (system, from) in [("y' = 1", "(0, 0)"), ("x' = y, y' = -x", "(1, 0)")] {
        let plot = solution(system, from);
        assert!(plot_mesh(&plot, square(Plane::Xy)).is_some(), "{system}");
        assert_eq!(plot_mesh(&plot, square(Plane::Xz)), None, "{system}");
        assert_eq!(plot_mesh(&plot, square(Plane::Yz)), None, "{system}");
        let v = vertices(plot_mesh(&plot, square(Plane::Xy)));
        // each step starts where the one before it ended
        assert!(v[1..v.len() - 1].chunks(2).all(|s| s[0] == s[1]));
        assert!(v.iter().all(|v| v.width == CURVE_WIDTH_2D && v.color == RED));
    }
    let helix = solution("x' = -y, y' = x, z' = 1", "(1, 0, 0)");
    for plane in Plane::ALL {
        assert_eq!(plot_mesh(&helix, square(plane)), None);
    }
    assert!(plot_mesh(&helix, Region::ThreeD(render::DEFAULT_BOUNDS)).is_some());
}
