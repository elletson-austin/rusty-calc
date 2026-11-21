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

    pub fn name(self) -> &'static str {
        match self {
            Plane::Xy => "xy",
            Plane::Xz => "xz",
            Plane::Yz => "yz",
        }
    }

    pub fn from_name(name: &str) -> Option<Plane> {
        Plane::ALL.into_iter().find(|p| p.name() == name)
    }

    /// (horizontal axis, vertical axis, out-of-plane axis), as drawn on screen.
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewState {
    pub mode: ViewMode,
    /// Manual ranges, used by 2D views. Private so every range goes through `with_range`.
    ranges: BTreeMap<Axis, (f64, f64)>,
}

impl ViewState {
    pub fn plane(&self) -> Option<Plane> {
        match self.mode {
            ViewMode::ThreeD => None,
            ViewMode::Plane(plane) => Some(plane),
        }
    }

    pub fn is_2d(&self) -> bool {
        self.plane().is_some()
    }

    pub fn range_of(&self, axis: Axis) -> Option<(f64, f64)> {
        self.ranges.get(&axis).copied()
    }

    /// Every manual range, ordered by axis (x, y, z).
    pub fn ranges(&self) -> impl Iterator<Item = (Axis, (f64, f64))> {
        self.ranges.iter().map(|(axis, range)| (*axis, *range))
    }

    pub fn has_ranges(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// (horizontal range, vertical range) if both in-plane axes have manual ranges.
    pub fn fixed_ranges(&self) -> Option<((f64, f64), (f64, f64))> {
        let (h, v, _) = self.plane()?.axes();
        Some((self.range_of(h)?, self.range_of(v)?))
    }

    pub fn with_mode(&self, mode: ViewMode) -> ViewState {
        ViewState { mode, ..self.clone() }
    }

    pub fn with_range(&self, axis: Axis, lo: f64, hi: f64) -> ViewState {
        let mut ranges = self.ranges.clone();
        ranges.insert(axis, (lo, hi));
        ViewState { ranges, ..self.clone() }
    }

    pub fn without_ranges(&self) -> ViewState {
        ViewState { mode: self.mode, ranges: BTreeMap::new() }
    }
}
