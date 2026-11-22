//! Cameras: the two 2D tests from test_meshes.py, plus 3D camera behavior.

use document::Plane;
use glam::{DMat4, DVec3};
use render::{Camera2D, Camera3D, Projection};

/// Where a world point lands on screen, in normalized device coordinates (x, y in -1..1).
fn screen(view: DMat4, projection: DMat4, point: DVec3) -> (f64, f64, f64) {
    let p = (projection * view).project_point3(point);
    (p.x, p.y, p.z)
}

fn unit(index: usize) -> DVec3 {
    let mut u = DVec3::ZERO;
    u[index] = 1.0;
    u
}

#[test]
fn camera_2d_shows_horizontal_axis_left_to_right() {
    // The bug in the first Python camera: xz and yz were mirrored relative to the labels.
    for plane in Plane::ALL {
        let camera = Camera2D { distance: 10.0, ..Camera2D::new(plane) };
        let (view, projection) = (camera.view_matrix(), camera.projection_matrix(100.0, 100.0, None));
        let (h, v, _) = plane.axes();
        let (rx, ry, _) = screen(view, projection, unit(h.index()));
        let (ux, uy, _) = screen(view, projection, unit(v.index()));
        assert!(rx > 0.0 && ry.abs() < 1e-9, "{plane:?}: h axis at ({rx}, {ry})");
        assert!(uy > 0.0 && ux.abs() < 1e-9, "{plane:?}: v axis at ({ux}, {uy})");
    }
}

#[test]
fn camera_2d_manual_ranges_map_to_screen_edges() {
    // The other old bug: 'range x 0 10' showed 5..15 because the camera offset was ignored.
    let ranges = ((0.0, 10.0), (0.0, 4.0));
    let camera = Camera2D::new(Plane::Xy).fitted(ranges.0, ranges.1);
    let (view, projection) = (camera.view_matrix(), camera.projection_matrix(100.0, 100.0, Some(ranges)));
    let (x0, y0, _) = screen(view, projection, DVec3::new(0.0, 0.0, 0.0));
    let (x1, y1, _) = screen(view, projection, DVec3::new(10.0, 4.0, 0.0));
    for (actual, expected) in [(x0, -1.0), (y0, -1.0), (x1, 1.0), (y1, 1.0)] {
        assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
    }
}

#[test]
fn camera_2d_visible_ranges_follow_center_distance_and_aspect() {
    let camera = Camera2D { center: DVec3::new(5.0, 1.0, 0.0), distance: 10.0, ..Camera2D::new(Plane::Xy) };
    assert_eq!(camera.visible_ranges(200.0, 100.0), ((-5.0, 15.0), (-4.0, 6.0)));
}

#[test]
fn camera_2d_pan_drags_the_plane() {
    let camera = Camera2D { distance: 10.0, ..Camera2D::new(Plane::Xy) };
    // drag 10 px right and 10 px down in a 100 px tall view: the plane moves with the mouse,
    // so the center moves 1 unit left and 1 unit up
    let panned = camera.panned(10.0, 10.0, 100.0, 100.0);
    assert!((panned.center - DVec3::new(-1.0, 1.0, 0.0)).length() < 1e-12);
    assert_eq!(camera.panned(10.0, 10.0, 0.0, 0.0), camera); // no size: no change
}

#[test]
fn camera_2d_zoom_is_clamped() {
    let camera = Camera2D::new(Plane::Xy);
    assert_eq!(camera.zoomed(1e-9).distance, 1e-3);
    assert_eq!(camera.zoomed(1e9).distance, 1e5);
}

#[test]
fn everything_in_view_has_depth_between_0_and_1() {
    // wgpu clips depth outside 0..1, so both cameras must map what they show into it
    let camera = Camera3D::default();
    for projection in [Projection::Perspective, Projection::Orthographic] {
        let camera = Camera3D { projection, ..camera };
        let (_, _, depth) = screen(camera.view_matrix(), camera.projection_matrix(100.0, 100.0), DVec3::ZERO);
        assert!((0.0..1.0).contains(&depth), "{projection:?}: depth {depth}");
    }
    let flat = Camera2D::new(Plane::Xz);
    let (_, _, depth) = screen(flat.view_matrix(), flat.projection_matrix(100.0, 100.0, None), DVec3::ZERO);
    assert!((0.0..1.0).contains(&depth));
}

