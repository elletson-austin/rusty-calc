//! Restrictions: what is cut, what is kept, and the outline (round 35, T).

use document::{Document, Plane, Plot, actions};
use render::meshes::CURVE_SAMPLES;
use render::{
    DEFAULT_BOUNDS, LineVertex, Mesh, Place, Region, Shape, SurfaceVertex, outline_mesh, plot_mesh,
};

fn drawn(row: &str, drawing: &str) -> Plot {
    let mut doc = Document::default();
    for (indent, text) in [(0, row), (1, drawing)] {
        doc = actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    doc.plot(doc.entries()[1].id).expect("a plot").clone()
}

fn flat(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

fn square(half: f64) -> Region {
    flat(Plane::Xy, (-half, half), (-half, half))
}

fn lines(mesh: Option<Mesh>) -> Vec<LineVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Lines(vertices), .. }) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

fn triangles(mesh: Option<Mesh>) -> Vec<SurfaceVertex> {
    match mesh {
        Some(Mesh { shape: Shape::Triangles(vertices), .. }) => vertices,
        other => panic!("expected triangles, got {other:?}"),
    }
}

fn low_high(values: impl Iterator<Item = f32>) -> (f32, f32) {
    values.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn near(a: f32, b: f64, tolerance: f64) -> bool {
    (f64::from(a) - b).abs() <= tolerance
}

#[test]
fn a_segment_is_cut_where_it_crosses_at_either_end() {
    let v = lines(plot_mesh(&drawn("y = 2x", "plot {0.3 <= x <= 1.7}"), square(10.0)));
    let (lo, hi) = low_high(v.iter().map(|v| v.position[0]));
    assert!(near(lo, 0.3, 1e-6) && near(hi, 1.7, 1e-6), "{lo} {hi}");
    let (lo, hi) = low_high(v.iter().map(|v| v.position[1]));
    assert!(near(lo, 0.6, 1e-6) && near(hi, 3.4, 1e-6), "{lo} {hi}");
    // whole segments in the middle, pairs still
    assert_eq!(v.len() % 2, 0);
    assert!(v.chunks(2).all(|s| s[0].position[0] < s[1].position[0]));
}

#[test]
fn a_restriction_on_the_output_reads_it_from_the_inputs() {
    let v = lines(plot_mesh(&drawn("y = 2x", "plot {y <= 1}"), square(10.0)));
    let (_, hi) = low_high(v.iter().map(|v| v.position[0]));
    assert!(near(hi, 0.5, 1e-6), "{hi}");
    // a contour is flat in 2D: its z is worked out again, not read from the point
    let v = lines(plot_mesh(&drawn("z = x^2 + y^2", "contour every 1 {z <= 4.5}"), square(4.0)));
    let radius = |v: &LineVertex| v.position[0].hypot(v.position[1]);
    assert!(v.iter().all(|v| radius(v) < 2.13), "inside the circle of radius √4.5");
    assert!(v.iter().any(|v| near(radius(v), 2.0, 0.05)), "the level 4 is kept");
}

#[test]
fn a_segment_from_a_point_with_no_m_is_left_out() {
    // one sample per unit: the ends of the segments are the even numbers
    let last = (2 * CURVE_SAMPLES - 2) as f64;
    let region = flat(Plane::Xy, (0.0, last), (-1000.0, 1000.0));
    let v = lines(plot_mesh(&drawn("y = x", "plot {x ≠ 4}"), region));
    let has = |a: f32, b: f32| v.chunks(2).any(|s| s[0].position[0] == a && s[1].position[0] == b);
    assert!(has(0.0, 2.0) && has(6.0, 8.0));
    assert!(!has(4.0, 6.0), "no crossing can be said from a point that isn't a number away");
    assert!(!has(2.0, 4.0));
}

#[test]
fn nothing_left_is_no_mesh_unless_a_note_is() {
    assert_eq!(plot_mesh(&drawn("y = x", "plot {x >= 100}"), square(10.0)), None);
    assert_eq!(plot_mesh(&drawn("z = x + 0*y", "plot {x >= 100}"), Region::ThreeD(DEFAULT_BOUNDS)), None);
    let none = drawn("z = x + y", "extrema on x^2 + y^2 = -1 {x >= 0}");
    let mesh = plot_mesh(&none, square(3.0)).expect("the note alone");
    assert!(mesh.note.is_some() && mesh.vertex_count() == 0 && mesh.labels.is_empty());
}

#[test]
fn a_label_stays_when_its_anchor_is_inside_or_on_the_edge() {
    // the extrema of x on the circle: (-1, 0) and (1, 0)
    let dots = |guard: &str| {
        let plot = drawn("z = x + 0*y", &format!("extrema on x^2 + y^2 = 1 {guard}"));
        let mesh = plot_mesh(&plot, square(3.0)).unwrap();
        let mut at: Vec<f64> =
            mesh.labels.iter().filter(|l| l.place == Place::Dot).map(|l| l.anchor[0]).collect();
        at.sort_by(f64::total_cmp);
        at
    };
    assert_eq!(dots(""), [-1.0, 1.0]);
    assert_eq!(dots("{x >= 0}"), [1.0]);
    assert_eq!(dots("{x >= 1}"), [1.0], "on the edge");
}

/// The area of the triangles seen from above.
fn area(v: &[SurfaceVertex]) -> f64 {
    v.chunks(3)
        .map(|t| {
            let p: Vec<[f64; 2]> =
                t.iter().map(|v| [f64::from(v.position[0]), f64::from(v.position[1])]).collect();
            ((p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1])).abs()
                / 2.0
        })
        .sum()
}

