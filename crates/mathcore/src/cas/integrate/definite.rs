//! The exact definite integral (C3, decision 5; docs/design/cas/c3-integration.md): F(b) −
//! F(a) where f and F are sure to be continuous from a to b.

use super::cases;
use super::classics::{classic, euler};
use super::ends::{self, Limit};
use super::gaussian::gaussian;
use super::pieces;
use super::zero_divisor::not_divided_by_zero;
use super::{Integrated, add, depends_on, mul, plain_verdict, poly_in, power_of, rational, replace, var};
use crate::cas::calculus::substitute;
use crate::cas::canon::{Canon, Piece};
use crate::cas::enclose;
use crate::cas::isolate::isolate;
use crate::cas::simplify::{condition_of, simplify};
use crate::exact::Rational;
use crate::lang::cause::{Cause, Part};
use crate::lang::error::MathError;
use crate::lang::expr::{BinOp, Condition, Expr, Func, Var, children, free_vars, infinite_bound};
use crate::lang::verdict::{Proof, Verdict};

/// ∫ from lo to hi of f dt exactly, F(hi⁻) − F(lo⁺), where that's sure to be right (decision
/// 5): f and F are continuous between lo and hi. f either has no piece that must be defined
/// (so it's continuous on any [lo, hi]), or its pieces (1/(t − 2): t − 2 ≠ 0) all hold
/// over [lo, hi], bounds that are numbers (`enclose::holds_between`: by intervals, or by
/// Sturm's theorem for a rational function; ∫₁² 1/t = ln 2, where ∫₋₁¹ 1/t stays numeric).
/// A piece may fail at an end itself (`ends::inside`): the integral is then improper there,
/// and F's limit is read by `ends::limit` (∫₀¹ 1/√t = 2). The same for F's pieces (an
/// atan(p/q) jumps where q = 0), and a root sum in F must be one that can't jump
/// (`root_sums_continuous`). And the answer must be defined everywhere (∫₀¹ sin(x·t) dt =
/// (1 − cos x)/x is right only for x ≠ 0, where the integral is 0 at x = 0). The classic
/// integrals to ±inf with no elementary F are told first (`classics`), and Euler's where
/// none is found. None, proven,
/// when F is infinite at an end: the integral diverges, whatever the other end does.
/// Can't tell otherwise, and why (O9a, O9f A): the caller keeps the user's integral,
/// computed numerically. An atan or asin at a textbook angle is written out (atan(1) = π/4).
#[must_use]
pub fn definite(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Verdict<Expr> {
    let failed = |e: MathError| Verdict::CantTell(Cause::Error(Box::new(e)).into());
    if let Err(e) = Var::new(t).map(|_| ()).and_then(|()| not_divided_by_zero(f)) {
        return failed(e);
    }
    // no F to look for: a textbook value to ±inf
    if let Some(value) = classic(f, t, lo, hi) {
        return Verdict::exact(value);
    }
    // F, once it's asked for: the pieces want it too
    let mut own = None;
    let mut found = || own.get_or_insert_with(|| antiderivative_for(f, t, lo, hi)).clone();
    let whole = on_interval(f, &mut found, t, lo, hi);
    if !matches!(whole, Verdict::CantTell(_)) {
        return whole;
    }
    // no F, but a textbook value
    if let Some(value) = euler(f, t, lo, hi) {
        return Verdict::exact(value);
    }
    // across a singularity or a jump: piece by piece (`pieces`); else why the whole isn't
    let split = pieces::split(f, own, t, lo, hi).unwrap_or(whole);
    if !matches!(split, Verdict::CantTell(_)) {
        return split;
    }
    cases::between(f, t, lo, hi).unwrap_or(split)
}

/// F for f: `antiderivative_verdict`'s, and where there's none and a bound is infinite, erf
/// for a Gaussian (∫ e^(−t²) over ℝ is √π, though no elementary F exists).
pub(super) fn antiderivative_for(
    f: &Expr,
    t: &str,
    lo: &Expr,
    hi: &Expr,
) -> Result<Verdict<Integrated>, MathError> {
    let found = plain_verdict(f, t)?;
    if matches!(found, Verdict::Found(_)) || (infinite_bound(lo).is_none() && infinite_bound(hi).is_none()) {
        return Ok(found);
    }
    Ok(gaussian(f, t).map_or(found, |result| Verdict::exact(Integrated { result, steps: Vec::new() })))
}

/// `definite` with no point between the bounds where f or F fails, given F.
pub(super) fn on_interval(
    f: &Expr,
    antiderivative: &mut dyn FnMut() -> Result<Verdict<Integrated>, MathError>,
    t: &str,
    lo: &Expr,
    hi: &Expr,
) -> Verdict<Expr> {
    let not_continuous = |part: Part| {
        let bounds = Box::new([lo.clone(), hi.clone()]);
        Verdict::CantTell(Cause::NotContinuous { part, bounds }.into())
    };
    let failed = |e: MathError| Verdict::CantTell(Cause::Error(Box::new(e)).into());
    let infinite = infinite_bound(lo).is_some() || infinite_bound(hi).is_some();
    // ∫ from inf to inf is nothing
    if jumps_in(f, t) || infinite && lo == hi {
        return not_continuous(Part::Integrand);
    }
    let Some(closed_f) = continuity(f, t, lo, hi) else { return not_continuous(Part::Integrand) };
    // over an unbounded range the integral is improper, however f behaves
    let proper = closed_f && !infinite;
    let antiderivative = match antiderivative() {
        Ok(Verdict::Found(found)) => found.value.result,
        Ok(Verdict::None(proof)) => {
            return Verdict::CantTell(Cause::NoElementaryForm(Box::new(proof)).into());
        }
        Ok(Verdict::CantTell(why)) => return Verdict::CantTell(why),
        Err(e) => return failed(e),
    };
    // F's root sums are judged on their own (their ln(t − z) has no value to a real z above t)
    // the guard on F is f's own, checked above
    let unguarded = match &antiderivative {
        Expr::Guarded(value, _) => value,
        other => other,
    };
    // by parts F keeps f's steps (t·ln(floor t) for ln(floor t)), and jumps where f doesn't
    // show it
    if jumps_in(unguarded, t) {
        return not_continuous(Part::Antiderivative);
    }
    let rest = without_root_sums(unguarded);
    // F mostly asks for what f already has (cos x ≠ 0 for tan x and ln|cos x|): proven once
    let closed = if asks_no_more(&rest, f) {
        // each end is checked on its own below, where the whole closed interval isn't known
        closed_f
    } else {
        let Some(closed) = continuity(&rest, t, lo, hi) else { return not_continuous(Part::Antiderivative) };
        closed
    };
    if !root_sums_continuous(&antiderivative, t, lo, hi) {
        return not_continuous(Part::RootSum);
    }
    let kept = guards_without(&antiderivative, t);
    // F at an end: put in where F is continuous there, else its limit from inside
    let at = |bound: &Expr, other: &Expr| {
        let put_in = infinite_bound(bound).is_none() && (closed || defined_between(&rest, t, bound, bound));
        at_end(&kept, unguarded, put_in, t, bound, other)
    };
    let (at_hi, at_lo) = match (at(hi, lo), at(lo, hi)) {
        (Ok(at_hi), Ok(at_lo)) => (at_hi, at_lo),
        (Err(e), _) | (_, Err(e)) => return failed(e),
    };
    let (at_hi, at_lo) = match (at_hi, at_lo) {
        (Limit::Value(at_hi), Limit::Value(at_lo)) => (at_hi, at_lo),
        // one infinite end is enough: that half of the integral diverges
        (Limit::Infinite, _) | (_, Limit::Infinite) if !proper => return Verdict::None(Proof::Diverges),
        (Limit::Infinite | Limit::Unknown | Limit::Value(_), _) => {
            return not_continuous(Part::Antiderivative);
        }
    };
    let exact = simplify(&Expr::bin(BinOp::Sub, at_hi, at_lo)).to_expr();
    let written = inverse_values(&exact);
    let exact = if written == exact { exact } else { simplify(&written).to_expr() };
    if defined_everywhere(&exact) {
        Verdict::exact(exact)
    } else {
        Verdict::CantTell(Cause::HoldsOnlyWhereDefined(Box::new(exact)).into())
    }
}

/// f's conditions on t are proven over the interval, and at an end where F is continuous
/// they may fail (t/t from 0): F's guard keeps only those without t.
fn guards_without(antiderivative: &Expr, t: &str) -> Expr {
    match antiderivative {
        Expr::Guarded(value, conditions) => {
            let without_t = |c: &&Condition| c.exprs().into_iter().all(|e| !depends_on(e, t));
            Expr::guarded((**value).clone(), conditions.iter().filter(without_t).cloned().collect())
        }
        other => other.clone(),
    }
}

/// F at `bound`, the other end at `other`: `kept` with the bound put in, or `f`'s limit.
fn at_end(
    kept: &Expr,
    f: &Expr,
    put_in: bool,
    t: &str,
    bound: &Expr,
    other: &Expr,
) -> Result<Limit, MathError> {
    if put_in { substitute(kept, t, bound).map(Limit::Value) } else { Ok(ends::limit(f, t, bound, other)) }
}

/// What F's two ends say of a piece before anything is proven of it, which costs far less
/// than the proofs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Prospect {
    /// F is infinite at an end: proven continuous, the piece diverges.
    MayDiverge,
    /// Both ends have a value: proven continuous, the piece converges.
    Finite,
    /// No F, or an end that can't be read: the piece stays undecided.
    Hopeless,
}

