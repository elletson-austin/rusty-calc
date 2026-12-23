//! The cameras, the box, the grid, surfaces and level lines, to the number (O8j).

use document::{Document, Plane, Plot, PlotKind, actions};
use glam::{DVec3, DVec4};
use mathcore::parse_equation;
use render::{
    Camera, Camera2D, Camera3D, Cameras, GridLevel, GridVertex, Mesh, NearWalls, Place, Projection, Region,
    Shape, axes_mesh, focus_mesh, frame, grid_mesh, height_color, level_lines, near_walls, plot_mesh, widened,
};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * (1.0 + b.abs())
}

// ---- cameras ---------------------------------------------------------------------------

#[test]
fn the_projections_show_their_field_of_view_and_keep_their_depth_range() {
    let camera = Camera3D { distance: 20.0, fov: 90.0, ..Camera3D::default() };
    let at = |m: glam::DMat4, p: [f64; 3]| {
        let c = m * DVec4::new(p[0], p[1], p[2], 1.0);
        c.truncate() / c.w
    };
    // perspective: from 0.2 to 200 ahead, 45 degrees up reaches the top
    let m = camera.projection_matrix(200.0, 100.0);
    assert!(close(at(m, [0.0, 5.0, -5.0]).y, 1.0) && close(at(m, [10.0, 0.0, -5.0]).x, 1.0));
    assert!(at(m, [0.0, 0.0, -0.2]).z.abs() < 1e-9 && close(at(m, [0.0, 0.0, -200.0]).z, 1.0));
    // orthographic: the view is `distance` tall
    let m = Camera3D { projection: Projection::Orthographic, ..camera }.projection_matrix(200.0, 100.0);
    assert!(close(at(m, [20.0, 10.0, -1.0]).x, 1.0) && close(at(m, [20.0, 10.0, -1.0]).y, 1.0));
    assert!(at(m, [0.0, 0.0, 200.0]).z.abs() < 1e-9 && close(at(m, [0.0, 0.0, -200.0]).z, 1.0));
}

#[test]
fn a_drag_turns_by_the_degrees_per_pixel() {
    let camera = Camera3D { pitch: 10.0, yaw: 100.0, ..Camera3D::default() };
    let turned = camera.orbited(10.0, 5.0);
    assert!(close(turned.yaw, 96.0) && close(turned.pitch, 12.0), "{turned:?}");
}

#[test]
fn framing_fits_the_boxs_sphere_in_the_narrowest_view() {
    let camera = Camera3D::default().framed([(2.0, 6.0), (-1.0, 5.0), (10.0, 22.0)]);
    assert_eq!(camera.center, DVec3::new(4.0, 2.0, 16.0));
    let radius = (4.0f64 * 4.0 + 6.0 * 6.0 + 12.0 * 12.0).sqrt() / 2.0;
    let half_v = 30f64.to_radians();
    let half_h = (half_v.tan() * 0.75).atan();
    let expected = 1.02 * (radius / half_h.sin()).max(2.0 * radius / 0.75);
    assert!(close(camera.distance, expected), "{} {expected}", camera.distance);
    // wide angles: the orthographic view is what needs the room
    let wide = Camera3D { fov: 150.0, ..camera }.framed([(2.0, 6.0), (-1.0, 5.0), (10.0, 22.0)]);
    assert!(close(wide.distance, 1.02 * 2.0 * radius / 0.75), "{}", wide.distance);
}

#[test]
fn moving_goes_the_way_the_camera_faces() {
    let camera = Camera3D { yaw: 0.0, pitch: 30.0, ..Camera3D::default() };
    // it sits toward +x, so forward is -x and right is +y
    let moved = camera.moved(2.0, 3.0);
    assert!((moved.center - camera.center - DVec3::new(-2.0, 3.0, 0.0)).length() < 1e-9, "{moved:?}");
}

