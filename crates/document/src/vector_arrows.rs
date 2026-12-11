//! The arrows of a vector field `F(x, y)` or `F(x, y, z)` (Step 9a, docs/design/vectors.md),
//! drawn as `PlotKind::Arrows`, and of a `gradient` line's ∇f (R3d2). Moved out of plot.rs
//! to keep that file from growing.

use mathcore::{Definitions, Equation, Result, VectorField, parse_ode_with, system_field, vector_field};

use crate::plot::GRADIENT_SAMPLES;

#[derive(Debug, Clone, PartialEq)]
pub struct VectorArrows {
    pub field: VectorField,
    /// Arrows along each side of the grid; `None`: `default_density`.
    pub density: Option<u32>,
    /// The graph whose gradient the field is, for a `gradient` line: its text, what a
    /// restriction may use (`{x > 0}`, `{z < 1}`), the readout's numbers.
    pub graph: Option<Equation>,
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

/// The field `arrows` draws for `formula` by `VectorArrows`: a vector field's name, or a
/// system of three equations in x, y, z (R3c). `None`: neither, so a system in the plane
/// (`PlaneField`) or an error there.
pub(crate) fn arrows_field(formula: &str, defs: &Definitions) -> Option<Result<VectorField>> {
    if defs.vectors().contains_key(formula.trim()) {
        return Some(vector_field(formula.trim(), defs));
    }
    let system = parse_ode_with(formula, defs).ok()?;
    // one equation of order 3 has three state variables too, but no field in space
    let in_space = system.dimension() == 3 && system.independent() != "x";
    in_space.then(|| system_field(&system))
}
