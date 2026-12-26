//! Critical points of a surface z = f(x, y), found and classified by the second derivative
//! test (docs/design/critical-points.md).
//!
//! ```text
//! CriticalSurface::new(&surface)    f's two partials, compiled
//! .find(x_range, y_range)           the points where ∇f = 0 in the rectangle, each
//!                                   classified by D = f_xx·f_yy − f_xy²
//! ```
//!
//! The search is `numeric/find_critical.rs` (Newton's method from a grid of seeds). It is
//! numeric and approximate; the range is an argument, never guessed. `.exact()` tries
//! first to solve ∇f = 0 exactly (`critical_exact.rs`), over the whole plane.

use crate::cas::calculus::diff;
use crate::constrained::curves::{add_value, curve_of_critical_points, is_known};
use crate::critical::curves::{Along, Flats};
use crate::critical::exact::{DrawnPoint, ExactCritical, exact_critical, exact_in_window};
use crate::critical::hessdet::{Extremum, test_fails};
use crate::critical::proven::{Proven, prove};
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::lang::verdict::{CantTell, Coverage, Verdict};
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_critical::{MAX_POINTS, SEEDS_PER_SIDE, derivatives, find_every_stationary};
use crate::plot::axis::Axis;
use crate::plot::equation::Equation;

/// A Hessian whose determinant is below this fraction of the scale squared "is zero": the
/// test says nothing there.
const FLAT: f64 = 1e-8;
/// The Newton steps per seed the cost estimate assumes (most settle in a handful; the cap
/// is `MAX_ITERATIONS`).
const TYPICAL_ITERATIONS: usize = 10;

/// A surface and its two partial derivatives, ready to search.
#[derive(Debug, Clone)]
pub struct CriticalSurface {
    /// The surface's two inputs, in the order the points give them.
    pub inputs: [Axis; 2],
    expr: Expr,
    f: Compiled,
    fx: Compiled,
    fy: Compiled,
    /// The partials as expressions, for the proof.
    gradient: [Expr; 2],
}

/// One critical point: where, the surface's height there, and what the test says.
#[derive(Debug, Clone, PartialEq)]
pub struct CriticalPoint {
    /// (first input, second input).
    pub at: [f64; 2],
    pub value: f64,
    /// Approximate; can't tell ("test fails") where D ≈ 0.
    pub verdict: Verdict<Extremum>,
}

/// The points found, sorted by the first input then the second.
#[derive(Debug, Clone, PartialEq)]
pub struct CriticalPoints {
    pub points: Vec<CriticalPoint>,
    /// More were found than are kept (`find_critical::MAX_POINTS`).
    pub truncated: bool,
    /// The curves of critical points met: their points aren't in `points`.
    pub curves: CriticalCurves,
    /// Whether `points` are proven to be all there are in the ranges (V2).
    pub coverage: Coverage,
}

/// The curves of critical points a search met: what f is along them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CriticalCurves {
    values: Vec<f64>,
    /// Whether one of them is a whole region (f constant around a point).
    region: bool,
}

impl CriticalCurves {
    /// Why the critical points can't all be listed, if they can't: `name` is what f's value
    /// is called, `all` whether no point is left to list.
    #[must_use]
    pub fn reason(&self, name: &str, all: bool) -> Option<CantTell> {
        (!self.values.is_empty()).then(|| curve_of_critical_points(name, &self.values, self.region, all))
    }

    /// Whether `at` is on a curve, noted if so.
    fn takes(&mut self, flats: &Flats<'_>, at: [f64; 2]) -> bool {
        // where f has no finite value it has no critical points to lie along
        if !flats.f.eval(&at).is_finite() {
            return false;
        }
        let Some(along) = flats.along(at) else { return false };
        add_value(&mut self.values, flats.f.eval(&at));
        self.region |= along == Along::Region;
        true
    }

    /// The seeds where the Hessian is singular, where the search's Newton can't run (x²:
    /// singular everywhere), each settled across its flat direction and looked at.
    fn look_from_seeds(&mut self, flats: &Flats<'_>, x: (f64, f64), y: (f64, f64)) {
        let seed = |(lo, hi): (f64, f64), i: usize| lo + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * (hi - lo);
        let inside = |(lo, hi): (f64, f64), v: f64| (lo..=hi).contains(&v);
        for j in 0..SEEDS_PER_SIDE {
            for i in 0..SEEDS_PER_SIDE {
                let start = [seed(x, i), seed(y, j)];
                if flats.is_degenerate(start)
                    && let Some(at) = flats.settle(start)
                    && inside(x, at[0])
                    && inside(y, at[1])
                    && !is_known(&self.values, flats.f.eval(&at))
                {
                    let _ = self.takes(flats, at); // noted when it is on a curve
                }
            }
        }
    }
}

impl CriticalSurface {
    /// The partials of `surface`, which must have two inputs.
    pub fn new(surface: &Equation) -> Result<CriticalSurface> {
        let [a, b] = surface.inputs[..] else {
            return Err(MathError::new(format!(
                "critical points need a surface (two inputs); '{}' has {}",
                surface.text,
                surface.inputs.len()
            )));
        };
        let names = [a.name(), b.name()];
        let f = compile(&surface.expr, &names)?;
        let gradient = [diff(&surface.expr, names[0])?, diff(&surface.expr, names[1])?];
        let fx = compile(&gradient[0], &names)?;
        let fy = compile(&gradient[1], &names)?;
        Ok(CriticalSurface { inputs: [a, b], expr: surface.expr.clone(), f, fx, fy, gradient })
    }

