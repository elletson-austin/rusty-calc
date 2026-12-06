//! Exact critical points of a surface z = f(x, y) (docs/design/critical-points.md, "Exact
//! critical points"): where ∇f = 0 is solved by `cas/stationary.rs` (isolation, then
//! resultants), each point is put through the second derivative test with its numbers kept
//! exact, and the points are kept where f is defined.
//!
//! ```text
//! exact_critical(f, [x, y])    Ok: every critical point, exact, with its verdict and height
//!                              Err: no exact method answered (the numeric search is next)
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
//! not a proof, right for the periodic functions families come from.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::canon::Canon;
use crate::cas::simplify::{domain, simplify};
use crate::cas::solve::still_open;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, index_names, solve_stationary};
use crate::hessdet::Verdict;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, free_vars};
use crate::numeric::compile::compile;

/// The indices of a family are tried at the whole numbers 0 up to this (not included).
pub const INDEX_TRIES: i64 = 4;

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
        match (self.isolation, self.resultants) {
            (true, true) => "isolation and resultants",
            (true, false) => "isolation",
            (false, true) => "resultants",
            (false, false) => "",
        }
    }
}

/// The critical points of `f` in the unknowns `names`, exactly. An error when no exact method
/// answers; the numeric search then does.
pub fn exact_critical(f: &Expr, names: [&str; 2]) -> Result<ExactCritical> {
    let [x, y] = names;
    let (fx, fy) = (diff(f, x)?, diff(f, y)?);
    let hessian = [diff(&fx, x)?, diff(&fx, y)?, diff(&fy, y)?];
    let stationary = solve_stationary(&fx, &fy, names)?;
    let too_big = || MathError::new("the numbers got too big");
    let mut conditions: Vec<Condition> = Vec::new();
    for e in [f, &fx, &fy] {
        for c in domain(e).ok_or_else(too_big)? {
            if !conditions.contains(&c) {
                conditions.push(c);
            }
        }
    }
    let indices = index_names(names);
    let mut points = Vec::new();
    for at in stationary.points {
        if !defined_at(&conditions, names, &at, &indices)? {
            continue;
        }
        let mut found: Vec<String> = at.iter().flat_map(free_vars).collect();
        found.sort();
        found.dedup();
        let outcomes = outcomes_at(f, &hessian, names, &at, &found)?;
        points.push(ExactPoint { at, indices: found, outcomes });
    }
    let mut keyed: Vec<(bool, [f64; 2], ExactPoint)> = Vec::with_capacity(points.len());
    for p in points {
        // + 0.0: so that -0 and 0 are one place in the order
        let key = [numeric(&p.at[0], &p.indices)? + 0.0, numeric(&p.at[1], &p.indices)? + 0.0];
        keyed.push((!p.indices.is_empty(), key, p));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])).then(a.1[1].total_cmp(&b.1[1])));
    if keyed.len() > MAX_STATIONARY_POINTS {
        return Err(MathError::new("too many critical points to list"));
    }
    Ok(ExactCritical {
        points: keyed.into_iter().map(|(_, _, p)| p).collect(),
        isolation: stationary.isolation,
        resultants: stationary.resultants,
    })
}

/// Whether the point is in the domain of f and its partials: every condition decided true.
/// `false` when one is decided false; an error when one can't be decided.
fn defined_at(
    conditions: &[Condition],
    names: [&str; 2],
    at: &[Expr; 2],
    indices: &[String; 2],
) -> Result<bool> {
    let mut open = conditions.to_vec();
    for side in 0..2 {
        let family = free_vars(&at[side]).contains(&indices[side]).then_some(indices[side].as_str());
        match still_open(&open, names[side], &at[side], family)? {
            Some(rest) => open = rest,
            None => return Ok(false),
        }
    }
    if open.is_empty() {
        Ok(true)
    } else {
        Err(MathError::new("can't tell whether a critical point is where f is defined"))
    }
}

/// The verdict and height at the point; for a family, at each assignment of the indices
/// 0..`INDEX_TRIES`, the different ones.
fn outcomes_at(
    f: &Expr,
    hessian: &[Expr; 3],
    names: [&str; 2],
    at: &[Expr; 2],
    indices: &[String],
) -> Result<Vec<ExactOutcome>> {
    let mut assignments: Vec<BTreeMap<String, Expr>> = vec![BTreeMap::new()];
    for index in indices {
        assignments = assignments
            .into_iter()
            .flat_map(|a| {
                (0..INDEX_TRIES).map(move |k| {
                    let mut with = a.clone();
                    with.insert(index.clone(), Expr::int(k));
                    with
                })
            })
            .collect();
    }
    let mut outcomes: Vec<ExactOutcome> = Vec::new();
    for assignment in assignments {
        let here: BTreeMap<String, Expr> = names
            .iter()
            .zip(at)
            .map(|(n, e)| Ok((n.to_string(), simplify(&substitute_all(e, &assignment)?).expr)))
            .collect::<Result<_>>()?;
        let outcome = classify(f, hessian, &here)?;
        if !outcomes.contains(&outcome) {
            outcomes.push(outcome);
        }
    }
    Ok(outcomes)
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

/// The sign of a number: exactly when the CAS can tell, else by floating point (|v| < 1e-10
/// is 0). An error for a value that isn't a finite real number.
fn sign(e: &Expr) -> Result<Ordering> {
    if let Some(exact) = Canon::of(e).and_then(|c| c.exact_sign()) {
        return Ok(exact);
    }
    let v = numeric(e, &[])?;
    Ok(if v.abs() < 1e-10 {
        Ordering::Equal
    } else if v < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    })
}

/// A number (an expression with no variables, but the indices, taken as 0) in floating
/// point.
fn numeric(e: &Expr, indices: &[String]) -> Result<f64> {
    let zeros: BTreeMap<String, Expr> = indices.iter().map(|i| (i.clone(), Expr::int(0))).collect();
    let v = compile(&substitute_all(e, &zeros)?, &[])?.eval(&[]);
    if v.is_finite() { Ok(v) } else { Err(MathError::new("a critical point that isn't a finite number")) }
}
