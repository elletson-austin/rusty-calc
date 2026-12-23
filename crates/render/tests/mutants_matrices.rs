//! A matrix drawn: the moved lattice, its notes, and its eigenvector lines, to the number (O8j).

use document::{Color, Plane, Plot, PlotKind};
use mathcore::{Definition, Definitions, parse_definition};
use render::{LineVertex, Mesh, Place, Region, Shape, plot_mesh};

const RED: Color = [1.0, 0.0, 0.0];

fn view(h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane: Plane::Xy, h_range, v_range }
}

fn mesh(definition: &str, kind: PlotKind, region: Region) -> Mesh {
    let list: Vec<Definition> = vec![parse_definition(definition).unwrap()];
    let defs = Definitions::new(&list).unwrap();
    let plot = Plot::matrix("A", kind, None, &defs, RED).unwrap();
    plot_mesh(&plot, region).expect("a mesh")
}

fn vertices(mesh: &Mesh) -> &[LineVertex] {
    match &mesh.shape {
        Shape::Lines(vertices) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

fn near(a: [f32; 3], b: [f64; 2]) -> bool {
    (f64::from(a[0]) - b[0]).abs() < 1e-3 && (f64::from(a[1]) - b[1]).abs() < 1e-3 && a[2] == 0.0
}

#[test]
fn the_lattice_is_the_image_of_sixty_one_lines_each_way() {
    // the shorter side of the view is 40 across: a line every 5 (about a tenth, in 1, 2, 5)
    let region = view((-50.0, 50.0), (-20.0, 20.0));
    let m = mesh("A = [[2, 1], [-1, 3]]", PlotKind::Grid, region);
    let v = vertices(&m);
    let apply = |x: f64, y: f64| [2.0 * x + y, -x + 3.0 * y];
    let step = mathcore::nice_spacing(40.0, 10);
    let reach = 30.0 * step;
    // 61 lines each way, then î and ĵ, a shaft and two head strokes each
    assert_eq!(v.len(), 61 * 4 + 2 * 6);
    for (k, lines) in (-30..=30).zip(v.chunks(4)) {
        let at = f64::from(k) * step;
        let ends = [apply(at, -reach), apply(at, reach), apply(-reach, at), apply(reach, at)];
        for (got, want) in lines.iter().zip(ends) {
            assert!(near(got.position, want), "k = {k}: {:?}, not {want:?}", got.position);
            // the moved axes are wide and full color, the lattice thin and dim
            if k == 0 {
                assert!(got.width > 1.5 && got.color == RED);
            } else {
                assert!(got.width == 1.0 && got.color[0] < 0.9 && got.color[0] > 0.0);
            }
        }
    }
    let arrows = &v[61 * 4..];
    assert!(near(arrows[1].position, [2.0, -1.0]) && near(arrows[7].position, [1.0, 3.0]));
}

fn note(definition: &str) -> Option<String> {
    mesh(definition, PlotKind::Grid, view((-10.0, 10.0), (-10.0, 10.0))).note
}

#[test]
fn singular_is_judged_against_the_size_of_the_entries() {
    let singular = |d: &str| note(d).is_some_and(|n| n.contains("singular"));
    assert!(singular("A = [[1, 2], [2, 4]]"));
    assert!(!singular("A = [[2, 1], [1, 3]]"));
    assert!(!singular("A = [[2, 3], [1, 1]]"));
    // det 1e-4 beside entries of 1000 is nothing; det 1e-11 beside entries of 0.001 is not
    assert!(singular("A = [[1000, 0], [0, 10^-7]]"));
    assert!(!singular("A = [[10^-3, 0], [0, 10^-8]]"));
    assert!(note("A = [[0, 0], [0, 0]]").is_some_and(|n| n.contains("zero matrix")));
}

/// The eigen mesh's labels but the origin's dot, as (text, x, y).
fn names(m: &Mesh) -> Vec<(String, f64, f64)> {
    m.labels
        .iter()
        .filter(|l| l.place != Place::Dot)
        .map(|l| (l.text.clone(), l.anchor[0], l.anchor[1]))
        .collect()
}

fn eigen(definition: &str, h: (f64, f64), v: (f64, f64)) -> Mesh {
    mesh(definition, PlotKind::Eigen, view(h, v))
}

/// The line `i`'s direction, a unit vector, and that it runs `long` each way from the origin.
fn direction(m: &Mesh, i: usize, long: f64) -> (f64, f64) {
    let pair = &vertices(m)[2 * i..2 * i + 2];
    let (a, b) = (pair[0].position, pair[1].position);
    let (dx, dy) = (f64::from(b[0]) / long, f64::from(b[1]) / long);
    assert!((dx.hypot(dy) - 1.0).abs() < 1e-4, "{dx} {dy}: {pair:?}");
    assert!(near(a, [-f64::from(b[0]), -f64::from(b[1])]));
    assert!(pair[0].width > 1.0);
    (dx, dy)
}

/// Where the name goes: 0.65 of the way to where the line leaves the view, forward if it can.
fn expected(d: (f64, f64), h: (f64, f64), v: (f64, f64)) -> (f64, f64) {
    let reach = |sign: f64| {
        let along = |(lo, hi): (f64, f64), c: f64| {
            if c * sign > 1e-9 {
                hi.max(0.0) / (c * sign)
            } else if c * sign < -1e-9 {
                lo.min(0.0) / (c * sign)
            } else {
                f64::INFINITY
            }
        };
        along(h, d.0).min(along(v, d.1))
    };
    let (sign, s) = if reach(1.0) > 0.0 { (1.0, reach(1.0)) } else { (-1.0, reach(-1.0)) };
    let s = if s > 0.0 { 0.65 * s } else { 1.0 };
    (sign * s * d.0, sign * s * d.1)
}

#[test]
fn an_eigenvector_line_runs_past_the_view_and_is_named_inside_it() {
    let views = [
        ((-4.0, 8.0), (-3.0, 5.0)),
        ((-8.0, 4.0), (-5.0, 3.0)),
        ((3.0, 9.0), (-9.0, -3.0)),
        ((-9.0, -3.0), (3.0, 9.0)),
        ((3.0, 9.0), (3.0, 9.0)),
        ((-9.0, -3.0), (-9.0, -3.0)),
    ];
    for definition in ["A = [[2, 0], [0, 3]]", "A = [[0, 1], [1, 0]]", "A = [[1, 2], [3, 2]]"] {
        for (h, v) in views {
            let m = eigen(definition, h, v);
            let long = 2.0 * (f64::max(h.0.abs(), h.1.abs()) + f64::max(v.0.abs(), v.1.abs())) + 1.0;
            assert_eq!(vertices(&m).len(), 4, "{definition}");
            let found = names(&m);
            assert_eq!(found.len(), 2);
            for (i, (text, x, y)) in found.iter().enumerate() {
                assert!(text.starts_with("λ = "), "{text}");
                let want = expected(direction(&m, i, long), h, v);
                assert!(
                    (x - want.0).abs() < 1e-3 && (y - want.1).abs() < 1e-3,
                    "{definition} in {h:?} {v:?}, line {i}: ({x}, {y}), not {want:?}"
                );
            }
        }
    }
}
