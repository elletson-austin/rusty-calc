//! A picture's grid and colors (`render::pictures`, docs/design/maps.md).

use document::actions::add_preset;
use document::{Document, ObjectId, Preset};
use render::height_color;
use render::pictures::{Picture, Start, count_color, count_position, picture_bar, pictures, ramp};

fn id() -> ObjectId {
    let doc = add_preset(&Document::default(), Preset::Lorenz).doc;
    doc.entries()[0].id
}

fn picture(lo: [f64; 2], hi: [f64; 2], across: u32, up: u32) -> Picture {
    Picture {
        id: id(),
        map: String::new(),
        constants: vec![],
        lo,
        hi,
        across,
        up,
        start: Start::Point,
        steps: 10,
    }
}

#[test]
fn the_grids_points_are_the_cells_centres() {
    let p = picture([-2.0, -1.0], [1.0, 1.0], 7, 5);
    assert_eq!(p.spacing(), [0.5, 0.5]);
    assert_eq!(p.point(0, 0), [-2.0, -1.0]);
    assert_eq!(p.point(6, 4), [1.0, 1.0]);
    assert_eq!(p.cells(), ([-2.25, -1.25], [1.25, 1.25]));
    // no width: the cells are as wide as they are high
    let line = picture([3.0, 0.0], [3.0, 4.0], 1, 5);
    assert_eq!(line.cells(), ([2.5, -0.5], [3.5, 4.5]));
}

#[test]
fn points_closer_than_f32_tells_apart_are_not_drawn() {
    assert!(picture([-2.0, -1.5], [1.0, 1.5], 600, 600).resolvable());
    assert!(picture([0.5, 0.5], [0.5001, 0.5001], 600, 600).resolvable());
    assert!(!picture([0.5, 0.5], [0.500001, 0.500001], 600, 600).resolvable());
    // one direction is enough, and a single point has no neighbour
    assert!(!picture([1000.0, 0.0], [1000.01, 1.0], 600, 2).resolvable());
    assert!(picture([1000.0, 0.0], [1000.0, 1.0], 1, 5).resolvable());
}

#[test]
fn counts_are_colored_by_their_logarithm() {
    assert_eq!(count_position(0, 200), 0.0);
    assert_eq!(count_position(200, 200), 1.0);
    assert_eq!(count_position(0, 0), 0.0);
    assert!((count_position(3, 15) - 0.5).abs() < 1e-12); // ln 4 is half of ln 16
    assert_eq!(count_color(3, 15), height_color(0.5));
    // the sampled ramp keeps the colormap's own corners
    let ramp = ramp();
    for quarter in 0..=4 {
        assert_eq!(ramp[quarter * 16], height_color(quarter as f64 / 4.0));
    }
}

#[test]
fn the_bar_marks_round_counts_up_to_the_steps() {
    let counts = |steps| picture_bar(steps).marks.iter().map(|m| m.1).collect::<Vec<_>>();
    assert_eq!(counts(200), [0, 1, 2, 5, 10, 20, 50, 100, 200]);
    assert_eq!(counts(120), [0, 1, 2, 5, 10, 20, 50, 120]); // 100 would run into 120
    assert_eq!(counts(1), [0, 1]);
    assert_eq!(counts(0), [0]);
    let bar = picture_bar(200);
    assert!(bar.marks.windows(2).all(|m| m[0].0 < m[1].0), "{:?}", bar.marks);
    assert_eq!(bar.marks.last(), Some(&(1.0, 200)));
    assert_eq!(bar.inside_label, "still inside after 200 steps");
    assert_eq!(picture_bar(1).inside_label, "still inside after 1 step");
}

#[test]
fn no_line_makes_a_picture_yet() {
    assert!(pictures(&Document::default()).is_empty());
}
