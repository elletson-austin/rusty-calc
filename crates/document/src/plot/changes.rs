//! A plot changed: drawn another way (`with_kind`) or of another text (`with_text`), each
//! checked as a new plot is. Moved out of plot.rs to keep it under the length cap (R3f).

use mathcore::{
    Coloring, Definitions, Hessdet, MathError, ParametricSurface, PlaneField, Result, Run, Solution, Tangent,
    coloring_of, parse_equation_with, parse_hessdet_with, parse_map_with, parse_run_with,
    parse_solution_with, parse_tangent_with, plane_field, system_of, vector_field,
};

use super::{Plot, PlotKind, Source};
use crate::matrix_plot::MatrixView;
use crate::vector_arrows::VectorArrows;

impl Plot {
    /// The same plot with a different kind (e.g. a new contour interval), if it fits.
    pub fn with_kind(&self, kind: PlotKind) -> Result<Plot> {
        let plot = match &self.source {
            Source::Equation(equation) => Plot::new(equation.clone(), self.color, kind)?,
            Source::Parametric(curve) if kind == PlotKind::Parametric => {
                Plot::parametric(curve.clone(), self.color)?
            }
            Source::Parametric(list) if kind == PlotKind::Point => Plot::point(list.clone(), self.color)?,
            Source::Parametric(curve) => {
                return Err(MathError::new(format!(
                    "'{}' is a parametric curve; it can't be drawn as a {}",
                    curve.text,
                    kind.name()
                )));
            }
            Source::ParametricSurface(surface) => match kind {
                PlotKind::Surface { colormap } => {
                    Plot::parametric_surface(ParametricSurface::clone(surface), colormap, self.color)?
                }
                PlotKind::Curve
                | PlotKind::Contour { .. }
                | PlotKind::Parametric
                | PlotKind::Point
                | PlotKind::Critical
                | PlotKind::Extrema
                | PlotKind::Solution
                | PlotKind::Orbit
                | PlotKind::Domain
                | PlotKind::Arrows { .. }
                | PlotKind::Slopes
                | PlotKind::Particles
                | PlotKind::Arrow
                | PlotKind::Grid
                | PlotKind::Morph
                | PlotKind::Eigen
                | PlotKind::Equilibria
                | PlotKind::Eigenvectors
                | PlotKind::Separatrices
                | PlotKind::Roots => {
                    return Err(MathError::new(format!(
                        "'{}' is a parametric surface; it can't be drawn as a {}",
                        surface.text,
                        kind.name()
                    )));
                }
            },
            Source::Tangent(tangent) if kind == self.kind => {
                Plot::tangent(Tangent::clone(tangent), self.color)?
            }
            Source::Tangent(tangent) => {
                return Err(MathError::new(format!(
                    "'{}' is a tangent; it can't be drawn as a {}",
                    tangent.text,
                    kind.name()
                )));
            }
            Source::Hessdet(hessdet) => match kind {
                PlotKind::Contour { interval, bold } => {
                    Plot::hessdet(Hessdet::clone(hessdet), self.color, interval, bold)?
                }
                PlotKind::Curve
                | PlotKind::Surface { .. }
                | PlotKind::Parametric
                | PlotKind::Point
                | PlotKind::Critical
                | PlotKind::Extrema
                | PlotKind::Solution
                | PlotKind::Orbit
                | PlotKind::Domain
                | PlotKind::Arrows { .. }
                | PlotKind::Slopes
                | PlotKind::Particles
                | PlotKind::Arrow
                | PlotKind::Grid
                | PlotKind::Morph
                | PlotKind::Eigen
                | PlotKind::Equilibria
                | PlotKind::Eigenvectors
                | PlotKind::Separatrices
                | PlotKind::Roots => {
                    return Err(MathError::new(format!(
                        "'{}' is a hessdet; it can't be drawn as a {}",
                        hessdet.text,
                        kind.name()
                    )));
                }
            },
            Source::Extrema(_) if kind == PlotKind::Extrema => self.clone(),
            Source::Extrema(search) => {
                return Err(MathError::new(format!(
                    "'{}' on {} is a constrained extremum; it can't be drawn as a {}",
                    search.surface.text,
                    search.constraint,
                    kind.name()
                )));
            }
            Source::Solution(solution) if kind == PlotKind::Solution => {
                Plot::solution(Solution::clone(solution), self.color)?
            }
            Source::Solution(solution) => {
                return Err(MathError::new(format!(
                    "'{}' is a differential equation; it can't be drawn as a {}",
                    solution.system().text,
                    kind.name()
                )));
            }
            Source::Orbit(run) if kind == PlotKind::Orbit => Plot::orbit(Run::clone(run), self.color)?,
            Source::Orbit(run) => {
                return Err(MathError::new(format!(
                    "'{}' is a map; it can't be drawn as a {}",
                    run.map().text(),
                    kind.name()
                )));
            }
            Source::Coloring(coloring) if kind == PlotKind::Domain => {
                Plot::coloring(Coloring::clone(coloring), self.color)?
            }
            Source::Coloring(coloring) => {
                return Err(MathError::new(format!(
                    "'{}' is a coloring; it can't be drawn as a {}",
                    coloring.text(),
                    kind.name()
                )));
            }
            // `Plot::field` refuses kinds other than arrows and slopes
            Source::Field(field) => Plot::field(PlaneField::clone(field), self.color, kind)?,
            Source::Vector(arrows) => match kind {
                PlotKind::Arrows { normed } => {
                    Plot::arrows_of(VectorArrows::clone(arrows), normed, self.color)?
                }
                PlotKind::Curve
                | PlotKind::Surface { .. }
                | PlotKind::Contour { .. }
                | PlotKind::Parametric
                | PlotKind::Point
                | PlotKind::Critical
                | PlotKind::Extrema
                | PlotKind::Solution
                | PlotKind::Orbit
                | PlotKind::Domain
                | PlotKind::Slopes
                | PlotKind::Particles
                | PlotKind::Arrow
                | PlotKind::Grid
                | PlotKind::Morph
                | PlotKind::Eigen
                | PlotKind::Equilibria
                | PlotKind::Eigenvectors
                | PlotKind::Separatrices
                | PlotKind::Roots => {
                    return Err(MathError::new(format!(
                        "{} is a vector field; it can only be drawn as arrows",
                        arrows.field.name()
                    )));
                }
            },
            Source::Shaped(draw) => Plot::of_shaped(draw.drawn_as(kind)?, kind, self.color),
            Source::Matrix(_) if kind == self.kind => self.clone(),
            Source::Matrix(draw) => {
                return Err(MathError::new(format!(
                    "{} is a matrix; it can't be drawn as a {}",
                    draw.name,
                    kind.name()
                )));
            }
            Source::Particles(_) if kind == PlotKind::Particles => self.clone(),
            Source::Particles(particles) => {
                return Err(MathError::new(format!(
                    "'{}' is a differential equation's particles; they can't be drawn as a {}",
                    particles.flow.system().text,
                    kind.name()
                )));
            }
            Source::Space(_) | Source::Roots(_) if kind == self.kind => self.clone(),
            Source::Roots(roots) => {
                return Err(MathError::new(format!(
                    "'{}' lists points; it can't be drawn as a {}",
                    roots.call(),
                    kind.name()
                )));
            }
            Source::Space(space) => {
                return Err(MathError::new(format!(
                    "'{}' lists points; it can't be drawn as a {}",
                    space.text,
                    kind.name()
                )));
            }
            Source::Equilibria(equilibria) if kind == PlotKind::Separatrices => {
                crate::equilibria_rows::check_separatrices(equilibria)?;
                Plot { kind, ..self.clone() }
            }
            Source::Equilibria(_) if matches!(kind, PlotKind::Equilibria | PlotKind::Eigenvectors) => {
                Plot { kind, ..self.clone() }
            }
            Source::Equilibria(equilibria) => {
                return Err(MathError::new(format!(
                    "'{}''s equilibria can't be drawn as a {}",
                    equilibria.text(),
                    kind.name()
                )));
            }
        };
        Ok(plot)
    }

