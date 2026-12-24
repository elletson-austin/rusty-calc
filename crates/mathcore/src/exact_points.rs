//! What exact critical points and exact constrained extrema share (`critical_exact.rs`,
//! `constrained_exact.rs`): the points of a two- or three-unknown solution, kept where the function is
//! defined, classified at each assignment of a family's indices, signed exactly or by floating
//! point, and put in order for printing.
//!
//! A family (a whole-number index in the coordinates) has infinitely many points, and its
//! verdict may depend on the indices (a maximum where m + k is even, a minimum where it's
//! odd). It is classified at the indices 0 up to `INDEX_TRIES` and each different outcome is
//! listed: a check at samples, not a proof, right for the periodic functions families come from.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::cas::canon::Canon;
use crate::cas::simplify::{domain, simplify};
use crate::cas::solve::still_open;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, Expr, free_vars};
use crate::lang::verdict::{CantTell, Exactness, Methods, Proof, Rigour, Stopped, Verdict};
use crate::numeric::compile::compile;

/// The indices of a family are tried at the whole numbers 0 up to this (not included).
pub const INDEX_TRIES: i64 = 4;

fn too_big() -> MathError {
    MathError::new("the numbers got too big")
}

/// The conditions under which every one of `exprs` is defined.
pub(crate) fn conditions_of(exprs: &[&Expr]) -> Result<Vec<Condition>> {
    let mut conditions: Vec<Condition> = Vec::new();
    for e in exprs {
        for c in domain(e).ok_or_else(too_big)? {
            if !conditions.contains(&c) {
                conditions.push(c);
            }
        }
    }
    Ok(conditions)
}

/// Whether the point is where the conditions hold: every one decided true. `false` when one
/// is decided false; can't tell when one can't be decided.
pub(crate) fn defined_at<'a>(
    conditions: &[Condition],
    names: impl AsRef<[&'a str]>,
    at: &[Expr],
    indices: &[String],
) -> Stopped<bool> {
    let mut open = conditions.to_vec();
    let names = names.as_ref();
    for side in 0..at.len() {
        let family = free_vars(&at[side]).contains(&indices[side]).then_some(indices[side].as_str());
        match still_open(&open, names[side], &at[side], family)? {
            Some(rest) => open = rest,
            None => return Ok(false),
        }
    }
    if open.is_empty() {
        Ok(true)
    } else {
        Err(CantTell::outside_scope("can't tell whether a point is where the function is defined").into())
    }
}

/// The whole numbers a family's names (`indices`) are put at: every assignment of
/// 0..`INDEX_TRIES` to each (one empty assignment when there are none).
#[must_use]
pub(crate) fn index_assignments(indices: &[String]) -> Vec<BTreeMap<String, Expr>> {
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
    assignments
}

/// The coordinates of `at` with `assignment` put in, as a map from each unknown's name.
pub(crate) fn place<'a>(
    names: impl AsRef<[&'a str]>,
    at: &[Expr],
    assignment: &BTreeMap<String, Expr>,
) -> Result<BTreeMap<String, Expr>> {
    names
        .as_ref()
        .iter()
        .zip(at)
        .map(|(n, e)| Ok((n.to_string(), simplify(&substitute_all(e, assignment)?).expr)))
        .collect()
}

/// What `classify` says at the point, or for a family at each assignment of its indices, the
/// different answers in order.
pub(crate) fn outcomes_at<'a, T: PartialEq>(
    names: impl AsRef<[&'a str]> + Copy,
    at: &[Expr],
    indices: &[String],
    classify: impl Fn(&BTreeMap<String, Expr>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut outcomes: Vec<T> = Vec::new();
    for assignment in index_assignments(indices) {
        let outcome = classify(&place(names, at, &assignment)?)?;
        if !outcomes.contains(&outcome) {
            outcomes.push(outcome);
        }
    }
    Ok(outcomes)
}

/// The sign of a number: exactly when the CAS can tell, else by floating point (|v| < 1e-10
/// is 0). An error for a value that isn't a finite real number.
pub(crate) fn sign(e: &Expr) -> Result<Ordering> {
    sign_how(e).map(|(sign, _)| sign)
}

/// The sign of a number, and whether it was decided exactly or in floating point.
pub(crate) fn sign_how(e: &Expr) -> Result<(Ordering, Exactness)> {
    if let Some(exact) = Canon::of(e).and_then(|c| c.exact_sign()) {
        return Ok((exact, Exactness::Exact));
    }
    let v = numeric(e, &[])?;
    let sign = if v.abs() < 1e-10 {
        Ordering::Equal
    } else if v < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    };
    // Floating point only: no bound is proven on `v`, so this is never `Enclosed`.
    Ok((sign, Exactness::Approximate(Rigour::Estimated)))
}

/// A number (an expression with no variables, but the indices, taken as 0) in floating
/// point.
pub(crate) fn numeric(e: &Expr, indices: &[String]) -> Result<f64> {
    let zeros: BTreeMap<String, Expr> = indices.iter().map(|i| (i.clone(), Expr::int(0))).collect();
    let v = compile(&substitute_all(e, &zeros)?, &[])?.eval(&[]);
    if v.is_finite() { Ok(v) } else { Err(MathError::new("a point that isn't a finite number")) }
}

