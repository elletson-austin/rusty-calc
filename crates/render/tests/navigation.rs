//! Cameras per view mode, and `navigate`: mouse and keys → the new camera.

use document::{Plane, ViewMode, ViewState};
use glam::DVec3;
use mathcore::Axis;
use render::navigation::{MAX_STEP_SECONDS, MOVE_SPEED, ZOOM_STEP};
use render::{Camera, Camera2D, Camera3D, Cameras, Input, Navigated, navigate, plane_point};

const SIZE: (f64, f64) = (800.0, 500.0);

fn flat(plane: Plane) -> ViewState {
    ViewState::default().with_mode(ViewMode::Plane(plane))
}

fn moved(camera: Camera, input: Input) -> Navigated {
    navigate(camera, &input, SIZE.0, SIZE.1)
}

fn three_d(camera: Camera) -> Camera3D {
    let Camera::ThreeD(c) = camera else { panic!("expected 3D, got {camera:?}") };
    c
}

fn two_d(camera: Camera) -> Camera2D {
    let Camera::Flat(c) = camera else { panic!("expected 2D, got {camera:?}") };
    c
}

/// The world point (h, v) under `pixel` for a 2D camera.
fn under(camera: Camera2D, pixel: (f64, f64)) -> (f64, f64) {
    let (h, v) = camera.visible_ranges(SIZE.0, SIZE.1);
    plane_point(pixel, SIZE, h, v)
}

// ---- one camera per view mode ----

#[test]
fn each_view_mode_starts_from_its_default() {
    let cameras = Cameras::default();
    assert_eq!(cameras.for_view(&ViewState::default(), SIZE.0, SIZE.1), Camera::ThreeD(Camera3D::default()));
    for plane in Plane::ALL {
        assert_eq!(cameras.for_view(&flat(plane), SIZE.0, SIZE.1), Camera::Flat(Camera2D::new(plane)));
    }
}

#[test]
fn range_in_2d_doesnt_carry_into_3d() {
    // The Python version's bug: after `range x -5 5` in xy, the 3D view started far too
    // close, because the new 3D camera took the 2D zoom.
    let xy = flat(Plane::Xy).with_range(Axis::X, -5.0, 5.0).with_range(Axis::Y, -5.0, 5.0);
    let mut cameras = Cameras::default();
    let fitted = cameras.for_view(&xy, SIZE.0, SIZE.1);
    assert_eq!(two_d(fitted).distance, 10.0);
    cameras = cameras.with(fitted);
    let back = three_d(cameras.for_view(&xy.with_mode(ViewMode::ThreeD), SIZE.0, SIZE.1));
    assert_eq!(back.distance, Camera3D::default().distance);
}

#[test]
fn coming_back_to_a_view_restores_where_you_were() {
    let left_3d = Camera3D::default().orbited(50.0, -20.0).zoomed(0.5).with_projection_toggled();
    let panned_xy = Camera2D::new(Plane::Xy).panned(120.0, -40.0, SIZE.0, SIZE.1).zoomed(0.25);
    let cameras = Cameras::default().with(Camera::ThreeD(left_3d)).with(Camera::Flat(panned_xy));
    // zoom far out in xz: neither 3D nor xy notices
    let cameras = cameras.with(Camera::Flat(Camera2D::new(Plane::Xz).zoomed(100.0)));
    assert_eq!(cameras.for_view(&ViewState::default(), SIZE.0, SIZE.1), Camera::ThreeD(left_3d));
    assert_eq!(cameras.for_view(&flat(Plane::Xy), SIZE.0, SIZE.1), Camera::Flat(panned_xy));
    assert_eq!(cameras.for_view(&flat(Plane::Yz), SIZE.0, SIZE.1), Camera::Flat(Camera2D::new(Plane::Yz)));
}

#[test]
fn fixed_ranges_fit_the_camera() {
    let view = flat(Plane::Xy).with_range(Axis::X, 0.0, 10.0).with_range(Axis::Y, 0.0, 4.0);
    // stretching: exactly those ranges
    let c = two_d(Cameras::default().for_view(&view.with_equal_scales(false), SIZE.0, SIZE.1));
    assert_eq!((c.center, c.distance), (DVec3::new(5.0, 2.0, 0.0), 4.0));
    // equal scales: the height grows to the window's shape (800 × 500: 10 wide is 6.25 tall)
    let c = two_d(Cameras::default().for_view(&view, SIZE.0, SIZE.1));
    assert_eq!((c.center, c.distance), (DVec3::new(5.0, 2.0, 0.0), 6.25));
}

#[test]
fn one_fixed_range_doesnt_fit() {
    let view = flat(Plane::Xy).with_range(Axis::X, 0.0, 10.0);
    assert_eq!(Cameras::default().for_view(&view, SIZE.0, SIZE.1), Camera::Flat(Camera2D::new(Plane::Xy)));
}

