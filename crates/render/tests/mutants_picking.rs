//! Picking's edges: rays made by hand, rounding, and which handles can be grabbed (O8j).

use document::{Document, commands};
use glam::DVec3;
use render::picking::{Move, dot_at, drag_to, dragged_point, lifted, round_for_view};
use render::{Bounds, Cameras, Frame, Region, frame};

const SIZE: (f64, f64) = (800.0, 600.0);
const CUBE: Bounds = [(-10.0, 10.0); 3];

fn doc(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| commands::run(&doc, line).doc)
}

fn plan(doc: &Document) -> Frame {
    frame(doc, Cameras::default().for_view(doc.view(), SIZE.0, SIZE.1), SIZE.0, SIZE.1)
}

/// Where a ray drags the plane tangent to `text`'s graph.
fn dragged(text: &str, origin: [f64; 3], direction: [f64; 3], bounds: Bounds) -> Option<[f64; 2]> {
    let doc = doc(&[text]);
    let plot = doc.plots().next().unwrap().1;
    let ray = (DVec3::from_array(origin), DVec3::from_array(direction));
    dragged_point(plot.tangent_plane().unwrap(), ray, bounds)
}

fn is(found: Option<[f64; 2]>, expected: [f64; 2]) {
    let found = found.expect("a point");
    assert!(
        (found[0] - expected[0]).abs() < 1e-9 && (found[1] - expected[1]).abs() < 1e-9,
        "{found:?}, not {expected:?}"
    );
}

const BOWL: &str = "tangent z = x^2 + y^2 at (1, 2)";

#[test]
fn a_slanting_ray_lands_where_it_first_meets_the_surface() {
    // (1 + 0.5s, 0, 10 - s): z = x^2 where 10 - s = (1 + 0.5s)^2, s = -4 + sqrt(52)
    let s = 52f64.sqrt() - 4.0;
    is(dragged(BOWL, [1.0, 0.0, 10.0], [0.5, 0.0, -1.0], CUBE), [1.0 + 0.5 * s, 0.0]);
    // and in a box off centre
    let off = [(0.0, 10.0), (-2.0, 6.0), (1.0, 19.0)];
    is(dragged(BOWL, [1.0, 0.0, 10.0], [0.5, 0.0, -1.0], off), [1.0 + 0.5 * s, 0.0]);
}

#[test]
fn a_surface_met_only_past_the_box_is_not_met() {
    // level at z = 4: it meets the bowl at x = -sqrt(3), after it has left x in -10..-5
    let bounds = [(-10.0, -5.0), (-10.0, 10.0), (-10.0, 10.0)];
    assert_eq!(dragged(BOWL, [-20.0, 1.0, 4.0], [1.0, 0.0, 0.0], bounds), None);
    // all but level counts as level
    assert_eq!(dragged(BOWL, [-20.0, 1.0, 4.0], [1.0, 0.0, 1e-14], bounds), None);
}

#[test]
fn a_ray_that_misses_the_box_slides_on_the_level_plane() {
    // the ray passes z's slab before it reaches y's, and meets the surface in between
    let bounds = [(-10.0, 10.0), (-10.0, 10.0), (20.0, 30.0)];
    let found = dragged("tangent z = 14 + x + 0*y at (0, 0)", [0.0, -30.0, 37.0], [0.3, 1.0, -1.0], bounds);
    is(found, [0.3 * 23.0, -7.0]);
}

#[test]
fn off_the_surface_the_ray_meets_the_level_through_the_point_ahead_of_it_only() {
    let text = "tangent z = 50 + x + 0*y at (0, 0)";
    is(dragged(text, [0.0, 0.0, 80.0], [0.1, 0.2, -1.0], CUBE), [3.0, 6.0]);
    assert_eq!(dragged(text, [0.0, 0.0, 80.0], [0.1, 0.2, 1.0], CUBE), None, "it looks away");
}

