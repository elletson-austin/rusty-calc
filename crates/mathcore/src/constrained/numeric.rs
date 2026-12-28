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

use crate::cas::calculus::diff;
use crate::constrained::curves::{STEPS, add_value, is_known, same_value};
pub use crate::constrained::exact::{CurveExtremum, curve_test_fails};
use crate::constrained::exact::{
    DrawnConstrained, ExactConstrained, constrained_in_window, constraint_expr, exact_constrained,
};
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::lang::verdict::Verdict;
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::contours::{Segment2, marching_squares};
use crate::numeric::find_constrained::{
    ConstrainedScan, Local, ON_CURVE, Problem, SEEDS_PER_SIDE, find_constrained,
};
use crate::numeric::grid::{Grid, linspace};
use crate::plot::axis::Axis;
use crate::plot::equation::Equation;

/// Q is "zero" below this fraction of the size of its terms.
const FLAT: f64 = 1e-8;
/// How far along the curve the neighbours are, as a fraction of the larger side.
pub(crate) const NEIGHBOUR: f64 = 1e-3;
/// The steps along a curve of extrema are moved back onto the constraint this much closer
/// than the search asks, so that the projection's own error says nothing about f.
const FINE: f64 = 1e-4;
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
#[derive(Debug, Clone, PartialEq)]
pub struct ConstrainedPoint {
    pub at: [f64; 2],
    pub value: f64,
    pub lambda: f64,
    /// Approximate; can't tell ("test fails") where neither test could.
    pub verdict: Verdict<CurveExtremum>,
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
    /// f on the curves of extrema found (`curves.rs`): their points are not listed.
    pub curves: Vec<f64>,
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
        let usage = format!("the constraint is an equation like g({a}, {b}) = c, not '{constraint}'");
        let expr = constraint_expr(constraint, defs, &usage)?;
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
    /// `constrained_exact.rs`. Can't tell when no exact method answers; `find` is the numeric
    /// search then.
    pub fn exact(&self) -> Result<Verdict<ExactConstrained>> {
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

    pub(crate) fn problem(&self) -> Problem<'_> {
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
        let points: Vec<ConstrainedPoint> = scan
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
        let mut curves = self.curves_from_seeds(&problem, x, y, scan.g_scale);
        let mut kept = Vec::new();
        for point in points {
            // whatever the test said: on a curve its neighbours differ only by rounding
            match self.on_curve_of_extrema(&problem, point.at, scan.g_scale, side) {
                Some(value) => add_value(&mut curves, value),
                None => kept.push(point),
            }
        }
        Ok(ConstrainedExtrema { points: kept, singular, curves, truncated: scan.truncated })
    }

    /// f's value at `at`, a point of the curve, if f keeps it along the curve from there
    /// (`curves.rs`): `at` is then one of a curve of extrema.
    fn on_curve_of_extrema(&self, problem: &Problem, at: [f64; 2], g_scale: f64, side: f64) -> Option<f64> {
        // the search's point is only as near the curve as its tolerance: judge from one nearer
        let at = problem.onto_curve(at, FINE * ON_CURVE * g_scale)?;
        let local = problem.local(at)?;
        if local.grad_g == [0.0; 2] {
            return None;
        }
        let t = unit_tangent(local.grad_g);
        let value = self.f.eval(&at);
        let slope = local.grad_f[0].hypot(local.grad_f[1]);
        let same = |sign: f64, step: f64| {
            let d = sign * step * side;
            let next = [at[0] + d * t[0], at[1] + d * t[1]];
            let near = problem.onto_curve(next, FINE * ON_CURVE * g_scale);
            near.is_some_and(|q| {
                let moved = (q[0] - at[0]).hypot(q[1] - at[1]);
                moved >= 0.5 * d.abs() && same_value(value, self.f.eval(&q), slope, moved)
            })
        };
        [1.0, -1.0].into_iter().any(|sign| STEPS.iter().all(|&step| same(sign, step))).then_some(value)
    }