pub(super) fn prospect(
    antiderivative: &Result<Verdict<Integrated>, MathError>,
    t: &str,
    lo: &Expr,
    hi: &Expr,
) -> Prospect {
    let Ok(Verdict::Found(found)) = antiderivative else { return Prospect::Hopeless };
    let antiderivative = &found.value.result;
    let unguarded = match antiderivative {
        Expr::Guarded(value, _) => value,
        other => other,
    };
    if jumps_in(unguarded, t) {
        return Prospect::Hopeless;
    }
    let rest = without_root_sums(unguarded);
    let kept = guards_without(antiderivative, t);
    let at = |bound: &Expr, other: &Expr| {
        let put_in = infinite_bound(bound).is_none() && defined_between(&rest, t, bound, bound);
        at_end(&kept, unguarded, put_in, t, bound, other)
    };
    match (at(lo, hi), at(hi, lo)) {
        (Ok(Limit::Infinite), _) | (_, Ok(Limit::Infinite)) => Prospect::MayDiverge,
        (Ok(Limit::Value(_)), Ok(Limit::Value(_))) => Prospect::Finite,
        (Ok(Limit::Value(_) | Limit::Unknown) | Err(_), Ok(Limit::Value(_) | Limit::Unknown) | Err(_)) => {
            Prospect::Hopeless
        }
    }
}

