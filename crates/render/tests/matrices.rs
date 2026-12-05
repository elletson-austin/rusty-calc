//! Steps 9e and 9f: a 2×2 matrix's meshes (docs/design/vectors-matrices.md, decision 5): the
//! grid moved by it, the morph at a t, the eigenvector lines.

use document::{Color, Plane, Plot, PlotKind};
use mathcore::{Definition, Definitions, parse_definition};
use render::{LineVertex, Mesh, Place, Region, Shape, plot_mesh};

const RED: Color = [1.0, 0.0, 0.0];
const XY: Region = Region::Plane { plane: Plane::Xy, h_range: (-10.0, 10.0), v_range: (-10.0, 10.0) };

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap()
}

fn mesh(texts: &[&str], kind: PlotKind, slider: Option<&str>) -> Mesh {
    let plot = Plot::matrix("A", kind, slider, &defs(texts), RED).unwrap();
    plot_mesh(&plot, XY).expect("a mesh")
}

fn vertices(mesh: &Mesh) -> &[LineVertex] {
    match &mesh.shape {
        Shape::Lines(vertices) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

/// The segments of a mesh as (from, to) in the plane.
fn segments(mesh: &Mesh) -> Vec<([f32; 2], [f32; 2])> {
    vertices(mesh)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| ([p[0].position[0], p[0].position[1]], [p[1].position[0], p[1].position[1]]))
        .collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn the_identity_leaves_the_lattice_where_it_was() {
    let m = mesh(&["A = [[1, 0], [0, 1]]"], PlotKind::Grid, None);
    // every lattice segment is axis-parallel and lies on a whole multiple of the unit step
    let lattice: Vec<_> = segments(&m)
        .into_iter()
        .filter(|(a, b)| (a[0] - b[0]).abs() > 1.0 || (a[1] - b[1]).abs() > 1.0)
        .collect();
    assert!(lattice.len() >= 120, "{}", lattice.len());
    for (a, b) in lattice {
        let vertical = (a[0] - b[0]).abs() < 1e-4;
        let horizontal = (a[1] - b[1]).abs() < 1e-4;
        assert!(vertical || horizontal, "{a:?} {b:?}");
    }
}

#[test]
fn a_shear_slants_the_vertical_lines_and_lands_i_and_j_at_the_columns() {
    let m = mesh(&["A = [[1, 1], [0, 1]]"], PlotKind::Grid, None);
    // x → x + y: a vertical line x = k becomes the slope-1 line through (k, 0)
    let slanted = segments(&m)
        .into_iter()
        .filter(|(a, b)| (a[0] - b[0]).abs() > 1.0 && (a[1] - b[1]).abs() > 1.0)
        .count();
    assert!(slanted >= 55, "{slanted}");
    // î lands at (1, 0) and ĵ at (1, 1), labelled with the matrix's name
    let label = |text: &str| m.labels.iter().find(|l| l.text == text).map(|l| l.anchor);
    assert_eq!(label("A·î"), Some([1.0, 0.0, 0.0]));
    assert_eq!(label("A·ĵ"), Some([1.0, 1.0, 0.0]));
}

#[test]
fn a_rotation_by_a_quarter_turn_swaps_the_axes() {
    let m = mesh(&["A = [[0, -1], [1, 0]]"], PlotKind::Grid, None);
    let label = |text: &str| m.labels.iter().find(|l| l.text == text).map(|l| l.anchor);
    assert_eq!(label("A·î"), Some([0.0, 1.0, 0.0]));
    assert_eq!(label("A·ĵ"), Some([-1.0, 0.0, 0.0]));
}

#[test]
fn a_singular_matrix_collapses_the_grid_with_nothing_divided_by_zero() {
    for text in ["A = [[1, 2], [2, 4]]", "A = [[0, 0], [0, 0]]", "A = [[1, 0], [0, 0]]"] {
        let m = mesh(&[text], PlotKind::Grid, None);
        assert!(vertices(&m).iter().all(|v| v.position.iter().all(|c| c.is_finite())), "{text}");
        assert!(
            m.note.as_deref().is_some_and(|n| n.contains("singular") || n.contains("zero matrix")),
            "{text}: {:?}",
            m.note
        );
    }
    // rank 1: every segment lies on the one line y = 2x
    let line = mesh(&["A = [[1, 2], [2, 4]]"], PlotKind::Grid, None);
    // (the lattice, not the two arrows to the columns, whose heads lean off it)
    for (a, b) in segments(&line).into_iter().filter(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]) > 5.0) {
        assert!((a[1] - 2.0 * a[0]).abs() < 1e-2 && (b[1] - 2.0 * b[0]).abs() < 1e-2, "{a:?} {b:?}");
    }
    // the zero matrix: a dot at the origin, no segments
    let zero = mesh(&["A = [[0, 0], [0, 0]]"], PlotKind::Grid, None);
    assert!(vertices(&zero).is_empty());
    assert!(zero.labels.iter().any(|l| l.place == Place::Dot && l.anchor == [0.0, 0.0, 0.0]));
}

