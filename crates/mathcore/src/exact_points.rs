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

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::canon::Canon;
use crate::cas::simplify::{domain, simplify};
use crate::cas::solve::still_open;
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, Expr, free_vars};
use crate::lang::verdict::{Exactness, Methods, Proof, Rigour, Stopped, Verdict};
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
    if open.is_empty() { Ok(true) } else { Err(Cause::DefinednessUndecided.into()) }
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

/// A family's index that no coordinate places (`family_reach`) is enumerated over
/// -`INDEX_WINDOW` up to `INDEX_WINDOW` to find the points in a window.
pub const INDEX_WINDOW: i64 = 100;
/// The most points one window shows.
pub const MAX_WINDOW_POINTS: usize = 100;
/// The most assignments of indices tried for one family: past it each index runs over fewer
/// whole numbers, those in the middle of its own, and the list counts as cut.
const MAX_TUPLES: u64 = 201 * 201;
/// The largest index told apart from the next one in floating point.
const FAR: f64 = 1e15;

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

/// A coordinate that moves with one index alone and evenly, `a + b*n`.
struct Line {
    coordinate: usize,
    a: f64,
    b: f64,
}

/// The coordinates of `at` that are `a + b*n` in the index `index`, b ≠ 0: what says which
/// whole numbers can put the point inside a box.
fn lines_in(at: &[Expr], indices: &[String], index: &str) -> Vec<Line> {
    let line = |(coordinate, c): (usize, &Expr)| {
        let free = free_vars(c);
        if !free.contains(index) || indices.iter().any(|other| other != index && free.contains(other)) {
            return None;
        }
        let slope = diff(c, index).ok()?;
        if !free_vars(&slope).is_empty() {
            return None;
        }
        let (a, b) = (numeric(c, indices).ok()?, numeric(&slope, &[]).ok()?);
        (b != 0.0).then_some(Line { coordinate, a, b })
    };
    at.iter().enumerate().filter_map(line).collect()
}

/// Whether the points of a family in a box are all found from it: every index has a
/// coordinate that places it. Else only the members near 0 are tried (`INDEX_WINDOW`).
#[must_use]
pub fn family_reaches_any_box(at: &[Expr], indices: &[String]) -> bool {
    indices.iter().all(|index| !lines_in(at, indices, index).is_empty())
}

/// The whole numbers to try for one index, from `first`, `count` of them; `cut` when some
/// that might be inside are left out.
struct Tried {
    first: i64,
    count: u64,
    cut: bool,
}

/// Those that can put each of `lines` inside its range, or the window where there are none.
fn tried(lines: &[Line], ranges: &[(f64, f64)]) -> Tried {
    if lines.is_empty() {
        return Tried { first: -INDEX_WINDOW, count: 2 * INDEX_WINDOW.unsigned_abs() + 1, cut: false };
    }
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for line in lines {
        let (from, to) = ranges[line.coordinate];
        let (p, q) = ((from - line.a) / line.b, (to - line.a) / line.b);
        lo = lo.max(p.min(q));
        hi = hi.min(p.max(q));
    }
    // outwards, so that rounding loses none: what isn't inside is dropped where it's placed
    let (first, last) = (lo.floor(), hi.ceil());
    let cut = first < -FAR || last > FAR;
    let (first, last) = (first.clamp(-FAR, FAR) as i64, last.clamp(-FAR, FAR) as i64);
    let count = u64::try_from(last - first + 1).unwrap_or(0);
    Tried { first, count, cut }
}

/// Cuts the ranges down until there are at most `MAX_TUPLES` assignments, the shortest
/// served first; `true` when any was cut.
fn within_limit(all: &mut [Tried]) -> bool {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| all[i].count);
    let mut left = MAX_TUPLES;
    let mut cut = false;
    for (served, &i) in order.iter().enumerate() {
        let shares = u32::try_from(all.len() - served).unwrap_or(u32::MAX);
        // the largest odd number whose `shares`th power fits in what's left
        let mut share = (left as f64).powf(1.0 / f64::from(shares)).floor() as u64 + 1;
        while share > 1 && (share.is_multiple_of(2) || share.checked_pow(shares).is_none_or(|n| n > left)) {
            share -= 1;
        }
        let t = &mut all[i];
        if t.count > share {
            t.first += i64::try_from((t.count - share) / 2).unwrap_or(0);
            t.count = share;
            cut = true;
        }
        left /= t.count.max(1);
    }
    cut
}

