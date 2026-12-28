//! Critical points of a function of three variables f(x, y, z), classified by the second
//! derivative test (docs/design/critical-points.md, "Three variables").
//!
//! ```text
//! CriticalVolume::new(f, ["x", "y", "z"])
//!   .exact()                  ∇f = 0 solved exactly (`cas/stationary.rs`), over all of space
//!   .find(ranges)             the numeric search in a box (`numeric/find_space.rs`)
//! ```
//!
//! The test: at a critical point the Hessian H is symmetric, so its eigenvalues are real.
//! All positive: a minimum; all negative: a maximum; some of each: a saddle (also with a
//! zero among them: f already rises one way and falls another); otherwise, with a zero and
//! the rest of one sign, it says nothing ("test fails"). The eigenvalues aren't worked out:
//! H's characteristic polynomial λ³ − t·λ² + s·λ − d (t the trace, s the sum of the three
//! principal 2×2 minors, d the determinant) has only real roots, so Descartes' rule of signs
//! counts the positive and the negative ones exactly.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::simplify::simplify;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, index_names3, solve_stationary3};
use crate::constrained::curves::{add_value, curve_of_critical_points, is_known};
use crate::critical::curves::{Along, Flats3};
use crate::critical::hessdet::{Extremum, test_fails};
use crate::definitions::set::Definitions;
use crate::exact_points::{
    MAX_WINDOW_POINTS, conditions_of, defined_at, every_point, in_box, indices_of, numeric, ordered,
    outcomes_at, place, sign_how,
};
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, free_vars};
use crate::lang::verdict::{CantTell, Exactness, Methods, Rigour, Stop, Stopped, Verdict};
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_critical::MAX_POINTS;
use crate::numeric::find_space::{SEEDS_PER_SIDE, find_every_in_space, values_and_jacobian};
use crate::work_out::parse_with;

/// A coefficient of the (scaled) characteristic polynomial this close to 0 "is zero".
const FLAT: f64 = 1e-8;
/// The Newton steps per seed the cost estimate assumes.
const TYPICAL_ITERATIONS: usize = 10;

/// What the test says at one point of a family (or the only point), and f's value there.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceOutcome {
    pub value: Expr,
    pub verdict: Verdict<Extremum>,
}

/// One critical point, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactSpacePoint {
    pub at: [Expr; 3],
    /// The whole numbers a family ranges over (empty for a single point).
    pub indices: Vec<String>,
    /// One for a point; for a family each different (value, verdict) among the indices tried.
    pub outcomes: Vec<SpaceOutcome>,
}

/// All the critical points, and the method that found them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactCriticalSpace {
    /// Single points by their coordinates, then the families.
    pub points: Vec<ExactSpacePoint>,
    pub methods: Methods,
}

impl ExactCriticalSpace {
    /// Whether some point is a family: infinitely many points.
    #[must_use]
    pub fn infinite(&self) -> bool {
        self.points.iter().any(|p| !p.indices.is_empty())
    }
}

/// One critical point of the numeric search.
#[derive(Debug, Clone, PartialEq)]
pub struct SpacePoint {
    pub at: [f64; 3],
    pub value: f64,
    /// Approximate; can't tell ("test fails") where an eigenvalue is 0 to rounding.
    pub verdict: Verdict<Extremum>,
}

/// The points the numeric search found, sorted by x, y, z.
#[derive(Debug, Clone, PartialEq)]
pub struct SpacePoints {
    pub points: Vec<SpacePoint>,
    /// More were found than are kept (`find_critical::MAX_POINTS`).
    pub truncated: bool,
    /// The curves and surfaces of critical points the search met: their points aren't in
    /// `points`.
    pub shapes: SpaceCurves,
}

/// The curves and surfaces of critical points a 3D search met: what f is along them
/// (`critical::curves::Flats3`, the 2D `CriticalCurves`'s partner).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceCurves {
    values: Vec<f64>,
    /// Whether one of them fills a region: a surface (two flat directions) or a fully
    /// three-dimensional flat spot (three), told from a one-dimensional curve the same way
    /// as in the plane (`Along::Region` vs `Along::Curve`), but not told apart from each
    /// other.
    region: bool,
}

