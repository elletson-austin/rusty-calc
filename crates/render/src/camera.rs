//! Cameras turn world coordinates into screen coordinates (view and projection matrices).
//!
//! `Camera3D` orbits around a center point, z up. `Camera2D` looks straight at one plane.
//! Both are plain values: moving a camera returns a new one. The math is `f64` so deep 2D
//! zooms stay precise; the GPU code converts the final matrix to `f32`.
//!
//! Matrices follow wgpu's conventions (right-handed, depth 0..1), so they differ from the
//! Python version's OpenGL matrices in depth only: x and y on screen are the same.
//! Pixel arguments are in egui points: x right, y down.

use document::{DEFAULT_RANGE, Plane, ViewMode, ViewState};
use glam::dcamera::rh::proj::directx;
use glam::dcamera::rh::view::look_at_mat4;
use glam::{DMat4, DVec3};

use crate::meshes::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Orthographic,
}

/// Degrees turned per pixel dragged.
pub const ORBIT_DEGREES_PER_PIXEL: f64 = 0.4;

/// Orbits around `center` with z pointing up, like a calculus textbook.
///
/// `yaw` is the angle around the z-axis from +x toward +y; `pitch` is the angle above the
/// xy-plane, both in degrees. The default looks from the first octant, so x points toward
/// you, y to the right, and z up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    pub center: DVec3,
    pub pitch: f64,
    pub yaw: f64,
    pub distance: f64,
    /// Vertical field of view, in degrees.
    pub fov: f64,
    pub projection: Projection,
}

impl Default for Camera3D {
    /// The default angle, framing the default box.
    fn default() -> Self {
        let camera = Camera3D {
            center: DVec3::ZERO,
            pitch: 25.0,
            yaw: 30.0,
            distance: 40.0,
            fov: 60.0,
            projection: Projection::Perspective,
        };
        camera.framed([DEFAULT_RANGE; 3])
    }
}

/// The narrowest view a framed box still fits in: 3 wide by 4 tall.
pub const FRAME_MIN_ASPECT: f64 = 0.75;
/// A little room around a framed box.
const FRAME_MARGIN: f64 = 1.02;
/// The closest and farthest a camera can be: zooming stops there. Wide enough for any box
/// `range` allows (each wall within ±1e30, each range at least a little wide).
pub const MIN_DISTANCE: f64 = 1e-9;
pub const MAX_DISTANCE: f64 = 1e32;

impl Camera3D {
    #[must_use]
    pub fn position(&self) -> DVec3 {
        let (pitch, yaw) = (self.pitch.to_radians(), self.yaw.to_radians());
        let offset = DVec3::new(pitch.cos() * yaw.cos(), pitch.cos() * yaw.sin(), pitch.sin());
        self.center + self.distance * offset
    }

    #[must_use]
    pub fn view_matrix(&self) -> DMat4 {
        look_at_mat4(self.position(), self.center, DVec3::Z)
    }

    #[must_use]
    pub fn projection_matrix(&self, width: f64, height: f64) -> DMat4 {
        let aspect = aspect(width, height);
        match self.projection {
            // depth limits scale with the distance, so a tiny box and a huge one both fit
            Projection::Perspective => directx::perspective(
                self.fov.to_radians(),
                aspect,
                self.distance / 100.0,
                self.distance * 10.0,
            ),
            Projection::Orthographic => {
                let half_h = self.distance / 2.0;
                let depth = self.distance * 10.0;
                directx::orthographic(-half_h * aspect, half_h * aspect, -half_h, half_h, -depth, depth)
            }
        }
    }

    #[must_use]
    pub fn with_projection_toggled(&self) -> Camera3D {
        let projection = match self.projection {
            Projection::Perspective => Projection::Orthographic,
            Projection::Orthographic => Projection::Perspective,
        };
        Camera3D { projection, ..*self }
    }

    /// A mouse drag rotates the scene: drag right spins it right, drag down tilts it toward you.
    #[must_use]
    pub fn orbited(&self, dx_pixels: f64, dy_pixels: f64) -> Camera3D {
        Camera3D {
            yaw: (self.yaw - dx_pixels * ORBIT_DEGREES_PER_PIXEL).rem_euclid(360.0),
            pitch: (self.pitch + dy_pixels * ORBIT_DEGREES_PER_PIXEL).clamp(-89.0, 89.0),
            ..*self
        }
    }

    /// Closer for `factor` < 1, farther for > 1.
    #[must_use]
    pub fn zoomed(&self, factor: f64) -> Camera3D {
        Camera3D { distance: (self.distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE), ..*self }
    }

