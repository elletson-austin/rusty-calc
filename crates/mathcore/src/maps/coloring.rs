//! A value at every point of a grid in ℂ, to color them by (docs/design/maps.md; complex.md,
//! 8d):
//!
//! ```text
//! c = grid(-2 - 2i, 2 + 2i, 400)
//! w = c^2 + 1
//!     plot colormap                each point's cell colored by w's angle and size
//! ```
//!
//! This is the CPU's value at a point (the readout, the tests' reference) and the GPU's text:
//! a map of one step whose next value is w.

use crate::definitions::grid::PointGrid;
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::maps::run::{MapShader, gpu_text};
use crate::numeric::compile::{CompiledComplex, compile_complex};
use crate::numeric::complex::Complex;

/// One value over one grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Coloring {
    name: String,
    /// `w = c^2 + 1`, as typed.
    text: String,
    points: String,
    grid: PointGrid,
    value: CompiledComplex,
    shader: Result<MapShader>,
}

impl Coloring {
    /// The value's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The grid's name, which its points are written with.
    #[must_use]
    pub fn points(&self) -> &str {
        &self.points
    }

    #[must_use]
    pub fn grid(&self) -> &PointGrid {
        &self.grid
    }

    /// The value at the point (re, im), worked out here on the CPU. Where it has none, a part
    /// is NaN or infinite (a pole).
    #[must_use]
    pub fn at(&self, point: [f64; 2]) -> [f64; 2] {
        let value = self.value.eval(&[Complex { re: point[0], im: point[1] }]);
        [value.re, value.im]
    }

    /// How many nodes one value visits.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.value.cost()
    }

    /// What the GPU runs (`rc_map(z, p)` is the value at p), or why it can't.
    pub fn shader(&self) -> std::result::Result<&MapShader, &MathError> {
        self.shader.as_ref()
    }
}

/// The values named `name`, ready to color: `None` if it isn't a value at a grid's points.
#[must_use]
pub fn coloring_of(name: &str, defs: &Definitions) -> Option<Result<Coloring>> {
    let name = name.trim();
    let (points, body, naming, typed) = defs.on_grid(name)?;
    let grid = defs.grid(points).expect("values are at a grid's points").clone();
    Some(compile_complex(body, &[points]).map(|value| Coloring {
        name: name.to_string(),
        text: format!("{name} = {typed}"),
        points: points.to_string(),
        grid,
        value,
        // the value's name can't be in its own body, so it is free for the unused variable
        shader: gpu_text(naming, &[], name, points, defs),
    }))
}
