//! Extrema of f(x, y, z) on a surface g(x, y, z) = c (docs/design/constrained-extrema.md,
//! "Three variables"): Lagrange multipliers in space.
//!
//! ```text
//! ConstrainedVolume::read("x + y + z", "x^2 + y^2 + z^2 = 1", &defs)
//!   .exact()        ∇f ∥ ∇g and g = 0, exactly, over all of space
//!   .find(ranges)   the numeric search in a box (`numeric/find_constrained_space.rs`)
//! ```
//!
//! Exact: ∇f = λ∇g without λ is ∇f × ∇g = 0, three equations (any two of them are not
//! enough where ∇g has a 0 entry), which with g = 0 go to `cas/stationary.rs`. It holds at
//! the singular points too (∇g = 0), which are listed apart. λ = f_k/g_k for a g_k ≠ 0.
//!
//! The second-order test is the bordered Hessian's, for three variables and one constraint,
//! said on the tangent plane: with g_k ≠ 0 and i, j the other two, v_i = g_k·e_i − g_i·e_k and
//! v_j are a basis of the plane, and M (2×2) is the Hessian of L = f − λg between them. (The
//! bordered Hessian's determinant, variables ordered k first, is −g_k²·… of det M: the same
//! signs.) det M < 0: f rises one way along the surface and falls another, neither;
//! det M > 0: a minimum where M is positive (M_ii > 0), else a maximum; det M = 0: the test
//! fails.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::simplify::simplify;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, index_names3, solve_stationary3};
use crate::constrained::curves::{STEPS, add_value, is_known, same_value};
use crate::constrained::exact::{
    ConstrainedKind, CurveExtremum, ExactConstrainedOutcome, constraint_expr, curve_test_fails,
};
use crate::definitions::set::Definitions;
use crate::exact_points::{
    MAX_WINDOW_POINTS, conditions_of, defined_at, every_point, in_box, indices_of, numeric, ordered,
    outcomes_at, place, sign, sign_how,
};
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, free_vars};
use crate::lang::verdict::{Methods, Stop, Stopped, Verdict};
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_constrained_space::{
    Multiplied, SurfaceProblem, find_on_surface, onto_stationary, stationary_seeds,
};
use crate::numeric::find_space::{SEEDS_PER_SIDE, values_and_jacobian};
use crate::work_out::parse_with;

/// det M (scaled) is "zero" below this.
const FLAT: f64 = 1e-8;
/// The Newton steps per seed the cost estimate assumes.
const TYPICAL_ITERATIONS: usize = 10;
const NAMES: [&str; 3] = ["x", "y", "z"];

/// One point of the surface, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactSpaceExtremum {
    pub at: [Expr; 3],
    /// The whole numbers a family ranges over (empty for a single point).
    pub indices: Vec<String>,
    /// One for a point; for a family each different outcome among the indices tried.
    pub outcomes: Vec<ExactConstrainedOutcome>,
}

/// All the points, and the method that found them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactConstrainedSpace {
    /// Single points by their coordinates, then the families.
    pub points: Vec<ExactSpaceExtremum>,
    pub methods: Methods,
}

impl ExactConstrainedSpace {
    /// Whether some point is a family: infinitely many points.
    #[must_use]
    pub fn infinite(&self) -> bool {
        self.points.iter().any(|p| !p.indices.is_empty())
    }
}

/// One extremum candidate of the numeric search.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceExtremum {
    pub at: [f64; 3],
    pub value: f64,
    pub lambda: f64,
    /// Approximate; can't tell ("test fails") where det M ≈ 0.
    pub verdict: Verdict<CurveExtremum>,
}

/// The points the numeric search found.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceExtrema {
    pub points: Vec<SpaceExtremum>,
    /// Where ∇g = 0 on the surface: (where, f there).
    pub singular: Vec<([f64; 3], f64)>,
    /// f on the curves (or surfaces) of extrema found: their points are not listed.
    pub curves: Vec<f64>,
    pub truncated: bool,
}

/// f, the constraint g = lhs − rhs, and their partials, compiled.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstrainedVolume {
    /// The constraint as typed.
    pub constraint: String,
    f_expr: Expr,
    g_expr: Expr,
    f: Compiled,
    g: Compiled,
    grad_f: [Compiled; 3],
    grad_g: [Compiled; 3],
}

