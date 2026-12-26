//! Exact constrained extrema of z = f(x, y) on g(x, y) = 0 (docs/design/constrained-extrema.md,
//! "Exact extrema"): Lagrange's condition ∇f = λ∇g without λ is h = f_x·g_y − f_y·g_x = 0,
//! and h = 0 with g = 0 is two equations in x and y, solved by `cas/stationary.rs` as for
//! critical points (isolation, then resultants). Each point then gets its multiplier λ (f_x/g_x,
//! or f_y/g_y where g_x = 0) and the second-order test along the curve, with its numbers kept
//! exact.
//!
//! ```text
//! exact_constrained(f, g, [x, y])     Ok: every point of g = 0 where ∇f ∥ ∇g, or ∇g = 0 (singular),
//!                                     exact; Err: no exact method answered (the numeric search
//!                                     is next)
//! constrained_in_window(…)            those points inside a window, in floating point
//! ```
//!
//! The test is Q = L_xx·g_y² − 2·L_xy·g_x·g_y + L_yy·g_x² for L = f − λg (the Hessian of L on
//! the tangent (−g_y, g_x)): Q > 0 a minimum, Q < 0 a maximum, Q = 0 "test fails" (no
//! neighbours are compared here: the numeric search does that). Signs are decided exactly when
//! the CAS can sign the value, else in floating point with |v| < 1e-10 meaning 0. A point
//! where ∇g = 0 satisfies h = 0 trivially and Lagrange doesn't apply: it is singular.
//! Families are classified at samples of their indices (`exact_points.rs`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::simplify::simplify;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, index_names, solve_stationary};
use crate::definitions::set::Definitions;
use crate::exact_points::{
    MAX_WINDOW_POINTS, conditions_of, defined_at, every_point, in_window, indices_of, numeric, ordered,
    outcomes_at, place, sign, sign_how,
};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr};
use crate::lang::verdict::{CantTell, Methods, Stop, Stopped, Verdict};
use crate::work_out::parse_with;

/// What the second-order condition says a point of the curve is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveExtremum {
    Max,
    Min,
    /// f is higher on one side along the curve and lower on the other.
    Neither,
}

/// The test's answer where neither test could tell (O9a): f is flat along the curve to
/// rounding, or Q = 0, and no higher-order test is built.
#[must_use]
pub fn curve_test_fails() -> Verdict<CurveExtremum> {
    Verdict::CantTell(CantTell::outside_scope("the second-order test along the curve fails: Q = 0"))
}

/// A point of the curve, regular or singular.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstrainedKind {
    /// ∇f = λ∇g there, and the test's verdict.
    Regular { lambda: Expr, verdict: Verdict<CurveExtremum> },
    /// ∇g = 0 (a cusp, a crossing): Lagrange doesn't apply.
    Singular,
}

/// f's value at a point (or at one of a family's), and what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactConstrainedOutcome {
    pub value: Expr,
    pub kind: ConstrainedKind,
}

/// One point of the constraint curve, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactConstrainedPoint {
    /// (first input, second input), exact; a family has its indices in it.
    pub at: [Expr; 2],
    /// The whole numbers a family ranges over (empty for a single point).
    pub indices: Vec<String>,
    /// One for a point; for a family each different outcome among the indices tried.
    pub outcomes: Vec<ExactConstrainedOutcome>,
}

/// All the points, and the method that found them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactConstrained {
    /// Single points by their coordinates, then the families.
    pub points: Vec<ExactConstrainedPoint>,
    /// Which of `cas/stationary.rs`'s methods found them.
    pub methods: Methods,
}

impl ExactConstrained {
    /// Whether some point is a family: infinitely many points.
    #[must_use]
    pub fn infinite(&self) -> bool {
        self.points.iter().any(|p| !p.indices.is_empty())
    }

    /// The method that answered, in words, or "" when no pair needed solving.
    #[must_use]
    pub fn method(&self) -> &'static str {
        self.methods.words()
    }
}

/// g = lhs − rhs of a constraint typed `lhs = rhs`,; `usage`
/// is the message for anything that isn't an equation.
pub(crate) fn constraint_expr(constraint: &str, defs: &Definitions, usage: &str) -> Result<Expr> {
    let usage = || MathError::new(usage);
    let (lhs, rhs) = constraint.split_once('=').ok_or_else(usage)?;
    if rhs.contains('=') || lhs.trim().is_empty() || rhs.trim().is_empty() {
        return Err(usage());
    }
    parse_with(&format!("({}) - ({})", lhs.trim(), rhs.trim()), defs)
}

/// f, g and their first and second partials.
struct Derivatives {
    f: Expr,
    fx: Expr,
    fy: Expr,
    gx: Expr,
    gy: Expr,
    /// (xx, xy, yy) of f and of g.
    hess_f: [Expr; 3],
    hess_g: [Expr; 3],
}

impl Derivatives {
    fn of(f: &Expr, g: &Expr, [x, y]: [&str; 2]) -> Result<Derivatives> {
        let (fx, fy, gx, gy) = (diff(f, x)?, diff(f, y)?, diff(g, x)?, diff(g, y)?);
        Ok(Derivatives {
            f: f.clone(),
            hess_f: [diff(&fx, x)?, diff(&fx, y)?, diff(&fy, y)?],
            hess_g: [diff(&gx, x)?, diff(&gx, y)?, diff(&gy, y)?],
            fx,
            fy,
            gx,
            gy,
        })
    }
}