/// Whether `e` has a step function of t, or cases: it may jump where it has no condition that says so.
fn jumps_in(e: &Expr, t: &str) -> bool {
    matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign, u) if depends_on(u, t))
        || matches!(e, Expr::Piecewise { .. }) && depends_on(e, t)
        || children(e).into_iter().any(|c| jumps_in(c, t))
}

/// Whether every root sum in F is continuous in `t` from `lo` to `hi`: one over the
/// roots z of a polynomial with no real root there, t only inside ln(t − z) (how the
/// rational case writes them, `risch::rational::root_sum`). For a z that isn't real, t − z
/// never crosses ln's cut; for a real one outside [lo, hi] it keeps one sign, so the
/// imaginary part of the ln is one constant, which F(hi) − F(lo) cancels. Any other root
/// sum (logs of polynomials in ln t or eᵗ, over a tower) isn't shown continuous.
pub(super) fn root_sums_continuous(e: &Expr, t: &str, lo: &Expr, hi: &Expr) -> bool {
    let Expr::RootSum { poly, var: z, body } = e else {
        return children(e).into_iter().all(|c| root_sums_continuous(c, t, lo, hi));
    };
    let linear = Expr::bin(BinOp::Sub, var(t), Expr::Var(z.clone()));
    // the roots not in [lo, hi]: the same question as whether poly(t) ≠ 0 there
    let at_t = substitute(poly, z.as_str(), &var(t));
    at_t.is_ok_and(|p| enclose::holds_between(&[Condition::NonZero(p)], t, lo, hi))
        && !depends_on(&replace(body, &Expr::call(Func::Ln, linear), &Expr::int(0)), t)
}

/// `e` with every root sum 0.
pub(super) fn without_root_sums(e: &Expr) -> Expr {
    if matches!(e, Expr::RootSum { .. }) {
        return Expr::int(0);
    }
    let parts = children(e);
    if parts.is_empty() {
        return e.clone();
    }
    e.with_children(parts.into_iter().map(without_root_sums).collect())
}

/// `e` with each atan or asin of a constant at a textbook angle written as that multiple
/// of π.
pub(super) fn inverse_values(e: &Expr) -> Expr {
    let parts = children(e);
    if parts.is_empty() {
        return e.clone();
    }
    let e = e.with_children(parts.into_iter().map(inverse_values).collect());
    if let Expr::Call(inverse @ (Func::Atan | Func::Asin), v) = &e
        && free_vars(v).is_empty()
        && let Some(found) = angle(if *inverse == Func::Atan { Func::Tan } else { Func::Sin }, v)
    {
        return found;
    }
    e
}

