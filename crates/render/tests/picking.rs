//! Picking in the 3D view: the ray under the cursor, which tangent dot it's on, and where
//! a dragged point lands on its surface.

use document::{Document, commands};
use glam::DVec3;
use render::picking::{
    DOT_GRAB_RADIUS, dot_at, dragged_point, ray_at, round_for_view, surface_hit, value_under,
};
use render::{Camera, Camera3D, Cameras, Frame, Projection, frame};

const SIZE: (f64, f64) = (800.0, 600.0);

fn doc(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| commands::run(&doc, line).doc)
}

fn plan(doc: &Document, projection: Projection) -> Frame {
    let camera = Camera3D { projection, ..Cameras::default().three_d };
    frame(doc, Camera::ThreeD(camera), SIZE.0, SIZE.1)
}

/// How far `point` is from the ray.
fn distance_to_ray(origin: DVec3, direction: DVec3, point: DVec3) -> f64 {
    (point - origin).cross(direction.normalize()).length()
}

#[test]
fn the_ray_under_a_point_passes_through_it() {
    let doc = Document::default();
    for projection in [Projection::Perspective, Projection::Orthographic] {
        let plan = plan(&doc, projection);
        for p in [[0.0, 0.0, 0.0], [3.0, -4.0, 5.0], [-9.0, 9.0, -9.0]] {
            let screen = plan.world_to_screen(p).unwrap();
            let (origin, direction) = ray_at(&plan, screen).unwrap();
            let d = distance_to_ray(origin, direction, DVec3::from_array(p));
            assert!(d < 1e-6, "{projection:?} {p:?}: {d}");
        }
    }
}

#[test]
fn the_dot_under_the_pointer() {
    let doc = doc(&["z = x^2 + y^2", "tangent z = x^2 + y^2 at (1, 2)"]);
    let plan = plan(&doc, Projection::Perspective);
    let (tangent_id, _) = doc.plots().nth(1).unwrap();
    let (x, y) = plan.world_to_screen([1.0, 2.0, 5.0]).unwrap();
    assert_eq!(dot_at(&doc, &plan, (x, y)), Some(tangent_id));
    assert_eq!(dot_at(&doc, &plan, (x + DOT_GRAB_RADIUS - 1.0, y)), Some(tangent_id), "close is enough");
    assert_eq!(dot_at(&doc, &plan, (x + DOT_GRAB_RADIUS + 3.0, y)), None);
    // not in 2D, and not when the point is outside the box (its dot isn't drawn)
    let flat = frame(&doc, Cameras::default().for_view(&doc_view_xy(), SIZE.0, SIZE.1), SIZE.0, SIZE.1);
    assert_eq!(dot_at(&doc, &flat, (x, y)), None);
    let low = self::doc(&["range z -10 4", "tangent z = x^2 + y^2 at (1, 2)"]);
    let low_plan = plan_of(&low);
    let (x, y) = low_plan.world_to_screen([1.0, 2.0, 5.0]).unwrap();
    assert_eq!(dot_at(&low, &low_plan, (x, y)), None);
}

fn doc_view_xy() -> document::ViewState {
    doc(&["view xy"]).view().clone()
}

fn plan_of(doc: &Document) -> Frame {
    frame(doc, Cameras::default().for_view(doc.view(), SIZE.0, SIZE.1), SIZE.0, SIZE.1)
}

