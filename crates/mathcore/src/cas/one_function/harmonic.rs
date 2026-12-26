//! a·sin(v) + b·cos(v) = d with numbers a, b, d (docs/design/cas/c4-solving.md, "What C4n
//! left"). With a > 0 (all three negated if not), R = √(a² + b²) and φ = atan(b/a):
//!
//! ```text
//! d² > R²                            no real solutions
//! d = a·sin(v₀) + b·cos(v₀)          v = v₀ or π − v₀ − 2φ     v₀ = 0, ±π/2, π
//! else                               sin(v + φ) = d/R, undone as C4d undoes it
//! ```
//!
//! The middle line is sin(x) + cos(x) = 1 as `0` and `π/2`, which the last would write
//! through φ. d² = R² is one family: d/R is exactly ±1 there.

use std::cmp::Ordering;

use crate::cas::isolate::{atan_of, isolate, multiple_of_pi, pi_times};
use crate::cas::one_function::angles::Coefficients;
use crate::cas::one_function::{InT, solved_in_t};
use crate::cas::simplify::{decided, simplify};
use crate::cas::solve::{Solutions, take_cases, unguarded};
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, free_vars};
use crate::lang::verdict::Stopped;

/// f = Σ e·sⁱ·cʲ = 0 solved when it is a·s + b·c = d.
pub(super) fn harmonic(
    f: &Coefficients,
    v: &Expr,
    x: &str,
    conditions: &[Condition],
) -> Stopped<Option<Solutions>> {
    if f.keys().any(|at| !matches!(at, (1, 0) | (0, 1) | (0, 0)))
        || f.values().any(|e| !free_vars(e).is_empty())
    {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (f.get(&(1, 0)), f.get(&(0, 1))) else { return Ok(None) };
    let Some(sign_a) = sign(a) else { return Ok(None) };
    if sign(b).is_none() {
        return Ok(None);
    }
    // a·s + b·c = 0: tan(v) = −b/a
    let Some(c) = f.get(&(0, 0)) else {
        let terms = vec![(1, a.clone()), (0, b.clone())];
        return solved_in_t(&InT::new(Expr::call(Func::Tan, v.clone()), x, terms), x, conditions);
    };
    // with a > 0: a·s + b·c = d
    let turned = |e: &Expr| {
        if sign_a == Ordering::Less { plain(Expr::negate(e.clone())) } else { e.clone() }
    };
    let (a, b, d) = (turned(a), turned(b), turned(&plain(Expr::negate(c.clone()))));
    let square = |e: &Expr| Expr::bin(BinOp::Pow, e.clone(), Expr::int(2));
    let r2 = plain(Expr::bin(BinOp::Add, square(&a), square(&b)));
    let gap = Expr::bin(BinOp::Sub, r2.clone(), square(&d));
    let Some(gap) = sign(&plain(gap)) else { return Ok(None) };
    if gap == Ordering::Less {
        let mut none = Solutions::none(x);
        none.not_real = true;
        return Ok(Some(none));
    }
    let phi = atan_of(plain(Expr::bin(BinOp::Div, b.clone(), a.clone())));
    if gap == Ordering::Greater
        && let Some((first, second)) = at_an_axis(&a, &b, &d, &phi)
    {
        return families(v, [first, second], x, conditions);
    }
    let ratio = if gap == Ordering::Equal {
        // d/R = ±1 exactly, however R is written
        Expr::int(if sign(&d) == Some(Ordering::Less) { -1 } else { 1 })
    } else {
        plain(Expr::bin(BinOp::Div, d, Expr::call(Func::Sqrt, r2)))
    };
    let shifted = Expr::call(Func::Sin, Expr::bin(BinOp::Add, v.clone(), phi));
    let Some(mut found) = isolate(&shifted, &ratio, x)? else { return Ok(None) };
    let mut solutions = Solutions::none(x);
    solutions.not_real = found.not_real;
    solutions.unlisted_non_real = found.unlisted_non_real;
    let mut checked = conditions.to_vec();
    checked.append(&mut found.guards);
    take_cases(found, x, &checked, &[], &mut solutions)?;
    Ok(Some(solutions))
}

/// v₀ and π − v₀ − 2φ, when d is a·sin(v₀) + b·cos(v₀) for a v₀ on an axis.
fn at_an_axis(a: &Expr, b: &Expr, d: &Expr, phi: &Expr) -> Option<(Expr, Expr)> {
    let half = Rational::new(1, 2)?;
    let minus_b = Expr::negate(b.clone());
    let minus_a = Expr::negate(a.clone());
    let axes = [(Rational::ZERO, b), (half.clone(), a), (Rational::ONE, &minus_b), (-&half, &minus_a)];
    let (at, _) = axes
        .into_iter()
        .find(|(_, value)| plain(Expr::bin(BinOp::Sub, d.clone(), (*value).clone())) == Expr::int(0))?;
    let other = Expr::bin(
        BinOp::Sub,
        pi_times(Rational::ONE.checked_sub(&at)?),
        Expr::bin(BinOp::Mul, Expr::int(2), phi.clone()),
    );
    let mut other = plain(other);
    // a fraction of π is brought into (−π, π]
    if let Some(mut r) = multiple_of_pi(&other) {
        let (one, two) = (Rational::ONE, Rational::integer(2));
        // φ is within π/2 of 0, so r is within 2 of it: at most two turns
        for _ in 0..2 {
            if r > one {
                r = r.checked_sub(&two)?;
            } else if r <= -&one {
                r = r.checked_add(&two)?;
            }
        }
        other = pi_times(r);
    }
    Some((pi_times(at), other))
}

/// x from v = value + 2πn, for each of `values`.
fn families(v: &Expr, values: [Expr; 2], x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let n = if x == "n" { "k" } else { "n" };
    let turn =
        Expr::bin(BinOp::Mul, Expr::bin(BinOp::Mul, Expr::int(2), Expr::Const(Constant::Pi)), Expr::var(n));
    let mut solutions = Solutions::none(x);
    for value in values {
        let at =
            if value == Expr::int(0) { turn.clone() } else { Expr::bin(BinOp::Add, value, turn.clone()) };
        let Some(mut found) = isolate(v, &at, x)? else { return Ok(None) };
        // a periodic v would need a second whole number
        if found.integer.is_some() {
            return Ok(None);
        }
        found.integer = Some(n.to_string());
        solutions.not_real |= found.not_real;
        solutions.unlisted_non_real |= found.unlisted_non_real;
        let mut checked = conditions.to_vec();
        checked.append(&mut found.guards);
        take_cases(found, x, &checked, &[], &mut solutions)?;
    }
    Ok(Some(solutions))
}

fn plain(e: Expr) -> Expr {
    unguarded(simplify(&e).expr).0
}

/// Whether the number `e` is below, at or above 0, when that's decided.
fn sign(e: &Expr) -> Option<Ordering> {
    let zero = || vec![e.clone(), Expr::int(0)];
    let is = |rel: Rel| decided(&Condition::Compare { sides: zero(), ops: vec![rel] });
    if is(Rel::Greater) == Some(true) {
        Some(Ordering::Greater)
    } else if is(Rel::Less) == Some(true) {
        Some(Ordering::Less)
    } else {
        (plain(e.clone()) == Expr::int(0)).then_some(Ordering::Equal)
    }
}
