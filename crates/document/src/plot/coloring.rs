//! A value over a grid as a plot (docs/design/maps.md): `plot colormap` under `w = c^2 + 1`.
//! The GPU draws it, as a map's picture.

use mathcore::{Coloring, MathError, Result};

use super::{Color, MAX_PLOT_COST, Plot, PlotKind, Source};

impl Plot {
    /// The coloring's picture. Refused for a value too slow to work out at the cursor.
    pub fn coloring(coloring: Coloring, color: Color) -> Result<Plot> {
        if coloring.cost() > MAX_PLOT_COST {
            return Err(MathError::new(format!(
                "{} is too slow to color: each of its values takes too long to work out",
                coloring.name()
            )));
        }
        Ok(Plot::of(Source::Coloring(Box::new(coloring)), color, PlotKind::Domain))
    }

    /// The values, for `PlotKind::Domain`.
    #[must_use]
    pub fn coloring_of(&self) -> Option<&Coloring> {
        match &self.source {
            Source::Coloring(coloring) => Some(coloring),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_)
            | Source::Equilibria(_)
            | Source::Orbit(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }
}