    /// This plot with the text `text`, read against `defs`, keeping its color.
    /// Curves, surfaces and parametric curves turn into each other (each is just what
    /// typing the text plots); a contour stays a contour, so it fails if the equation
    /// stops having 2 inputs, and a tangent plane stays one (`<surface> at (a, b)`).
    pub fn with_text(&self, text: &str, defs: &Definitions) -> Result<Plot> {
        if self.space_of().is_some() || self.kind == PlotKind::Roots {
            return Err(MathError::new("edit the line itself to change its search"));
        }
        if let Some(draw) = self.shaped_of() {
            // another named point or vector, drawn the same way
            let from = draw.from.as_ref().map(|(text, _)| text.as_str());
            return Plot::shaped(text.trim(), self.kind, from, defs, self.color);
        }
        if let Some(draw) = self.matrix_of() {
            // another matrix, drawn the same way
            let slider = match &draw.view {
                MatrixView::Morph { slider, .. } => Some(slider.as_str()),
                MatrixView::Grid | MatrixView::Eigen { .. } => None,
            };
            return Plot::matrix(text.trim(), self.kind, slider, defs, self.color);
        }
        if let (Some(_), PlotKind::Contour { interval, bold }) = (self.hessdet_of(), self.kind) {
            // another surface's D, drawn the same way
            return Plot::hessdet(parse_hessdet_with(text, defs)?, self.color, interval, bold);
        }
        if self.tangent_plane().is_some() {
            // another graph's tangent, or the same one at another point
            return Plot::tangent(parse_tangent_with(text, defs)?, self.color);
        }
        let plot = match self.kind {
            PlotKind::Curve | PlotKind::Surface { .. } | PlotKind::Parametric | PlotKind::Point => {
                Plot::from_text(text, defs, self.color)?
            }
            PlotKind::Contour { .. } | PlotKind::Critical => {
                Plot::new(parse_equation_with(text, defs)?, self.color, self.kind)?
            }
            // a new surface, the same constraint
            PlotKind::Extrema => {
                let constraint =
                    &self.extrema_of().expect("a Plot with PlotKind::Extrema has a search").constraint;
                Plot::extrema(&parse_equation_with(text, defs)?, constraint, defs, self.color)?
            }
            // a new system, from the same point
            PlotKind::Solution => {
                let from = &self.solution_of().expect("a Plot with PlotKind::Solution has one").text;
                let system = system_of(text, defs)?;
                Plot::solution(parse_solution_with(&system, from, defs)?, self.color)?
            }
            // a new map, run from the same line
            PlotKind::Orbit => {
                let from = self.orbit_of().expect("a Plot with PlotKind::Orbit has a run").text();
                Plot::orbit(parse_run_with(&parse_map_with(text, defs)?, from, defs)?, self.color)?
            }
            // a new value over its grid
            PlotKind::Domain => {
                let coloring = coloring_of(text, defs).ok_or_else(|| {
                    MathError::new("a coloring draws a value at a grid's points: w = c^2 + 1")
                })??;
                Plot::coloring(coloring, self.color)?
            }
            // another graph's ∇f
            PlotKind::Arrows { normed } if self.gradient_of().is_some() => {
                Plot::gradient(parse_equation_with(text, defs)?, normed, self.color)?
            }
            PlotKind::Arrows { normed } if let Some(arrows) = self.vector_of() => {
                let field = crate::vector_arrows::arrows_field(text, defs)
                    .unwrap_or_else(|| vector_field(text.trim(), defs))?;
                Plot::vector_arrows(field, normed, arrows.density, self.color)?
            }
            PlotKind::Arrows { .. } | PlotKind::Slopes => {
                let phase =
                    self.field_of().expect("a Plot with PlotKind::Arrows or Slopes has a field").is_phase();
                Plot::field(plane_field(&system_of(text, defs)?, phase)?, self.color, self.kind)?
            }
            // an arrow is always a named point's or vector's, taken care of above
            PlotKind::Arrow => {
                return Err(MathError::new("an arrow draws a point or vector: arrow under P = (2, 1)"));
            }
            PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => {
                return Err(MathError::new("a matrix's drawing is a line under it: plot, morph s or eigen"));
            }
            // a new system, the same particles
            PlotKind::Particles => {
                let options = self.particles_of().expect("a Plot with PlotKind::Particles has them").options;
                Plot::particles(&system_of(text, defs)?, options, self.color)?
            }
            PlotKind::Roots => unreachable!("refused above"),
            // a new system's equilibria
            PlotKind::Equilibria | PlotKind::Eigenvectors | PlotKind::Separatrices => {
                Plot::equilibria(&system_of(text, defs)?, self.color)?.with_kind(self.kind)?
            }
        };
        Ok(plot)
    }
}