    /// This camera moved to show all of `bounds` (the 3D box), from the same angle: aimed at
    /// the box's center, and back far enough that the box's bounding sphere fits any view
    /// at least `FRAME_MIN_ASPECT` wide, in either projection (so Tab keeps it in view).
    #[must_use]
    pub fn framed(&self, bounds: [Range; 3]) -> Camera3D {
        let mid = |(lo, hi): Range| (lo + hi) / 2.0;
        let span = |(lo, hi): Range| hi - lo;
        let center = DVec3::new(mid(bounds[0]), mid(bounds[1]), mid(bounds[2]));
        let radius = DVec3::new(span(bounds[0]), span(bounds[1]), span(bounds[2])).length() / 2.0;
        // perspective: the sphere fits the narrower of the two view angles
        let half_v = self.fov.to_radians() / 2.0;
        let half_h = (half_v.tan() * FRAME_MIN_ASPECT).atan();
        let perspective = radius / half_v.min(half_h).sin();
        // orthographic: the view is `distance` tall, and FRAME_MIN_ASPECT times that wide
        let orthographic = 2.0 * radius / FRAME_MIN_ASPECT.min(1.0);
        let distance = (FRAME_MARGIN * perspective.max(orthographic)).clamp(MIN_DISTANCE, MAX_DISTANCE);
        Camera3D { center, distance, ..*self }
    }

    /// Slide the center across the xy-plane, relative to the way the camera faces.
    #[must_use]
    pub fn moved(&self, forward_amount: f64, right_amount: f64) -> Camera3D {
        let mut forward = self.center - self.position();
        forward.z = 0.0;
        let forward = normalize(forward);
        let right = normalize(forward.cross(DVec3::Z));
        Camera3D { center: self.center + forward * forward_amount + right * right_amount, ..*self }
    }
}

/// Looks straight at a plane, with its horizontal axis pointing right and vertical axis up.
///
/// For plane (h, v) the camera sits on the h × v side, so the view is right-handed:
/// xy is seen from +z, xz from −y, yz from −x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2D {
    pub plane: Plane,
    pub center: DVec3,
    /// Visible height, in world units.
    pub distance: f64,
}

impl Camera2D {
    #[must_use]
    pub fn new(plane: Plane) -> Camera2D {
        Camera2D { plane, center: DVec3::ZERO, distance: 50.0 }
    }

    fn h_unit(&self) -> DVec3 {
        unit(self.plane.axes().0.index())
    }

    fn v_unit(&self) -> DVec3 {
        unit(self.plane.axes().1.index())
    }

    /// The center's (horizontal, vertical) coordinates.
    fn center_hv(&self) -> (f64, f64) {
        (self.center.dot(self.h_unit()), self.center.dot(self.v_unit()))
    }

    #[must_use]
    pub fn position(&self) -> DVec3 {
        self.center + self.distance * self.h_unit().cross(self.v_unit())
    }

    #[must_use]
    pub fn view_matrix(&self) -> DMat4 {
        look_at_mat4(self.position(), self.center, self.v_unit())
    }

    /// The (horizontal, vertical) world ranges shown at this viewport size.
    #[must_use]
    pub fn visible_ranges(&self, width: f64, height: f64) -> (Range, Range) {
        let (half_h, half_w) = (self.distance / 2.0, self.distance * aspect(width, height) / 2.0);
        let (h, v) = self.center_hv();
        ((h - half_w, h + half_w), (v - half_h, v + half_h))
    }

    /// Centered on the given world ranges (used when the user fixes both ranges).
    #[must_use]
    pub fn fitted(&self, h_range: Range, v_range: Range) -> Camera2D {
        let mut center = self.center;
        center[self.plane.axes().0.index()] = (h_range.0 + h_range.1) / 2.0;
        center[self.plane.axes().1.index()] = (v_range.0 + v_range.1) / 2.0;
        Camera2D { center, distance: v_range.1 - v_range.0, ..*self }
    }

    /// `fitted`, with a unit the same length on both axes: the ranges are widened on the side
    /// the window is longer on (`widened`), so everything inside them is visible.
    #[must_use]
    pub fn fitted_equal(&self, h_range: Range, v_range: Range, width: f64, height: f64) -> Camera2D {
        let (h_range, v_range) = widened(h_range, v_range, width, height);
        self.fitted(h_range, v_range)
    }

    /// Orthographic. With `ranges`, shows exactly those world ranges (which may stretch).
    #[must_use]
    pub fn projection_matrix(&self, width: f64, height: f64, ranges: Option<(Range, Range)>) -> DMat4 {
        let ((left, right), (bottom, top)) = ranges.unwrap_or_else(|| self.visible_ranges(width, height));
        // The view matrix puts the center at the origin, so shift the world ranges by it.
        let (ch, cv) = self.center_hv();
        orthographic(left - ch, right - ch, bottom - cv, top - cv)
    }

    /// Drag the plane with the mouse (pixel y grows downward).
    #[must_use]
    pub fn panned(&self, dx_pixels: f64, dy_pixels: f64, width: f64, height: f64) -> Camera2D {
        if width <= 0.0 || height <= 0.0 {
            return *self;
        }
        let units_per_pixel = self.distance / height;
        let shift =
            -dx_pixels * units_per_pixel * self.h_unit() + dy_pixels * units_per_pixel * self.v_unit();
        Camera2D { center: self.center + shift, ..*self }
    }