#[test]
fn a_view_without_a_size_is_not_panned_or_zoomed_about_a_point() {
    let camera = Camera2D::new(Plane::Xy);
    for (w, h) in [(0.0, 100.0), (100.0, 0.0), (-100.0, 100.0), (100.0, -100.0)] {
        assert_eq!(camera.panned(10.0, 10.0, w, h), camera, "{w} {h}");
        assert_eq!(camera.zoomed_at(0.5, (10.0, 10.0), w, h), camera.zoomed(0.5), "{w} {h}");
    }
    for at in [(f64::NAN, 10.0), (10.0, f64::INFINITY)] {
        assert_eq!(camera.zoomed_at(0.5, at, 100.0, 100.0), camera.zoomed(0.5));
    }
}

#[test]
fn each_views_camera_is_kept_in_its_own_place() {
    let cameras = Cameras::default();
    for plane in [Plane::Xy, Plane::Xz, Plane::Yz] {
        let moved = Camera2D { distance: 7.0, ..Camera2D::new(plane) };
        let with = cameras.with(Camera::Flat(moved));
        let stored = [with.xy, with.xz, with.yz];
        let before = [cameras.xy, cameras.xz, cameras.yz];
        for (new, old) in stored.iter().zip(before) {
            assert_eq!(*new, if new.plane == plane { moved } else { old });
        }
    }
}

#[test]
fn ranges_are_widened_only_for_a_window_and_ranges_with_size() {
    let given = ((0.0, 2.0), (0.0, 1.0));
    for (h, v, width, height) in [
        (given.0, given.1, 0.0, 100.0),
        (given.0, given.1, 100.0, 0.0),
        ((1.0, 1.0), given.1, 100.0, 100.0),
        (given.0, (1.0, 1.0), 100.0, 100.0),
    ] {
        assert_eq!(widened(h, v, width, height), (h, v));
    }
    assert_eq!(widened(given.0, given.1, 100.0, 100.0), ((0.0, 2.0), (-0.5, 1.5)));
}

// ---- the grid --------------------------------------------------------------------------

/// The values of the grid's vertical lines, by level.
fn verticals(mesh: &Mesh, level: GridLevel) -> Vec<f64> {
    let Shape::Grid(v) = &mesh.shape else { panic!("a grid") };
    let is = |a: &GridVertex| a.alpha == level.alpha() && a.width == level.width();
    let mut at: Vec<f64> = v
        .chunks(2)
        .filter(|p| is(&p[0]) && p[0].position[0] == p[1].position[0])
        .map(|p| f64::from(p[0].position[0]))
        .collect();
    at.sort_by(f64::total_cmp);
    at
}

fn all_verticals(mesh: &Mesh) -> Vec<f64> {
    let mut at: Vec<f64> = GridLevel::ALL.iter().flat_map(|&l| verticals(mesh, l)).collect();
    at.sort_by(f64::total_cmp);
    at
}

#[test]
fn a_grid_keeps_the_shorter_sides_step_until_it_would_need_too_many_lines() {
    let across = |h: (f64, f64)| grid_mesh(Plane::Xy, h, (0.0, 20.0), (4000.0, 600.0));
    // 400 units of 1: still steps of 1, too many for fifths
    let at = all_verticals(&across((0.0, 400.0)));
    assert_eq!(at.len(), 401);
    assert!(close(at[1] - at[0], 1.0));
    // 80 units: 400 fine lines, the most there are
    let at = all_verticals(&across((0.0, 80.0)));
    assert!(close(at[1] - at[0], 0.2), "{}", at.len());
    // the longer side gets its own numbers only past the limit
    let labels = |h: (f64, f64)| {
        let values: Vec<f64> = across(h)
            .labels
            .iter()
            .filter(|l| l.place == Place::AxisH)
            .map(|l| l.anchor[0])
            .collect();
        values[1] - values[0]
    };
    assert!(close(labels((0.0, 400.0)), 5.0), "{}", labels((0.0, 400.0)));
    // a view off the origin covers its ranges and no further
    let at = all_verticals(&across((3.05, 23.05)));
    assert!(close(at[0], 3.0) && close(*at.last().unwrap(), 23.2), "{at:?}");
}

