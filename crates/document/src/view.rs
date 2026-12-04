//! View state: which view is active and any manually set axis ranges.
//!
//! A value like everything else in the document. The viewport turns it into a camera;
//! the view state itself knows nothing about the GPU.

use std::collections::BTreeMap;

use mathcore::Axis;

/// The three 2D views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plane {
    Xy,
    Xz,
    Yz,
}

impl Plane {
    pub const ALL: [Plane; 3] = [Plane::Xy, Plane::Xz, Plane::Yz];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Plane::Xy => "xy",
            Plane::Xz => "xz",
            Plane::Yz => "yz",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Plane> {
        Plane::ALL.into_iter().find(|p| p.name() == name)
    }

    /// (horizontal axis, vertical axis, out-of-plane axis), as drawn on screen.
    #[must_use]
    pub fn axes(self) -> (Axis, Axis, Axis) {
        match self {
            Plane::Xy => (Axis::X, Axis::Y, Axis::Z),
            Plane::Xz => (Axis::X, Axis::Z, Axis::Y),
            Plane::Yz => (Axis::Z, Axis::Y, Axis::X),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ViewMode {
    #[default]
    ThreeD,
    Plane(Plane),
}

impl ViewMode {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            ViewMode::ThreeD => "3d",
            ViewMode::Plane(plane) => plane.name(),
        }
    }

    /// `"3d"`, `"xy"`, `"xz"` or `"yz"`.
    pub fn from_name(name: &str) -> Option<ViewMode> {
        match name {
            "3d" => Some(ViewMode::ThreeD),
            other => Plane::from_name(other).map(ViewMode::Plane),
        }
    }
}

/// The 3D box's extent along an axis with no range set.
pub const DEFAULT_RANGE: (f64, f64) = (-10.0, 10.0);

/// Which view is showing, and the manual ranges. The 2D views and the 3D box keep separate
/// ranges: zooming a 2D view in on a detail doesn't shrink the 3D box (the Python plan's
/// Step 3 regression), and the box's height doesn't fix a 2D view. `range` sets the ones of
/// the view it's typed in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewState {
    pub mode: ViewMode,
    /// The 2D views' fixed ranges, one per axis at most (shared by the three planes).
    /// Private so every range goes through `with_range`.
    ranges: BTreeMap<Axis, (f64, f64)>,
    /// The 3D box's walls, where set (see `bounds`).
    box_ranges: BTreeMap<Axis, (f64, f64)>,
}

impl ViewState {
    #[must_use]
    pub fn plane(&self) -> Option<Plane> {
        match self.mode {
            ViewMode::ThreeD => None,
            ViewMode::Plane(plane) => Some(plane),
        }
    }

    #[must_use]
    pub fn is_2d(&self) -> bool {
        self.plane().is_some()
    }

    /// A 2D range: how much of `axis` the 2D views show, if fixed.
    #[must_use]
    pub fn range_of(&self, axis: Axis) -> Option<(f64, f64)> {
        self.ranges.get(&axis).copied()
    }

    /// Every 2D range, ordered by axis (x, y, z).
    pub fn ranges(&self) -> impl Iterator<Item = (Axis, (f64, f64))> {
        self.ranges.iter().map(|(axis, range)| (*axis, *range))
    }

    /// Every wall of the 3D box that's been set, ordered by axis.
    pub fn box_ranges(&self) -> impl Iterator<Item = (Axis, (f64, f64))> {
        self.box_ranges.iter().map(|(axis, range)| (*axis, *range))
    }

    /// Whether the current view has manual ranges (the 2D ones in 2D, the box's in 3D).
    #[must_use]
    pub fn has_ranges(&self) -> bool {
        !self.current().is_empty()
    }

    /// The ranges `range` and `range auto` change in the current view.
    fn current(&self) -> &BTreeMap<Axis, (f64, f64)> {
        if self.is_2d() { &self.ranges } else { &self.box_ranges }
    }

    /// (horizontal range, vertical range) if both in-plane axes have manual ranges.
    #[must_use]
    pub fn fixed_ranges(&self) -> Option<((f64, f64), (f64, f64))> {
        let (h, v, _) = self.plane()?.axes();
        Some((self.range_of(h)?, self.range_of(v)?))
    }

    #[must_use]
    pub fn with_mode(&self, mode: ViewMode) -> ViewState {
        ViewState { mode, ..self.clone() }
    }

    /// This view with `axis`'s range set: a 2D range in a 2D view, a wall of the box in 3D.
    #[must_use]
    pub fn with_range(&self, axis: Axis, lo: f64, hi: f64) -> ViewState {
        let mut new = self.clone();
        let ranges = if self.is_2d() { &mut new.ranges } else { &mut new.box_ranges };
        ranges.insert(axis, (lo, hi));
        new
    }

    /// This view with the current view's ranges cleared (the 2D ones in 2D, the box's in
    /// 3D); the others stay.
    #[must_use]
    pub fn without_ranges(&self) -> ViewState {
        let mut new = self.clone();
        let ranges = if self.is_2d() { &mut new.ranges } else { &mut new.box_ranges };
        ranges.clear();
        new
    }

    /// The x range the current view shows, as far as the document knows: the fixed one
    /// (`range x -5 5`: the 2D range in a 2D view, the box's wall in 3D), else
    /// `DEFAULT_RANGE`. (An auto-fitted or panned camera lives in the app.) `solve` searches
    /// it for numeric roots (7c).
    #[must_use]
    pub fn x_range(&self) -> (f64, f64) {
        self.range_in(Axis::X)
    }

    /// `x_range` for any axis: what `critical(f)` searches (the surface's two inputs).
    #[must_use]
    pub fn range_in(&self, axis: Axis) -> (f64, f64) {
        self.current().get(&axis).copied().unwrap_or(DEFAULT_RANGE)
    }

    /// The 3D view's box: each axis's wall, or `DEFAULT_RANGE` where none is set, in x, y,
    /// z order. 3D plots are drawn inside it and cut off at its walls.
    #[must_use]
    pub fn bounds(&self) -> [(f64, f64); 3] {
        Axis::ALL.map(|axis| self.box_ranges.get(&axis).copied().unwrap_or(DEFAULT_RANGE))
    }
}
