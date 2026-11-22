//! `frame`: what goes on screen for a document and a camera.

use document::{Document, Plane, commands};
use render::{
    Camera, Camera2D, Camera3D, Cameras, DEFAULT_BOUNDS, Key, Place, Region, Shape, Signature, frame,
};

const SIZE: (f64, f64) = (800.0, 500.0);

fn doc(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let outcome = commands::run(&doc, line);
        assert!(
            outcome.messages.iter().all(|m| m.level != document::Level::Error),
            "{line}: {:?}",
            outcome.messages
        );
        outcome.doc
    })
}

/// The frame for the document's own view, through default cameras (as the viewport starts).
fn plan(doc: &Document) -> render::Frame {
    frame(doc, Cameras::default().for_view(doc.view()), SIZE.0, SIZE.1)
}

#[test]
fn in_3d_the_axes_then_every_plot() {
    let doc = doc(&["y = x^2", "z = x*y"]);
    let plan = plan(&doc);
    assert_eq!(plan.region, Region::ThreeD(DEFAULT_BOUNDS));
    let keys: Vec<Key> = plan.items.iter().map(|i| i.key).collect();
    let ids: Vec<Key> = doc.plots().map(|(id, _)| Key::Plot(id)).collect();
    assert_eq!(keys, [vec![Key::Axes], ids].concat());
    assert_eq!(plan.items[0].signature, Signature::Axes { bounds: DEFAULT_BOUNDS });
    let axes = plan.items[0].signature.build().unwrap();
    let Shape::Lines(vertices) = &axes.shape else { panic!("axes are lines") };
    assert_eq!(vertices[1].position, [10.0, 0.0, 0.0], "the x axis reaches the default box's wall");
    assert!(axes.labels.is_empty());
}

#[test]
fn in_2d_a_grid_then_every_plot() {
    let doc = doc(&["view xy", "y = x^2"]);
    let plan = plan(&doc);
    let Region::Plane { plane: Plane::Xy, h_range, v_range } = plan.region else {
        panic!("xy: {:?}", plan.region)
    };
    assert_eq!((h_range, v_range), Camera2D::new(Plane::Xy).visible_ranges(SIZE.0, SIZE.1));
    assert_eq!(plan.items[0].key, Key::Grid);
    assert_eq!(plan.items[0].signature, Signature::Grid { plane: Plane::Xy, h_range, v_range });
    let grid = plan.items[0].signature.build().unwrap();
    assert!(grid.labels.iter().all(|l| matches!(l.place, Place::BottomEdge | Place::LeftEdge)));
    let curve = plan.items[1].signature.build().unwrap();
    assert_eq!(curve.labels.len(), 1, "the curve's name");
}

#[test]
fn fixed_ranges_are_the_region() {
    let doc = doc(&["view xz", "range x 0 10", "range z -1 1"]);
    let plan = plan(&doc);
    assert_eq!(plan.region, Region::Plane { plane: Plane::Xz, h_range: (0.0, 10.0), v_range: (-1.0, 1.0) });
    // stretched to exactly those ranges: the corners land on the view's corners
    let corner = |p: [f64; 3]| plan.world_to_screen(p).unwrap();
    let close = |(a, b): (f64, f64), (c, d): (f64, f64)| (a - c).abs() < 1e-6 && (b - d).abs() < 1e-6;
    assert!(close(corner([0.0, 0.0, -1.0]), (0.0, SIZE.1)), "{:?}", corner([0.0, 0.0, -1.0]));
    assert!(close(corner([10.0, 0.0, 1.0]), (SIZE.0, 0.0)), "{:?}", corner([10.0, 0.0, 1.0]));
}

#[test]
fn a_surface_in_2d_is_listed_but_draws_nothing() {
    let doc = doc(&["view xy", "z = x*y"]);
    let plan = plan(&doc);
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.items[1].signature.build(), None);
}

#[test]
fn world_to_screen_in_3d() {
    let doc = Document::default();
    let camera = Camera3D::default();
    let plan = frame(&doc, Camera::ThreeD(camera), SIZE.0, SIZE.1);
    // the orbit center is in the middle of the view
    let (x, y) = plan.world_to_screen(camera.center.to_array()).unwrap();
    assert!((x - SIZE.0 / 2.0).abs() < 1e-6 && (y - SIZE.1 / 2.0).abs() < 1e-6, "({x}, {y})");
    // z points up: higher on screen means smaller y
    let (_, up) = plan.world_to_screen([0.0, 0.0, 5.0]).unwrap();
    assert!(up < y);
    // behind the camera: nowhere
    let behind = camera.position() + (camera.position() - camera.center);
    assert_eq!(plan.world_to_screen(behind.to_array()), None);
}

#[test]
fn grid_labels_land_on_their_lines() {
    let doc = doc(&["view xy"]);
    let plan = plan(&doc);
    let grid = plan.items[0].signature.build().unwrap();
    let Region::Plane { h_range, .. } = plan.region else { panic!("2D") };
    for label in grid.labels.iter().filter(|l| l.place == Place::BottomEdge) {
        let (x, y) = plan.world_to_screen(label.anchor).unwrap();
        let expected = (label.anchor[0] - h_range.0) / (h_range.1 - h_range.0) * SIZE.0;
        assert!((x - expected).abs() < 1e-6, "{}: x {x}, expected {expected}", label.text);
        assert!((y - SIZE.1).abs() < 1e-6, "on the bottom edge: y {y}");
    }
}

#[test]
fn the_light_is_above_the_box() {
    use render::frame::light_for;
    assert_eq!(
        light_for(DEFAULT_BOUNDS),
        glam::DVec3::new(20.0, 10.0, 40.0),
        "as before, for the default box"
    );
    // a box 10 times taller, centered at z = 100: higher up and farther out
    let tall = light_for([(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]);
    assert!(tall.z > 200.0, "{tall}");
}

#[test]
fn hidden_plots_are_left_out() {
    let doc = doc(&["y = x^2", "z = x*y", "hide z = x*y"]);
    let keys: Vec<Key> = plan(&doc).items.iter().map(|i| i.key).collect();
    let (shown, _) = doc.plots().next().unwrap();
    assert_eq!(keys, [Key::Axes, Key::Plot(shown)]);
}
