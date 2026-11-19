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
/// Switching kind carries the center and distance over, like the Python version (so a
/// 2D zoom carries into 3D; the Python roadmap's Step 3 revisits this). With both
/// in-plane ranges fixed, a 2D camera is fitted to exactly those ranges.
pub fn camera_for(view: &ViewState, current: Camera) -> Camera {
    let (center, distance) = match current {
        Camera::ThreeD(c) => (c.center, c.distance),
        Camera::Flat(c) => (c.center, c.distance),
    };
    let camera = match (view.mode, current) {
        (ViewMode::ThreeD, Camera::ThreeD(c)) => Camera::ThreeD(c),
        (ViewMode::ThreeD, Camera::Flat(_)) => {
            Camera::ThreeD(Camera3D { center, distance, ..Camera3D::default() })
        }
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
        assert_eq!(camera_for(&ViewState::default(), orbited), orbited);
    }

    #[test]
    fn switching_kind_carries_center_and_distance() {
        let moved = Camera3D { center: DVec3::new(1.0, 2.0, 3.0), distance: 12.0, ..Camera3D::default() };
        let Camera::Flat(c) = camera_for(&flat(Plane::Xz), Camera::ThreeD(moved)) else { panic!("2D") };
        assert_eq!((c.plane, c.center, c.distance), (Plane::Xz, moved.center, 12.0));
        let Camera::ThreeD(back) = camera_for(&ViewState::default(), Camera::Flat(c)) else { panic!("3D") };
        assert_eq!((back.center, back.distance, back.yaw), (moved.center, 12.0, Camera3D::default().yaw));
    }

    #[test]
    fn another_plane_gets_a_new_2d_camera() {
        let xy = camera_for(&flat(Plane::Xy), Camera::default());
        let Camera::Flat(c) = camera_for(&flat(Plane::Yz), xy) else { panic!("2D") };
        assert_eq!(c.plane, Plane::Yz);
    }

    #[test]
    fn fixed_ranges_fit_the_camera() {
        let view = flat(Plane::Xy).with_range(Axis::X, 0.0, 10.0).with_range(Axis::Y, 0.0, 4.0);
        let Camera::Flat(c) = camera_for(&view, Camera::default()) else { panic!("2D") };
        assert_eq!((c.center, c.distance), (DVec3::new(5.0, 2.0, 0.0), 4.0));
    }
}