/// The points of one exact answer inside a box, `ranges` one for each coordinate: a single
/// point is kept when it's inside, a family is enumerated over the indices that can put it
/// there (`tried`). `true` when more than `MAX_WINDOW_POINTS` were found (the rest are
/// dropped) or not every such index was tried (`MAX_TUPLES`). Only what to draw, not part of
/// any answer.
pub(crate) fn in_box(
    at: &[Expr],
    indices: &[String],
    ranges: &[(f64, f64)],
) -> Result<(Vec<ShownInBox>, bool)> {
    let inside = |p: &[f64]| p.iter().zip(ranges).all(|(v, r)| *v >= r.0 && *v <= r.1);
    let names: Vec<&str> = indices.iter().map(String::as_str).collect();
    let coordinates = at.iter().map(|c| compile(c, &names)).collect::<Result<Vec<_>>>()?;
    let mut all: Vec<Tried> =
        indices.iter().map(|index| tried(&lines_in(at, indices, index), ranges)).collect();
    let mut cut = all.iter().any(|t| t.cut);
    cut |= within_limit(&mut all);
    let mut tuples: Vec<Vec<i64>> = vec![Vec::new()];
    for t in &all {
        tuples = tuples
            .into_iter()
            .flat_map(|tuple| {
                (0..t.count).map(move |k| {
                    let mut with = tuple.clone();
                    with.push(t.first + i64::try_from(k).unwrap_or(0));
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
    Ok((found, cut))
}

/// The members of one family of roots (`pi/6 + 2*pi*n {n in Z}`) inside `range`, from the
/// left, at most `MAX_WINDOW_POINTS` of them; `true` when there are more. Those where the
/// family's conditions on n don't hold are left out. Only what to draw, not part of any
/// answer.
///
/// An error when they can't all be listed: the value isn't `a + b*n` in one index, a
/// condition can't be decided, or more than `MAX_TUPLES` indices would have to be tried.
pub fn members_in(family: &Expr, range: (f64, f64)) -> Result<(Vec<f64>, bool)> {
    let unlisted = || MathError::new("this family's members can't all be listed");
    let (value, conditions) = match family {
        Expr::Guarded(value, conditions) => ((**value).clone(), conditions.as_slice()),
        plain => (plain.clone(), &[][..]),
    };
    let indices = indices_of(std::slice::from_ref(&value));
    let [index] = indices.as_slice() else { return Err(unlisted()) };
    let conditions: Vec<Condition> = conditions
        .iter()
        .filter(|c| !matches!(c, Condition::Integer(Expr::Var(v)) if v.as_str() == index))
        .cloned()
        .collect();
    let line = lines_in(std::slice::from_ref(&value), &indices, index).pop().ok_or_else(unlisted)?;
    let tried = tried(std::slice::from_ref(&line), &[range]);
    let compiled = compile(&value, &[index.as_str()])?;
    // from the left: up from the first index, or for a falling family down from the last
    let count = tried.count.min(MAX_TUPLES);
    let last = tried.first.saturating_add_unsigned(tried.count.saturating_sub(1));
    let mut found = Vec::new();
    for step in 0..count {
        let back = i64::try_from(step).map_err(|_| unlisted())?;
        let k = if line.b > 0.0 { tried.first + back } else { last - back };
        let at = compiled.eval(&[k as f64]);
        if !(range.0 <= at && at <= range.1) {
            continue;
        }
        match still_open(&conditions, index, &Expr::int(k), None)? {
            Some(open) if open.is_empty() => {}
            Some(_) => return Err(unlisted()),
            None => continue,
        }
        if found.len() == MAX_WINDOW_POINTS {
            return Ok((found, true));
        }
        found.push(at);
    }
    if tried.cut || tried.count > count {
        return Err(unlisted());
    }
    Ok((found, false))
}

/// An exact method's points as an answer (O9a): found, every one (the method gives them
/// all); none, proven by it, when there are none. Shared by critical points, constrained
/// extrema and equilibria.
#[must_use]
pub(crate) fn every_point<T>(found: T, empty: bool, methods: Methods) -> Verdict<T> {
    if empty { Verdict::None(Proof::Exhausted(methods)) } else { Verdict::exact(found) }
}