    /// Every critical point, exactly and over the whole plane (not a range), found by
    /// isolation or resultants and classified with exact numbers: `critical_exact.rs`.
    /// Can't tell when no exact method answers; `find` is the numeric search then.
    pub fn exact(&self) -> Result<Verdict<ExactCritical>> {
        exact_critical(&self.expr, [self.inputs[0].name(), self.inputs[1].name()])
    }

    /// The points of an exact answer inside `x` × `y`, in floating point (what to draw), and
    /// whether the list was cut.
    pub fn exact_in_window(
        &self,
        found: &ExactCritical,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<(Vec<DrawnPoint>, bool)> {
        exact_in_window(&self.expr, [self.inputs[0].name(), self.inputs[1].name()], found, x, y)
    }

    /// About how many evaluations of f a search takes: every seed's typical steps, four
    /// dual-number passes each, over the partials (a little bigger than f).
    #[must_use]
    pub fn cost(&self) -> f64 {
        let seeds = (SEEDS_PER_SIDE * SEEDS_PER_SIDE * TYPICAL_ITERATIONS) as f64;
        seeds * 4.0 * DUAL_COST * (self.fx.cost() + self.fy.cost()) / 2.0
    }

    /// The critical points with the first input in `x` and the second in `y`: the search's,
    /// and those the proof found beside them. An error if a range isn't a finite interval.
    pub fn find(&self, x: (f64, f64), y: (f64, f64)) -> Result<CriticalPoints> {
        let scan = find_every_stationary(&self.fx, &self.fy, x, y).ok_or_else(|| {
            MathError::new("critical points need finite ranges, each with its lower end below its upper")
        })?;
        let flats = Flats {
            f: &self.f,
            fx: &self.fx,
            fy: &self.fy,
            scale: scan.hessian_scale,
            side: (x.1 - x.0).max(y.1 - y.0),
        };
        let mut curves = CriticalCurves::default();
        let mut kept: Vec<[f64; 2]> = scan
            .points
            .iter()
            .copied()
            // the partials may have a value where the surface has none (ln)
            .filter(|at| self.f.eval(at).is_finite() && !curves.takes(&flats, *at))
            .collect();
        curves.look_from_seeds(&flats, x, y);
        let coverage = self.coverage(&mut kept, &mut curves, x, y);
        let points = kept
            .iter()
            .take(MAX_POINTS)
            .map(|&at| CriticalPoint {
                at,
                value: self.f.eval(&at),
                verdict: self.classify(at, scan.hessian_scale),
            })
            .collect();
        Ok(CriticalPoints { points, truncated: kept.len() > MAX_POINTS, curves, coverage })
    }

    /// Whether the search's points `kept` are all, proven; those it missed are added.
    fn coverage(
        &self,
        kept: &mut Vec<[f64; 2]>,
        curves: &mut CriticalCurves,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Coverage {
        if kept.len() > MAX_POINTS {
            return Coverage::Some(Cause::TooManyCriticalPoints.into());
        }
        let [a, b] = &self.gradient;
        let names = self.inputs.map(|axis| axis.name());
        let Proven { missed, coverage } = prove([a, b], names, Some(&self.expr), x, y, kept);
        // a surface flat to rounding far out (e^(−x²−y²)) looks like a curve to the search:
        // where every zero is proven, there is none, and the points it took are among those
        // the proof found
        match curves.reason("f", kept.is_empty()) {
            Some(why) if coverage != Coverage::All => return Coverage::Some(why),
            Some(_) => *curves = CriticalCurves::default(),
            None => {}
        }
        if !missed.is_empty() {
            kept.extend(missed);
            kept.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
        }
        match coverage {
            Coverage::All if kept.len() > MAX_POINTS => Coverage::Some(Cause::TooManyCriticalPoints.into()),
            said @ (Coverage::All | Coverage::Some(_)) => said,
        }
    }

    /// The second derivative test at `at`: D < 0 a saddle; D > 0 a minimum (f_aa > 0) or a
    /// maximum; D within rounding of 0 (next to the Hessian's typical size) the test
    /// fails.
    fn classify(&self, at: [f64; 2], scale: f64) -> Verdict<Extremum> {
        let (_, h) = derivatives(&self.fx, &self.fy, at);
        let (faa, fab, fbb) = (h[0][0], 0.5 * (h[0][1] + h[1][0]), h[1][1]);
        let d = faa * fbb - fab * fab;
        let own = faa.abs().max(fab.abs()).max(fbb.abs());
        if !d.is_finite() || d.abs() <= FLAT * scale.max(own).powi(2) {
            test_fails()
        } else if d < 0.0 {
            Verdict::approximate(Extremum::Saddle)
        } else if faa + fbb > 0.0 {
            Verdict::approximate(Extremum::Min)
        } else {
            Verdict::approximate(Extremum::Max)
        }
    }
}

/// How a verdict reads in a list of critical points.
#[must_use]
pub fn verdict_word(verdict: &Verdict<Extremum>) -> &'static str {
    match verdict.found() {
        Some(Extremum::Saddle) => "saddle",
        Some(Extremum::Min) => "min",
        Some(Extremum::Max) => "max",
        None => "test fails",
    }
}