    /// The values f takes on curves of extrema through the seeds moved onto the curve (on
    /// such a curve h is 0 everywhere, and the search may settle on no point of it).
    fn curves_from_seeds(&self, problem: &Problem, x: (f64, f64), y: (f64, f64), g_scale: f64) -> Vec<f64> {
        let side = (x.1 - x.0).max(y.1 - y.0);
        let seed = |r: (f64, f64), i: usize| r.0 + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * (r.1 - r.0);
        let inside = |p: [f64; 2]| (x.0..=x.1).contains(&p[0]) && (y.0..=y.1).contains(&p[1]);
        let mut values = Vec::new();
        for j in 0..SEEDS_PER_SIDE {
            for i in 0..SEEDS_PER_SIDE {
                let on = problem.onto_curve([seed(x, i), seed(y, j)], FINE * ON_CURVE * g_scale);
                if let Some(value) = on
                    // a curve already recorded needs no second proof
                    .filter(|&p| inside(p) && !is_known(&values, self.f.eval(&p)))
                    .and_then(|p| self.on_curve_of_extrema(problem, p, g_scale, side))
                {
                    add_value(&mut values, value);
                }
            }
        }
        values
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
    ) -> Verdict<CurveExtremum> {
        let found = |kind: Option<CurveExtremum>| kind.map_or_else(curve_test_fails, Verdict::approximate);
        if let Some(kind) = second_order(local, lambda) {
            return found(Some(kind));
        }
        let t = unit_tangent(local.grad_g);
        let value = self.f.eval(&at);
        let along = |sign: f64| {
            let step = sign * NEIGHBOUR * side;
            let near = problem.onto_curve([at[0] + step * t[0], at[1] + step * t[1]], 1e-9 * g_scale)?;
            Some(self.f.eval(&near) - value)
        };
        let (Some(a), Some(b)) = (along(1.0), along(-1.0)) else { return found(None) };
        found(by_neighbours(a, b, value))
    }
}

/// The curve's direction at a point where its normal is `grad_g` (not zero), of length 1.
fn unit_tangent([gx, gy]: [f64; 2]) -> [f64; 2] {
    let norm = gx.hypot(gy);
    [-gy / norm, gx / norm]
}

/// The verdict from how much f rises at the two neighbours (`a`, `b`) of a point where it
/// is `value`: both up a min, both down a max, one each neither. A change under 1e-12 of f's
/// size is rounding, which says nothing: the test fails (`None`).
fn by_neighbours(a: f64, b: f64, value: f64) -> Option<CurveExtremum> {
    let tolerance = 1e-12 * (1.0 + value.abs());
    if a > tolerance && b > tolerance {
        Some(CurveExtremum::Min)
    } else if a < -tolerance && b < -tolerance {
        Some(CurveExtremum::Max)
    } else if (a > tolerance && b < -tolerance) || (a < -tolerance && b > tolerance) {
        Some(CurveExtremum::Neither)
    } else {
        None
    }
}

/// Q, the Hessian of f − λg applied to the tangent (−g_y, g_x), and the size of its terms
/// (what Q is "zero" next to). The Hessians are symmetrized first.
fn bordered_q(local: &Local, lambda: f64) -> (f64, f64) {
    let (hf, hg) = (local.hess_f, local.hess_g);
    let [gx, gy] = local.grad_g;
    let lxx = hf[0][0] - lambda * hg[0][0];
    let lxy = 0.5 * (hf[0][1] + hf[1][0]) - lambda * 0.5 * (hg[0][1] + hg[1][0]);
    let lyy = hf[1][1] - lambda * hg[1][1];
    let q = lxx * gy * gy - 2.0 * lxy * gx * gy + lyy * gx * gx;
    let own = (lxx.abs() + 2.0 * lxy.abs() + lyy.abs()) * (gx * gx + gy * gy);
    (q, own)
}

/// The second-order test alone: Q > 0 a minimum, Q < 0 a maximum, `None` when Q is too
/// small next to its terms (or not finite) to say.
fn second_order(local: &Local, lambda: f64) -> Option<CurveExtremum> {
    let (q, own) = bordered_q(local, lambda);
    if !(q.is_finite() && q.abs() > FLAT * own) {
        return None;
    }
    Some(if q > 0.0 { CurveExtremum::Min } else { CurveExtremum::Max })
}

