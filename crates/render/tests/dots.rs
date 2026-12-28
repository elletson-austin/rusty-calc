//! A `dots` line drawn (docs/design/display.md, "Dots under a solve row"): flat in the xy
//! plane at (r, the right side's value), and nothing in any other view.

use document::reading::Item;
use document::{Document, Plane, Plot, load_script};
use render::{DEFAULT_BOUNDS, Place, Region, Shape, plot_mesh};

fn dots(call: &str) -> Plot {
    let doc = load_script(&Document::default(), &format!("solve({call})\n    dots\n")).doc;
    let id = doc.entries().last().unwrap().id;
    match doc.reading_of(id).map(|reading| &reading.item) {
        Some(Item::Plot(plot)) => (**plot).clone(),
        other => panic!("not a plot: {other:?}"),
    }
}

fn plane(plane: Plane, h_range: (f64, f64)) -> Region {
    Region::Plane { plane, h_range, v_range: (-10.0, 10.0) }
}

#[test]
fn plain_dots_over_the_range_shown() {
    let mesh = plot_mesh(&dots("x^2 = x + 2, x"), plane(Plane::Xy, (-10.0, 10.0))).expect("a mesh");
    assert_eq!(mesh.shape, Shape::Lines(Vec::new()));
    let at: Vec<_> = mesh.labels.iter().map(|l| (l.anchor, l.place, l.text.as_str())).collect();
    assert_eq!(at, [([-1.0, 1.0, 0.0], Place::Dot, ""), ([2.0, 4.0, 0.0], Place::Dot, "")]);
    assert_eq!(mesh.note, None);
    // a family follows the range
    let family = dots("sin(x) = 0, x");
    let count = |h| plot_mesh(&family, plane(Plane::Xy, h)).unwrap().labels.len();
    assert_eq!((count((-4.0, 4.0)), count((-7.0, 7.0))), (3, 5));
}

#[test]
fn the_note_comes_with_the_mesh() {
    let mesh = plot_mesh(&dots("x^2 = -1, x"), plane(Plane::Xy, (-10.0, 10.0))).expect("a mesh");
    assert!(mesh.labels.is_empty());
    assert_eq!(mesh.note.as_deref(), Some("no roots to draw here"));
}

#[test]
fn only_the_xy_view_draws_them() {
    let plot = dots("x^2 = x + 2, x");
    for other in [Plane::Xz, Plane::Yz] {
        assert!(plot_mesh(&plot, plane(other, (-10.0, 10.0))).is_none());
    }
    assert!(plot_mesh(&plot, Region::ThreeD(DEFAULT_BOUNDS)).is_none());
}
