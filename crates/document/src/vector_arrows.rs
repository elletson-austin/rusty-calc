//! The arrows of a vector field `F(x, y)` or `F(x, y, z)` (Step 9a, docs/design/vectors.md),
//! drawn as `PlotKind::Arrows`. Moved out of plot.rs to keep that file from growing.

use mathcore::VectorField;

use crate::plot::GRADIENT_SAMPLES;

#[derive(Debug, Clone, PartialEq)]
pub struct VectorArrows {
    pub field: VectorField,
    /// Arrows along each side of the grid; `None`: `default_density`.
    pub density: Option<u32>,
}

/// The fewest and most arrows along a side of a vector field's grid (a 3D grid is the cube
/// of it: 8000 arrows at most).
pub const DENSITY_RANGE: (u32, u32) = (2, 20);
/// Arrows along each side of a field in 3D when `density` isn't written.
pub const FIELD_DENSITY_3D: u32 = 7;

impl VectorArrows {
    /// Arrows along each side of the grid: a plane field's like a gradient's, a 3D field's
    /// fewer, so the box doesn't fill up.
    #[must_use]
    pub fn grid(&self) -> usize {
        let default = if self.field.dimension() == 3 { FIELD_DENSITY_3D } else { GRADIENT_SAMPLES as u32 };
        self.density.unwrap_or(default) as usize
    }
}