impl ConstrainedVolume {
    /// `extrema(f, constraint)` in three variables: f a function of x, y and z, or an
    /// expression where f or the constraint uses all three. `None` for anything else (the
    /// two-variable reading then says what's wrong with it).
    pub fn read(f: &str, constraint: &str, defs: &Definitions) -> Result<Option<ConstrainedVolume>> {
        let (f, constraint) = (f.trim(), constraint.trim());
        let Ok(g) = constraint_expr(constraint, defs, "not an equation") else {
            return Ok(None);
        };
        let axes = |vars: &[String]| vars.iter().all(|v| NAMES.contains(&v.as_str()));
        let g_vars: Vec<String> = free_vars(&g).into_iter().collect();
        let body = if let Some((params, body)) = defs.function(f) {
            if params.len() != 3 || !axes(params) {
                return Ok(None);
            }
            if !axes(&g_vars) {
                return Err(MathError::new(format!(
                    "the constraint '{constraint}' uses a variable other than x, y and z"
                )));
            }
            body.clone()
        } else {
            if f.contains('=') {
                return Ok(None);
            }
            let Ok(body) = parse_with(f, defs) else {
                return Ok(None);
            };
            let f_vars: Vec<String> = free_vars(&body).into_iter().collect();
            let all_three = |vars: &[String]| vars == NAMES;
            if !(axes(&f_vars) && axes(&g_vars) && (all_three(&f_vars) || all_three(&g_vars))) {
                return Ok(None);
            }
            body
        };
        let partials = |e: &Expr| -> Result<[Compiled; 3]> {
            let partial = |v: &str| compile(&diff(e, v)?, &NAMES);
            Ok([partial("x")?, partial("y")?, partial("z")?])
        };
        Ok(Some(ConstrainedVolume {
            constraint: constraint.to_string(),
            f: compile(&body, &NAMES)?,
            g: compile(&g, &NAMES)?,
            grad_f: partials(&body)?,
            grad_g: partials(&g)?,
            f_expr: body,
            g_expr: g,
        }))
    }

    /// Every extremum candidate on the surface, exactly and over all of space (O9a): found,
    /// every one; none, proven; or can't tell when no exact method answers (`find` is the
    /// numeric search then). An error for bad input.
    pub fn exact(&self) -> Result<Verdict<ExactConstrainedSpace>> {
        Stop::into_verdict(self.exact_points(), |found| {
            let (empty, methods) = (found.points.is_empty(), found.methods);
            every_point(found, empty, methods)
        })
    }

    /// The points of an exact answer inside `ranges` (x, y, z), in floating point (what to
    /// draw), each classified at its own indices.
    pub fn exact_in_box(
        &self,
        found: &ExactConstrainedSpace,
        ranges: [(f64, f64); 3],
    ) -> Result<SpaceExtrema> {
        let d = Derivatives::of(&self.f_expr, &self.g_expr)?;
        let mut drawn =
            SpaceExtrema { points: Vec::new(), singular: Vec::new(), curves: Vec::new(), truncated: false };
        for point in &found.points {
            let (shown, more) = in_box(&point.at, &point.indices, &ranges)?;
            drawn.truncated |= more;
            for s in shown {
                let outcome = match &point.outcomes[..] {
                    [one] if point.indices.is_empty() => one.clone(),
                    [] | [_, ..] => classify(&d, &place(NAMES, &point.at, &s.assignment)?)?,
                };
                let at = [s.at[0], s.at[1], s.at[2]];
                let value = numeric(&outcome.value, &[])?;
                match outcome.kind {
                    ConstrainedKind::Singular => drawn.singular.push((at, value)),
                    ConstrainedKind::Regular { lambda, verdict } => {
                        let lambda = numeric(&lambda, &[])?;
                        drawn.points.push(SpaceExtremum { at, value, lambda, verdict });
                    }
                }
            }
        }
        drawn.truncated |= drawn.points.len() > MAX_WINDOW_POINTS || drawn.singular.len() > MAX_WINDOW_POINTS;
        drawn.points.truncate(MAX_WINDOW_POINTS);
        drawn.singular.truncate(MAX_WINDOW_POINTS);
        Ok(drawn)
    }

