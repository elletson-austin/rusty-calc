//! Extrema of a surface z = f(x, y) on a constraint curve g(x, y) = c, numerically
//! (docs/design/constrained-extrema.md): Lagrange multipliers.
//!
//! ```text
//! ConstrainedSurface::new(&surface, "x^2 + y^2 = 1", &defs)
//!                          f and g (as lhs − rhs), their partials, compiled
//! .find(x_range, y_range)  the points where ∇f = λ∇g on the curve in the rectangle, each
//!                          with λ and a verdict; the curve's singular points apart
//! .curve(x_range, y_range) the constraint curve as segments, to draw
//! ```
//!
//! The search is `numeric/find_constrained.rs`. A point is classified by the second-order
//! condition on the curve: Q = (f − λg)'s Hessian applied to the tangent (−g_y, g_x) on both
//! sides; Q > 0 a minimum, Q < 0 a maximum. Where Q ≈ 0 the test says nothing, so f is
//! compared at the two neighbours along the curve (both higher: min, both lower: max,
//! one each: neither).

use crate::axis::Axis;
use crate::cas::calculus::diff;
pub use crate::constrained_exact::ConstrainedVerdict;
use crate::constrained_exact::{
    DrawnConstrained, ExactConstrained, constrained_in_window, exact_constrained,
};
use crate::defined::Definitions;
use crate::equation::Equation;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::contours::{Segment2, marching_squares};
use crate::numeric::find_constrained::{ConstrainedScan, Local, Problem, SEEDS_PER_SIDE, find_constrained};
use crate::numeric::grid::{Grid, linspace};
use crate::work_out::parse_with;

/// Q is "zero" below this fraction of the size of its terms.
const FLAT: f64 = 1e-8;
/// How far along the curve the neighbours are, as a fraction of the larger side.
const NEIGHBOUR: f64 = 1e-3;
/// Typical Newton steps per seed, for the cost estimate.
const TYPICAL_ITERATIONS: usize = 10;
/// Cells per side of the grid the constraint curve is drawn from.
pub const CURVE_SAMPLES: usize = 200;

/// f, the constraint g = lhs − rhs, and what the search needs of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstrainedSurface {
    /// f's two inputs, in the order the points give them.
    pub inputs: [Axis; 2],
    /// The surface (its output names the height).
    pub surface: Equation,
    /// The constraint as typed: `x^2 + y^2 = 1`.
    pub constraint: String,
    /// g = lhs − rhs, the constraint as g = 0.
    expr: Expr,
    f: Compiled,
    fx: Compiled,
    fy: Compiled,
    g: Compiled,
    gx: Compiled,
    gy: Compiled,
}

/// One extremum candidate: where, f there, λ (∇f = λ∇g), and the verdict.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstrainedPoint {
    pub at: [f64; 2],
    pub value: f64,
    pub lambda: f64,
    pub verdict: ConstrainedVerdict,
}

/// A point of the curve where ∇g = 0 (a cusp, a crossing): Lagrange doesn't apply there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingularPoint {
    pub at: [f64; 2],
    pub value: f64,
}

/// The points found, sorted by the first input then the second.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstrainedExtrema {
    pub points: Vec<ConstrainedPoint>,
    pub singular: Vec<SingularPoint>,
    /// More were found than are kept (`find_constrained::MAX_POINTS`).
    pub truncated: bool,
}

impl ConstrainedSurface {
    /// `surface` (two inputs) constrained by `constraint`, an equation in its inputs
    /// (`x^2 + y^2 = 1`, read against `defs`).
    pub fn new(surface: &Equation, constraint: &str, defs: &Definitions) -> Result<ConstrainedSurface> {
        let [a, b] = surface.inputs[..] else {
            return Err(MathError::new(format!(
                "extrema need a surface (two inputs); '{}' has {}",
                surface.text,
                surface.inputs.len()
            )));
        };
        let names = [a.name(), b.name()];
        let constraint = constraint.trim();
        let usage = || {
            MathError::new(format!("the constraint is an equation like g({a}, {b}) = c, not '{constraint}'"))
        };
        let (lhs, rhs) = constraint.split_once('=').ok_or_else(usage)?;
        if rhs.contains('=') || lhs.trim().is_empty() || rhs.trim().is_empty() {
            return Err(usage());
        }
        let expr = parse_with(&format!("({}) - ({})", lhs.trim(), rhs.trim()), defs)?;
        if let Some(other) = free_vars(&expr).iter().find(|v| !names.contains(&v.as_str())) {
            return Err(MathError::new(format!(
                "the constraint '{constraint}' uses {other}, but the surface's inputs are {a} and {b}"
            )));
        }
        Ok(ConstrainedSurface {
            inputs: [a, b],
            surface: surface.clone(),
            constraint: constraint.to_string(),
            f: compile(&surface.expr, &names)?,
            fx: compile(&diff(&surface.expr, names[0])?, &names)?,
            fy: compile(&diff(&surface.expr, names[1])?, &names)?,
            g: compile(&expr, &names)?,
            gx: compile(&diff(&expr, names[0])?, &names)?,
            gy: compile(&diff(&expr, names[1])?, &names)?,
            expr,
        })
    }

    /// Every extremum candidate on the curve, exactly and over the whole plane (not a range),
    /// found by isolation or resultants and classified with exact numbers:
    /// `constrained_exact.rs`. An error when no exact method answers; `find` is the numeric
    /// search then.
    pub fn exact(&self) -> Result<ExactConstrained> {
        exact_constrained(&self.surface.expr, &self.expr, self.names())
    }

