//! The exact definite integral (C3, decision 5; docs/design/cas/c3-integration.md): F(b) −
//! F(a) where f and F are sure to be continuous from a to b.

use super::{add, antiderivative_verdict, depends_on, mul, poly_in, power_of, rational, replace, var};
use crate::cas::calculus::substitute;
use crate::cas::canon::{Canon, Piece};
use crate::cas::enclose;
use crate::cas::isolate::isolate;
use crate::cas::simplify::{condition_of, simplify};
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Expr, Func, Var, children, free_vars};
use crate::lang::verdict::{CantTell, Verdict};

/// ∫ from lo to hi of f dt exactly, F(hi) − F(lo), where that's sure to be right (decision
/// 5): f and F are continuous from lo to hi. f either has no piece that must be defined
/// (so it's continuous on any [lo, hi]), or its pieces (1/(t − 2): t − 2 ≠ 0) all hold
/// over [lo, hi], bounds that are numbers (`enclose::holds_between`: by intervals, or by
/// Sturm's theorem for a rational function; ∫₁² 1/t = ln 2, where ∫₋₁¹ 1/t stays numeric).
/// The same for F's pieces (an atan(p/q) jumps where q = 0), and a root sum in F must be
/// one that can't jump (`root_sums_continuous`). And the answer must be defined everywhere
/// (∫₀¹ sin(x·t) dt = (1 − cos x)/x is right only for x ≠ 0, where the integral is 0 at
/// x = 0). Can't tell otherwise, and why (O9a, O9f A): the caller keeps the user's integral,
/// computed numerically. An atan or asin at a textbook angle is written out (atan(1) = π/4). Never
/// "none": a definite integral of a continuous function has a value, found or not.
#[must_use]
pub fn definite(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Verdict<Expr> {
    let not_continuous = |what: &str| {
        Verdict::CantTell(CantTell::outside_scope(format!(
            "{what} isn't shown continuous from {lo} to {hi}, so F(b) − F(a) may not be the integral"
        )))
    };
    if let Err(e) = Var::new(t) {
        return Verdict::CantTell(CantTell::outside_scope(e.message));
    }
    if !defined_everywhere(f) && !defined_between(f, t, lo, hi) {
        return not_continuous("the integrand");
    }
    let antiderivative = match antiderivative_verdict(f, t) {
        Ok(Verdict::Found(found)) => found.value.result,
        Ok(Verdict::None(proof)) => {
            return Verdict::CantTell(CantTell::outside_scope(format!(
                "{proof}, so no F(b) − F(a): the value is a number with no elementary form found"
            )));
        }
        Ok(Verdict::CantTell(why)) => return Verdict::CantTell(why),
        Err(e) => return Verdict::CantTell(CantTell::outside_scope(e.message)),
    };
    // F's root sums are judged on their own (their ln(t − z) has no value to a real z above t)
    // the guard on F is f's own, checked above
    let unguarded = match &antiderivative {
        Expr::Guarded(value, _) => value,
        other => other,
    };
    let rest = without_root_sums(unguarded);
    if !defined_everywhere(&rest) && !defined_between(&rest, t, lo, hi) {
        return not_continuous("the antiderivative");
    }
    if !root_sums_continuous(&antiderivative, t, lo, hi) {
        return not_continuous("a root sum in the antiderivative");
    }
    let at = |bound: &Expr| substitute(&antiderivative, t, bound);
    let (at_hi, at_lo) = match (at(hi), at(lo)) {
        (Ok(at_hi), Ok(at_lo)) => (at_hi, at_lo),
        (Err(e), _) | (_, Err(e)) => return Verdict::CantTell(CantTell::outside_scope(e.message)),
    };
    let exact = simplify(&Expr::bin(BinOp::Sub, at_hi, at_lo)).to_expr();
    let written = inverse_values(&exact);
    let exact = if written == exact { exact } else { simplify(&written).to_expr() };
    if defined_everywhere(&exact) {
        Verdict::exact(exact)
    } else {
        Verdict::CantTell(CantTell::outside_scope(format!(
            "F(b) − F(a) = {exact} holds only where it is defined, and the integral may differ elsewhere"
        )))
    }
}

/// Whether every root sum in F is continuous in `t` from `lo` to `hi`: one over the
/// roots z of a polynomial with no real root there, t only inside ln(t − z) (how the
/// rational case writes them, `risch::rational::root_sum`). For a z that isn't real, t − z
/// never crosses ln's cut; for a real one outside [lo, hi] it keeps one sign, so the
/// imaginary part of the ln is one constant, which F(hi) − F(lo) cancels. Any other root
/// sum (logs of polynomials in ln t or eᵗ, over a tower) isn't shown continuous.
fn root_sums_continuous(e: &Expr, t: &str, lo: &Expr, hi: &Expr) -> bool {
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
fn without_root_sums(e: &Expr) -> Expr {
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
fn inverse_values(e: &Expr) -> Expr {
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
fn defined_everywhere(e: &Expr) -> bool {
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
fn defined_between(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> bool {
    let Some(pieces) = varying_pieces(f) else { return false };
    let conditions: Option<Vec<Condition>> = pieces.iter().map(condition_of).collect();
    conditions.is_some_and(|conditions| {
        let conditions: Vec<Condition> = conditions.into_iter().map(|c| completed_square(c, t)).collect();
        enclose::holds_between(&conditions, t, lo, hi)
    })
}

/// A comparison's quadratic sides written a·(t − m)² + k. The intervals take each t on its
/// own, so 2t − t² ≥ 0 isn't decided over [0, 2] (they give [−4, 4]); with t written once
/// it is, its ends included (what √(2t − t²) needs).
fn completed_square(condition: Condition, t: &str) -> Condition {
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