/// atan(v) or asin(v) as r·π, where `isolate`'s table of textbook angles knows v: the u with
/// f(u) = v that undoing gives first is the inverse function's value + a whole number of
/// periods, taken at none. `None` when it stays an inverse function.
fn angle(f: Func, v: &Expr) -> Option<Expr> {
    let unknown = "u";
    let found = isolate(&Expr::call(f, var(unknown)), v, unknown).ok()??;
    let case = found.cases.first()?;
    let root = substitute(&case.root, found.integer.as_deref()?, &Expr::int(0)).ok()?;
    let root = simplify(&root).to_expr();
    let mut stack = vec![&root];
    while let Some(part) = stack.pop() {
        if matches!(part, Expr::Call(Func::Atan | Func::Asin, _)) {
            return None;
        }
        stack.extend(children(part));
    }
    Some(root)
}

/// Whether `e` has a value at every point, or at none: nothing in it with a variable that
/// must be defined (no division by x, root, log, …: Canon notes none) and no guard. A piece
/// with no variable (x/2 notes 2 ≠ 0) is the same at every point, so it can't make an
/// answer wrong on part of an interval.
pub(super) fn defined_everywhere(e: &Expr) -> bool {
    varying_pieces(e).is_some_and(|pieces| pieces.is_empty())
}

/// The pieces of `e` that have a variable (what must be defined at some points and not
/// others); `None` when `e` has no canonical form or is guarded.
fn varying_pieces(e: &Expr) -> Option<Vec<Piece>> {
    let mut pieces = std::collections::BTreeSet::new();
    let has_variables = |c: &Canon| c.to_expr().is_none_or(|e| !free_vars(&e).is_empty());
    let varies = |piece: &Piece| match piece {
        Piece::NonZero(c) | Piece::Defined(c) | Piece::Integer(c) | Piece::NotInteger(c) => has_variables(c),
        Piece::Holds(sides, _) => sides.iter().any(has_variables),
    };
    Canon::of_noting(e, &mut pieces)?;
    if matches!(e, Expr::Guarded(..)) {
        return None;
    }
    Some(pieces.into_iter().filter(|piece| varies(piece)).collect())
}

/// Whether every piece of `f` that has a variable holds at every `t` from `lo` to `hi`
/// (decision 5's "deciding [a, b] avoids the trouble", by the intervals of `enclose`).
pub(super) fn defined_between(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> bool {
    conditions_of(f).is_some_and(|conditions| {
        let zero = |need: ends::Need| need.zero_at(t, lo) || need.zero_at(t, hi);
        if conditions.iter().flat_map(ends::needs).any(zero) {
            return false;
        }
        let conditions: Vec<Condition> = conditions.into_iter().map(|c| completed_square(c, t)).collect();
        enclose::holds_between(&conditions, t, lo, hi)
    })
}

/// Whether every condition of `e` is one of `f`'s.
fn asks_no_more(e: &Expr, f: &Expr) -> bool {
    let (Some(asked), Some(proven)) = (conditions_of(e), conditions_of(f)) else { return false };
    let proven: Vec<ends::Need> = proven.iter().flat_map(ends::needs).collect();
    asked.iter().flat_map(ends::needs).all(|need| proven.iter().any(|known| known.same(&need)))
}

/// Whether `e` has a value all over the closed interval from `lo` to `hi` (`Some(true)`),
/// or only between its ends (`Some(false)`); `None` when neither is shown. A point that
/// breaks a piece is looked for first: most refusals end there.
fn continuity(e: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Option<bool> {
    if defined_everywhere(e) {
        return Some(true);
    }
    let conditions = conditions_of(e)?;
    if ends::broken(&conditions, t, lo, hi) {
        return None;
    }
    if defined_between(e, t, lo, hi) {
        return Some(true);
    }
    ends::inside(&conditions, t, lo, hi).then_some(false)
}

/// The pieces of `f` that have a variable, as conditions.
pub(super) fn conditions_of(f: &Expr) -> Option<Vec<Condition>> {
    varying_pieces(f)?.iter().map(condition_of).collect()
}

/// A comparison's quadratic sides written a·(t − m)² + k. The intervals take each t on its
/// own, so 2t − t² ≥ 0 isn't decided over [0, 2] (they give [−4, 4]); with t written once
/// it is, its ends included (what √(2t − t²) needs).
pub(super) fn completed_square(condition: Condition, t: &str) -> Condition {
    let Condition::Compare { sides, ops } = condition else { return condition };
    let square = |side: &Expr| -> Option<Expr> {
        let p = poly_in(side, t)?;
        let [_, b, a] = p.coeffs() else { return None };
        let m = (-b).checked_div(&a.checked_mul(&Rational::integer(2))?)?;
        let from_m = add(var(t), rational(-&m));
        Some(add(mul(rational(a.clone()), power_of(from_m, 2)), rational(p.eval(&m)?)))
    };
    let sides = sides.into_iter().map(|side| square(&side).unwrap_or(side)).collect();
    Condition::Compare { sides, ops }
}