#[test]
fn a_dragged_point_lands_on_the_surface_under_the_cursor() {
    let doc = doc(&["tangent z = (x^2 + y^2)/8 at (1, 1)"]);
    let plan = plan(&doc, Projection::Perspective);
    let tangent = doc.plots().next().unwrap().1.tangent_plane().unwrap();
    let bounds = doc.view().bounds();
    let f = |u: f64, v: f64| (u * u + v * v) / 8.0;
    for (u, v) in [(2.0, 4.0), (-3.0, 5.0), (6.0, -1.0), (-6.0, -5.0)] {
        let ray = ray_at(&plan, plan.world_to_screen([u, v, f(u, v)]).unwrap()).unwrap();
        let [pu, pv] = dragged_point(tangent, ray, bounds).unwrap();
        // the answer is on the surface, and on the ray (the surface's first crossing, which
        // may be a nearer wall of the bowl in front of (u, v))
        let hit = DVec3::new(pu, pv, f(pu, pv));
        let d = distance_to_ray(ray.0, ray.1, hit);
        assert!(d < 1e-6, "({u}, {v}) → ({pu}, {pv}): {d} off the ray");
    }
    // a point facing the camera is hit itself
    let ray = ray_at(&plan, plan.world_to_screen([2.0, 4.0, f(2.0, 4.0)]).unwrap()).unwrap();
    let [pu, pv] = dragged_point(tangent, ray, bounds).unwrap();
    assert!((pu - 2.0).abs() < 1e-6 && (pv - 4.0).abs() < 1e-6, "({pu}, {pv})");
}

#[test]
fn off_the_surface_the_point_slides_at_its_height_and_stays_in_the_box() {
    // z = 50 + x is above the default box everywhere, so no ray meets it inside: the point follows
    // the level plane through it instead, clamped to the box's walls
    let doc = doc(&["tangent z = 50 + x + 0*y at (0, 0)"]);
    let plan = plan_of(&doc);
    let bounds = doc.view().bounds();
    let tangent = doc.plots().next().unwrap().1.tangent_plane().unwrap();
    let ray = ray_at(&plan, (5.0, 5.0)).unwrap(); // the view's top left corner
    let [u, v] = dragged_point(tangent, ray, bounds).unwrap();
    assert!((-10.0..=10.0).contains(&u) && (-10.0..=10.0).contains(&v), "({u}, {v})");
}

#[test]
fn rounding_to_what_a_pixel_shows() {
    // a box 20 wide shows to about 0.02: two decimals
    assert_eq!(round_for_view(1.234_567, 20.0), 1.23);
    assert_eq!(round_for_view(-0.004, 20.0), 0.0, "no -0");
    // a box 0.002 wide: about six
    assert_eq!(round_for_view(0.001_234_567, 0.002), 0.001_235);
    assert_eq!(round_for_view(1234.5678, 20_000.0), 1235.0);
}

#[test]
fn a_hidden_tangent_plane_cant_be_grabbed() {
    let doc = doc(&["tangent z = x^2 + y^2 at (1, 2)", "hide tangent z = x^2 + y^2 at (1, 2)"]);
    let plan = plan(&doc, Projection::Perspective);
    let (x, y) = plan.world_to_screen([1.0, 2.0, 5.0]).unwrap();
    assert_eq!(dot_at(&doc, &plan, (x, y)), None);
}

// ---- points ----

use render::picking::{Move, drag_to, lifted};
use render::{Region, point_shown};

#[test]
fn points_show_where_they_lie() {
    let in_xy = Region::Plane { plane: document::Plane::Xy, h_range: (-5.0, 5.0), v_range: (-5.0, 5.0) };
    let in_xz = Region::Plane { plane: document::Plane::Xz, h_range: (-5.0, 5.0), v_range: (-5.0, 5.0) };
    let box_ = Region::ThreeD([(-10.0, 10.0); 3]);
    assert!(point_shown([1.0, 2.0, 0.0], in_xy), "(1, 2) lies in xy");
    assert!(!point_shown([1.0, 2.0, 0.0], in_xz), "…but not in xz (its y isn't 0)");
    assert!(!point_shown([1.0, 2.0, 3.0], in_xy), "(1, 2, 3) is off the xy plane");
    assert!(point_shown([1.0, 2.0, 3.0], box_));
    assert!(!point_shown([1.0, 2.0, 30.0], box_), "outside the box");
}

