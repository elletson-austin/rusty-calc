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
    frame(doc, Cameras::default().for_view(doc.view(), SIZE.0, SIZE.1), SIZE.0, SIZE.1)
}

/// The frame through a 3D camera framed on the box as drawn, as the viewport does.
fn framed_plan(doc: &Document) -> render::Frame {
    let drawn = render::drawn_bounds(doc.view().bounds(), doc.view().scales());
    frame(doc, Camera::ThreeD(Camera3D::default().framed(drawn)), SIZE.0, SIZE.1)
}

#[test]
fn a_scaled_box_is_drawn_as_its_range_over_its_scale() {
    // range y -20 20 at scale 2 looks like the default cube: every corner lands where the
    // default box's does, and the walls (where plots are cut off) stay in world units
    let cube = framed_plan(&doc(&[]));
    let scaled_doc = doc(&["range y -20 20", "scale y 2"]);
    let scaled = framed_plan(&scaled_doc);
    assert_eq!(scaled.region, Region::ThreeD([(-10.0, 10.0), (-20.0, 20.0), (-10.0, 10.0)]));
    for corner in 0..8 {
        let at = |i: usize| if corner & (1 << i) == 0 { -10.0 } else { 10.0 };
        let p = [at(0), at(1), at(2)];
        let (a, b) =
            (cube.world_to_screen(p).unwrap(), scaled.world_to_screen([p[0], 2.0 * p[1], p[2]]).unwrap());
        assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{p:?}: {a:?} vs {b:?}");
    }
    // lit the same as drawn: eye and light are the default cube's
    assert_eq!((scaled.eye, scaled.light), (cube.eye, cube.light));
    assert_eq!(scaled.scale, glam::DVec3::new(1.0, 2.0, 1.0));
    // without a scale, the same range is drawn twice as long
    let long = framed_plan(&doc(&["range y -20 20"]));
    let (top, bottom) = (long.world_to_screen([10.0, 20.0, 10.0]), cube.world_to_screen([10.0, 10.0, 10.0]));
    assert_ne!(top, bottom);
    // picking goes back to world units: the ray under a corner passes through it
    let corner = [10.0, 20.0, -10.0];
    let screen = scaled.world_to_screen(corner).unwrap();
    let (origin, direction) = render::picking::ray_at(&scaled, screen).unwrap();
    let to = glam::DVec3::from_array(corner) - origin;
    assert!(to.cross(direction).length() / direction.length() < 1e-6, "the ray misses {corner:?}");
}

#[test]
fn in_3d_the_axes_then_every_plot() {
    let doc = doc(&["y = x^2", "z = x*y"]);
    let plan = plan(&doc);
    assert_eq!(plan.region, Region::ThreeD(DEFAULT_BOUNDS));
    let keys: Vec<Key> = plan.items.iter().map(|i| i.key).collect();
    let ids: Vec<Key> = doc.plots().map(|(id, _)| Key::Plot(id)).collect();
    assert_eq!(keys, [vec![Key::Axes], ids].concat());
    assert!(matches!(plan.items[0].signature, Signature::Axes { bounds: DEFAULT_BOUNDS, .. }));
    let axes = plan.items[0].signature.build().unwrap();
    let Shape::Lines(vertices) = &axes.shape else { panic!("axes are lines") };
    assert_eq!(vertices[1].position, [10.0, 0.0, 0.0], "the x axis reaches the default box's wall");
    // named, and ticked on the walls facing the default camera (+x, +y)
    assert!(axes.labels.iter().any(|l| l.text == "z"));
    let Signature::Axes { near, .. } = plan.items[0].signature else { panic!() };
    assert_eq!(near, render::NearWalls { x_high: true, y_high: true });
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
    assert_eq!(plan.items[0].signature, Signature::Grid { plane: Plane::Xy, h_range, v_range, size: SIZE });
    let grid = plan.items[0].signature.build().unwrap();
    assert!(grid.labels.iter().all(|l| matches!(l.place, Place::AxisH | Place::AxisV)));
    let curve = plan.items[1].signature.build().unwrap();
    assert!(curve.labels.is_empty(), "the curve's name is in the legend, not on the curve");
}