/// The free names of a point's coordinates: the indices of a family (none for a point).
#[must_use]
pub(crate) fn indices_of(at: &[Expr]) -> Vec<String> {
    let mut found: Vec<String> = at.iter().flat_map(free_vars).collect();
    found.sort();
    found.dedup();
    found
}

/// Puts points in order: single points by their coordinates, then the families.
pub(crate) fn ordered<T, P: AsRef<[Expr]>>(points: Vec<(T, P, Vec<String>)>) -> Result<Vec<T>> {
    let mut keyed: Vec<(bool, Vec<f64>, T)> = Vec::with_capacity(points.len());
    for (value, at, indices) in points {
        // + 0.0: so that -0 and 0 are one place in the order
        let key =
            at.as_ref().iter().map(|c| Ok(numeric(c, &indices)? + 0.0)).collect::<Result<Vec<f64>>>()?;
        keyed.push((!indices.is_empty(), key, value));
    }
    keyed.sort_by(|a, b| {
        let coordinates = a.1.iter().zip(&b.1).map(|(p, q)| p.total_cmp(q));
        coordinates.fold(a.0.cmp(&b.0), std::cmp::Ordering::then)
    });
    Ok(keyed.into_iter().map(|(_, _, v)| v).collect())
}

/// A family's indices are enumerated over -`INDEX_WINDOW` up to `INDEX_WINDOW` to find the
/// points in a window.
pub const INDEX_WINDOW: i64 = 100;
/// The most points one window shows.
pub const MAX_WINDOW_POINTS: usize = 100;
/// The most assignments of indices tried for one family: with three indices each runs over
/// less than `INDEX_WINDOW` (−17 … 17), and the list counts as cut.
const MAX_TUPLES: usize = 201 * 201;

/// One point of an exact answer inside a window: the values of its indices, and where it is.
pub(crate) struct Shown {
    pub assignment: BTreeMap<String, Expr>,
    pub at: [f64; 2],
}

/// The points of one exact answer inside `x` × `y`, as `in_box`.
pub(crate) fn in_window(
    at: &[Expr; 2],
    indices: &[String],
    x: (f64, f64),
    y: (f64, f64),
) -> Result<(Vec<Shown>, bool)> {
    let (found, cut) = in_box(at, indices, &[x, y])?;
    let shown = found.into_iter().map(|s| Shown { assignment: s.assignment, at: [s.at[0], s.at[1]] });
    Ok((shown.collect(), cut))
}

/// `Shown` with any number of coordinates.
pub(crate) struct ShownInBox {
    pub assignment: BTreeMap<String, Expr>,
    pub at: Vec<f64>,
}

/// The points of one exact answer inside a box, `ranges` one for each coordinate: a single
/// point is kept when it's inside, a family is enumerated over its indices. `true` when more
/// than `MAX_WINDOW_POINTS` were found (the rest are dropped) or not every index was tried
/// (`MAX_TUPLES`). Only what to draw, not part of any answer.
pub(crate) fn in_box(
    at: &[Expr],
    indices: &[String],
    ranges: &[(f64, f64)],
) -> Result<(Vec<ShownInBox>, bool)> {
    let inside = |p: &[f64]| p.iter().zip(ranges).all(|(v, r)| *v >= r.0 && *v <= r.1);
    let names: Vec<&str> = indices.iter().map(String::as_str).collect();
    let coordinates = at.iter().map(|c| compile(c, &names)).collect::<Result<Vec<_>>>()?;
    let mut half = INDEX_WINDOW;
    let tuples_of = |half: i64| {
        indices.iter().fold(1usize, |n, _| n.saturating_mul(usize::try_from(2 * half + 1).unwrap_or(1)))
    };
    while half > 1 && tuples_of(half) > MAX_TUPLES {
        half -= 1;
    }
    let narrowed = half < INDEX_WINDOW;
    let mut tuples: Vec<Vec<i64>> = vec![Vec::new()];
    for _ in indices {
        tuples = tuples
            .into_iter()
            .flat_map(|t| {
                (-half..=half).map(move |k| {
                    let mut with = t.clone();
                    with.push(k);
                    with
                })
            })
            .collect();
    }
    let mut found = Vec::new();
    for tuple in tuples {
        let values: Vec<f64> = tuple.iter().map(|&k| k as f64).collect();
        let p: Vec<f64> = coordinates.iter().map(|c| c.eval(&values)).collect();
        if !inside(&p) {
            continue;
        }
        if found.len() == MAX_WINDOW_POINTS {
            return Ok((found, true));
        }
        let assignment = indices.iter().cloned().zip(tuple.iter().map(|&k| Expr::int(k))).collect();
        found.push(ShownInBox { assignment, at: p });
    }
    Ok((found, narrowed))
}

/// An exact method's points as an answer (O9a): found, every one (the method gives them
/// all); none, proven by it, when there are none. Shared by critical points, constrained
/// extrema and equilibria.
#[must_use]
pub(crate) fn every_point<T>(found: T, empty: bool, methods: Methods) -> Verdict<T> {
    if empty { Verdict::None(Proof::Exhausted(methods)) } else { Verdict::exact(found) }
}
