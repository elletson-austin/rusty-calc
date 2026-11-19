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
    assert_eq!(camera.zoomed(0.5).distance, 20.0);
    assert_eq!(camera.zoomed(1e-6).distance, 1.0);
}