/// How a verdict reads in a list of extrema.
#[must_use]
pub fn constrained_word(verdict: &Verdict<CurveExtremum>) -> &'static str {
    match verdict.found() {
        Some(CurveExtremum::Max) => "max",
        Some(CurveExtremum::Min) => "min",
        Some(CurveExtremum::Neither) => "neither",
        None => "test fails",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(hess_f: [[f64; 2]; 2], hess_g: [[f64; 2]; 2], grad_g: [f64; 2]) -> Local {
        Local { grad_f: [0.0; 2], hess_f, grad_g, hess_g, g: 0.0, h: 0.0, dh: [0.0; 2] }
    }

    /// `classify` falls back on f at the neighbours when Q says nothing, and that fallback
    /// gives the right verdict on its own, so the search tests can't see a wrong Q
    /// (mutation testing, O8j): Q is checked here against a hand computation.
    #[test]
    fn q_is_the_bordered_hessian_on_the_tangent() {
        // L = f − g/4 with asymmetric Hessians (symmetrized): lxx = 1/2, lxy = 5/2,
        // lyy = 7/4; Q = lxx·3² − 2·lxy·2·3 + lyy·2² = −37/2; own = (1/2 + 5 + 7/4)·13
        let at = local([[1.0, 2.0], [4.0, 3.0]], [[2.0, 1.0], [3.0, 5.0]], [2.0, 3.0]);
        assert_eq!(bordered_q(&at, 0.25), (-18.5, 94.25));
        assert_eq!(second_order(&at, 0.25), Some(CurveExtremum::Max));
        let bowl = local([[2.0, 0.0], [0.0, 2.0]], [[0.0; 2]; 2], [1.0, 1.0]);
        assert_eq!(second_order(&bowl, 1.0), Some(CurveExtremum::Min));
    }

    #[test]
    fn a_q_small_next_to_its_terms_says_nothing() {
        // ∇g = (0, 1): Q = lxx, tiny next to lyy
        let flat = local([[1e-10, 0.0], [0.0, 1.0]], [[0.0; 2]; 2], [0.0, 1.0]);
        assert_eq!(second_order(&flat, 0.0), None);
        let nan = local([[f64::NAN, 0.0], [0.0, 1.0]], [[0.0; 2]; 2], [0.0, 1.0]);
        assert_eq!(second_order(&nan, 0.0), None);
    }

    #[test]
    fn the_tangent_is_a_unit_vector_across_the_normal() {
        for grad in [[3.0, 4.0], [0.0, 2.0], [-5.0, 0.5], [1e-9, -3e-9]] {
            let t = unit_tangent(grad);
            assert!((t[0].hypot(t[1]) - 1.0).abs() < 1e-15, "{grad:?}: {t:?}");
            assert!((t[0] * grad[0] + t[1] * grad[1]).abs() < 1e-15 * grad[0].hypot(grad[1]), "{grad:?}");
        }
        assert_eq!(unit_tangent([3.0, 4.0]), [-0.8, 0.6]);
    }

    /// Changes under 1e-12 of (1 + |f|) are rounding: they decide nothing.
    #[test]
    fn neighbours_decide_only_past_the_rounding() {
        use CurveExtremum::{Max, Min, Neither};
        assert_eq!(by_neighbours(1e-6, 2e-6, 0.0), Some(Min));
        assert_eq!(by_neighbours(-1e-6, -2e-6, 0.0), Some(Max));
        assert_eq!(by_neighbours(1e-6, -2e-6, 0.0), Some(Neither));
        assert_eq!(by_neighbours(-1e-6, 2e-6, 0.0), Some(Neither));
        // one side flat: the test fails
        assert_eq!(by_neighbours(1e-6, 0.0, 0.0), None);
        assert_eq!(by_neighbours(0.0, -1e-6, 0.0), None);
        // the rounding scales with f: 1e-11 is a rise at f = 1, rounding at f = 1e6
        assert_eq!(by_neighbours(1e-11, 1e-11, 1.0), Some(Min));
        assert_eq!(by_neighbours(1e-11, 1e-11, 1e6), None);
        assert_eq!(by_neighbours(-1e-11, -1e-11, -1e6), None);
        assert_eq!(by_neighbours(5e-13, 5e-13, 0.0), None);
        assert_eq!(by_neighbours(2e-12, 2e-12, 0.0), Some(Min));
        assert_eq!(by_neighbours(1.5e-12, 1.5e-12, 1.0), None);
    }

    /// The estimate: seeds × typical steps × eight dual passes × the partials' mean cost.
    #[test]
    fn the_cost_is_seeds_times_steps_times_the_partials() {
        let surface = crate::plot::equation::parse_equation("z = x^3*y + sin(y)").unwrap();
        let c = ConstrainedSurface::new(&surface, "x^2 + y = 1", &Definitions::default()).unwrap();
        let costs = [c.fx.cost(), c.fy.cost(), c.gx.cost(), c.gy.cost()];
        assert!(costs[0] != costs[1] && costs[2] != costs[3], "{costs:?}");
        let mean = costs.iter().sum::<f64>() / 4.0;
        let seeds = (SEEDS_PER_SIDE * SEEDS_PER_SIDE * TYPICAL_ITERATIONS) as f64;
        assert_eq!(c.cost(), seeds * 8.0 * DUAL_COST * mean);
    }
}