    /// `exact`, before it is a verdict.
    fn exact_points(&self) -> Stopped<ExactConstrainedSpace> {
        let d = Derivatives::of(&self.f_expr, &self.g_expr)?;
        let cross = |i: usize, j: usize| sub(mul(&d.df[i], &d.dg[j]), mul(&d.df[j], &d.dg[i]));
        let equations = [cross(0, 1), cross(0, 2), cross(1, 2), self.g_expr.clone()];
        let stationary = solve_stationary3(&equations, NAMES)?;
        let [a, b, c] = &d.df;
        let [u, v, w] = &d.dg;
        let conditions = conditions_of(&[&self.f_expr, a, b, c, &self.g_expr, u, v, w])?;
        let indices = index_names3(NAMES);
        let mut points = Vec::new();
        for at in stationary.points {
            if !defined_at(&conditions, NAMES, &at, &indices)? {
                continue;
            }
            let found = indices_of(&at);
            let outcomes = outcomes_at(NAMES, &at, &found, |here| classify(&d, here))?;
            points.push((ExactSpaceExtremum { at: at.clone(), indices: found.clone(), outcomes }, at, found));
        }
        let points = ordered(points)?;
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(Cause::TooManyPoints.into());
        }
        Ok(ExactConstrainedSpace { points, methods: stationary.methods })
    }

    /// About how many evaluations of f a numeric search takes: every seed's typical steps,
    /// three dual-number passes over each partial of f and of g.
    #[must_use]
    pub fn cost(&self) -> f64 {
        let seeds = (SEEDS_PER_SIDE.pow(3) * TYPICAL_ITERATIONS) as f64;
        seeds * 3.0 * DUAL_COST * self.grad_f.iter().chain(&self.grad_g).map(Compiled::cost).sum::<f64>()
    }

    /// The extremum candidates in the box `ranges` (x, y, z). An error if a range isn't a
    /// finite interval.
    pub fn find(&self, ranges: [(f64, f64); 3]) -> Result<SpaceExtrema> {
        let problem = SurfaceProblem { g: &self.g, grad_f: &self.grad_f, grad_g: &self.grad_g };
        let scan = find_on_surface(&problem, ranges).ok_or_else(|| {
            MathError::new("extrema need finite ranges, each with its lower end below its upper")
        })?;
        let points: Vec<SpaceExtremum> = scan
            .points
            .iter()
            .map(|p| SpaceExtremum {
                at: p.at,
                value: self.f.eval(&p.at),
                lambda: p.lambda,
                verdict: self.classify_numbers(p.at, p.lambda),
            })
            .collect();
        let singular = scan.singular.iter().map(|&p| (p, self.f.eval(&p))).collect();
        let side = ranges.iter().fold(0.0f64, |m, (lo, hi)| m.max(hi - lo));
        let mut curves = Vec::new();
        for seed in stationary_seeds(&problem, ranges) {
            // a curve already recorded needs no second proof
            if !is_known(&curves, self.f.eval(&seed.at))
                && let Some(value) = self.on_curve_of_extrema(&problem, seed, side)
            {
                add_value(&mut curves, value);
            }
        }
        let mut kept = Vec::new();
        for point in points {
            let at = Multiplied { at: point.at, lambda: point.lambda };
            match self.on_curve_of_extrema(&problem, at, side) {
                Some(value) => add_value(&mut curves, value),
                None => kept.push(point),
            }
        }
        Ok(SpaceExtrema { points: kept, singular, curves, truncated: scan.truncated })
    }

    /// f's value at `at` if the extrema go on from there (`curves.rs`): a curve, or a
    /// surface, of points with Lagrange's condition and the same f. Looked for only where the
    /// second-order test is degenerate along the surface (`flat_direction`).
    fn on_curve_of_extrema(&self, problem: &SurfaceProblem<'_>, at: Multiplied, side: f64) -> Option<f64> {
        // the search's point is only as near the surface as its tolerance: judge from one nearer
        let at = Multiplied { at: onto_stationary(problem, at.at)?, lambda: at.lambda };
        let direction = self.flat_direction(at)?;
        let value = self.f.eval(&at.at);
        let (df, _) = values_and_jacobian(&self.grad_f, at.at);
        let slope = df[0].hypot(df[1]).hypot(df[2]);
        let same = |sign: f64, step: f64| {
            let d = sign * step * side;
            let next = std::array::from_fn(|i| at.at[i] + d * direction[i]);
            onto_stationary(problem, next).is_some_and(|q| {
                let moved = (q[0] - at.at[0]).hypot(q[1] - at.at[1]).hypot(q[2] - at.at[2]);
                moved >= 0.5 * d.abs() && same_value(value, self.f.eval(&q), slope, moved)
            })
        };
        [1.0, -1.0].into_iter().any(|sign| STEPS.iter().all(|&step| same(sign, step))).then_some(value)
    }

    /// A direction of the surface, of length 1, along which f − λg has no second derivative
    /// (to rounding); `None` where there is none, and so no curve goes on from the point.
    fn flat_direction(&self, point: Multiplied) -> Option<[f64; 3]> {
        let (_, hf) = values_and_jacobian(&self.grad_f, point.at);
        let (dg, hg) = values_and_jacobian(&self.grad_g, point.at);
        let norm = dg[0].hypot(dg[1]).hypot(dg[2]);
        if !(norm.is_finite() && norm > 0.0) {
            return None;
        }
        let n = dg.map(|c| c / norm);
        // the tangent plane's basis: u across the axis n leans on least, v across both
        let mut least = 0;
        for k in 1..3 {
            if n[k].abs() < n[least].abs() {
                least = k;
            }
        }
        let axis: [f64; 3] = std::array::from_fn(|i| f64::from(u8::from(i == least)));
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let u = cross(n, axis);
        let length = u[0].hypot(u[1]).hypot(u[2]);
        let u = u.map(|c| c / length);
        let v = cross(n, u);
        let l = |a: [f64; 3], b: [f64; 3]| {
            (0..3)
                .flat_map(|i| (0..3).map(move |k| (i, k)))
                .map(|(i, k)| a[i] * (hf[i][k] - point.lambda * hg[i][k]) * b[k])
                .sum::<f64>()
        };
        let (a, b, c) = (l(u, u), l(u, v), l(v, v));
        let largest = |h: &[[f64; 3]; 3]| h.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs()));
        let unit = largest(&hf) + point.lambda.abs() * largest(&hg);
        // the eigenvalue of [[a, b], [b, c]] nearer 0, and its eigenvector
        let (mean, half) = (0.5 * (a + c), (0.5 * (a - c)).hypot(b));
        let small = if mean >= 0.0 { mean - half } else { mean + half };
        if !(small.is_finite() && small.abs() <= 1e-6 * unit) {
            return None;
        }
        let (first, second) = ((b, small - a), (small - c, b));
        let (x, y) = if first.0.hypot(first.1) >= second.0.hypot(second.1) { first } else { second };
        let size = x.hypot(y);
        // both eigenvalues the same: every direction is one
        if size <= 1e-6 * unit {
            return Some(u);
        }
        Some(std::array::from_fn(|i| (x * u[i] + y * v[i]) / size))
    }

    /// The second-order test at a point of the numeric search.
    fn classify_numbers(&self, at: [f64; 3], lambda: f64) -> Verdict<CurveExtremum> {
        let (_, hf) = values_and_jacobian(&self.grad_f, at);
        let (dg, hg) = values_and_jacobian(&self.grad_g, at);
        let l = std::array::from_fn(|a| std::array::from_fn(|b| hf[a][b] - lambda * hg[a][b]));
        let largest = |h: &[[f64; 3]; 3]| h.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs()));
        kind_of(&l, [dg[0], dg[1], dg[2]], largest(&hf) + lambda.abs() * largest(&hg))
    }
}

