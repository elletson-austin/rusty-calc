//! The plot axes x, y, z (O7b): what an equation's output and inputs are named, and what a
//! definition's name must not be. Split out of `equation.rs` so that `definitions.rs` can
//! ask whether a name is an axis without importing the file that reads equations with it.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Axis> {
        Axis::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Position in an (x, y, z) point.
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A point as (x, y, z).
pub type Point = [f64; 3];

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
