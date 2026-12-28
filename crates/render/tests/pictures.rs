//! A picture's grid and colors (`render::pictures`, docs/design/maps.md).

use document::actions::{self, add_preset};
use document::{Document, ObjectId, Plane, Preset};
use render::pictures::{
    Paint, Picture, Start, UNDEFINED_COLOR, count_color, count_position, domain_bar, domain_color,
    picture_bar, pictures, ramp,
};
use render::{height_color, legend};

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
        paint: Paint::Counts,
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
    let counts = |steps| {
        picture_bar(steps).marks.iter().map(|m| m.1.parse::<u32>().expect("a count")).collect::<Vec<_>>()
    };
    assert_eq!(counts(200), [0, 1, 2, 5, 10, 20, 50, 100, 200]);
    assert_eq!(counts(120), [0, 1, 2, 5, 10, 20, 50, 120]); // 100 would run into 120
    assert_eq!(counts(1), [0, 1]);
    assert_eq!(counts(0), [0]);
    let bar = picture_bar(200);
    assert!(bar.marks.windows(2).all(|m| m[0].0 < m[1].0), "{:?}", bar.marks);
    assert_eq!(bar.marks.last(), Some(&(1.0, "200".to_string())));
    assert_eq!(bar.inside_label, "still inside after 200 steps");
    assert_eq!(picture_bar(1).inside_label, "still inside after 1 step");
}

#[test]
fn no_line_makes_a_picture_yet() {
    assert!(pictures(&Document::default()).is_empty());
}

/// The document these lines make, four leading spaces meaning indented.
fn typed(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, text| {
        let trimmed = text.trim_start_matches(' ');
        actions::insert_line(&doc, usize::MAX, u8::from(trimmed.len() < text.len()), trimmed).doc
    })
}

#[test]
fn a_run_over_a_grid_is_a_picture() {
    let row = "z -> z^2 + c {|z| <= 2}";
    let doc = typed(&["c = grid(-2 - 1.5i, 1 + 1.5i, 7)", row, "    from 0 steps 20 colormap"]);
    let [picture] = &pictures(&doc)[..] else { panic!("one picture") };
    assert_eq!((picture.across, picture.up, picture.steps), (7, 7, 20));
    assert_eq!((picture.lo, picture.hi), ([-2.0, -1.5], [1.0, 1.5]));
    assert_eq!((picture.start, picture.constants.len()), (Start::Fixed([0.0; 2]), 0));
    // a Julia set: each point is a start, and the constant is read
    let julia = typed(&[
        "c = -1 + 0i",
        "p = grid(-1 - i, 1 + i, 5)",
        "z -> z^2 + c - 0i*z {|z| <= 2}",
        "    from p steps 9 colormap",
    ]);
    assert_eq!(pictures(&julia)[0].start, Start::Point);
    // one the GPU can't run isn't asked for
    let lacking =
        typed(&["c = grid(-1 - i, 1 + i, 5)", "z -> erf(z) + c {|z| <= 2}", "    from 0 steps 9 colormap"]);
    assert!(pictures(&lacking).is_empty());

    // the legend: the bar, and the cursor's cell with how long its point goes on
    let at = |cursor: (f64, f64)| {
        let plots = doc.visible_plots().map(|(_, plot)| plot);
        let row = legend(plots, Plane::Xy, Some((cursor, 0.01))).rows.remove(0);
        assert_eq!(row.value, None);
        row.picture.expect("a picture's part").at
    };
    assert_eq!(at((0.05, 0.02)).as_deref(), Some("c = 0 + 0i: still inside after 20 steps"));
    assert_eq!(at((1.1, -0.1)).as_deref(), Some("c = 1 + 0i: leaves after 3 steps"));
    assert_eq!(at((5.0, 0.0)), None);
    let plots = doc.visible_plots().map(|(_, plot)| plot);
    assert!(legend(plots, Plane::Xz, None).rows[0].picture.is_none());
}

/// Domain coloring's known colors: the hue is the angle, the lightness the size.
#[test]
fn a_values_color_is_its_angle_and_size() {
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6);
    // |w| = 1: the pure hues
    assert!(close(domain_color([1.0, 0.0]), [1.0, 0.0, 0.0]));
    assert!(close(domain_color([-1.0, 0.0]), [0.0, 1.0, 1.0]));
    let third = std::f64::consts::TAU / 3.0;
    assert!(close(domain_color([third.cos(), third.sin()]), [0.0, 1.0, 0.0]));
    assert!(close(domain_color([third.cos(), -third.sin()]), [0.0, 0.0, 1.0]));
    // a zero is black, a pole and an overflow toward white, no value grey
    assert_eq!(domain_color([0.0, 0.0]), [0.0; 3]);
    assert!(domain_color([1e-6, 0.0]).iter().all(|&c| c < 0.01));
    assert!(domain_color([1e9, 0.0]).iter().all(|&c| c > 0.99));
    assert_eq!(domain_color([f64::INFINITY, 0.0]), [1.0; 3]);
    assert!(domain_color([1e308, 1e308]).iter().all(|&c| c > 0.99));
    assert_eq!(domain_color([f64::NAN, 0.0]), UNDEFINED_COLOR);
    let bar = domain_bar();
    assert_eq!(bar.colors[bar.colors.len() / 2], [1.0, 0.0, 0.0]);
    assert!(close(bar.colors[0], bar.colors[bar.colors.len() - 1]));
}

#[test]
fn a_value_over_a_grid_is_a_picture_and_read_at_the_cursor() {
    let doc = typed(&["c = grid(-2 - 2i, 2 + 2i, 5)", "w = c^2 + 1", "    plot colormap"]);
    let [picture] = &pictures(&doc)[..] else { panic!("one picture") };
    assert_eq!((picture.across, picture.up, picture.steps, picture.paint), (5, 5, 1, Paint::Values));
    let at = |doc: &Document, cursor: (f64, f64)| {
        let plots = doc.visible_plots().map(|(_, plot)| plot);
        let row = legend(plots, Plane::Xy, Some((cursor, 0.01))).rows.remove(0);
        row.picture.expect("a picture's part").at
    };
    assert_eq!(at(&doc, (1.1, 0.9)).as_deref(), Some("c = 1 + 1i: w = 1 + 2i, |w| = 2.23607, arg = 1.10715"));
    assert_eq!(at(&doc, (9.0, 0.0)), None);
    let pole = typed(&["c = grid(-1 - i, 1 + i, 3)", "w = 1/c", "    plot colormap"]);
    assert_eq!(at(&pole, (0.0, 0.0)).as_deref(), Some("c = 0 + 0i: w has no value"));
}