#[test]
fn camera_3d_has_z_up_and_looks_at_the_center() {
    let camera = Camera3D::default();
    let (view, projection) = (camera.view_matrix(), camera.projection_matrix(100.0, 100.0));
    let (cx, cy, _) = screen(view, projection, camera.center);
    assert!(cx.abs() < 1e-9 && cy.abs() < 1e-9); // the center is in the middle of the screen
    let (_, up, _) = screen(view, projection, DVec3::new(0.0, 0.0, 5.0));
    assert!(up > 0.0); // +z is up on screen
    let (right, _, _) = screen(view, projection, DVec3::new(0.0, 5.0, 0.0));
    assert!(right > 0.0); // from the default first-octant view, +y is to the right
}

#[test]
fn camera_3d_orbit_wraps_yaw_and_clamps_pitch() {
    let camera = Camera3D::default();
    let turned = camera.orbited(100.0, 0.0); // 40° to the right
    assert!((turned.yaw - 350.0).abs() < 1e-9);
    assert_eq!(camera.orbited(0.0, 1e6).pitch, 89.0);
    assert_eq!(camera.orbited(0.0, -1e6).pitch, -89.0);
    assert_eq!(camera.orbited(0.0, 0.0), camera);
}

#[test]
fn camera_3d_moves_in_the_xy_plane_toward_where_it_faces() {
    let camera = Camera3D { yaw: 0.0, ..Camera3D::default() }; // looking from +x toward the origin
    let moved = camera.moved(2.0, 0.0);
    assert!((moved.center - DVec3::new(-2.0, 0.0, 0.0)).length() < 1e-9);
    assert_eq!(moved.center.z, 0.0); // pitch doesn't lift it off the plane
}

#[test]
fn camera_3d_toggle_projection_and_zoom() {
    let camera = Camera3D::default();
    assert_eq!(camera.with_projection_toggled().projection, Projection::Orthographic);
    assert_eq!(camera.with_projection_toggled().with_projection_toggled(), camera);
    assert_eq!(camera.zoomed(0.5).distance, camera.distance * 0.5);
    assert_eq!(camera.zoomed(1e-30).distance, render::camera::MIN_DISTANCE, "zooming in stops");
    assert_eq!(camera.zoomed(1e60).distance, render::camera::MAX_DISTANCE, "zooming out stops");
}

// ---- framing the 3D box ----------------------------------------------------------------

/// Every corner of `bounds` lands inside the view (NDC within -1..1, depth within 0..1).
fn shows_the_whole_box(camera: &Camera3D, bounds: [(f64, f64); 3], width: f64, height: f64) -> bool {
    let (view, projection) = (camera.view_matrix(), camera.projection_matrix(width, height));
    (0..8).all(|corner: usize| {
        let pick = |axis: usize| if corner >> axis & 1 == 0 { bounds[axis].0 } else { bounds[axis].1 };
        let (x, y, z) = screen(view, projection, DVec3::new(pick(0), pick(1), pick(2)));
        x.abs() <= 1.0 && y.abs() <= 1.0 && (0.0..=1.0).contains(&z)
    })
}

#[test]
fn framing_shows_the_whole_box_from_the_same_angle() {
    let start = Camera3D { yaw: 70.0, pitch: 40.0, ..Camera3D::default() };
    for bounds in [
        [(-10.0, 10.0); 3],
        [(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)],
        [(-1e-3, 1e-3); 3],
        [(1e6, 1e6 + 10.0), (-5.0, 5.0), (-1e4, 1e4)],
        [(-1e20, 1e20); 3],
    ] {
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let framed = Camera3D { projection, ..start }.framed(bounds);
            assert_eq!((framed.yaw, framed.pitch, framed.projection), (70.0, 40.0, projection), "only moves");
            for (w, h) in [(800.0, 600.0), (600.0, 800.0)] {
                assert!(shows_the_whole_box(&framed, bounds, w, h), "{bounds:?} {projection:?} {w}x{h}");
            }
            // and it isn't needlessly far: zoomed in by half, a corner leaves the view
            assert!(!shows_the_whole_box(&framed.zoomed(0.5), bounds, 800.0, 600.0), "{bounds:?}");
        }
    }
}

#[test]
fn the_default_box_is_framed_from_the_start() {
    let bounds = [(-10.0, 10.0); 3];
    assert_eq!(Camera3D::default().framed(bounds), Camera3D::default());
}
