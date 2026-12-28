//! Constrained extrema drawn: the points, the curve's clipping and the notes (round 35, T).

use document::{Color, Document, Plane, Plot, actions};
use mathcore::{CurveShape, MAX_CONSTRAINED_POINTS, curve_of_extrema};
use render::{Label, LineVertex, Mesh, Place, Region, Shape, plot_mesh};

fn extrema(surface: &str, under: &str) -> Plot {
    let mut doc = Document::default();
    for (indent, text) in [(0, surface), (1, under)] {
        doc = actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    doc.plot(doc.entries()[1].id).expect("a plot").clone()
}

fn flat(plane: Plane, h_range: (f64, f64), v_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range }
}

fn note(plot: &Plot, region: Region) -> Option<String> {
    plot_mesh(plot, region).expect("a mesh").note
}

fn vertices(mesh: &Mesh) -> &[LineVertex] {
    match &mesh.shape {
        Shape::Lines(vertices) => vertices,
        other => panic!("expected lines, got {other:?}"),
    }
}

fn dots(mesh: &Mesh) -> Vec<[f64; 3]> {
    mesh.labels.iter().filter(|l| l.place == Place::Dot).map(|l| l.anchor).collect()
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-8)
}

#[test]
fn a_note_of_nothing_found_names_each_inputs_range() {
    let plot = extrema("z = x + y", "extrema on x^2 + y^2 = -1");
    assert_eq!(
        note(&plot, flat(Plane::Xy, (-1.0, 2.0), (-3.0, 4.0))).unwrap(),
        "no extrema found on x^2 + y^2 = -1 in -1 ≤ x ≤ 2, -3 ≤ y ≤ 4"
    );
    let boxed = Region::ThreeD([(-1.0, 2.0), (-3.0, 4.0), (-5.0, 6.0)]);
    assert_eq!(note(&plot, boxed).unwrap(), "no extrema found on x^2 + y^2 = -1 in -1 ≤ x ≤ 2, -3 ≤ y ≤ 4");
    // x = f(y, z) takes its inputs' ranges, in yz (z horizontal) or the box
    let side = extrema("x = y + z", "extrema on y^2 + z^2 = -1");
    let expected = "no extrema found on y^2 + z^2 = -1 in -3 ≤ y ≤ 4, -5 ≤ z ≤ 6";
    assert_eq!(note(&side, boxed).unwrap(), expected);
    assert_eq!(note(&side, flat(Plane::Yz, (-5.0, 6.0), (-3.0, 4.0))).unwrap(), expected);
    for plane in [Plane::Xy, Plane::Xz] {
        assert_eq!(plot_mesh(&side, flat(plane, (-1.0, 1.0), (-1.0, 1.0))), None);
    }
}

#[test]
fn a_guard_on_both_sides_replaces_its_inputs_range_only() {
    let region = flat(Plane::Xy, (-1.0, 2.0), (-3.0, 4.0));
    let guarded = |guard: &str| {
        note(&extrema("z = x + y", &format!("extrema on x^2 + y^2 = -1 {guard}")), region).unwrap()
    };
    assert_eq!(guarded("{-7 <= x <= 8}"), "no extrema found on x^2 + y^2 = -1 in -7 ≤ x ≤ 8, -3 ≤ y ≤ 4");
    assert_eq!(guarded("{-7 <= y <= 8}"), "no extrema found on x^2 + y^2 = -1 in -1 ≤ x ≤ 2, -7 ≤ y ≤ 8");
    // one side alone bounds nothing
    assert_eq!(guarded("{x <= 8}"), "no extrema found on x^2 + y^2 = -1 in -1 ≤ x ≤ 2, -3 ≤ y ≤ 4");
}

#[test]
fn a_searched_answer_that_finds_nothing_says_it_is_approximate() {
    let plot = extrema("z = x + y", "extrema on sin(x) + sin(y) = 5");
    assert_eq!(
        note(&plot, flat(Plane::Xy, (-1.0, 2.0), (-3.0, 4.0))).unwrap(),
        "no extrema found on sin(x) + sin(y) = 5 in -1 ≤ x ≤ 2, -3 ≤ y ≤ 4, approximate"
    );
}

#[test]
fn points_in_3d_are_on_the_surface_on_their_own_axes() {
    // y + z on y² + z² = 1: x = ±√2 at y = z = ±√½
    let plot = extrema("x = y + z", "extrema on y^2 + z^2 = 1");
    let mesh = plot_mesh(&plot, Region::ThreeD(render::DEFAULT_BOUNDS)).unwrap();
    let (r, h) = (2f64.sqrt(), 0.5f64.sqrt());
    let at = dots(&mesh);
    assert_eq!(at.len(), 2);
    assert!(at.iter().any(|p| close(*p, [r, h, h])), "{at:?}");
    assert!(at.iter().any(|p| close(*p, [-r, -h, -h])), "{at:?}");
    assert!(vertices(&mesh).iter().all(|v| {
        let [x, y, z] = v.position;
        (x - (y + z)).abs() < 1e-5 && (y.hypot(z) - 1.0).abs() < 0.01
    }));
    // flat in yz: no height
    let mesh = plot_mesh(&plot, flat(Plane::Yz, (-2.0, 2.0), (-2.0, 2.0))).unwrap();
    assert!(dots(&mesh).iter().all(|p| p[0] == 0.0));
    assert!(vertices(&mesh).iter().all(|v| v.position[0] == 0.0));
    assert_eq!(mesh.note, None);
}