    #[must_use]
    pub fn zoomed(&self, factor: f64) -> Camera2D {
        Camera2D { distance: (self.distance * factor).clamp(1e-3, 1e5), ..*self }
    }

    /// Zoomed so the world point under `pixel` (x right, y down, from the top left of a
    /// `width` × `height` view) stays under it.
    #[must_use]
    pub fn zoomed_at(&self, factor: f64, (x, y): (f64, f64), width: f64, height: f64) -> Camera2D {
        let zoomed = self.zoomed(factor);
        if width <= 0.0 || height <= 0.0 || !(x.is_finite() && y.is_finite()) {
            return zoomed;
        }
        // The point at fraction (fx, fy) from the center sits fx·(visible width) from it.
        // Keep that point fixed while the visible size scales by `shrink`.
        let shrink = zoomed.distance / self.distance;
        let (fx, fy) = (x / width - 0.5, 0.5 - y / height);
        let (visible_w, visible_h) = (self.distance * aspect(width, height), self.distance);
        let shift = (1.0 - shrink) * (fx * visible_w * self.h_unit() + fy * visible_h * self.v_unit());
        Camera2D { center: self.center + shift, ..zoomed }
    }
}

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

/// One camera per view mode, so switching modes never converts one camera into another,
/// and coming back to a view restores where you were in it.
///
/// Cameras are not in the document: they change every frame while dragging, which would
/// flood the undo history and mark the file unsaved. The document's `view` and `range`s
/// are what's saved; the camera is how you're looking at them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cameras {
    pub three_d: Camera3D,
    pub xy: Camera2D,
    pub xz: Camera2D,
    pub yz: Camera2D,
}

impl Default for Cameras {
    fn default() -> Self {
        Cameras {
            three_d: Camera3D::default(),
            xy: Camera2D::new(Plane::Xy),
            xz: Camera2D::new(Plane::Xz),
            yz: Camera2D::new(Plane::Yz),
        }
    }
}

impl Cameras {
    /// The camera for `view`, in a window of `width` × `height` points. With both in-plane
    /// ranges fixed, a 2D camera is fitted to them: exactly, if the view stretches
    /// (`ViewState::stretched`), else widened to the window's shape (`widened`).
    #[must_use]
    pub fn for_view(&self, view: &ViewState, width: f64, height: f64) -> Camera {
        let flat = match view.mode {
            ViewMode::ThreeD => return Camera::ThreeD(self.three_d),
            ViewMode::Plane(plane) => self.plane(plane),
        };
        match view.fixed_ranges() {
            Some((h, v)) if view.stretched() => Camera::Flat(flat.fitted(h, v)),
            Some((h, v)) => Camera::Flat(flat.fitted_equal(h, v, width, height)),
            None => Camera::Flat(flat),
        }
    }

    fn plane(&self, plane: Plane) -> Camera2D {
        match plane {
            Plane::Xy => self.xy,
            Plane::Xz => self.xz,
            Plane::Yz => self.yz,
        }
    }

    /// These cameras with `camera` stored in its view's place.
    #[must_use]
    pub fn with(&self, camera: Camera) -> Cameras {
        match camera {
            Camera::ThreeD(c) => Cameras { three_d: c, ..*self },
            Camera::Flat(c) => match c.plane {
                Plane::Xy => Cameras { xy: c, ..*self },
                Plane::Xz => Cameras { xz: c, ..*self },
                Plane::Yz => Cameras { yz: c, ..*self },
            },
        }
    }
}

/// The ranges `h_range` × `v_range` widened, about their centers, to the shape of a window
/// `width` × `height`, so one unit is as long on screen along one axis as along the other:
/// the range of the axis the window is longer on grows, the other stays. (Unchanged if the
/// window has no size.)
#[must_use]
pub fn widened(h_range: Range, v_range: Range, width: f64, height: f64) -> (Range, Range) {
    let (h_span, v_span) = (h_range.1 - h_range.0, v_range.1 - v_range.0);
    if !(width > 0.0 && height > 0.0 && h_span > 0.0 && v_span > 0.0) {
        return (h_range, v_range);
    }
    let per_point = (h_span / width).max(v_span / height);
    let grow = |range: Range, size: f64| {
        let center = (range.0 + range.1) / 2.0;
        (center - per_point * size / 2.0, center + per_point * size / 2.0)
    };
    (grow(h_range, width), grow(v_range, height))
}

fn aspect(width: f64, height: f64) -> f64 {
    if height > 0.0 { width / height } else { 1.0 }
}

fn orthographic(left: f64, right: f64, bottom: f64, top: f64) -> DMat4 {
    directx::orthographic(left, right, bottom, top, -1000.0, 1000.0)
}

fn normalize(v: DVec3) -> DVec3 {
    if v.length() > 1e-6 { v.normalize() } else { v }
}

fn unit(index: usize) -> DVec3 {
    let mut u = DVec3::ZERO;
    u[index] = 1.0;
    u
}