#[test]
fn a_clipped_surface_covers_exactly_the_region() {
    let region = Region::ThreeD(DEFAULT_BOUNDS);
    let clipped =
        |guard: &str| triangles(plot_mesh(&drawn("z = x/10 + 0*y", &format!("plot {guard}")), region));
    // a half plane cuts the 20 × 20 square: a strip, a corner triangle, all but a corner
    for (guard, expected) in [
        ("{x <= 0.3}", 20.0 * 10.3),
        ("{x >= 0.3}", 20.0 * 9.7),
        ("{y <= 0.3}", 20.0 * 10.3),
        ("{x + y <= 0.3}", 400.0 - 19.7 * 19.7 / 2.0),
        ("{x + y >= 0.3}", 19.7 * 19.7 / 2.0),
        ("{y - x <= 0.3}", 400.0 - 19.7 * 19.7 / 2.0),
    ] {
        let v = clipped(guard);
        assert_eq!(v.len() % 3, 0);
        assert!((area(&v) - expected).abs() < 0.01, "{guard}: {} not {expected}", area(&v));
        // every vertex still on the plane, facing the same way
        assert!(v.iter().all(|v| near(v.position[2], f64::from(v.position[0]) / 10.0, 1e-5)), "{guard}");
        assert!(v.iter().all(|w| w.normal == v[0].normal), "{guard}");
    }
}

#[test]
fn a_cut_vertex_takes_the_colour_between_its_ends() {
    let region = Region::ThreeD(DEFAULT_BOUNDS);
    let whole = triangles(plot_mesh(&drawn("z = x + 0*y", "plot colormap"), region));
    let cut = triangles(plot_mesh(&drawn("z = x + 0*y", "plot colormap {x <= 0.3}"), region));
    // the grid columns either side of 0.3
    let below = low_high(whole.iter().map(|v| v.position[0]).filter(|x| *x <= 0.3)).1;
    let above = low_high(whole.iter().map(|v| v.position[0]).filter(|x| *x > 0.3)).0;
    let color = |x: f32| whole.iter().find(|v| v.position[0] == x).unwrap().color;
    let along = (0.3 - f64::from(below)) / f64::from(above - below);
    let (a, b) = (color(below), color(above));
    assert_ne!(a, b);
    let on_edge: Vec<_> = cut.iter().filter(|v| near(v.position[0], 0.3, 1e-5)).collect();
    assert!(!on_edge.is_empty());
    for v in on_edge {
        for i in 0..3 {
            let expected = f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * along;
            assert!(near(v.color[i], expected, 1e-5), "{:?}", v.color);
        }
    }
}

// ---- the outline ----

fn bounds(v: &[LineVertex], axis: usize) -> (f32, f32) {
    low_high(v.iter().map(|v| v.position[axis]))
}

#[test]
fn the_outline_of_a_sideways_surface_is_on_its_floor_and_in_its_view() {
    let plot = drawn("x = y + z", "plot {y <= 1}");
    // yz: z is horizontal, y vertical
    let v = lines(outline_mesh(&plot, flat(Plane::Yz, (-3.0, 4.0), (-2.0, 5.0))));
    assert!(v.iter().all(|v| v.position[0] == 0.0 && near(v.position[1], 1.0, 1e-5)));
    assert_eq!(bounds(&v, 2), (-3.0, 4.0));
    assert!(v.iter().all(|v| v.color == plot.color()));
    let v = lines(outline_mesh(&plot, Region::ThreeD([(-7.0, 7.0), (-2.0, 5.0), (-3.0, 4.0)])));
    assert!(v.iter().all(|v| v.position[0] == -7.0 && near(v.position[1], 1.0, 1e-5)));
    assert_eq!(bounds(&v, 2), (-3.0, 4.0));
    assert_eq!(outline_mesh(&plot, square(3.0)), None);
    assert_eq!(outline_mesh(&plot, flat(Plane::Xz, (-3.0, 3.0), (-3.0, 3.0))), None);
}

#[test]
fn the_outline_is_drawn_where_m_has_no_value_beyond_it() {
    // m has no value for x < 0, so that side of 0 ≤ x ≤ 1 is an edge too
    let plot = drawn("z = x*y", "plot {sqrt(x) <= 1}");
    let v = lines(outline_mesh(&plot, square(2.0)));
    let cell = 4.0 / 119.0;
    assert!(v.iter().any(|v| near(v.position[0], 0.0, cell)), "the edge at 0");
    assert!(v.iter().any(|v| near(v.position[0], 1.0, cell)), "the edge at 1");
}
