//! Which camera the viewport uses for the document's view. Pure, so it's unit-tested.

use document::{ViewMode, ViewState};
use render::{Camera2D, Camera3D};

/// The viewport's camera: one kind per kind of view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Camera {
    ThreeD(Camera3D),
    Flat(Camera2D),
}

impl Default for Camera {
    fn default() -> Self {
        Camera::ThreeD(Camera3D::default())
    }
}

/// The camera to use for `view`, starting from `current`.
///
/// Going back to 3D restores `last_3d`, the 3D camera as it was when you left it (angle,
/// zoom, center, projection). The Python version built a new 3D camera that kept the 2D
/// zoom, so after `range x -5 5` the 3D view started far too close (its roadmap's Step 3
/// lists that as a bug). Going to 2D carries the center and distance over, as in Python.
/// With both in-plane ranges fixed, a 2D camera is fitted to exactly those ranges.
pub fn camera_for(view: &ViewState, current: Camera, last_3d: Camera3D) -> Camera {
    let (center, distance) = match current {
        Camera::ThreeD(c) => (c.center, c.distance),
        Camera::Flat(c) => (c.center, c.distance),
    };
    let camera = match (view.mode, current) {
        (ViewMode::ThreeD, Camera::ThreeD(c)) => Camera::ThreeD(c),
        (ViewMode::ThreeD, Camera::Flat(_)) => Camera::ThreeD(last_3d),
        (ViewMode::Plane(plane), Camera::Flat(c)) if c.plane == plane => Camera::Flat(c),
        (ViewMode::Plane(plane), _) => Camera::Flat(Camera2D { center, distance, ..Camera2D::new(plane) }),
    };
    match (camera, view.fixed_ranges()) {
        (Camera::Flat(c), Some((h, v))) => Camera::Flat(c.fitted(h, v)),
        _ => camera,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use document::Plane;
    use glam::DVec3;
    use mathcore::Axis;

    fn flat(plane: Plane) -> ViewState {
        ViewState::default().with_mode(ViewMode::Plane(plane))
    }

    #[test]
    fn same_kind_keeps_the_camera() {
        let orbited = Camera::ThreeD(Camera3D::default().orbited(30.0, 10.0));
        assert_eq!(camera_for(&ViewState::default(), orbited, Camera3D::default()), orbited);
    }

    #[test]
    fn going_to_2d_carries_center_and_distance() {
        let moved = Camera3D { center: DVec3::new(1.0, 2.0, 3.0), distance: 12.0, ..Camera3D::default() };
        let Camera::Flat(c) = camera_for(&flat(Plane::Xz), Camera::ThreeD(moved), moved) else {
            panic!("2D")
        };
        assert_eq!((c.plane, c.center, c.distance), (Plane::Xz, moved.center, 12.0));
    }

    #[test]
    fn coming_back_to_3d_restores_the_3d_camera() {
        // orbit, zoom and switch projection in 3D, then zoom and pan a lot in 2D
        let left = Camera3D::default().orbited(50.0, -20.0).zoomed(0.5).with_projection_toggled();
        let flat_camera =
            Camera2D { center: DVec3::new(100.0, -7.0, 0.0), distance: 2.0, ..Camera2D::new(Plane::Xy) };
        let back = camera_for(&ViewState::default(), Camera::Flat(flat_camera), left);
        assert_eq!(back, Camera::ThreeD(left)); // none of the 2D zoom or pan leaks into 3D
    }

    #[test]
    fn another_plane_gets_a_new_2d_camera() {
        let xy = camera_for(&flat(Plane::Xy), Camera::default(), Camera3D::default());
        let Camera::Flat(c) = camera_for(&flat(Plane::Yz), xy, Camera3D::default()) else { panic!("2D") };
        assert_eq!(c.plane, Plane::Yz);
    }

    #[test]
    fn fixed_ranges_fit_the_camera() {
        let view = flat(Plane::Xy).with_range(Axis::X, 0.0, 10.0).with_range(Axis::Y, 0.0, 4.0);
        let Camera::Flat(c) = camera_for(&view, Camera::default(), Camera3D::default()) else { panic!("2D") };
        assert_eq!((c.center, c.distance), (DVec3::new(5.0, 2.0, 0.0), 4.0));
    }
}
