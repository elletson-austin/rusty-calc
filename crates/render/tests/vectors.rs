//! Step 9a: a vector field's arrows (docs/design/vectors.md): meshes in 3D and in the plane,
//! their colors, and the hover readout.

use document::reading::{Item, Line, read};
use document::{Plane, Plot};
use render::{DEFAULT_BOUNDS, LineVertex, Mesh, Region, Shape, plot_mesh, readout};

/// The arrows of the field defined by `definition` (a vector field), with `arrows_line`
/// under it (`arrows normed`, …).
fn arrows(definition: &str, arrows_line: &str) -> Plot {
    let lines = [Line::new(0, definition, [1.0, 0.0, 0.0]), Line::new(1, arrows_line, [1.0, 0.0, 0.0])];
    match read(&lines).lines()[1].item.clone() {
        Item::Plot(plot) => *plot,
        other => panic!("not a plot: {other:?}"),
    }
}

fn vertices(mesh: Option<Mesh>) -> Vec<LineVertex> {
    match mesh.expect("a mesh").shape {
        Shape::Lines(vertices) => vertices,
        other => panic!("not lines: {other:?}"),
    }
}

fn shaft_length(arrow: &[LineVertex]) -> f32 {
    let (a, b) = (arrow[0].position, arrow[1].position);
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

const BOX: Region = Region::ThreeD(DEFAULT_BOUNDS);

#[test]
fn a_3d_field_fills_the_box_with_a_grid_of_arrows() {
    let plot = arrows("F(x, y, z) = (x, y, z)", "arrows");
    let v = vertices(plot_mesh(&plot, BOX));
    // 7 x 7 x 7 cells, the middle one's field is 0: no arrow; each arrow is a shaft and
    // a head of four strokes
    assert_eq!(v.len(), (7 * 7 * 7 - 1) * 10);
    // every tail is inside the box, at a cell's center
    let cell = 20.0 / 7.0;
    for arrow in v.chunks(10) {
        for c in arrow[0].position {
            assert!(c.abs() < 10.0);
            let cells = (c + 10.0) / cell - 0.5;
            assert!((cells - cells.round()).abs() < 1e-3, "tail at {c}");
        }
    }
    // the longest arrow fits a cell
    let longest = v.chunks(10).map(shaft_length).fold(0.0, f32::max);
    assert!(longest <= cell + 1e-4 && longest > 0.8 * cell, "{longest}");
}

#[test]
fn arrows_are_colored_by_size_and_normed_ones_are_one_length() {
    let scaled = vertices(plot_mesh(&arrows("F(x, y, z) = (x, y, z)", "arrows"), BOX));
    let (shortest, longest) = scaled
        .chunks(10)
        .fold((f32::MAX, 0.0f32), |(lo, hi), a| (lo.min(shaft_length(a)), hi.max(shaft_length(a))));
    assert!(shortest < longest / 3.0);
    let color_of =
        |length: f32| scaled.chunks(10).find(|a| (shaft_length(a) - length).abs() < 1e-6).unwrap()[0].color;
    // the ends of the scale: smallest arrow and largest arrow differ, in the colormap's ends
    assert_ne!(color_of(shortest), color_of(longest));
    assert!(color_of(longest)[0] > 0.9, "yellow at the top: {:?}", color_of(longest));
    // an arrow's own vertices are all one color
    for arrow in scaled.chunks(10) {
        assert!(arrow.iter().all(|v| v.color == arrow[0].color));
    }

    let normed = vertices(plot_mesh(&arrows("F(x, y, z) = (x, y, z)", "arrows normed"), BOX));
    let lengths: Vec<f32> = normed.chunks(10).map(shaft_length).collect();
    assert!(lengths.iter().all(|l| (l - lengths[0]).abs() < 1e-4));
    // color still shows |F|
    assert!(normed.chunks(10).any(|a| a[0].color != normed[0].color));
}

#[test]
fn density_changes_the_grid_and_an_equal_field_is_one_color() {
    let v = vertices(plot_mesh(&arrows("F(x, y, z) = (1, 0, 0)", "arrows density 3"), BOX));
    assert_eq!(v.len(), 27 * 10);
    assert!(v.iter().all(|vertex| vertex.color == v[0].color));
}

#[test]
fn where_the_field_is_undefined_there_is_no_arrow() {
    // x < 0: sqrt is undefined
    let v = vertices(plot_mesh(&arrows("F(x, y, z) = (sqrt(x), 1, 0)", "arrows density 4"), BOX));
    assert_eq!(v.len(), 2 * 4 * 4 * 10);
}

#[test]
fn a_field_in_the_plane_is_flat_like_a_gradient() {
    let plot = arrows("G(x, y) = (-y, x)", "arrows");
    let region = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let v = vertices(plot_mesh(&plot, region));
    // at (k + ½)·0.5 (the round step near 6/15), 12 × 12, none at the origin where G = 0
    assert_eq!(v.len(), 12 * 12 * 6);
    assert!(v.iter().all(|vertex| vertex.position[2] == 0.0 && vertex.color == [1.0, 0.0, 0.0]));
    // in 3D, on the plane z = 0 (R3d5, the user's answer (C))
    let v = vertices(plot_mesh(&plot, BOX));
    assert!(v.iter().all(|vertex| vertex.position[2] == 0.0));
    // and in no other plane
    let xz = Region::Plane { plane: Plane::Xz, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    assert_eq!(plot_mesh(&plot, xz), None);
}

#[test]
fn a_3d_field_in_a_2d_view_says_where_to_look() {
    let plot = arrows("F(x, y, z) = (x, y, z)", "arrows");
    let region = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let mesh = plot_mesh(&plot, region).expect("a note");
    assert_eq!(mesh.vertex_count(), 0);
    assert!(mesh.note.unwrap().contains("3D view"));
}

#[test]
fn hovering_gives_the_field_at_the_cursor() {
    let plot = arrows("G(x, y) = (-y, 2*x)", "arrows");
    let lines = readout([&plot], Plane::Xy, (1.0, 3.0), 0.01);
    assert!(lines.iter().any(|l| l.text == "G:  (-3, 2)"), "{lines:?}");
    // a field of three inputs has nothing to say in the plane
    let three = arrows("F(x, y, z) = (x, y, z)", "arrows");
    assert_eq!(readout([&three], Plane::Xy, (1.0, 3.0), 0.01).len(), 1);
}

#[test]
fn a_gradient_line_draws_the_arrows_of_its_grad_field() {
    // R3d2: `gradient` under a graph draws ∇f as arrows, the same ones a field written
    // out as ∇f draws: f = x²y - y³/3, ∇f = (2xy, x² - y²)
    let gradient = arrows("z = x^2*y - y^3/3", "gradient");
    let field = arrows("G(x, y) = (2*x*y, x^2 - y^2)", "arrows");
    let xy = Region::Plane { plane: Plane::Xy, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    for region in [xy, BOX] {
        let (a, b) = (vertices(plot_mesh(&gradient, region)), vertices(plot_mesh(&field, region)));
        assert!(!a.is_empty() && a.len() == b.len());
        for (p, q) in a.iter().zip(&b) {
            assert!(p.position.iter().zip(q.position).all(|(s, t)| (s - t).abs() < 1e-4), "{p:?} {q:?}");
        }
    }
    // a graph over other inputs: its arrows in their view, on the plane x = 0 in 3D
    let sideways = arrows("x = y*z", "gradient");
    let yz = Region::Plane { plane: Plane::Yz, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let v = vertices(plot_mesh(&sideways, yz));
    assert!(!v.is_empty() && v.iter().all(|vertex| vertex.position[0] == 0.0));
    assert!(vertices(plot_mesh(&sideways, BOX)).iter().all(|vertex| vertex.position[0] == 0.0));
    assert_eq!(plot_mesh(&sideways, xy), None);
}