#[test]
fn no_numbers_for_an_axis_with_no_room_or_no_step() {
    use render::meshes::label_values;
    for (range, unit, extent) in [
        ((0.0, 1.0), 0.0, 100.0),
        ((0.0, 1.0), f64::INFINITY, 100.0),
        ((1.0, 1.0), 1.0, 100.0),
        ((0.0, 1.0), 1.0, 0.0),
    ] {
        assert!(label_values(range, unit, extent, false).is_empty(), "{range:?} {unit} {extent}");
    }
    assert_eq!(label_values((0.0, 2.0), 1.0, 100.0, false), [0.0, 1.0, 2.0]);
}

// ---- the box ---------------------------------------------------------------------------

#[test]
fn the_near_walls_are_the_eyes_side_of_an_uneven_box() {
    let bounds = [(2.0, 10.0), (-10.0, -2.0), (0.0, 1.0)];
    let at = |x, y| near_walls(bounds, [x, y, 0.0]);
    assert_eq!(at(7.0, -5.0), NearWalls { x_high: true, y_high: true });
    assert_eq!(at(5.0, -7.0), NearWalls { x_high: false, y_high: false });
}

#[test]
fn ticks_and_names_stand_outside_the_box_by_fractions_of_its_spans() {
    let bounds = [(2.0, 12.0), (-4.0, 0.0), (100.0, 200.0)];
    let mesh = axes_mesh(bounds, NearWalls { x_high: true, y_high: false });
    let span = [10.0, 4.0, 100.0];
    // x's numbers: along the bottom edge of the near y wall
    let tick = mesh.labels.iter().find(|l| l.place == Place::Center && l.text == "4").unwrap();
    assert!(close(tick.anchor[0], 4.0) && close(tick.anchor[1], -4.0 - 0.08 * span[1]), "{tick:?}");
    assert!(close(tick.anchor[2], 100.0 - 0.08 * span[2]));
    // and its mark, a shorter step the same way
    let Shape::Lines(v) = &mesh.shape else { panic!("lines") };
    let end = [4.0f32, -4.0 - 0.025 * 4.0, 100.0 - 0.025 * 100.0];
    assert!(v.iter().any(|v| (0..3).all(|i| (v.position[i] - end[i]).abs() < 1e-4)), "{end:?}");
    for (i, name) in ["x", "y", "z"].into_iter().enumerate() {
        let label = mesh.labels.iter().find(|l| l.place == Place::Name && l.text == name).unwrap();
        assert!(close(label.anchor[i], bounds[i].1 + 0.06 * span[i]), "{label:?}");
    }
}

#[test]
fn a_box_too_big_for_the_gpu_drops_what_it_cannot_draw() {
    let mesh = axes_mesh([(0.0, 1e39), (0.0, 1.0), (0.0, 1.0)], NearWalls { x_high: false, y_high: false });
    let Shape::Lines(v) = mesh.shape else { panic!("lines") };
    assert!(v.iter().all(|v| v.position.iter().all(|c| c.is_finite())));
}

// ---- surfaces and level lines ----------------------------------------------------------

#[test]
fn heights_are_colored_along_the_scale() {
    // the five stops are evenly spaced, and between two the color is their mix
    let (a, b) = (height_color(0.25), height_color(0.5));
    let mid = height_color(0.375);
    assert!((0..3).all(|i| (mid[i] - (a[i] + b[i]) / 2.0).abs() < 1e-5), "{mid:?}");
    assert!(height_color(1.0).iter().zip([0.993, 0.906, 0.144]).all(|(a, b)| (a - b).abs() < 1e-5));
    assert_eq!(height_color(f64::NAN), height_color(0.0));
}

#[test]
fn a_surfaces_normals_are_unit_and_perpendicular_to_its_faces() {
    let plot = Plot::graph(parse_equation("z = x*y/5 + 2x - 3y").unwrap(), RED).unwrap();
    let mesh = plot_mesh(&plot, Region::ThreeD([(-1.0, 3.0), (1.0, 2.0), (-50.0, 50.0)])).unwrap();
    let Shape::Triangles(v) = mesh.shape else { panic!("triangles") };
    for t in v.chunks(3) {
        let p = |i: usize| DVec3::from_array(t[i].position.map(f64::from));
        let n = DVec3::from_array(t[0].normal.map(f64::from));
        assert!((n.length() - 1.0).abs() < 1e-4, "{n}");
        for edge in [p(1) - p(0), p(2) - p(0)] {
            assert!(n.dot(edge.normalize()).abs() < 1e-3, "{n} {edge}");
        }
        assert!(n.z < 0.0, "wound one way: {n}");
    }
}

