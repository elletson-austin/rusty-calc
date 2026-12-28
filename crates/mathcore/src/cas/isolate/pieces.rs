//! Small pieces: expressions built and read by the steps of undoing.

use std::cmp::Ordering;

use super::{MAX_FOLDED, turned_over};
use crate::cas::canon::Canon;
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, size};
use crate::lang::number::Number;

/// ln(t), with ln(e^u) = u, and −ln(1/t) for a number below 1.
pub(super) fn ln_of(t: Expr) -> Expr {
    let (turned, t) = turned_over(t);
    if turned {
        return Expr::negate(Expr::call(Func::Ln, t));
    }
    let e = Expr::Const(Constant::E);
    if t == e {
        return Expr::int(1);
    }
    if let Expr::Bin(BinOp::Pow, base, u) = &t
        && **base == e
    {
        return (**u).clone();
    }
    if let Expr::Call(Func::Exp, u) = &t {
        return (**u).clone();
    }
    // ln(1/e^u) = −u
    if let Expr::Bin(BinOp::Div, one, under) = &t
        && **one == Expr::int(1)
    {
        if **under == e {
            return Expr::int(-1);
        }
        if let Expr::Bin(BinOp::Pow, base, u) = &**under
            && **base == e
        {
            return Expr::negate((**u).clone());
        }
    }
    Expr::call(Func::Ln, t)
}

/// e^t, with e^ln(u) = u and e^(−ln(u)) = 1/u (u > 0 where ln(u) is defined).
pub(super) fn exp_of(t: Expr) -> Expr {
    if let Expr::Call(Func::Ln | Func::Log, u) = &t {
        return (**u).clone();
    }
    if let Expr::Neg(inner) = &t
        && let Expr::Call(Func::Ln | Func::Log, u) = &**inner
    {
        return div(Expr::int(1), (**u).clone());
    }
    Expr::bin(BinOp::Pow, Expr::Const(Constant::E), t)
}

/// The exact number `e` is, if it is one.
pub(super) fn exact(e: &Expr) -> Option<Rational> {
    Canon::of(e)?.exact_number()
}

/// The sign of `e` when it's known exactly.
pub(super) fn sign(e: &Expr) -> Option<Ordering> {
    Canon::of(e)?.exact_sign()
}

/// An exact number as itself, (3 − 1)² is 4; anything else simplified when that's strictly
/// smaller, atan(1) − 2 + 2 is atan(1) (so the next step sees the call), while
/// (ln(5) − 1)/2 stays as it reads.
pub(super) fn fold(e: Expr) -> Expr {
    // past this size, working it out at every step costs too much (e^e^e^…, 99 high, took
    // tens of seconds); it's simplified once at the end (`solve.rs`)
    if size(&e) > MAX_FOLDED {
        return e;
    }
    if let Some(q) = exact(&e) {
        return number(q);
    }
    let simplified = simplify(&e).expr;
    if size(&simplified) < size(&e) { simplified } else { e }
}

pub(super) fn number(q: Rational) -> Expr {
    Expr::Num(Number::Exact(q))
}

pub(super) fn pi() -> Expr {
    Expr::Const(Constant::Pi)
}

/// r·π, simplified: `pi/6`, `-pi/2`, 0.
pub(crate) fn pi_times(r: Rational) -> Expr {
    simplify(&mul(number(r), pi())).expr
}

pub(super) fn compare(a: Expr, rel: Rel, b: Expr) -> Condition {
    Condition::Compare { sides: vec![a, b], ops: vec![rel] }
}

pub(super) fn between(lo: Expr, first: Rel, t: Expr, second: Rel, hi: Expr) -> Condition {
    Condition::Compare { sides: vec![lo, t, hi], ops: vec![first, second] }
}

pub(super) fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}

/// a − b; a + c for b = −c, so that no root reads `1 - -24^(1/3)`.
pub(super) fn sub(a: Expr, b: Expr) -> Expr {
    if let Expr::Neg(c) = b {
        return add(a, *c);
    }
    Expr::bin(BinOp::Sub, a, b)
}

pub(super) fn mul(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}

pub(super) fn div(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}