#[test]
fn each_point_is_a_dot_then_its_word_in_the_plots_colour() {
    let plot = extrema("z = y + 0*x", "extrema on y = x^3 + x^2");
    // y' = x(3x + 2): a max of y at x = -2/3 (4/27), a min at 0
    let mesh = plot_mesh(&plot, flat(Plane::Xy, (-2.0, 2.0), (-2.0, 2.0))).unwrap();
    let color: Color = plot.color();
    assert_eq!(mesh.labels.len(), 4);
    let mut words = Vec::new();
    for pair in mesh.labels.chunks(2) {
        let [dot, word]: &[Label; 2] = pair.try_into().unwrap();
        assert_eq!((dot.place, word.place), (Place::Dot, Place::AboveLeft));
        assert_eq!((dot.text.as_str(), dot.color, word.color), ("", color, color));
        assert_eq!(dot.anchor, word.anchor);
        words.push((word.text.clone(), word.anchor[0] < -0.5));
    }
    words.sort();
    assert_eq!(words, [("max".to_string(), true), ("min".to_string(), false)]);
    assert!(vertices(&mesh).iter().all(|v| v.color == color));
}

#[test]
fn the_box_cuts_off_the_curve_and_the_dots_above_it() {
    // z = x + y on the unit circle reaches ±√2
    let plot = extrema("z = x + y", "extrema on x^2 + y^2 = 1");
    for (z, kept) in [((-10.0, 1.0), -1.0), ((-1.0, 10.0), 1.0)] {
        let mesh = plot_mesh(&plot, Region::ThreeD([(-2.0, 2.0), (-2.0, 2.0), z])).unwrap();
        let at = dots(&mesh);
        assert_eq!(at.len(), 1, "{z:?}");
        assert!(at[0][2] * kept > 0.0);
        assert_eq!(mesh.labels.len(), 2);
        let v = vertices(&mesh);
        assert!(!v.is_empty() && v.len() % 2 == 0);
        // both ends of a segment are in the box, to the sample
        assert!(v.iter().all(|v| f64::from(v.position[2]) >= z.0 && f64::from(v.position[2]) <= z.1));
        assert!(v.chunks(2).all(|s| (s[0].position[0] - s[1].position[0]).abs() < 0.05
            && (s[0].position[1] - s[1].position[1]).abs() < 0.05));
    }
}

#[test]
fn a_singular_point_is_labelled_and_is_something_found() {
    // on (t², t³) the sum also has a maximum at t = −2/3, x = 4/9: just outside this view
    let plot = extrema("z = x + y", "extrema on y^2 = x^3");
    let mesh = plot_mesh(&plot, flat(Plane::Xy, (-0.4, 0.4), (-0.4, 0.4))).unwrap();
    let words: Vec<&str> =
        mesh.labels.iter().filter(|l| l.place == Place::AboveLeft).map(|l| l.text.as_str()).collect();
    assert_eq!(words, ["singular"]);
    assert_eq!(mesh.note, None);
    assert!(close(dots(&mesh)[0], [0.0; 3]));
}

#[test]
fn a_curve_of_extrema_cant_be_listed_and_says_why() {
    // f = sin x + sin y is 1 all along its constraint
    let plot = extrema("z = sin(x) + sin(y)", "extrema on sin(x) + sin(y) = 1");
    let mesh = plot_mesh(&plot, flat(Plane::Xy, (-3.0, 3.0), (-3.0, 3.0))).unwrap();
    let why = curve_of_extrema("z", &[1.0], CurveShape::Curve, true);
    assert_eq!(mesh.note, Some(format!("can't tell: {why}")));
    assert!(mesh.labels.is_empty() && !vertices(&mesh).is_empty());
}

#[test]
fn a_long_list_is_cut_and_said_so() {
    // y = -sin x: an extremum every π
    let plot = extrema("z = y + 0*x", "extrema on y + sin(x) = 0");
    let wide = |half: f64| flat(Plane::Xy, (-half, half), (-2.0, 2.0));
    let mesh = plot_mesh(&plot, wide(10.0)).unwrap();
    // π/2 + πm within ±10: m = -3 … 2
    assert_eq!(dots(&mesh).len(), 6);
    assert_eq!(mesh.note, None);
    let cut =
        format!("more than {MAX_CONSTRAINED_POINTS} extrema: the first {MAX_CONSTRAINED_POINTS} are shown");
    let mesh = plot_mesh(&plot, wide(1000.0)).unwrap();
    assert_eq!(dots(&mesh).len(), MAX_CONSTRAINED_POINTS);
    assert_eq!(mesh.note, Some(cut));
}