impl SpaceCurves {
    /// Why the critical points can't all be listed, if they can't: `name` is what f's value
    /// is called, `all` whether no point is left to list.
    #[must_use]
    pub fn reason(&self, name: &str, all: bool) -> Option<CantTell> {
        (!self.values.is_empty()).then(|| curve_of_critical_points(name, &self.values, self.region, all))
    }

    /// Whether `at` is on a curve or surface, noted if so.
    fn takes(&mut self, flats: &Flats3<'_>, at: [f64; 3]) -> bool {
        let Some(along) = flats.along(at) else { return false };
        add_value(&mut self.values, flats.f.eval(&at));
        self.region |= along == Along::Region;
        true
    }

    /// The seeds where the Jacobian is singular, where the search's Newton can't run (x²: a
    /// plane of critical points, singular everywhere), each settled across its flat
    /// direction(s) and looked at.
    fn look_from_seeds(&mut self, flats: &Flats3<'_>, ranges: [(f64, f64); 3]) {
        let seed = |(lo, hi): (f64, f64), i: usize| lo + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * (hi - lo);
        let inside = |(lo, hi): (f64, f64), v: f64| (lo..=hi).contains(&v);
        for k in 0..SEEDS_PER_SIDE {
            for j in 0..SEEDS_PER_SIDE {
                for i in 0..SEEDS_PER_SIDE {
                    let start = [seed(ranges[0], i), seed(ranges[1], j), seed(ranges[2], k)];
                    if flats.is_degenerate(start)
                        && let Some(at) = flats.settle(start)
                        && ranges.iter().zip(at).all(|(&r, v)| inside(r, v))
                        && !is_known(&self.values, flats.f.eval(&at))
                    {
                        let _ = self.takes(flats, at); // noted when it is on a curve or surface
                    }
                }
            }
        }
    }
}

/// A function of three variables and its gradient, ready to search.
#[derive(Debug, Clone, PartialEq)]
pub struct CriticalVolume {
    names: [String; 3],
    expr: Expr,
    f: Compiled,
    gradient: [Compiled; 3],
}

impl CriticalVolume {
    /// `expr`, written out, in the three unknowns `names` and no other variable.
    pub fn new(expr: &Expr, names: [&str; 3]) -> Result<CriticalVolume> {
        let [x, y, z] = names;
        if x == y || y == z || x == z {
            return Err(MathError::new("critical points need three different variables"));
        }
        let f = compile(expr, &names)?;
        let partial = |v: &str| -> Result<Compiled> { compile(&diff(expr, v)?, &names) };
        let gradient = [partial(x)?, partial(y)?, partial(z)?];
        Ok(CriticalVolume { names: names.map(str::to_string), expr: expr.clone(), f, gradient })
    }

    /// `text` as a function of three variables: the name of a function of x, y and z (its
    /// parameters in any order), or an expression in all three. `None` for anything else
    /// (the two-variable reading then says what's wrong with it).
    pub fn read(text: &str, defs: &Definitions) -> Result<Option<CriticalVolume>> {
        let names = ["x", "y", "z"];
        let text = text.trim();
        let all_three =
            |vars: &[String]| vars.len() == 3 && names.iter().all(|n| vars.iter().any(|v| v == n));
        if let Some((params, body)) = defs.function(text) {
            return if all_three(params) { CriticalVolume::new(body, names).map(Some) } else { Ok(None) };
        }
        if text.contains('=') {
            return Ok(None);
        }
        let Ok(expr) = parse_with(text, defs) else {
            return Ok(None);
        };
        let vars: Vec<String> = free_vars(&expr).into_iter().collect();
        if all_three(&vars) { CriticalVolume::new(&expr, names).map(Some) } else { Ok(None) }
    }

    fn name_refs(&self) -> [&str; 3] {
        [&self.names[0], &self.names[1], &self.names[2]]
    }

    /// Every critical point, exactly and over all of space (O9a): found, every one; none,
    /// proven; or can't tell when no exact method answers (`find` is the numeric search
    /// then). An error for bad input.
    pub fn exact(&self) -> Result<Verdict<ExactCriticalSpace>> {
        Stop::into_verdict(self.exact_points(), |found| {
            let (empty, methods) = (found.points.is_empty(), found.methods);
            every_point(found, empty, methods)
        })
    }