#[test]
fn a_morph_is_the_grid_at_one_minus_t_identity_plus_t_a() {
    // t = 0: the identity's arrows, î at (1, 0); t = 1: the matrix's; half way: the average
    let at = |t: &str| {
        let m = mesh(&[&format!("s = {t}"), "A = [[3, 0], [0, 5]]"], PlotKind::Morph, Some("s"));
        let anchor = |text: &str| m.labels.iter().find(|l| l.text == text).expect(text).anchor;
        (anchor("A·î"), anchor("A·ĵ"), m.note)
    };
    assert_eq!(at("0").0, [1.0, 0.0, 0.0]);
    assert_eq!(at("0").1, [0.0, 1.0, 0.0]);
    assert_eq!(at("1").0, [3.0, 0.0, 0.0]);
    assert_eq!(at("1").1, [0.0, 5.0, 0.0]);
    let half = at("0.5");
    assert_eq!((half.0, half.1), ([2.0, 0.0, 0.0], [0.0, 3.0, 0.0]));
    assert_eq!(half.2.as_deref(), Some("s = 0.5"));
}

#[test]
fn a_big_matrix_is_a_mesh_with_a_note_and_no_vertices() {
    let m = mesh(&["A = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]"], PlotKind::Grid, None);
    assert!(vertices(&m).is_empty());
    assert!(m.note.as_deref().is_some_and(|n| n.contains("3D")), "{:?}", m.note);
}

#[test]
fn eigen_lines_pass_through_the_origin_along_the_eigenvectors_with_their_lambda() {
    let m = mesh(&["A = [[2, 1], [1, 2]]"], PlotKind::Eigen, None);
    let lines = segments(&m);
    assert_eq!(lines.len(), 2);
    // λ = 1 along (1, -1) and λ = 3 along (1, 1): each segment is symmetric about the origin
    for (a, b) in &lines {
        assert!(near([a[0] + b[0], a[1] + b[1]], [0.0, 0.0]), "{a:?} {b:?}");
    }
    let along = |(a, b): &([f32; 2], [f32; 2])| (b[1] - a[1]) / (b[0] - a[0]);
    assert!(near([along(&lines[0]), 0.0], [-1.0, 0.0]) && near([along(&lines[1]), 0.0], [1.0, 0.0]));
    let names: Vec<&str> = m.labels.iter().map(|l| l.text.as_str()).collect();
    assert!(names.contains(&"λ = 1") && names.contains(&"λ = 3"), "{names:?}");
    // each λ is named inside the view, on its own line
    for label in m.labels.iter().filter(|l| l.text.starts_with('λ')) {
        let [x, y, _] = label.anchor;
        assert!(x.abs() <= 10.0 && y.abs() <= 10.0, "{:?}", label.anchor);
        let slope = if label.text == "λ = 1" { -1.0 } else { 1.0 };
        assert!((y - slope * x).abs() < 1e-9, "{label:?}");
    }
}

#[test]
fn complex_eigenvalues_draw_nothing_and_say_so() {
    let m = mesh(&["A = [[0, -1], [1, 0]]"], PlotKind::Eigen, None);
    assert!(vertices(&m).is_empty());
    assert!(m.note.as_deref().is_some_and(|n| n.contains("complex")), "{:?}", m.note);
    let scale = mesh(&["A = [[2, 0], [0, 2]]"], PlotKind::Eigen, None);
    assert!(vertices(&scale).is_empty());
    assert!(scale.note.as_deref().is_some_and(|n| n.contains("every direction")), "{:?}", scale.note);
}

#[test]
fn the_other_planes_and_the_box_are_handled() {
    let plot = Plot::matrix("A", PlotKind::Grid, None, &defs(&["A = [[1, 1], [0, 1]]"]), RED).unwrap();
    let xz = Region::Plane { plane: Plane::Xz, h_range: (-10.0, 10.0), v_range: (-10.0, 10.0) };
    assert!(plot_mesh(&plot, xz).is_none());
    assert!(plot_mesh(&plot, Region::ThreeD(render::DEFAULT_BOUNDS)).is_some());
}
