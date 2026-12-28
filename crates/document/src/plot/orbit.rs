//! A map's run as a plot (docs/design/maps.md): moved out of plot.rs, which is near its
//! length cap. A child module of `plot`, so it sees the private `Source`.

use mathcore::{MathError, Result, Run};

use super::{Color, MAX_PLOT_COST, Plot, PlotKind, Source};

impl Plot {
    /// A map's run: its dots, if they aren't too slow to draw (the most steps times one
    /// step's cost), or its picture, which the GPU draws.
    pub fn orbit(run: Run, color: Color) -> Result<Plot> {
        // a diagram runs every point of its grid
        let runs = run.diagram().map_or(1, |diagram| diagram.grid().count());
        let cost = runs as f64 * run.steps() as f64 * run.map().cost();
        if run.picture().is_none() && cost > MAX_PLOT_COST {
            return Err(MathError::new(format!(
                "this run is too slow to draw: about {:.0} million evaluations (the limit is {:.0} million). Try fewer {}.",
                cost / 1e6,
                MAX_PLOT_COST / 1e6,
                if runs > 1 { "points or steps" } else { "steps" }
            )));
        }
        Ok(Plot::of(Source::Orbit(Box::new(run)), color, PlotKind::Orbit))
    }

    /// The run, for `PlotKind::Orbit`.
    #[must_use]
    pub fn orbit_of(&self) -> Option<&Run> {
        match &self.source {
            Source::Orbit(run) => Some(run),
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
            | Source::Coloring(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }
}