    /// The points of an exact answer inside `ranges` (x, y, z), in floating point (what to
    /// draw), each classified at its own indices; `true` when the list was cut.
    pub fn exact_in_box(
        &self,
        found: &ExactCriticalSpace,
        ranges: [(f64, f64); 3],
    ) -> Result<(Vec<SpacePoint>, bool)> {
        let names = self.name_refs();
        let (_, hessian) = self.partials()?;
        let mut drawn = Vec::new();
        let mut cut = false;
        for point in &found.points {
            let (shown, more) = in_box(&point.at, &point.indices, &ranges)?;
            cut |= more;
            for s in shown {
                let outcome = match &point.outcomes[..] {
                    [one] if point.indices.is_empty() => one.clone(),
                    [] | [_, ..] => classify(&self.expr, &hessian, &place(names, &point.at, &s.assignment)?)?,
                };
                let at = [s.at[0], s.at[1], s.at[2]];
                let value = numeric(&outcome.value, &[])?;
                drawn.push(SpacePoint { at, value, verdict: outcome.verdict });
            }
        }
        cut |= drawn.len() > MAX_WINDOW_POINTS;
        drawn.truncate(MAX_WINDOW_POINTS);
        Ok((drawn, cut))
    }

    /// f's gradient and Hessian, written out.
    fn partials(&self) -> Result<([Expr; 3], [[Expr; 3]; 3])> {
        let [x, y, z] = self.name_refs();
        let f = &self.expr;
        let (fx, fy, fz) = (diff(f, x)?, diff(f, y)?, diff(f, z)?);
        let hessian = [
            [diff(&fx, x)?, diff(&fx, y)?, diff(&fx, z)?],
            [diff(&fy, x)?, diff(&fy, y)?, diff(&fy, z)?],
            [diff(&fz, x)?, diff(&fz, y)?, diff(&fz, z)?],
        ];
        Ok(([fx, fy, fz], hessian))
    }

    /// `exact`, before it is a verdict.
    fn exact_points(&self) -> Stopped<ExactCriticalSpace> {
        let names = self.name_refs();
        let f = &self.expr;
        let (gradient, hessian) = self.partials()?;
        let stationary = solve_stationary3(&gradient, names)?;
        let [fx, fy, fz] = &gradient;
        let conditions = conditions_of(&[f, fx, fy, fz])?;
        let indices = index_names3(names);
        let mut points = Vec::new();
        for at in stationary.points {
            if !defined_at(&conditions, names, &at, &indices)? {
                continue;
            }
            let found = indices_of(&at);
            let outcomes = outcomes_at(names, &at, &found, |here| classify(f, &hessian, here))?;
            points.push((ExactSpacePoint { at: at.clone(), indices: found.clone(), outcomes }, at, found));
        }
        let points = ordered(points)?;
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(Cause::TooManyCriticalPoints.into());
        }
        Ok(ExactCriticalSpace { points, methods: stationary.methods })
    }

    /// About how many evaluations of f a numeric search takes: every seed's typical steps,
    /// three dual-number passes over each partial.
    #[must_use]
    pub fn cost(&self) -> f64 {
        let seeds = (SEEDS_PER_SIDE.pow(3) * TYPICAL_ITERATIONS) as f64;
        seeds * 3.0 * DUAL_COST * self.gradient.iter().map(Compiled::cost).sum::<f64>()
    }

    /// The critical points in the box `ranges` (one range for each variable). An error if a
    /// range isn't a finite interval.
    pub fn find(&self, ranges: [(f64, f64); 3]) -> Result<SpacePoints> {
        let scan = find_every_in_space(&self.gradient, ranges).ok_or_else(|| {
            MathError::new("critical points need finite ranges, each with its lower end below its upper")
        })?;
        let side = ranges.iter().fold(0.0f64, |m, &(lo, hi)| m.max(hi - lo));
        let flats = Flats3 { f: &self.f, gradient: &self.gradient, scale: scan.jacobian_scale, side };
        let mut shapes = SpaceCurves::default();
        let kept: Vec<[f64; 3]> =
            scan.points.iter().copied().filter(|&at| !shapes.takes(&flats, at)).collect();
        shapes.look_from_seeds(&flats, ranges);
        let points = kept
            .iter()
            .take(MAX_POINTS)
            .map(|&at| {
                let (_, hessian) = values_and_jacobian(&self.gradient, at);
                SpacePoint {
                    at,
                    value: self.f.eval(&at),
                    verdict: classify_numbers(hessian, scan.jacobian_scale),
                }
            })
            .collect();
        Ok(SpacePoints { points, truncated: kept.len() > MAX_POINTS, shapes })
    }
}