fn mul(a: &Expr, b: &Expr) -> Expr {
    Expr::bin(BinOp::Mul, a.clone(), b.clone())
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

/// The points of the curve g = 0 where f has a constrained extremum candidate, in the unknowns
/// `names`, exactly (O9a): found, every one; none, proven; or can't tell when no exact method
/// answers (the numeric search then does). An error for bad input.
pub fn exact_constrained(f: &Expr, g: &Expr, names: [&str; 2]) -> Result<Verdict<ExactConstrained>> {
    Stop::into_verdict(constrained_points(f, g, names), |found| {
        let (empty, methods) = (found.points.is_empty(), found.methods);
        every_point(found, empty, methods)
    })
}

/// `exact_constrained`, before it is a verdict.
fn constrained_points(f: &Expr, g: &Expr, names: [&str; 2]) -> Stopped<ExactConstrained> {
    let d = Derivatives::of(f, g, names)?;
    let h = sub(mul(&d.fx, &d.gy), mul(&d.fy, &d.gx));
    let stationary = solve_stationary(&h, g, names)?;
    let conditions = conditions_of(&[f, &d.fx, &d.fy, g, &d.gx, &d.gy])?;
    let indices = index_names(names);
    let mut points = Vec::new();
    for at in stationary.points {
        if !defined_at(&conditions, names, &at, &indices)? {
            continue;
        }
        let found = indices_of(&at);
        let outcomes = outcomes_at(names, &at, &found, |here| classify(&d, here))?;
        points.push((ExactConstrainedPoint { at: at.clone(), indices: found.clone(), outcomes }, at, found));
    }
    let points = ordered(points)?;
    if points.len() > MAX_STATIONARY_POINTS {
        return Err(CantTell::too_costly("too many points to list").into());
    }
    Ok(ExactConstrained { points, methods: stationary.methods })
}

/// A point to draw: where, f there, and the verdict (`None` for a singular point of the
/// constraint), in floating point.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnConstrained {
    pub at: [f64; 2],
    pub value: f64,
    pub verdict: Option<Verdict<CurveExtremum>>,
}

/// The points of `found` (the answer of `exact_constrained(f, g, names)`) inside `x` × `y`:
/// families enumerated over the indices that can put them inside, each classified at its own
/// indices. `true` when the list was cut at `MAX_WINDOW_POINTS`.
pub fn constrained_in_window(
    f: &Expr,
    g: &Expr,
    names: [&str; 2],
    found: &ExactConstrained,
    x: (f64, f64),
    y: (f64, f64),
) -> Result<(Vec<DrawnConstrained>, bool)> {
    let d = Derivatives::of(f, g, names)?;
    let mut drawn: Vec<DrawnConstrained> = Vec::new();
    let mut cut = false;
    for point in &found.points {
        let (shown, more) = in_window(&point.at, &point.indices, x, y)?;
        cut |= more;
        for s in shown {
            let outcome = classify(&d, &place(names, &point.at, &s.assignment)?)?;
            let verdict = match outcome.kind {
                ConstrainedKind::Regular { verdict, .. } => Some(verdict),
                ConstrainedKind::Singular => None,
            };
            drawn.push(DrawnConstrained { at: s.at, value: numeric(&outcome.value, &[])?, verdict });
        }
    }
    cut |= drawn.len() > MAX_WINDOW_POINTS;
    drawn.truncate(MAX_WINDOW_POINTS);
    Ok((drawn, cut))
}

/// λ and the second-order test at one point (numbers only), or "singular" where ∇g = 0.
fn classify(d: &Derivatives, at: &BTreeMap<String, Expr>) -> Result<ExactConstrainedOutcome> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    let value = there(&d.f)?;
    let (gx, gy) = (there(&d.gx)?, there(&d.gy)?);
    let (sx, sy) = (sign(&gx)?, sign(&gy)?);
    if sx == Ordering::Equal && sy == Ordering::Equal {
        return Ok(ExactConstrainedOutcome { value, kind: ConstrainedKind::Singular });
    }
    // ∇f = λ∇g: λ from g_x, or from g_y where that is 0
    let lambda = if sx == Ordering::Equal {
        simplify(&Expr::bin(BinOp::Div, there(&d.fy)?, gy.clone())).expr
    } else {
        simplify(&Expr::bin(BinOp::Div, there(&d.fx)?, gx.clone())).expr
    };
    let lxx = sub(there(&d.hess_f[0])?, mul(&lambda, &there(&d.hess_g[0])?));
    let lxy = sub(there(&d.hess_f[1])?, mul(&lambda, &there(&d.hess_g[1])?));
    let lyy = sub(there(&d.hess_f[2])?, mul(&lambda, &there(&d.hess_g[2])?));
    let two = Expr::int(2);
    let q = sub(
        sub(mul(&lxx, &mul(&gy, &gy)), mul(&two, &mul(&lxy, &mul(&gx, &gy)))),
        Expr::negate(mul(&lyy, &mul(&gx, &gx))),
    );
    // exact where Q's sign was decided exactly (the multiplier's signs only pick a formula)
    let (q_sign, how) = sign_how(&simplify(&q).expr)?;
    let verdict = match q_sign {
        Ordering::Greater => Verdict::found_as(CurveExtremum::Min, how),
        Ordering::Less => Verdict::found_as(CurveExtremum::Max, how),
        Ordering::Equal => curve_test_fails(),
    };
    Ok(ExactConstrainedOutcome { value, kind: ConstrainedKind::Regular { lambda, verdict } })
}
