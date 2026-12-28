//! Whether a slowly fading oscillation's integral to ±∞ is proven to converge, by
//! Dirichlet's test (analysis.md, "Slow tails").
//!
//! f = g·sin φ or g·cos φ, and beyond some point φ′ keeps one sign, φ has no finite limit,
//! and h = g/φ′ is monotone and tends to 0. Then ∫ f = ±∫ h(t(φ))·sin φ dφ (or cos)
//! converges. A sum of such terms converges when each does. f must also have a value at
//! every point from where the integral is taken up: the test says nothing of a pole on
//! the way.

use super::infinity::{self, eventually_positive};
use super::{Limit, derivative, inside, is_zero, tidy};
use crate::cas::calculus::substitute;
use crate::cas::canon::expand;
use crate::cas::integrate::definite::conditions_of;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Constant, Expr, Func, children, free_vars, size};
use crate::lang::number::Number;

/// The largest integrand read, in nodes, and the most terms of it.
const MAX_SIZE: usize = 200;
const MAX_TERMS: usize = 32;

/// Whether ∫ f dt, from `from` to toward·∞ (toward is ±1), is proven to converge. `false`
/// says nothing: not every convergent integral is of this shape.
#[must_use]
pub(crate) fn fades(f: &Expr, t: &str, from: &Rational, toward: i64) -> bool {
    if size(f) > MAX_SIZE {
        return false;
    }
    // towards −∞ is towards ∞ in −t
    let (f, from) = if toward < 0 {
        let Ok(mirrored) = substitute(f, t, &Expr::negate(Expr::var(t))) else { return false };
        (mirrored, -from)
    } else {
        (f.clone(), from.clone())
    };
    let Some(start) = from.floor().and_then(|n| Rational::of(n, 1_i64.into())) else { return false };
    let Some(conditions) = conditions_of(&f) else { return false };
    let start = Expr::Num(Number::Exact(start));
    if !inside(&conditions, t, &start, &Expr::Const(Constant::Inf)) {
        return false;
    }
    let mut left = MAX_TERMS;
    every_term(&f, t, &mut left)
}

/// Whether each term of the sum `f` is proven. A term that isn't of the shape as written is
/// tried multiplied out.
fn every_term(f: &Expr, t: &str, left: &mut usize) -> bool {
    match f {
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => every_term(a, t, left) && every_term(b, t, left),
        Expr::Neg(a) => every_term(a, t, left),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            let Some(rest) = left.checked_sub(1) else { return false };
            *left = rest;
            if one_term(f, t) {
                return true;
            }
            match expand(f) {
                Ok(wide) if matches!(wide, Expr::Bin(BinOp::Add | BinOp::Sub, ..)) && wide != *f => {
                    every_term(&wide, t, left)
                }
                Ok(_) | Err(_) => false,
            }
        }
    }
}

/// Whether f is g·sin φ or g·cos φ passing the test, for some factor sin φ or cos φ of it.
fn one_term(f: &Expr, t: &str) -> bool {
    waves(f, t).into_iter().any(|(g, phi)| dirichlet(&g, &phi, t))
}

/// Each factor sin φ or cos φ of the product `f` with t in φ, as (f without it, φ).
fn waves(f: &Expr, t: &str) -> Vec<(Expr, Expr)> {
    match f {
        Expr::Call(Func::Sin | Func::Cos, u) if free_vars(u).contains(t) => {
            vec![(Expr::int(1), (**u).clone())]
        }
        Expr::Neg(a) => waves(a, t),
        Expr::Bin(op @ (BinOp::Mul | BinOp::Div), a, b) => {
            let mut found: Vec<(Expr, Expr)> =
                waves(a, t).into_iter().map(|(g, phi)| (Expr::bin(*op, g, (**b).clone()), phi)).collect();
            // a wave that is divided by isn't a factor
            if *op == BinOp::Mul {
                found.extend(waves(b, t).into_iter().map(|(g, phi)| (Expr::bin(*op, (**a).clone(), g), phi)));
            }
            found
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Vec::new(),
    }
}

/// `e` with each |u| written u or −u, where u keeps one sign far out: the test is only
/// about what f does there, and |u| has no derivative to read.
fn without_abs(e: &Expr, t: &str) -> Expr {
    let parts = children(e);
    if parts.is_empty() {
        return e.clone();
    }
    let e = e.with_children(parts.into_iter().map(|part| without_abs(part, t)).collect());
    let Expr::Call(Func::Abs, u) = &e else { return e };
    match sign_far_out(u, t) {
        Some(true) => (**u).clone(),
        Some(false) => Expr::negate((**u).clone()),
        None => e,
    }
}

/// The value of a guarded one: its guards are `f`'s own, which hold all the way out.
fn unguarded(e: Expr) -> Expr {
    match e {
        Expr::Guarded(value, _) => *value,
        other => other,
    }
}

/// The sign `e` keeps beyond some point, `true` for above 0, when it is shown to have one.
/// Products, quotients, powers, roots and exponentials are read factor by factor: `inside`
/// can't show a whole that goes to 0 (−1/t² is −u², 0 at u = 0) off 0, but can each of its
/// factors (−1, t and t).
fn sign_far_out(e: &Expr, t: &str) -> Option<bool> {
    match e {
        Expr::Neg(a) => sign_far_out(a, t).map(|up| !up),
        Expr::Bin(BinOp::Mul | BinOp::Div, a, b) => Some(sign_far_out(a, t)? == sign_far_out(b, t)?),
        Expr::Bin(BinOp::Pow, a, n) => match &**n {
            Expr::Num(Number::Exact(n)) if n.is_integer() => {
                let up = sign_far_out(a, t)?;
                Some(up || n.to_integer().is_some_and(|n| n.is_even()))
            }
            // e^u, and any power of what is above 0
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Neg(_)
            | Expr::Bin(..)
            | Expr::Call(..)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => {
                (matches!(**a, Expr::Const(Constant::E)) || sign_far_out(a, t)?).then_some(true)
            }
        },
        Expr::Call(Func::Exp, _) => Some(true),
        Expr::Call(Func::Sqrt, a) => sign_far_out(a, t)?.then_some(true),
        Expr::Call(Func::Cbrt, a) => sign_far_out(a, t),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            if eventually_positive(e, t) {
                Some(true)
            } else {
                eventually_positive(&Expr::negate(e.clone()), t).then_some(false)
            }
        }
    }
}

/// Dirichlet's test for g·sin φ, t → ∞.
fn dirichlet(g: &Expr, phi: &Expr, t: &str) -> bool {
    let (g, phi) = (&without_abs(g, t), &without_abs(phi, t));
    let Some(rate) = derivative(phi, t).map(tidy) else { return false };
    let rate = unguarded(rate);
    let signed = |d: &Expr| sign_far_out(d, t).is_some();
    if !signed(&rate) || !matches!(infinity::limit(phi, t, 1), Limit::Infinite) {
        return false;
    }
    let h = unguarded(tidy(Expr::bin(BinOp::Div, g.clone(), rate)));
    if !matches!(infinity::limit(&h, t, 1), Limit::Value(to) if is_zero(&to)) {
        return false;
    }
    derivative(&h, t).map(tidy).is_some_and(|slope| signed(&unguarded(slope)))
}