    /// The points of an exact answer inside `x` × `y`, in floating point (what to draw), and
    /// whether the list was cut.
    pub fn exact_in_window(
        &self,
        found: &ExactConstrained,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<(Vec<DrawnConstrained>, bool)> {
        constrained_in_window(&self.surface.expr, &self.expr, self.names(), found, x, y)
    }

    fn names(&self) -> [&str; 2] {
        [self.inputs[0].name(), self.inputs[1].name()]
    }

    fn problem(&self) -> Problem<'_> {
        Problem { fx: &self.fx, fy: &self.fy, g: &self.g, gx: &self.gx, gy: &self.gy }
    }

    /// About how many evaluations of f a search takes: every seed's typical steps, eight
    /// dual-number passes each (f's and g's Hessians).
    #[must_use]
    pub fn cost(&self) -> f64 {
        let seeds = (SEEDS_PER_SIDE * SEEDS_PER_SIDE * TYPICAL_ITERATIONS) as f64;
        let size = (self.fx.cost() + self.fy.cost() + self.gx.cost() + self.gy.cost()) / 4.0;
        seeds * 8.0 * DUAL_COST * size
    }

    /// The constraint g − c at a point (0 on the curve).
    #[must_use]
    pub fn constraint_value(&self, at: [f64; 2]) -> f64 {
        self.g.eval(&at)
    }

    /// f at a point.
    #[must_use]
    pub fn value(&self, at: [f64; 2]) -> f64 {
        self.f.eval(&at)
    }

    /// The constraint curve in `x` × `y`, as segments (marching squares over a grid).
    #[must_use]
    pub fn curve(&self, x: (f64, f64), y: (f64, f64)) -> Vec<Segment2> {
        let (u, v) = (linspace(x.0, x.1, CURVE_SAMPLES), linspace(y.0, y.1, CURVE_SAMPLES));
        let values = Grid::from_fn(CURVE_SAMPLES, CURVE_SAMPLES, |row, col| self.g.eval(&[u[col], v[row]]));
        marching_squares(&values, &u, &v, 0.0)
    }

    /// The extrema candidates with the first input in `x` and the second in `y`. An error
    /// if a range isn't a finite interval.
    pub fn find(&self, x: (f64, f64), y: (f64, f64)) -> Result<ConstrainedExtrema> {
        let problem = self.problem();
        let scan: ConstrainedScan = find_constrained(&problem, x, y).ok_or_else(|| {
            MathError::new("extrema need finite ranges, each with its lower end below its upper")
        })?;
        let side = (x.1 - x.0).max(y.1 - y.0);
        let points = scan
            .points
            .iter()
            .filter_map(|&at| {
                let local = problem.local(at)?;
                // ∇f = λ∇g: λ from the larger component of ∇g
                let lambda = if local.grad_g[0].abs() >= local.grad_g[1].abs() {
                    local.grad_f[0] / local.grad_g[0]
                } else {
                    local.grad_f[1] / local.grad_g[1]
                };
                let verdict = self.classify(&problem, at, &local, lambda, scan.g_scale, side);
                Some(ConstrainedPoint { at, value: self.f.eval(&at), lambda, verdict })
            })
            .collect();
        let singular =
            scan.singular.iter().map(|&at| SingularPoint { at, value: self.f.eval(&at) }).collect();
        Ok(ConstrainedExtrema { points, singular, truncated: scan.truncated })
    }

    /// Q > 0 min, Q < 0 max; Q ≈ 0: compare f at the neighbours along the curve.
    fn classify(
        &self,
        problem: &Problem,
        at: [f64; 2],
        local: &Local,
        lambda: f64,
        g_scale: f64,
        side: f64,
    ) -> ConstrainedVerdict {
        let (hf, hg) = (local.hess_f, local.hess_g);
        let [gx, gy] = local.grad_g;
        let lxx = hf[0][0] - lambda * hg[0][0];
        let lxy = 0.5 * (hf[0][1] + hf[1][0]) - lambda * 0.5 * (hg[0][1] + hg[1][0]);
        let lyy = hf[1][1] - lambda * hg[1][1];
        let q = lxx * gy * gy - 2.0 * lxy * gx * gy + lyy * gx * gx;
        let own = (lxx.abs() + 2.0 * lxy.abs() + lyy.abs()) * (gx * gx + gy * gy);
        if q.is_finite() && q.abs() > FLAT * own {
            return if q > 0.0 { ConstrainedVerdict::Min } else { ConstrainedVerdict::Max };
        }
        let norm = gx.hypot(gy);
        let value = self.f.eval(&at);
        let tolerance = 1e-12 * (1.0 + value.abs());
        let along = |sign: f64| {
            let t = [-gy / norm, gx / norm];
            let step = sign * NEIGHBOUR * side;
            let near = problem.onto_curve([at[0] + step * t[0], at[1] + step * t[1]], 1e-9 * g_scale)?;
            Some(self.f.eval(&near) - value)
        };
        let (Some(a), Some(b)) = (along(1.0), along(-1.0)) else { return ConstrainedVerdict::Fails };
        if a > tolerance && b > tolerance {
            ConstrainedVerdict::Min
        } else if a < -tolerance && b < -tolerance {
            ConstrainedVerdict::Max
        } else if (a > tolerance && b < -tolerance) || (a < -tolerance && b > tolerance) {
            ConstrainedVerdict::Neither
        } else {
            ConstrainedVerdict::Fails
        }
    }
}

/// How a verdict reads in a list of extrema.
#[must_use]
pub fn constrained_word(verdict: ConstrainedVerdict) -> &'static str {
    match verdict {
        ConstrainedVerdict::Max => "max",
        ConstrainedVerdict::Min => "min",
        ConstrainedVerdict::Neither => "neither",
        ConstrainedVerdict::Fails => "test fails",
    }
}