#[test]
fn fixed_ranges_are_the_region() {
    let doc = doc(&["view xz", "range x 0 10", "range z -1 1", "range stretch"]);
    let plan = plan(&doc);
    assert_eq!(plan.region, Region::Plane { plane: Plane::Xz, h_range: (0.0, 10.0), v_range: (-1.0, 1.0) });
    // stretched to exactly those ranges: the corners land on the view's corners
    let corner = |p: [f64; 3]| plan.world_to_screen(p).unwrap();
    let close = |(a, b): (f64, f64), (c, d): (f64, f64)| (a - c).abs() < 1e-6 && (b - d).abs() < 1e-6;
    assert!(close(corner([0.0, 0.0, -1.0]), (0.0, SIZE.1)), "{:?}", corner([0.0, 0.0, -1.0]));
    assert!(close(corner([10.0, 0.0, 1.0]), (SIZE.0, 0.0)), "{:?}", corner([10.0, 0.0, 1.0]));
}

/// By default a unit is as long on both axes: the fixed ranges widen on the side the window
/// is longer on, about their centers, and the camera (what pan and zoom start from) agrees.
#[test]
fn fixed_ranges_widen_to_the_windows_shape() {
    let doc = doc(&["view xz", "range x 0 10", "range z -1 1"]);
    let plan = plan(&doc);
    // 800 × 500 points: 10 wide is 0.0125 per point, so 6.25 tall
    assert_eq!(
        plan.region,
        Region::Plane { plane: Plane::Xz, h_range: (0.0, 10.0), v_range: (-3.125, 3.125) }
    );
    let corner = |p: [f64; 3]| plan.world_to_screen(p).unwrap();
    let (x, y) = corner([0.0, 0.0, -1.0]);
    assert!((x - 0.0).abs() < 1e-6 && (y - 330.0).abs() < 1e-6, "({x}, {y})");
    // a tall range widens horizontally instead
    let tall = self::doc(&["view xy", "range x -1 1", "range y -5 5"]);
    let Region::Plane { h_range, v_range, .. } = self::plan(&tall).region else { panic!("a plane") };
    assert_eq!(v_range, (-5.0, 5.0));
    assert!((h_range.0 + 8.0).abs() < 1e-9 && (h_range.1 - 8.0).abs() < 1e-9, "{h_range:?}");
    // the camera shows the same ranges, so taking control (pan, zoom) doesn't jump
    let camera = flat(&doc);
    assert_eq!(camera.visible_ranges(SIZE.0, SIZE.1), ((0.0, 10.0), (-3.125, 3.125)));
}

