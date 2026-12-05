//! Mouse and keys → a new camera. Pure: the viewport collects what happened since the last
//! frame into an `Input`, and everything after that is here, tested without a window.
//!
//! ```text
//! 3D: drag orbits, scroll zooms toward the orbit center, WASD moves the center
//! 2D: drag pans, scroll zooms toward the point under the cursor, WASD pans (W up, D right)
//! ```

use crate::camera::Camera;

/// One scroll notch zooms by this factor.
pub const ZOOM_STEP: f64 = 1.1;
/// WASD speed in 3D, as a fraction of the camera's distance per second: the same feel in
/// a box 0.002 wide or 2 000 wide (at the default framing, about 24 units a second).
pub const MOVE_SPEED: f64 = 0.5;
/// A slow frame moves WASD at most this far in time, so a stall doesn't fling the camera.
pub const MAX_STEP_SECONDS: f64 = 0.1;

/// What happened since the last frame. Positions and distances are in points (egui's
/// logical pixels), x right and y down.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    /// Where the pointer is, from the view's top left, if it's over the view.
    pub pointer: Option<(f64, f64)>,
    /// How far the primary button dragged.
    pub drag: (f64, f64),
    /// Scroll-wheel notches; positive zooms in.
    pub scroll: f64,
    /// W/S held: 1 forward, −1 back, 0 neither (or both).
    pub forward: f64,
    /// D/A held: 1 right, −1 left, 0 neither (or both).
    pub right: f64,
    /// Time since the last frame.
    pub seconds: f64,
}

/// The camera after some input, and whether the user took control of a 2D view by
/// panning or zooming it (which hands fixed ranges back to the mouse).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Navigated {
    pub camera: Camera,
    pub took_control: bool,
}

/// `camera` moved by `input`, in a view of `width` × `height` points.
#[must_use]
pub fn navigate(camera: Camera, input: &Input, width: f64, height: f64) -> Navigated {
    let finite = |x: f64| if x.is_finite() { x } else { 0.0 };
    let (dx, dy) = (finite(input.drag.0), finite(input.drag.1));
    let dragged = dx != 0.0 || dy != 0.0;
    let scroll = finite(input.scroll);
    let zoom = (scroll != 0.0).then(|| ZOOM_STEP.powf(-scroll));

    match camera {
        Camera::ThreeD(mut c) => {
            if dragged {
                c = c.orbited(dx, dy);
            }
            if let Some(factor) = zoom {
                c = c.zoomed(factor);
            }
            let (forward, right) =
                (finite(input.forward).clamp(-1.0, 1.0), finite(input.right).clamp(-1.0, 1.0));
            if forward != 0.0 || right != 0.0 {
                let step = finite(input.seconds).clamp(0.0, MAX_STEP_SECONDS) * MOVE_SPEED * c.distance;
                c = c.moved(forward * step, right * step);
            }
            Navigated { camera: Camera::ThreeD(c), took_control: false }
        }
        Camera::Flat(mut c) => {
            if dragged {
                c = c.panned(dx, dy, width, height);
            }
            if let Some(factor) = zoom {
                let at = input.pointer.unwrap_or((width / 2.0, height / 2.0));
                c = c.zoomed_at(factor, at, width, height);
            }
            let (up, right) = (finite(input.forward).clamp(-1.0, 1.0), finite(input.right).clamp(-1.0, 1.0));
            let keyed = up != 0.0 || right != 0.0;
            if keyed {
                // The same fraction of the visible height per second as 3D's: as pixels,
                // so `panned` finds the plane's own directions (a drag moves the content,
                // so the camera goes the other way: right is a negative pixel shift).
                let step = finite(input.seconds).clamp(0.0, MAX_STEP_SECONDS) * MOVE_SPEED * height;
                c = c.panned(-right * step, up * step, width, height);
            }
            Navigated { camera: Camera::Flat(c), took_control: dragged || zoom.is_some() || keyed }
        }
    }
}