// ---- navigate in 3D ----

#[test]
fn dragging_in_3d_orbits() {
    let before = Camera3D::default();
    let after = moved(Camera::ThreeD(before), Input { drag: (60.0, 10.0), ..Input::default() });
    assert_eq!(after.camera, Camera::ThreeD(before.orbited(60.0, 10.0)));
    assert!(!after.took_control, "only 2D views have ranges to take over");
}

#[test]
fn scrolling_in_3d_zooms_toward_the_center() {
    let before = Camera3D::default();
    let pointer = Some((10.0, 10.0)); // far from the middle: makes no difference in 3D
    let after =
        three_d(moved(Camera::ThreeD(before), Input { scroll: 2.0, pointer, ..Input::default() }).camera);
    assert!((after.distance - before.distance / ZOOM_STEP.powi(2)).abs() < 1e-9);
    assert_eq!(after.center, before.center);
    let out = three_d(moved(Camera::ThreeD(before), Input { scroll: -1.0, ..Input::default() }).camera);
    assert!(out.distance > before.distance);
}

#[test]
fn wasd_moves_the_center_at_a_steady_speed() {
    let before = Camera3D::default();
    let speed = MOVE_SPEED * before.distance; // world units per second, at this distance
    let input = Input { forward: 1.0, seconds: 0.05, ..Input::default() };
    let after = three_d(moved(Camera::ThreeD(before), input).camera);
    assert!(((after.center - before.center).length() - 0.05 * speed).abs() < 1e-9);
    assert_eq!(after.center.z, 0.0, "WASD slides across the xy-plane");
    // a stalled frame moves at most MAX_STEP_SECONDS' worth
    let stalled = three_d(moved(Camera::ThreeD(before), Input { seconds: 3.0, ..input }).camera);
    assert!(((stalled.center - before.center).length() - MAX_STEP_SECONDS * speed).abs() < 1e-9);
    // ten times farther away (a ten times bigger box), ten times faster
    let far = Camera3D { distance: before.distance * 10.0, ..before };
    let far_after = three_d(moved(Camera::ThreeD(far), input).camera);
    assert!(((far_after.center - far.center).length() - 0.5 * speed).abs() < 1e-9);
    // D and A: opposite ways, both square to forward
    let side = |right| {
        let input = Input { right, seconds: 0.05, ..Input::default() };
        three_d(moved(Camera::ThreeD(before), input).camera).center - before.center
    };
    assert!(side(1.0).dot(side(-1.0)) < 0.0);
    assert!(side(1.0).dot(after.center - before.center).abs() < 1e-9);
}

#[test]
fn no_input_changes_nothing() {
    for camera in [Camera::ThreeD(Camera3D::default()), Camera::Flat(Camera2D::new(Plane::Yz))] {
        let after = moved(camera, Input { pointer: Some((5.0, 5.0)), seconds: 0.016, ..Input::default() });
        assert_eq!(after, Navigated { camera, took_control: false });
    }
}

// ---- navigate in 2D ----

#[test]
fn dragging_in_2d_pans_and_takes_control() {
    let before = Camera2D::new(Plane::Xy);
    let after = moved(Camera::Flat(before), Input { drag: (40.0, 0.0), ..Input::default() });
    assert!(after.took_control);
    // the plane moves with the mouse: what was under (400, 250) is now under (440, 250)
    let c = two_d(after.camera);
    let (a, b) = (under(before, (400.0, 250.0)), under(c, (440.0, 250.0)));
    assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{a:?} vs {b:?}");
}

#[test]
fn scrolling_in_2d_keeps_the_point_under_the_cursor() {
    for plane in Plane::ALL {
        for pointer in [(0.0, 0.0), (123.0, 456.0), (800.0, 500.0), (400.0, 250.0), (799.5, 3.25)] {
            for scroll in [1.0, -1.0, 3.5, -0.2] {
                let before = Camera2D { center: DVec3::new(3.0, -7.0, 11.0), ..Camera2D::new(plane) };
                let input = Input { pointer: Some(pointer), scroll, ..Input::default() };
                let after = moved(Camera::Flat(before), input);
                assert!(after.took_control);
                let c = two_d(after.camera);
                assert!((c.distance - before.distance * ZOOM_STEP.powf(-scroll)).abs() < 1e-9);
                let (a, b) = (under(before, pointer), under(c, pointer));
                assert!(
                    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                    "{plane:?} at {pointer:?}, scroll {scroll}: {a:?} → {b:?}"
                );
                // the out-of-plane coordinate stays put
                let (_, _, normal) = plane.axes();
                assert_eq!(c.center[normal.index()], before.center[normal.index()]);
            }
        }
    }
}