/// The second-order test from L = f − λg's Hessian and ∇g, the size of L's terms being L's
/// own largest.
pub(crate) fn surface_kind(l: &[[f64; 3]; 3], dg: [f64; 3]) -> Verdict<CurveExtremum> {
    kind_of(l, dg, l.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs())))
}

/// det M's and M's signs, `size` what L's entries are small next to.
fn kind_of(l: &[[f64; 3]; 3], dg: [f64; 3], size: f64) -> Verdict<CurveExtremum> {
    // the largest g_k: the safest to divide by
    let mut k = 0;
    for c in 1..3 {
        if dg[c].abs() > dg[k].abs() {
            k = c;
        }
    }
    let [i, j] = others(k);
    let l = |a: usize, b: usize| l[a][b];
    let m = |a: usize, b: usize| {
        dg[k] * dg[k] * l(a, b) - dg[k] * dg[b] * l(a, k) - dg[a] * dg[k] * l(k, b) + dg[a] * dg[b] * l(k, k)
    };
    let unit = size * dg[k] * dg[k];
    if !(unit.is_finite() && unit > 0.0) {
        return curve_test_fails();
    }
    let (mii, mij, mjj) = (m(i, i) / unit, m(i, j) / unit, m(j, j) / unit);
    let det = mii * mjj - mij * mij;
    if !det.is_finite() || det.abs() <= FLAT {
        curve_test_fails()
    } else if det < 0.0 {
        Verdict::approximate(CurveExtremum::Neither)
    } else if mii > 0.0 {
        Verdict::approximate(CurveExtremum::Min)
    } else {
        Verdict::approximate(CurveExtremum::Max)
    }
}

