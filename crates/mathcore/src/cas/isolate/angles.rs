//! The textbook angles, both ways (C4d): asin(1/2) = π/6 and sin(π/6) = 1/2, for undoing
//! sin, cos and tan exactly. Canon has neither yet; its `exact_value` could take this table.

use super::{div, exact, number, pi, pi_times};
use crate::cas::canon::Canon;
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{Expr, Func};

/// sin(r·π) at the textbook angles r in [0, 1/2]; the rest by sin(−a) = −sin(a).
fn sines() -> [(Rational, Expr); 5] {
    let q = |a: i128, b: i128| Rational::new(a, b).expect("a denominator isn't 0");
    let root_over = |m: i64, d: i64| div(Expr::call(Func::Sqrt, Expr::int(m)), Expr::int(d));
    [
        (Rational::ZERO, Expr::int(0)),
        (q(1, 6), number(q(1, 2))),
        (q(1, 4), root_over(2, 2)),
        (q(1, 3), root_over(3, 2)),
        (q(1, 2), Expr::int(1)),
    ]
}

/// tan(r·π) at the textbook angles r in [0, 1/2); the rest by tan(−a) = −tan(a).
fn tangents() -> [(Rational, Expr); 4] {
    let q = |a: i128, b: i128| Rational::new(a, b).expect("a denominator isn't 0");
    let sqrt3 = Expr::call(Func::Sqrt, Expr::int(3));
    [
        (Rational::ZERO, Expr::int(0)),
        (q(1, 6), div(sqrt3.clone(), Expr::int(3))),
        (q(1, 4), Expr::int(1)),
        (q(1, 3), sqrt3),
    ]
}

/// r in a table where the value is v or −v (then −r), by r ≥ 0.
fn angle_of(table: &[(Rational, Expr)], v: &Expr) -> Option<Rational> {
    let v = Canon::of(v)?;
    table.iter().find_map(|(r, value)| {
        if Canon::of(value)? == v {
            Some(r.clone())
        } else {
            (Canon::of(&Expr::negate(value.clone()))? == v).then(|| -r)
        }
    })
}

/// The value at r in a table, or at −r negated.
fn value_at(table: &[(Rational, Expr)], r: &Rational) -> Option<Expr> {
    let size = if r.signum() < 0 { -r } else { r.clone() };
    let (_, value) = table.iter().find(|(q, _)| *q == size)?;
    Some(if r.signum() < 0 { simplify(&Expr::negate(value.clone())).expr } else { value.clone() })
}

pub(super) fn sine_at(r: &Rational) -> Option<Expr> {
    value_at(&sines(), r)
}

/// cos(r·π) = sin((1/2 − |r|)·π), for |r| ≤ 1.
pub(super) fn cosine_at(r: &Rational) -> Option<Expr> {
    let size = if r.signum() < 0 { -r } else { r.clone() };
    if size > Rational::ONE {
        return None;
    }
    sine_at(&Rational::new(1, 2).expect("2 isn't 0").checked_sub(&size)?)
}

pub(super) fn tangent_at(r: &Rational) -> Option<Expr> {
    value_at(&tangents(), r)
}

/// r when t = r·π, r exact.
pub(super) fn multiple_of_pi(t: &Expr) -> Option<Rational> {
    exact(&div(t.clone(), pi()))
}

/// sin(t): a textbook value, or v when t is asin(v) (where asin(v) is defined, sin(asin(v))
/// = v), or else the call.
pub(super) fn sin_of(t: Expr) -> Expr {
    forward(t, Func::Sin, Func::Asin, sine_at)
}

pub(super) fn cos_of(t: Expr) -> Expr {
    forward(t, Func::Cos, Func::Acos, cosine_at)
}

pub(super) fn tan_of(t: Expr) -> Expr {
    forward(t, Func::Tan, Func::Atan, tangent_at)
}

/// f(t) for sin, cos or tan: v when t is its inverse at v, the textbook value at r·π, or
/// else the call.
fn forward(t: Expr, f: Func, inverse: Func, at: fn(&Rational) -> Option<Expr>) -> Expr {
    if let Expr::Call(g, v) = &t
        && *g == inverse
    {
        return (**v).clone();
    }
    multiple_of_pi(&t).and_then(|r| at(&r)).unwrap_or_else(|| Expr::call(f, t))
}

pub(super) fn asin_of(t: Expr) -> Expr {
    angle_of(&sines(), &t).map_or_else(|| Expr::call(Func::Asin, t), pi_times)
}

/// acos(v) = π/2 − asin(v).
pub(super) fn acos_of(t: Expr) -> Expr {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    match angle_of(&sines(), &t).and_then(|r| half.checked_sub(&r)) {
        Some(r) => pi_times(r),
        None => Expr::call(Func::Acos, t),
    }
}

pub(super) fn atan_of(t: Expr) -> Expr {
    angle_of(&tangents(), &t).map_or_else(|| Expr::call(Func::Atan, t), pi_times)
}