#[test]
fn zooming_at_the_limit_keeps_the_point_under_the_cursor() {
    // zoom clamps the distance: the shift must use the clamped zoom, not the asked one
    let before = Camera2D { distance: 2e-3, ..Camera2D::new(Plane::Xy) };
    let input = Input { pointer: Some((700.0, 100.0)), scroll: 50.0, ..Input::default() };
    let c = two_d(moved(Camera::Flat(before), input).camera);
    assert_eq!(c.distance, 1e-3);
    let (a, b) = (under(before, (700.0, 100.0)), under(c, (700.0, 100.0)));
    assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12, "{a:?} → {b:?}");
}

#[test]
fn scrolling_without_a_pointer_zooms_about_the_middle() {
    let before = Camera2D { center: DVec3::new(1.0, 2.0, 0.0), ..Camera2D::new(Plane::Xy) };
    let c = two_d(moved(Camera::Flat(before), Input { scroll: 1.0, ..Input::default() }).camera);
    assert_eq!(c.center, before.center);
}

#[test]
fn hostile_input_leaves_a_usable_camera() {
    let nan = f64::NAN;
    let inputs = [
        Input { pointer: Some((nan, nan)), drag: (nan, f64::INFINITY), scroll: nan, ..Input::default() },
        Input {
            pointer: Some((1e300, -1e300)),
            scroll: 1e300,
            forward: 1e9,
            right: nan,
            seconds: nan,
            ..Input::default()
        },
        Input { scroll: -1e300, seconds: -5.0, forward: -1.0, ..Input::default() },
    ];
    for camera in [Camera::ThreeD(Camera3D::default()), Camera::Flat(Camera2D::new(Plane::Xz))] {
        for input in inputs {
            let after = moved(camera, input).camera;
            let finite = match after {
                Camera::ThreeD(c) => c.center.is_finite() && c.distance.is_finite(),
                Camera::Flat(c) => c.center.is_finite() && c.distance.is_finite() && c.distance > 0.0,
            };
            assert!(finite, "{input:?} gave {after:?}");
        }
    }
    // zero-sized view
    let after = navigate(Camera::Flat(Camera2D::new(Plane::Xy)), &inputs[1], 0.0, 0.0).camera;
    assert!(two_d(after).center.is_finite());
}

// ---- WASD in 2D ----

#[test]
fn wasd_pans_every_plane_the_way_the_screen_reads() {
    // (forward, right) → where the new center sat on the old screen, in pixels from the middle
    let seconds = 0.05;
    let px = seconds * MOVE_SPEED * SIZE.1;
    let cases = [
        ((1.0, 0.0), (0.0, -px)),  // W: up the screen
        ((-1.0, 0.0), (0.0, px)),  // S: down
        ((0.0, 1.0), (px, 0.0)),   // D: right
        ((0.0, -1.0), (-px, 0.0)), // A: left
        ((1.0, 1.0), (px, -px)),   // W+D: diagonal
    ];
    for plane in Plane::ALL {
        for ((forward, right), (sx, sy)) in cases {
            let before = Camera2D { center: DVec3::new(3.0, -7.0, 11.0), ..Camera2D::new(plane) };
            let input = Input { forward, right, seconds, ..Input::default() };
            let after = moved(Camera::Flat(before), input);
            assert!(after.took_control);
            let c = two_d(after.camera);
            let (a, b) = (under(before, (400.0 + sx, 250.0 + sy)), under(c, (400.0, 250.0)));
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{plane:?} {forward},{right}: {a:?} vs {b:?}"
            );
            assert_eq!(c.distance, before.distance);
        }
    }
}

#[test]
fn wasd_in_2d_is_a_fixed_fraction_of_the_view_whatever_the_zoom_or_frame_rate() {
    let shift = |distance: f64, seconds: f64| {
        let before = Camera2D { distance, ..Camera2D::new(Plane::Xy) };
        let input = Input { right: 1.0, seconds, ..Input::default() };
        two_d(moved(Camera::Flat(before), input).camera).center.x / distance
    };
    assert!((shift(2.0, 0.05) - shift(2000.0, 0.05)).abs() < 1e-12);
    assert!((shift(10.0, 0.05) - 0.05 * MOVE_SPEED).abs() < 1e-12);
    // a stall is clamped, and no time means no move
    assert_eq!(shift(10.0, 5.0), shift(10.0, MAX_STEP_SECONDS));
    assert_eq!(shift(10.0, 0.0), 0.0);
    let idle = moved(Camera::Flat(Camera2D::new(Plane::Xy)), Input { seconds: 0.05, ..Input::default() });
    assert!(!idle.took_control);
}