#[test]
fn a_handle_is_grabbed_near_it_both_ways() {
    let doc = doc(&["(1, 2)", "view xy"]);
    let plan = plan(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let (x, y) = plan.world_to_screen([1.0, 2.0, 0.0]).unwrap();
    for (dx, dy, found) in [(0.0, 6.0, true), (0.0, -6.0, true), (0.0, 30.0, false), (30.0, 0.0, false)] {
        assert_eq!(dot_at(&doc, &plan, (x + dx, y + dy)), found.then_some(id), "{dx} {dy}");
    }
}

#[test]
fn a_tangent_lines_dot_is_grabbed_in_3d_and_only_in_its_curves_plane_in_2d() {
    let in_space = doc(&["tangent y = x^2/4 at 2"]);
    let view = plan(&in_space);
    assert!(matches!(view.region, Region::ThreeD(_)));
    let at = view.world_to_screen([2.0, 1.0, 0.0]).unwrap();
    assert_eq!(dot_at(&in_space, &view, at), in_space.plots().next().map(|(id, _)| id));
    // at 0 the point is in the xz plane too, but the curve y = x^2/4 isn't drawn there
    let flat = doc(&["tangent y = x^2/4 at 0", "view xz"]);
    let view = plan(&flat);
    let at = view.world_to_screen([0.0, 0.0, 0.0]).unwrap();
    assert_eq!(dot_at(&flat, &view, at), None);
}

/// The ranges a 2D frame shows.
fn ranges(plan: &Frame) -> ((f64, f64), (f64, f64)) {
    match plan.region {
        Region::Plane { h_range, v_range, .. } => (h_range, v_range),
        Region::ThreeD(_) => panic!("a 2D view"),
    }
}

#[test]
fn a_dragged_point_in_a_view_is_rounded_to_the_views_pixels() {
    let doc = doc(&["(1, 2)", "view xy"]);
    let plan = plan(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let (h, v) = ranges(&plan);
    let (x, y) = (3.141_592_6, -2.718_281_8);
    let to = plan.world_to_screen([x, y, 0.0]).unwrap();
    let expected = [round_for_view(x, h.1 - h.0), round_for_view(y, v.1 - v.0), 0.0];
    assert_ne!(expected[0], x);
    assert_eq!(drag_to(&doc, &plan, id, to), Some(Move::Point(expected)));
}

#[test]
fn a_dragged_point_in_space_is_rounded_and_kept_ahead_of_the_camera() {
    let doc = doc(&["(1, 2, 3)"]);
    let plan = plan(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let to = plan.world_to_screen([-4.123_456, 5.654_321, 3.0]).unwrap();
    assert_eq!(drag_to(&doc, &plan, id, to), Some(Move::Point([-4.12, 5.65, 3.0])));
    // far above the view the line of sight climbs away from the level of the point
    assert_eq!(drag_to(&doc, &plan, id, (400.0, -3000.0)), None);
}

#[test]
fn a_dragged_tangent_plane_point_is_rounded() {
    let doc = doc(&["tangent z = (x^2 + y^2)/8 at (1, 1)"]);
    let plan = plan(&doc);
    let (id, _) = doc.plots().next().unwrap();
    let to = plan.world_to_screen([2.123_456, 4.0, (2.123_456f64.powi(2) + 16.0) / 8.0]).unwrap();
    assert_eq!(drag_to(&doc, &plan, id, to), Some(Move::TangentPoint([2.12, 4.0])));
}

#[test]
fn a_dragged_tangent_line_follows_the_cursor_along_its_own_input() {
    for (text, on_curve) in [
        ("tangent y = x^2/4 at 1", (|t: f64| [t, t * t / 4.0, 0.0]) as fn(f64) -> [f64; 3]),
        ("tangent x = y^2/4 at 1", |t: f64| [t * t / 4.0, t, 0.0]),
    ] {
        let doc = doc(&[text, "view xy"]);
        let plan = plan(&doc);
        let (id, _) = doc.plots().next().unwrap();
        for t in [-4.37, -1.234, 0.55, 3.21] {
            let to = plan.world_to_screen(on_curve(t)).unwrap();
            let Some(Move::TangentLine(u)) = drag_to(&doc, &plan, id, to) else { panic!("{text} {t}") };
            assert!((u - t).abs() < 0.02, "{text}: {u}, not {t}");
        }
    }
}

#[test]
fn lifting_counts_a_fiftieth_of_an_uneven_box() {
    let bounds = [(-10.0, 10.0), (-10.0, 10.0), (10.0, 20.0)];
    assert_eq!(lifted([1.0, 2.0, 13.0], 1.0, bounds), [1.0, 2.0, 13.2]);
    assert_eq!(lifted([1.0, 2.0, 13.000_4], 0.0, bounds), [1.0, 2.0, 13.0]);
}

#[test]
fn rounding_never_gives_a_negative_zero() {
    assert!(round_for_view(-0.000_1, 20.0).is_sign_positive());
}
