//! The differential-equation and vector-field constructors of `Plot` (Steps 5 and 9a): moved out
//! of plot.rs, which is over its length cap. A child module of `plot`, so it sees the private
//! `Source` and the fields of `Plot`.

use mathcore::{
    Equation, Equilibria, MathError, PlaneField, Result, Solution, VectorField, gradient_field, particle_flow,
};

use super::{Color, MAX_PLOT_COST, Plot, PlotKind, Source, check_cost};
use crate::particle_options::{ParticleOptions, Particles};
use crate::vector_arrows::{DENSITY_RANGE, VectorArrows};

impl Plot {
    /// An ODE's solution from a point (Step 5b), if it isn't too slow to draw: its most
    /// steps, times its method's stages, times one evaluation of the rates.
    pub fn solution(solution: Solution, color: Color) -> Result<Plot> {
        let kind = PlotKind::Solution;
        let evaluations = solution.max_steps() as f64 * solution.method().stages() as f64;
        let cost = evaluations * solution.system().cost();
        if cost > MAX_PLOT_COST {
            return Err(MathError::new(format!(
                "this solution is too slow to draw: about {:.0} million evaluations (the limit is {:.0} million). Try a larger step or a shorter range.",
                cost / 1e6,
                MAX_PLOT_COST / 1e6
            )));
        }
        Ok(Plot::of(Source::Solution(Box::new(solution)), color, kind))
    }

    /// The solution, for `PlotKind::Solution`.
    #[must_use]
    pub fn solution_of(&self) -> Option<&Solution> {
        match &self.source {
            Source::Solution(solution) => Some(solution),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Orbit(_)
            | Source::Coloring(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_)
            | Source::Equilibria(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }

    /// An ODE's field in the plane drawn as `kind`, `Arrows` or `Slopes` (Step 5c), if it
    /// isn't too slow to draw.
    pub fn field(field: PlaneField, color: Color, kind: PlotKind) -> Result<Plot> {
        if !matches!(kind, PlotKind::Arrows { .. } | PlotKind::Slopes) {
            return Err(MathError::new(format!(
                "'{}' is a differential equation's field; it can't be drawn as a {}",
                field.system().text,
                kind.name()
            )));
        }
        check_cost(&field.system().text, kind, field.cost(), &[])?;
        Ok(Plot::of(Source::Field(Box::new(field)), color, kind))
    }

    /// A `particles` line's flow (Step 5e3): `system`'s particles moving as `options` say.
    /// Refused as `particle_flow` refuses (second order without `phase`, a function the GPU
    /// doesn't have, …). Nothing here is stepped: the viewport runs it on the GPU.
    pub fn particles(system: &mathcore::OdeSystem, options: ParticleOptions, color: Color) -> Result<Plot> {
        let flow = particle_flow(system, options.phase)?;
        Ok(Plot::of(Source::Particles(Box::new(Particles { flow, options })), color, PlotKind::Particles))
    }

    /// A system's equilibria (docs/design/equilibria.md): a system of two or three variables that
    /// doesn't use its time, refused when its numeric search would be too slow to run on
    /// every change of the view.
    pub fn equilibria(system: &mathcore::OdeSystem, color: Color) -> Result<Plot> {
        let equilibria = Equilibria::new(system)?;
        crate::equilibria_rows::check_search(&equilibria)?;
        Ok(Plot::of(Source::Equilibria(Box::new(equilibria)), color, PlotKind::Equilibria))
    }

    /// The system, for `PlotKind::Equilibria`.
    #[must_use]
    pub fn equilibria_of(&self) -> Option<&Equilibria> {
        match &self.source {
            Source::Equilibria(equilibria) => Some(equilibria),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Orbit(_)
            | Source::Coloring(_)
            | Source::Field(_)
            | Source::Particles(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }

    /// The flow and its options, for `PlotKind::Particles`.
    #[must_use]
    pub fn particles_of(&self) -> Option<&Particles> {
        match &self.source {
            Source::Particles(particles) => Some(particles),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Orbit(_)
            | Source::Coloring(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Equilibria(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }

    /// The arrows of a vector field `F`, `normed` (all one length) or scaled to |F|, on a
    /// grid of `density` arrows a side (`None`: the default), if it isn't too slow to draw.
    pub fn vector_arrows(
        field: VectorField,
        normed: bool,
        density: Option<u32>,
        color: Color,
    ) -> Result<Plot> {
        if let Some(n) = density
            && !(DENSITY_RANGE.0..=DENSITY_RANGE.1).contains(&n)
        {
            return Err(MathError::new(format!(
                "density is a whole number from {} to {}, not {n}",
                DENSITY_RANGE.0, DENSITY_RANGE.1
            )));
        }
        Plot::arrows_of(VectorArrows { field, density, graph: None }, normed, color)
    }

    /// A `gradient` line (R3d2): the arrows of ∇f, the field of `graph`'s partials (in its
    /// two inputs), `normed` or scaled to |∇f|.
    pub fn gradient(graph: Equation, normed: bool, color: Color) -> Result<Plot> {
        let field = gradient_field(&graph)?;
        Plot::arrows_of(VectorArrows { field, density: None, graph: Some(graph) }, normed, color)
    }

    /// `arrows` drawn, if it isn't too slow to draw.
    pub(super) fn arrows_of(arrows: VectorArrows, normed: bool, color: Color) -> Result<Plot> {
        let evaluations = (arrows.grid() as f64).powi(arrows.field.dimension() as i32);
        if evaluations * arrows.field.cost() > MAX_PLOT_COST {
            let what = arrows.graph.as_ref().map_or(arrows.field.name(), |graph| &graph.text);
            return Err(MathError::new(format!(
                "{what} is too slow to draw as arrows: try a smaller density"
            )));
        }
        let (source, kind) = (Source::Vector(Box::new(arrows)), PlotKind::Arrows { normed });
        Ok(Plot::of(source, color, kind))
    }

    /// The graph whose ∇f a `gradient` line draws.
    #[must_use]
    pub fn gradient_of(&self) -> Option<&Equation> {
        self.vector_of()?.graph.as_ref()
    }

    /// The vector field's arrows, for `PlotKind::Arrows` of a vector field.
    #[must_use]
    pub fn vector_of(&self) -> Option<&VectorArrows> {
        match &self.source {
            Source::Vector(arrows) => Some(arrows),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Orbit(_)
            | Source::Coloring(_)
            | Source::Field(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_)
            | Source::Equilibria(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }

    /// " density n" for a vector field's written density, " phase" for a field in a phase
    /// plane (5d); "" otherwise.
    pub(super) fn field_words(&self) -> String {
        match self.vector_of() {
            Some(VectorArrows { density: Some(n), .. }) => format!(" density {n}"),
            Some(VectorArrows { density: None, .. }) | None => self.phase_word().to_string(),
        }
    }

    /// " phase" for a field in a phase plane (5d), as its line ends; "" otherwise.
    pub(super) fn phase_word(&self) -> &'static str {
        if self.field_of().is_some_and(PlaneField::is_phase) { " phase" } else { "" }
    }

    /// The field, for `PlotKind::Arrows` and `PlotKind::Slopes`.
    #[must_use]
    pub fn field_of(&self) -> Option<&PlaneField> {
        match &self.source {
            Source::Field(field) => Some(field),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::ParametricSurface(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Orbit(_)
            | Source::Coloring(_)
            | Source::Particles(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Equilibria(_)
            | Source::Space(_)
            | Source::Roots(_) => None,
        }
    }
}