#[test]
fn widened_keeps_the_ranges_it_cannot_shape() {
    let (h, v) = ((0.0, 4.0), (0.0, 4.0));
    assert_eq!(render::widened(h, v, 0.0, 100.0), (h, v));
    assert_eq!(render::widened(h, v, 100.0, 100.0), (h, v));
    assert_eq!(render::widened(h, v, 200.0, 100.0), ((-2.0, 6.0), v));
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
    assert!(grid.labels.iter().any(|l| l.place == Place::AxisH));
    for label in grid.labels.iter().filter(|l| l.place == Place::AxisH) {
        let (x, y) = plan.world_to_screen(label.anchor).unwrap();
        let expected = (label.anchor[0] - h_range.0) / (h_range.1 - h_range.0) * SIZE.0;
        assert!((x - expected).abs() < 1e-6, "{}: x {x}, expected {expected}", label.text);
        assert!((0.0..=SIZE.1).contains(&y), "on the x axis, which is in view: y {y}");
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

// ---- the sampling window: contours aren't re-sampled while a 2D view pans (M6b) ----

fn flat(doc: &Document) -> Camera2D {
    match Cameras::default().for_view(doc.view(), SIZE.0, SIZE.1) {
        Camera::Flat(c) => c,
        Camera::ThreeD(_) => panic!("a 2D view"),
    }
}

/// The signature of the plot drawn `n`th (after the grid).
fn signature(plan: &render::Frame, n: usize) -> Signature {
    // the n-th plot's own item
    let mut own = plan.items.iter().filter(|item| matches!(item.key, Key::Plot(_)));
    own.nth(n).expect("that many plots").signature.clone()
}

#[test]
fn a_new_window_is_the_view_with_a_margin() {
    let view = ((-4.0, 4.0), (-2.0, 3.0));
    let w = render::sample_window(None, Plane::Xy, view.0, view.1);
    assert_eq!((w.plane, w.h_range, w.v_range), (Plane::Xy, (-6.0, 6.0), (-3.25, 4.25)));
}

#[test]
fn the_window_is_kept_while_the_view_stays_inside_it() {
    let w = render::sample_window(None, Plane::Xy, (-4.0, 4.0), (-2.0, 2.0));
    // panned a little, and zoomed in a little: the same window
    assert_eq!(render::sample_window(Some(w), Plane::Xy, (-3.0, 5.0), (-1.5, 2.5)), w);
    assert_eq!(render::sample_window(Some(w), Plane::Xy, (-3.5, 3.5), (-1.8, 1.8)), w);
    // out of it, zoomed out, zoomed in a lot, or another plane: a new one
    let out = render::sample_window(Some(w), Plane::Xy, (0.0, 8.0), (-2.0, 2.0));
    assert_eq!(out.h_range, (-2.0, 10.0));
    assert_ne!(render::sample_window(Some(w), Plane::Xy, (-7.0, 7.0), (-2.0, 2.0)), w);
    assert_ne!(render::sample_window(Some(w), Plane::Xy, (-1.0, 1.0), (-0.5, 0.5)), w);
    assert_ne!(render::sample_window(Some(w), Plane::Xz, (-4.0, 4.0), (-2.0, 2.0)).plane, Plane::Xy);
}

#[test]
fn panning_inside_the_window_keeps_contours_but_redraws_curves() {
    let d = doc(&["contour z = x^2 + y^2", "hessdet z = x^3 - 3x*y^2", "y = x^2", "view xy"]);
    let camera = flat(&d);
    let first = render::frame_with_window(&d, Camera::Flat(camera), SIZE.0, SIZE.1, None);
    let window = first.window.expect("a 2D view has a window");
    let panned = camera.panned(30.0, 10.0, SIZE.0, SIZE.1);
    let second = render::frame_with_window(&d, Camera::Flat(panned), SIZE.0, SIZE.1, Some(window));
    assert_eq!(second.window, Some(window));
    assert_eq!(signature(&second, 0), signature(&first, 0), "the contour's mesh is reused");
    assert_eq!(signature(&second, 1), signature(&first, 1), "so is the hessdet's");
    assert_ne!(signature(&second, 2), signature(&first, 2), "a curve is still drawn over the view");
    // the contour is sampled over the window, not just the view
    let Signature::Plot { region: Region::Plane { h_range, .. }, .. } = signature(&second, 0) else {
        panic!()
    };
    assert_eq!(h_range, window.h_range);
}

#[test]
fn frame_alone_and_3d_need_no_window() {
    let d = doc(&["contour z = x^2 + y^2", "view xy"]);
    assert!(plan(&d).window.is_some(), "frame() makes a fresh one");
    assert_eq!(plan(&doc(&["contour z = x^2 + y^2"])).window, None, "none in 3D");
}

#[test]
fn orbiting_to_the_far_side_moves_the_ticks_to_the_walls_facing_it() {
    let d = doc(&["z = x*y"]);
    let Camera::ThreeD(camera) = Cameras::default().for_view(d.view(), SIZE.0, SIZE.1) else { panic!("3D") };
    let near = |c: Camera3D| match frame(&d, Camera::ThreeD(c), SIZE.0, SIZE.1).items[0].signature {
        Signature::Axes { near, .. } => near,
        _ => panic!("the axes first"),
    };
    let front = near(camera);
    let pixels = |degrees: f64| degrees / render::camera::ORBIT_DEGREES_PER_PIXEL;
    let behind = near(camera.orbited(pixels(180.0), 0.0));
    assert_eq!((behind.x_high, behind.y_high), (!front.x_high, !front.y_high));
    // a small orbit keeps them: the axes aren't rebuilt for it
    assert_eq!(near(camera.orbited(pixels(5.0), 0.0)), front);
}

#[test]
fn a_restricted_plot_brings_its_outline_and_integral() {
    // the user (2026-12-12, reversing R3d5's (A)): a restricted surface its region's
    // outline and its ∫∫ note, a restricted curve its ∫ note (one input: no outline)
    let d = doc(&["z = x*y", "plot z = x*y {x^2 + y^2 <= 1}", "y = x^2 {0 <= x <= 1}"]);
    let keys: Vec<Key> = plan(&d).items.iter().map(|i| i.key).collect();
    let ids: Vec<_> = d.plots().map(|(id, _)| id).collect();
    assert_eq!(
        keys,
        [
            Key::Axes,
            Key::Plot(ids[0]),
            Key::Plot(ids[1]),
            Key::Outline(ids[1]),
            Key::Integral(ids[1]),
            Key::Plot(ids[2]),
            Key::Integral(ids[2]),
        ]
    );
}

#[test]
fn a_searchs_guards_are_not_drawn() {
    // the guards the "+" menu writes on `critical points` and `extrema on …` bound the
    // search, not a plot: no outline, no note (the user, 2026-12-12)
    use document::actions::{Subplot, add_subplot, insert_line};
    let surface = insert_line(&Document::default(), usize::MAX, 0, "z = x*y");
    let d = add_subplot(&surface.doc, surface.value, Subplot::Critical, [document::DEFAULT_RANGE; 3]).doc;
    let d = add_subplot(&d, surface.value, Subplot::Extrema, [document::DEFAULT_RANGE; 3]).doc;
    let restricted = d.plots().filter(|(_, plot)| plot.restriction().has_region()).count();
    assert_eq!(restricted, 2, "both searches are guarded");
    let keys: Vec<Key> = plan(&d).items.iter().map(|i| i.key).collect();
    assert!(keys.iter().all(|key| matches!(key, Key::Axes | Key::Plot(_))), "{keys:?}");
}

#[test]
fn a_guarded_tangent_plane_brings_its_outline_and_integral() {
    let d = doc(&["tangent z = x^2 + y^2 at (1, 2) {-3 <= x <= 5}{-2 <= y <= 6}"]);
    let keys: Vec<Key> = plan(&d).items.iter().map(|i| i.key).collect();
    assert!(keys.iter().any(|key| matches!(key, Key::Outline(_))), "{keys:?}");
    assert!(keys.iter().any(|key| matches!(key, Key::Integral(_))), "{keys:?}");
}

#[test]
fn the_ranges_shown_are_the_views_and_the_box_for_the_rest() {
    let bounds = [(-1.0, 1.0), (-2.0, 2.0), (-3.0, 3.0)];
    assert_eq!(render::shown_ranges(Region::ThreeD(bounds), DEFAULT_BOUNDS), bounds);
    let flat = Region::Plane { plane: Plane::Xz, h_range: (0.0, 5.0), v_range: (-7.0, 7.0) };
    assert_eq!(render::shown_ranges(flat, bounds), [(0.0, 5.0), (-2.0, 2.0), (-7.0, 7.0)]);
}