/// The verdict from the signs of the characteristic polynomial's coefficients t, s and d.
fn verdict_of(t: Ordering, s: Ordering, d: Ordering, how: Exactness) -> Verdict<Extremum> {
    let changes = |signs: [Ordering; 4]| {
        let mut last = Ordering::Equal;
        let mut count = 0_usize;
        for sign in signs.into_iter().filter(|&sign| sign != Ordering::Equal) {
            if last != Ordering::Equal && sign != last {
                count += 1;
            }
            last = sign;
        }
        count
    };
    // λ³ − t·λ² + s·λ − d, and the same at −λ
    let positive = changes([Ordering::Greater, t.reverse(), s, d.reverse()]);
    let negative = changes([Ordering::Less, t.reverse(), s.reverse(), d.reverse()]);
    match (positive, negative) {
        (3, _) => Verdict::found_as(Extremum::Min, how),
        (_, 3) => Verdict::found_as(Extremum::Max, how),
        (1.., 1..) => Verdict::found_as(Extremum::Saddle, how),
        (_, 0) | (0, _) => test_fails(),
    }
}

/// The test on a Hessian in floating point; `scale` is its typical size over the box.
pub(crate) fn classify_numbers(h: [[f64; 3]; 3], scale: f64) -> Verdict<Extremum> {
    let own = h.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs()));
    let unit = scale.max(own);
    if !unit.is_finite() || unit == 0.0 || h.iter().flatten().any(|e| !e.is_finite()) {
        return test_fails();
    }
    let at = |i: usize, j: usize| 0.5 * (h[i][j] + h[j][i]) / unit;
    let minor = |i: usize, j: usize| at(i, i) * at(j, j) - at(i, j) * at(i, j);
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let minors = minor(0, 1) + minor(0, 2) + minor(1, 2);
    let det = at(0, 0) * minor(1, 2) - at(0, 1) * (at(0, 1) * at(2, 2) - at(1, 2) * at(0, 2))
        + at(0, 2) * (at(0, 1) * at(1, 2) - at(1, 1) * at(0, 2));
    let sign = |v: f64| {
        if v.abs() <= FLAT {
            Ordering::Equal
        } else if v < 0.0 {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    };
    // A float Hessian test, never a proven enclosure.
    verdict_of(sign(trace), sign(minors), sign(det), Exactness::Approximate(Rigour::Estimated))
}

/// The second derivative test at one exact point (numbers only), and f's value there.
fn classify(f: &Expr, hessian: &[[Expr; 3]; 3], at: &BTreeMap<String, Expr>) -> Result<SpaceOutcome> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    let mut h: [[Expr; 3]; 3] = hessian.clone();
    for row in &mut h {
        for entry in row {
            *entry = there(entry)?;
        }
    }
    let mul = |a: &Expr, b: &Expr| Expr::bin(BinOp::Mul, a.clone(), b.clone());
    let add = |a: Expr, b: Expr| Expr::bin(BinOp::Add, a, b);
    let sub = |a: Expr, b: Expr| Expr::bin(BinOp::Sub, a, b);
    let minor = |i: usize, j: usize| sub(mul(&h[i][i], &h[j][j]), mul(&h[i][j], &h[i][j]));
    let trace = add(add(h[0][0].clone(), h[1][1].clone()), h[2][2].clone());
    let minors = add(add(minor(0, 1), minor(0, 2)), minor(1, 2));
    let det = add(
        sub(
            mul(&h[0][0], &minor(1, 2)),
            mul(&h[0][1], &sub(mul(&h[0][1], &h[2][2]), mul(&h[1][2], &h[0][2]))),
        ),
        mul(&h[0][2], &sub(mul(&h[0][1], &h[1][2]), mul(&h[1][1], &h[0][2]))),
    );
    let (t, t_how) = sign_how(&simplify(&trace).expr)?;
    let (s, s_how) = sign_how(&simplify(&minors).expr)?;
    let (d, d_how) = sign_how(&simplify(&det).expr)?;
    let verdict = verdict_of(t, s, d, t_how.and(s_how).and(d_how));
    Ok(SpaceOutcome { value: there(f)?, verdict })
}
