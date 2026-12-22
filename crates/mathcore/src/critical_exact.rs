//! Exact critical points of a surface z = f(x, y) (docs/design/critical-points.md, "Exact
//! critical points"): where ∇f = 0 is solved by `cas/stationary.rs` (isolation, then
//! resultants), each point is put through the second derivative test with its numbers kept
//! exact, and the points are kept where f is defined.
//!
//! ```text
//! exact_critical(f, [x, y])    Ok: every critical point, exact, with its verdict and height
//!                              Err: no exact method answered (the numeric search is next)
//! exact_in_window(f, names, &answer, x, y)
//!                              the points of that answer inside a window, in floating point,
//!                              families enumerated: what the subplot draws
//! ```
//!
//! The test's signs are decided exactly when the value is a number the CAS can sign
//! (rationals, a + b√m, multiples of π); a value it can't sign is evaluated in floating
//! point, and one within 1e-10 of 0 counts as 0 ("test fails"). Nothing else is numeric,
//! except putting the points in order for printing.
//!
//! A family (a whole-number index in the coordinates: sin x·sin y has (π/2 + π·m,
//! π/2 + π·k)) has infinitely many points, and its verdict may depend on the indices (a
//! maximum where m + k is even, a minimum where it's odd). It is classified at the indices 0
//! up to `INDEX_TRIES` and each different (height, verdict) is listed: a check at samples,
//! not a proof, right for the periodic functions families come from (`exact_points.rs`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::simplify::simplify;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, index_names, solve_stationary};
pub use crate::exact_points::INDEX_TRIES;
use crate::exact_points::{
    conditions_of, defined_at, in_window, indices_of, ordered, outcomes_at, place, sign,
};
use crate::hessdet::Verdict;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr};

/// What the test says at one point of a family (or the only point), and f's value there.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactOutcome {
    pub value: Expr,
    pub verdict: Verdict,
}

/// One critical point, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactPoint {
    /// (first input, second input), exact; a family has its indices in it.
    pub at: [Expr; 2],
    /// The whole numbers a family ranges over (empty for a single point).
    pub indices: Vec<String>,
    /// One for a point; for a family each different (height, verdict) among the indices tried.
    pub outcomes: Vec<ExactOutcome>,
}

/// All the critical points, and the method that found them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactCritical {
    /// Single points by their coordinates, then the families.
    pub points: Vec<ExactPoint>,
    /// Isolation found some of them (see `cas/stationary.rs`).
    pub isolation: bool,
    /// Resultants found some of them.
    pub resultants: bool,
}

impl ExactCritical {
    /// Whether some point is a family: infinitely many points.
    #[must_use]
    pub fn infinite(&self) -> bool {
        self.points.iter().any(|p| !p.indices.is_empty())
    }

    /// The method that answered, in words: "isolation", "resultants", both, or "" when no
    /// pair of factors needed solving (no critical points at all).
    #[must_use]
    pub fn method(&self) -> &'static str {
        method_words(self.isolation, self.resultants)
    }
}

/// The exact method in words, from which of `cas/stationary.rs`'s two answered: shared by
/// critical points and equilibria (`equilibria.rs`).
#[must_use]
pub(crate) fn method_words(isolation: bool, resultants: bool) -> &'static str {
    match (isolation, resultants) {
        (true, true) => "isolation and resultants",
        (true, false) => "isolation",
        (false, true) => "resultants",
        (false, false) => "",
    }
}

/// The critical points of `f` in the unknowns `names`, exactly. An error when no exact method
/// answers; the numeric search then does.
pub fn exact_critical(f: &Expr, names: [&str; 2]) -> Result<ExactCritical> {
    let [x, y] = names;
    let (fx, fy) = (diff(f, x)?, diff(f, y)?);
    let hessian = hessian_of(f, names)?;
    let stationary = solve_stationary(&fx, &fy, names)?;
    let conditions = conditions_of(&[f, &fx, &fy])?;
    let indices = index_names(names);
    let mut points = Vec::new();
    for at in stationary.points {
        if !defined_at(&conditions, names, &at, &indices)? {
            continue;
        }
        let found = indices_of(&at);
        let outcomes = outcomes_at(names, &at, &found, |here| classify(f, &hessian, here))?;
        points.push((ExactPoint { at: at.clone(), indices: found.clone(), outcomes }, at, found));
    }
    let points = ordered(points)?;
    if points.len() > MAX_STATIONARY_POINTS {
        return Err(MathError::new("too many critical points to list"));
    }
    Ok(ExactCritical { points, isolation: stationary.isolation, resultants: stationary.resultants })
}

/// A critical point to draw: where, f there, and the verdict, in floating point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnPoint {
    pub at: [f64; 2],
    pub value: f64,
    pub verdict: Verdict,
}

/// The points of `found` (the answer of `exact_critical(f, names)`) inside `x` × `y`: single
/// points that are inside; families enumerated over their indices (`INDEX_WINDOW`), each
/// classified exactly at its own indices. `true` when the list was cut at
/// `MAX_WINDOW_POINTS`.
pub fn exact_in_window(
    f: &Expr,
    names: [&str; 2],
    found: &ExactCritical,
    x: (f64, f64),
    y: (f64, f64),
) -> Result<(Vec<DrawnPoint>, bool)> {
    let hessian = hessian_of(f, names)?;
    let mut drawn: Vec<DrawnPoint> = Vec::new();
    let mut cut = false;
    for point in &found.points {
        let (shown, more) = in_window(&point.at, &point.indices, x, y)?;
        cut |= more;
        for s in shown {
            let here = place(names, &point.at, &s.assignment)?;
            let outcome = classify(f, &hessian, &here)?;
            let value = crate::exact_points::numeric(&outcome.value, &[])?;
            drawn.push(DrawnPoint { at: s.at, value, verdict: outcome.verdict });
        }
    }
    cut |= drawn.len() > crate::exact_points::MAX_WINDOW_POINTS;
    drawn.truncate(crate::exact_points::MAX_WINDOW_POINTS);
    Ok((drawn, cut))
}

/// (f_xx, f_xy, f_yy).
fn hessian_of(f: &Expr, names: [&str; 2]) -> Result<[Expr; 3]> {
    let [x, y] = names;
    let (fx, fy) = (diff(f, x)?, diff(f, y)?);
    Ok([diff(&fx, x)?, diff(&fx, y)?, diff(&fy, y)?])
}

/// The second derivative test at one point (numbers only), and f's value there.
fn classify(f: &Expr, hessian: &[Expr; 3], at: &BTreeMap<String, Expr>) -> Result<ExactOutcome> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    let [fxx, fxy, fyy] = [there(&hessian[0])?, there(&hessian[1])?, there(&hessian[2])?];
    let product = Expr::bin(BinOp::Mul, fxx.clone(), fyy);
    let square = Expr::bin(BinOp::Mul, fxy.clone(), fxy);
    let d = simplify(&Expr::bin(BinOp::Sub, product, square)).expr;
    let verdict = match sign(&d)? {
        Ordering::Less => Verdict::Saddle,
        Ordering::Equal => Verdict::Fails,
        Ordering::Greater => match sign(&fxx)? {
            Ordering::Greater => Verdict::Min,
            Ordering::Less => Verdict::Max,
            Ordering::Equal => Verdict::Fails,
        },
    };
    Ok(ExactOutcome { value: there(f)?, verdict })
}