fn contour(text: &str, interval: f64) -> Plot {
    let kind = PlotKind::Contour { interval: Some(interval), bold: Some(2.0) };
    Plot::new(parse_equation(text).unwrap(), RED, kind).unwrap()
}

const XY: Region = Region::Plane { plane: Plane::Xy, h_range: (-6.0, 6.0), v_range: (-6.0, 6.0) };

#[test]
fn a_contour_drawn_wider_than_asked_says_so() {
    assert!(plot_mesh(&contour("z = x + y", 1.0), XY).unwrap().note.is_none());
    let note = plot_mesh(&contour("z = x^2 + y^2", 0.01), XY).unwrap().note.unwrap();
    assert!(note.contains("every 0.01 is too fine"), "{note}");
}

#[test]
fn level_labels_sit_in_the_middle_of_the_window_and_apart() {
    let labels = plot_mesh(&contour("z = x + 0*y", 0.5), XY).unwrap().labels;
    assert!(labels.len() > 2);
    for (i, l) in labels.iter().enumerate() {
        let [x, y, z] = l.anchor;
        assert!(x.abs() < 0.6 * 6.0 && y.abs() < 0.6 * 6.0 && z == 0.0, "{l:?}");
        // on its own level, as near the middle as the earlier labels leave room for
        assert!((x - l.text.parse::<f64>().unwrap()).abs() < 1e-3, "{l:?}");
        for other in &labels[..i] {
            assert!((other.anchor[0] - x).hypot(other.anchor[1] - y) >= 1.0 - 1e-9, "{other:?} {l:?}");
        }
    }
    let first = &labels[0];
    assert!(first.anchor[1].abs() < 0.2, "the first is at the middle height: {first:?}");
}

#[test]
fn the_focused_level_is_that_level_and_wider_if_bold() {
    let plot = contour("z = x + 0*y", 1.0);
    let lines = level_lines(&plot, XY);
    for level in [1.0, 2.0] {
        let Some(Mesh { shape: Shape::Lines(v), .. }) = focus_mesh(&plot, XY, Some(level)) else {
            panic!("level {level}")
        };
        let segments = lines.iter().find(|l| l.0 == level).unwrap().1.len();
        assert_eq!(v.len(), 2 * segments);
        assert!(v.iter().all(|v| (f64::from(v.position[0]) - level).abs() < 1e-3 && v.position[2] == 0.0));
        let width = if level == 2.0 { render::BOLD } else { 1.0 };
        assert!((v[0].width - width * render::FOCUS_WIDTH_FACTOR).abs() < 1e-6, "{}", v[0].width);
    }
}

#[test]
fn a_bigger_box_is_lit_from_further_up() {
    let doc = actions::add_plot(&Document::default(), "z = x*y", None).doc;
    let doc = render_box(&doc);
    let light = frame(&doc, Cameras::default().for_view(doc.view(), 800.0, 600.0), 800.0, 600.0).light;
    // drawn space: the box's middle, then (20, 10, 40) scaled by the box's size
    let view = doc.view();
    let b = view.bounds();
    let scale = view.scales();
    let centre = [0, 1, 2].map(|i| (b[i].0 + b[i].1) / 2.0 / scale[i]);
    let offset = DVec3::from_array([light.x - centre[0], light.y - centre[1], light.z - centre[2]]);
    assert!(offset.x > 0.0 && close(offset.z, 4.0 * offset.y) && close(offset.x, 2.0 * offset.y), "{offset}");
}

fn render_box(doc: &Document) -> Document {
    ["range x 2 12", "range y -4 0", "range z 10 20"]
        .iter()
        .fold(doc.clone(), |doc, line| document::commands::run(&doc, line).doc)
}