#[test]
fn dragging_a_point_in_2d_follows_the_cursor_in_that_plane() {
    let doc = doc(&["(1, 2)", "view xy"]);
    let plan = plan_of(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let (x, y) = plan.world_to_screen([1.0, 2.0, 0.0]).unwrap();
    assert_eq!(dot_at(&doc, &plan, (x, y)), Some(id));
    let to = plan.world_to_screen([3.0, -4.0, 0.0]).unwrap();
    let Some(Move::Point([px, py, pz])) = drag_to(&doc, &plan, id, to) else { panic!("a point move") };
    assert!((px - 3.0).abs() < 0.05 && (py + 4.0).abs() < 0.05 && pz == 0.0, "({px}, {py}, {pz})");
}

#[test]
fn dragging_a_point_in_3d_slides_it_level() {
    let doc = doc(&["(1, 2, 3)"]);
    let plan = plan(&doc, Projection::Perspective);
    let (id, _) = doc.plots().next().unwrap();
    let to = plan.world_to_screen([-4.0, 5.0, 3.0]).unwrap();
    let Some(Move::Point([px, py, pz])) = drag_to(&doc, &plan, id, to) else { panic!("a point move") };
    assert!((px + 4.0).abs() < 0.05 && (py - 5.0).abs() < 0.05, "({px}, {py})");
    assert_eq!(pz, 3.0, "z stays");
}

#[test]
fn the_scroll_wheel_lifts_a_held_point_within_the_box() {
    let bounds = [(-10.0, 10.0); 3];
    assert_eq!(lifted([1.0, 2.0, 3.0], 1.0, bounds), [1.0, 2.0, 3.4], "a fiftieth of 20 per notch");
    assert_eq!(lifted([1.0, 2.0, 3.0], -2.0, bounds), [1.0, 2.0, 2.2]);
    assert_eq!(lifted([1.0, 2.0, 9.9], 5.0, bounds), [1.0, 2.0, 10.0], "the lid stops it");
}

#[test]
fn dragging_a_tangent_lines_dot_follows_its_curve() {
    let doc = doc(&["tangent y = x^2/4 at 1", "view xy"]);
    let plan = plan_of(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let (x, y) = plan.world_to_screen([1.0, 0.25, 0.0]).unwrap();
    assert_eq!(dot_at(&doc, &plan, (x, y)), Some(id), "grabbable in 2D");
    // the cursor near the curve at x = 3: the point goes to x = 3 (on the curve, y = 2.25)
    let (cx, cy) = plan.world_to_screen([3.0, 2.25, 0.0]).unwrap();
    let Some(Move::TangentLine(u)) = drag_to(&doc, &plan, id, (cx + 2.0, cy - 1.0)) else {
        panic!("a line move")
    };
    assert!((u - 3.0).abs() < 0.1, "{u}");
}

#[test]
fn the_point_of_a_modulus_surface_under_the_cursor() {
    let file = "c = grid(-2 - 2i, 2 + 2i, 400)\nw = c^2 + 1\n    plot colormap\n";
    let doc = document::load_script(&Document::default(), file).doc;
    let doc = ["range x -3 3", "range y -3 3", "range z 0 10"]
        .iter()
        .fold(doc, |doc, line| commands::run(&doc, line).doc);
    let (id, _) = doc.visible_plots().next().unwrap();
    for projection in [Projection::Perspective, Projection::Orthographic] {
        let plan = plan(&doc, projection);
        // |c² + 1| at c = 0.5 + 1.5i is |-1 + 1.5i|: a point the default camera sees
        let on = [0.5, 1.5, 1.0f64.hypot(1.5)];
        let screen = plan.world_to_screen(on).unwrap();
        let found = value_under(doc.visible_plots(), &plan, screen).expect("a surface there");
        assert_eq!(found.id, id);
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        assert!((0..3).all(|i| near(found.on[i], on[i])), "{projection:?} {:?}", found.on);
        assert!(near(found.at[0], 0.5) && near(found.at[1], 1.5), "{:?}", found.at);
        // the ray past the box's side meets nothing
        assert_eq!(value_under(doc.visible_plots(), &plan, (1.0, 1.0)), None);
        // and there's no reading in 2D
        let flat = frame(&doc, Cameras::default().for_view(&doc_view_xy(), SIZE.0, SIZE.1), SIZE.0, SIZE.1);
        assert_eq!(value_under(doc.visible_plots(), &flat, screen), None);
    }
}

#[test]
fn the_ray_meets_the_nearest_side_of_a_surface_first() {
    let bounds = [(-10.0, 10.0); 3];
    let over = [(-2.0, 2.0), (-2.0, 2.0)];
    let bowl = |x: f64, y: f64| x * x + y * y;
    // straight down onto (1, 1): t is measured from z = 8
    let down = (DVec3::new(1.0, 1.0, 8.0), DVec3::new(0.0, 0.0, -1.0));
    let (t, [x, y]) = surface_hit(down, bounds, over, bowl, 100).unwrap();
    assert!((t - 6.0).abs() < 1e-9 && x == 1.0 && y == 1.0, "{t}");
    // level through both walls of the bowl at height 1: the near one
    let across = (DVec3::new(-5.0, 0.0, 1.0), DVec3::new(1.0, 0.0, 0.0));
    let (_, [x, _]) = surface_hit(across, bounds, over, bowl, 100).unwrap();
    assert!((x + 1.0).abs() < 1e-9, "{x}");
    // outside the rectangle it's drawn over, and where it has no value: nothing
    let beside = (DVec3::new(3.0, 3.0, 8.0), DVec3::new(0.0, 0.0, -1.0));
    assert_eq!(surface_hit(beside, bounds, over, bowl, 100), None);
    assert_eq!(surface_hit(down, bounds, over, |_, _| f64::NAN, 100), None);
}

/// The point under where `on` lands in the view.
fn picked(doc: &Document, on: [f64; 3]) -> Option<render::picking::SurfacePoint> {
    let plan = plan(doc, Projection::Orthographic);
    value_under(doc.visible_plots(), &plan, plan.world_to_screen(on).unwrap())
}

#[test]
fn the_cursor_finds_graphs_and_tangent_planes_the_nearest_first() {
    let load = |file: &str| document::load_script(&Document::default(), file).doc;
    let ids = |doc: &Document| doc.visible_plots().map(|(id, _)| id).collect::<Vec<_>>();
    // two planes, one above the other: the camera looks from above
    let doc = load("z = -2\n");
    assert_eq!(picked(&doc, [1.0, 1.0, -2.0]), None, "a row alone draws nothing");
    let doc = load("plot z = 0*x + 0*y - 2\nplot z = 0*x + 0*y + 2\n");
    let found = picked(&doc, [1.0, 1.0, 2.0]).expect("the upper plane");
    assert_eq!(found.id, ids(&doc)[1]);
    assert!((found.on[2] - 2.0).abs() < 1e-6 && (found.at[0] - 1.0).abs() < 0.03, "{found:?}");
    assert_eq!(found.decimals, [2, 2]);

    // a tangent plane, here to a surface that isn't drawn
    let doc = load("plot z = x^2 + y^2\ntangent z = x^2 + y^2 at (1, 1)\n");
    let doc = commands::run(&doc, "hide surface").doc;
    let doc = if doc.visible_plots().count() == 1 { doc } else { load("tangent z = x^2 + y^2 at (1, 1)\n") };
    let found = picked(&doc, [1.0, 1.0, 2.0]).expect("the tangent plane");
    assert!((found.on[2] - (2.0 * found.on[0] + 2.0 * found.on[1] - 2.0)).abs() < 1e-6, "{found:?}");

    // a graph x = f(y, z) and a parametric surface aren't found
    assert_eq!(picked(&load("plot x = 0*y + 0*z\n"), [0.0, 1.0, 1.0]), None);
    assert_eq!(picked(&load("plot (u, v, 0*u)\n"), [0.5, 0.5, 0.0]), None);
}

#[test]
fn nothing_is_found_off_a_restricted_surface_or_across_a_pole() {
    let load = |file: &str| document::load_script(&Document::default(), file).doc;
    let doc = load("plot z = 0*x + 0*y {x >= 0}\n");
    assert!(picked(&doc, [2.0, 1.0, 0.0]).is_some());
    assert_eq!(picked(&doc, [-2.0, 1.0, 0.0]), None);
    // 1/x jumps from -inf to inf at 0: a ray crossing there meets no surface
    let doc = load("plot z = 1/x + 0*y\n");
    let found = picked(&doc, [0.0, 0.0, 0.0]);
    assert!(found.is_none_or(|p| (p.on[2] - 1.0 / p.on[0]).abs() < 1e-3), "{found:?}");
}
