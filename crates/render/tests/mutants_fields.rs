//! Arrows, their heads and their places, points and named vectors (O8j).

use document::reading::{Item, Line, read};
use document::{Plane, Plot, PlotKind};
use mathcore::parse_ode_with;
use render::{Mesh, Region, Shape, height_color, plot_mesh, point_shown};

const RED: [f32; 3] = [1.0, 0.0, 0.0];
/// A box with different sides, none centred on 0.
const BOX: Region = Region::ThreeD([(-2.0, 6.0), (1.0, 4.0), (2.0, 4.0)]);

fn view(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

/// The plot `style` draws of the value `definition` names.
fn drawn(definition: &str, style: &str) -> Plot {
    let lines = [Line::new(0, definition, RED), Line::new(1, style, RED)];
    match read(&lines).lines()[1].item.clone() {
        Item::Plot(plot) => *plot,
        other => panic!("not a plot: {other:?}"),
    }
}

fn named(definitions: &[&str], name: &str, from: Option<&str>) -> Plot {
    let list: Vec<mathcore::Definition> =
        definitions.iter().map(|d| mathcore::parse_definition(d).unwrap()).collect();
    let resolved = mathcore::Definitions::new(&list).unwrap();
    Plot::shaped(name, PlotKind::Arrow, from, &resolved, RED).unwrap()
}

type P = [f64; 3];

fn points(mesh: Option<Mesh>) -> Vec<P> {
    match mesh.expect("a mesh").shape {
        Shape::Lines(v) => v.iter().map(|v| v.position.map(f64::from)).collect(),
        other => panic!("not lines: {other:?}"),
    }
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn size(a: P) -> f64 {
    dot(a, a).sqrt()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

fn same(a: P, b: P) -> bool {
    (0..3).all(|i| close(a[i], b[i]))
}

/// An arrow is its shaft (tail, tip), then `heads` strokes from the tip, each 0.3 of the
/// shaft long and 25 degrees off it, in opposite pairs. Returns (tail, shaft).
fn arrow(vertices: &[P], heads: usize) -> (P, P) {
    assert_eq!(vertices.len(), 2 + 2 * heads);
    let (tail, tip) = (vertices[0], vertices[1]);
    let shaft = sub(tip, tail);
    let length = size(shaft);
    let mut sides = Vec::new();
    for stroke in vertices[2..].chunks(2) {
        assert!(same(stroke[0], tip), "a head stroke starts at the tip");
        let along = sub(stroke[1], tip);
        assert!(close(size(along), 0.3 * length), "{along:?} of {length}");
        let cos = -dot(along, shaft) / (size(along) * length);
        assert!(close(cos, 25f64.to_radians().cos()), "{cos}");
        // what is left of the stroke across the shaft
        let across = dot(along, shaft) / (length * length);
        sides.push(sub(along, shaft.map(|c| c * across)));
    }
    for pair in sides.chunks(2) {
        assert!(same(pair[0], pair[1].map(|c| -c)) && size(pair[0]) > 0.01, "{pair:?}");
    }
    if heads == 4 {
        assert!(close(dot(sides[0], sides[2]), 0.0), "the two barbs are at right angles");
    }
    (tail, shaft)
}

#[test]
fn a_plane_arrow_has_a_head_of_two_strokes_in_the_plane() {
    let plot = drawn("F(x, y) = (3, 4)", "arrows normed density 2");
    let v = points(plot_mesh(&plot, view(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))));
    assert!(v.len() >= 6 && v.iter().all(|p| p[2] == 0.0));
    let shafts: Vec<(P, P)> = v.chunks(6).map(|a| arrow(a, 2)).collect();
    // 0.8 of the grid's spacing, along (3, 4)
    let spacing = shafts[1].0[0] - shafts[0].0[0];
    for (_, shaft) in shafts {
        assert!(same(shaft, [0.6 * 0.8 * spacing, 0.8 * 0.8 * spacing, 0.0]), "{shaft:?}");
    }
}

#[test]
fn a_space_arrow_has_four_strokes_around_its_shaft() {
    for components in ["(1, 2, 2)", "(2, -3, 1)", "(0, 1, 10)", "(0, 0, 1)", "(1, 0, 0)"] {
        let plot = drawn(&format!("F(x, y, z) = {components}"), "arrows density 2");
        let v = points(plot_mesh(&plot, BOX));
        assert_eq!(v.len(), 8 * 10, "{components}");
        for a in v.chunks(10) {
            let (_, shaft) = arrow(a, 4);
            // the longest (all, here): 0.9 of the smallest cell's side, the z one
            assert!(close(size(shaft), 0.9), "{components}: {shaft:?}");
        }
    }
}

/// The tails in 3D are the centres of an n by n grid of cells, x fastest.
fn centres(n: usize, u: (f64, f64), v: (f64, f64)) -> Vec<P> {
    let at = |r: (f64, f64), i: usize| r.0 + (r.1 - r.0) * (i as f64 + 0.5) / n as f64;
    (0..n * n).map(|i| [at(u, i % n), at(v, i / n), 0.0]).collect()
}

#[test]
fn in_3d_a_plane_fields_arrows_are_at_the_centres_of_the_boxs_cells() {
    let plot = drawn("F(x, y) = (3, 4)", "arrows density 4");
    let tails: Vec<P> = points(plot_mesh(&plot, BOX)).chunks(6).map(|a| a[0]).collect();
    let expected = centres(4, (-2.0, 6.0), (1.0, 4.0));
    assert_eq!(tails.len(), expected.len());
    assert!(tails.iter().zip(&expected).all(|(a, b)| same(*a, *b)), "{tails:?}");
    // the spacing is the smaller cell side (3/4): the longest is 0.9 of it
    let v = points(plot_mesh(&plot, BOX));
    assert!(close(size(sub(v[1], v[0])), 0.9 * 0.75));
}

#[test]
fn an_odes_arrows_in_3d_are_at_the_same_centres() {
    let system = parse_ode_with("x' = 1, y' = 1", &mathcore::Definitions::default()).unwrap();
    let field = mathcore::plane_field(&system, false).unwrap();
    let plot = Plot::field(field, RED, PlotKind::Arrows { normed: true }).unwrap();
    let tails: Vec<P> = points(plot_mesh(&plot, BOX)).chunks(6).map(|a| a[0]).collect();
    let n = (tails.len() as f64).sqrt().round() as usize;
    assert!(n > 2);
    let expected = centres(n, (-2.0, 6.0), (1.0, 4.0));
    assert!(tails.iter().zip(&expected).all(|(a, b)| same(*a, *b)), "{tails:?}");
}

#[test]
fn in_a_view_the_arrows_are_the_half_steps_in_range() {
    let plot = drawn("F(x, y) = (1, 1)", "arrows normed density 5");
    let (h, v) = ((0.3, 7.7), (-9.2, -2.9));
    let tails: Vec<P> = points(plot_mesh(&plot, view(Plane::Xy, h, v))).chunks(6).map(|a| a[0]).collect();
    for (axis, range) in [(0, h), (1, v)] {
        let mut at: Vec<f64> = tails.iter().map(|t| t[axis]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let step = mathcore::nice_spacing(range.1 - range.0, 5);
        let expected: Vec<f64> = (-100..100)
            .map(|k| (f64::from(k) + 0.5) * step)
            .filter(|p| (range.0..=range.1).contains(p))
            .collect();
        assert_eq!(at.len(), expected.len(), "{at:?} {expected:?}");
        assert!(at.iter().zip(&expected).all(|(a, b)| close(*a, *b)), "{at:?} {expected:?}");
    }
}

#[test]
fn a_range_that_has_no_step_has_no_arrows() {
    let plot = drawn("F(x, y) = (1, 1)", "arrows");
    for h in [(1.0, 1.0), (0.0, f64::INFINITY), (f64::NAN, 1.0)] {
        assert_eq!(plot_mesh(&plot, view(Plane::Xy, h, (-1.0, 1.0))), None, "{h:?}");
    }
}

#[test]
fn a_space_fields_colors_run_from_the_smallest_size_to_the_largest() {
    let plot = drawn("F(x, y, z) = (x + 20, 2y, 3z)", "arrows density 3");
    let Shape::Lines(v) = plot_mesh(&plot, BOX).unwrap().shape else { panic!("lines") };
    let magnitude = |tail: [f32; 3]| {
        let [x, y, z] = tail.map(f64::from);
        size([x + 20.0, 2.0 * y, 3.0 * z])
    };
    let sizes: Vec<f64> = v.chunks(10).map(|a| magnitude(a[0].position)).collect();
    assert_eq!(sizes.len(), 27);
    let low = sizes.iter().copied().fold(f64::INFINITY, f64::min);
    let high = sizes.iter().copied().fold(0.0, f64::max);
    for (a, m) in v.chunks(10).zip(&sizes) {
        let expected = height_color((m - low) / (high - low));
        assert!((0..3).all(|i| (a[0].color[i] - expected[i]).abs() < 1e-3), "{m}: {:?}", a[0].color);
    }
}

#[test]
fn a_field_of_one_size_is_the_scales_middle_color() {
    let plot = drawn("F(x, y, z) = (1, 2, 2)", "arrows density 2");
    let Shape::Lines(v) = plot_mesh(&plot, BOX).unwrap().shape else { panic!("lines") };
    assert!(v.iter().all(|v| v.color == height_color(0.5)), "{:?}", v[0].color);
}

#[test]
fn a_named_vector_is_drawn_true_to_length_with_its_name_at_the_tip() {
    for (definition, from, tail, tip) in [
        ("v = vector(3, -4, 12)", None, [0.0, 0.0, 0.0], [3.0, -4.0, 12.0]),
        ("v = vector(3, -4, 12)", Some("(1, 2, 3)"), [1.0, 2.0, 3.0], [4.0, -2.0, 15.0]),
        ("v = vector(0, 0, 2)", None, [0.0, 0.0, 0.0], [0.0, 0.0, 2.0]),
    ] {
        let mesh = plot_mesh(&named(&[definition], "v", from), BOX_ALL).expect(definition);
        assert!(mesh.labels.iter().any(|l| l.text == "v" && l.anchor == tip), "{:?}", mesh.labels);
        let (at, shaft) = arrow(&points(Some(mesh)), 4);
        assert!(same(at, tail) && same(shaft, sub(tip, tail)), "{definition}: {at:?} {shaft:?}");
    }
}

const BOX_ALL: Region = Region::ThreeD([(-20.0, 20.0); 3]);

#[test]
fn a_named_vector_shows_in_a_view_only_when_it_lies_in_that_plane() {
    let xy = view(Plane::Xy, (-10.0, 10.0), (-10.0, 10.0));
    assert!(plot_mesh(&named(&["v = vector(3, 4)"], "v", None), xy).is_some());
    // out of the plane at its tip, at its tail, or both
    assert!(plot_mesh(&named(&["v = vector(3, 4, 1)"], "v", None), xy).is_none());
    assert!(plot_mesh(&named(&["v = vector(3, 4, -1)"], "v", Some("(0, 0, 1)")), xy).is_none());
    assert!(plot_mesh(&named(&["v = vector(3, 4, 0)"], "v", Some("(0, 0, 1)")), xy).is_none());
    // no length, or too long for the GPU's numbers: nothing
    assert!(plot_mesh(&named(&["v = vector(0, 0, 0)"], "v", None), xy).is_none());
    assert!(plot_mesh(&named(&["v = vector(10^39, 0)"], "v", None), xy).is_none());
    assert!(plot_mesh(&named(&["v = vector(1, 0)"], "v", Some("(10^39, 0)")), xy).is_none());
}

#[test]
fn a_point_too_far_for_the_gpu_or_off_the_plane_is_not_shown() {
    let xy = view(Plane::Xy, (-1.0, 1.0), (-1.0, 1.0));
    assert!(point_shown([1.0, 2.0, 0.0], xy));
    assert!(!point_shown([1.0, 2.0, 3.0], xy));
    assert!(!point_shown([1e300, 0.0, 0.0], xy));
    assert!(!point_shown([f64::NAN, 0.0, 0.0], xy));
}