/// The two indices of 0, 1, 2 that aren't `k`.
fn others(k: usize) -> [usize; 2] {
    [usize::from(k == 0), if k == 2 { 1 } else { 2 }]
}

/// f, g and their first and second partials.
struct Derivatives {
    f: Expr,
    df: [Expr; 3],
    dg: [Expr; 3],
    hess_f: [[Expr; 3]; 3],
    hess_g: [[Expr; 3]; 3],
}

impl Derivatives {
    fn of(f: &Expr, g: &Expr) -> Result<Derivatives> {
        let [x, y, z] = NAMES;
        let gradient = |e: &Expr| -> Result<[Expr; 3]> { Ok([diff(e, x)?, diff(e, y)?, diff(e, z)?]) };
        let hessian = |d: &[Expr; 3]| -> Result<[[Expr; 3]; 3]> {
            Ok([gradient(&d[0])?, gradient(&d[1])?, gradient(&d[2])?])
        };
        let (df, dg) = (gradient(f)?, gradient(g)?);
        Ok(Derivatives { f: f.clone(), hess_f: hessian(&df)?, hess_g: hessian(&dg)?, df, dg })
    }
}

fn mul(a: &Expr, b: &Expr) -> Expr {
    Expr::bin(BinOp::Mul, a.clone(), b.clone())
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

/// λ and the second-order test at one exact point (numbers only), or "singular" where
/// ∇g = 0.
fn classify(d: &Derivatives, at: &BTreeMap<String, Expr>) -> Result<ExactConstrainedOutcome> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    let value = there(&d.f)?;
    let dg = [there(&d.dg[0])?, there(&d.dg[1])?, there(&d.dg[2])?];
    let mut pivot = None;
    for (k, g) in dg.iter().enumerate() {
        if sign(g)? != Ordering::Equal {
            pivot = Some(k);
            break;
        }
    }
    let Some(k) = pivot else {
        return Ok(ExactConstrainedOutcome { value, kind: ConstrainedKind::Singular });
    };
    let [i, j] = others(k);
    let lambda = simplify(&Expr::bin(BinOp::Div, there(&d.df[k])?, dg[k].clone())).expr;
    let l = |a: usize, b: usize| -> Result<Expr> {
        Ok(sub(there(&d.hess_f[a][b])?, mul(&lambda, &there(&d.hess_g[a][b])?)))
    };
    // M_ab = g_k²·L_ab − g_k·g_b·L_ak − g_a·g_k·L_kb + g_a·g_b·L_kk
    let m = |a: usize, b: usize| -> Result<Expr> {
        let first = sub(mul(&mul(&dg[k], &dg[k]), &l(a, b)?), mul(&mul(&dg[k], &dg[b]), &l(a, k)?));
        let second = sub(first, mul(&mul(&dg[a], &dg[k]), &l(k, b)?));
        Ok(Expr::bin(BinOp::Add, second, mul(&mul(&dg[a], &dg[b]), &l(k, k)?)))
    };
    let mii = simplify(&m(i, i)?).expr;
    let (mij, mjj) = (m(i, j)?, m(j, j)?);
    let det = simplify(&sub(mul(&mii, &mjj), mul(&mij, &mij))).expr;
    let (det_sign, det_how) = sign_how(&det)?;
    let verdict = match det_sign {
        Ordering::Less => Verdict::found_as(CurveExtremum::Neither, det_how),
        Ordering::Equal => curve_test_fails(),
        Ordering::Greater => {
            let (mii_sign, mii_how) = sign_how(&mii)?;
            let how = det_how.and(mii_how);
            match mii_sign {
                Ordering::Greater => Verdict::found_as(CurveExtremum::Min, how),
                Ordering::Less => Verdict::found_as(CurveExtremum::Max, how),
                Ordering::Equal => curve_test_fails(),
            }
        }
    };
    Ok(ExactConstrainedOutcome { value, kind: ConstrainedKind::Regular { lambda, verdict } })
}
