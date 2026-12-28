//! Integrals to ±inf with no elementary antiderivative and a textbook value
//! (docs/design/cas/c3-integration.md, "Dirichlet and Fresnel"), each by a rule whose
//! conditions are all checked. From 0 to inf, for a number a ≠ 0:
//!
//! ```text
//! Dirichlet   ∫ sin(at)/t  = sign(a)·π/2                Gradshteyn & Ryzhik 3.721.1
//! Fresnel     ∫ sin(at²)   = sign(a)·√(π/(8|a|))        Gradshteyn & Ryzhik 3.691.1
//!             ∫ cos(at²)   = √(π/(8|a|))
//! ```
//!
//! All three integrands are even, so the integral from −inf to 0 is the same and over the
//! whole line twice it. A sum of such terms is the sum of their values, each converging.

use std::cmp::Ordering;

use super::definite::conditions_of;
use super::{add, depends_on, div, mul, rational, var};
use crate::cas::canon::Canon;
use crate::cas::enclose;
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, free_vars, infinite_bound, size};
use crate::lang::number::Number;

/// The largest integrand matched against the rules, in nodes, and the most terms of it.
const MAX_SIZE: usize = 100;
const MAX_TERMS: usize = 8;

/// ∫ f dt from lo to hi by one of the rules above; `None` when f, its bounds or a sign
/// isn't as a rule needs.
pub(super) fn classic(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let halves = halves(lo, hi)?;
    if size(f) > MAX_SIZE {
        return None;
    }
    // nothing but t ≠ 0 may be asked of t or of a letter: a single point changes no integral
    let at_a_point = |c: &Condition| matches!(c, Condition::NonZero(e) if *e == var(t));
    if !conditions_of(f)?.iter().all(at_a_point) {
        return None;
    }
    let terms = Canon::of(&simplify(f).expr)?.term_views();
    if terms.len() > MAX_TERMS {
        return None;
    }
    let mut total = Expr::int(0);
    for (c, factors) in terms {
        total = add(total, mul(Expr::Num(c), half_line(&factors, t)?));
    }
    let value = simplify(&mul(rational(halves), total)).to_expr();
    (!free_vars(&value).is_empty() || enclose::is_defined(&value)).then_some(value)
}

/// How many times the integral from 0 to inf the one from lo to hi is: ±1, or ±2 for the
/// whole line.
fn halves(lo: &Expr, hi: &Expr) -> Option<Rational> {
    let zero = |e: &Expr| matches!(e, Expr::Num(n) if n.is_int(0));
    // where a bound is: −1, 0 or 1
    let at = |e: &Expr| infinite_bound(e).or_else(|| zero(e).then_some(0));
    let (from, to) = (at(lo)?, at(hi)?);
    (from != to).then(|| Rational::integer(i128::from(to - from)))
}

/// ∫ from 0 to inf of one term, its constant factors included.
fn half_line(factors: &[(Canon, i64)], t: &str) -> Option<Expr> {
    let (mut wave, mut over_t, mut constant) = (None, false, Expr::int(1));
    for (factor, k) in factors {
        let base = factor.to_expr()?;
        if !depends_on(&base, t) {
            constant = mul(constant, super::power_of(base, *k));
        } else if base == var(t) && *k == -1 {
            over_t = true;
        } else {
            let (Expr::Call(func @ (Func::Sin | Func::Cos), u), 1) = (base, *k) else { return None };
            if wave.replace((func, u)).is_some() {
                return None;
            }
        }
    }
    let (func, u) = wave?;
    let pi = Expr::Const(Constant::Pi);
    let value = match (func, over_t) {
        (Func::Sin, true) => {
            let (sign, _) = coefficient(&u, t, 1)?;
            mul(Expr::int(sign), div(pi, Expr::int(2)))
        }
        (Func::Sin | Func::Cos, false) => {
            let (sign, magnitude) = coefficient(&u, t, 2)?;
            let under = div(pi, mul(Expr::int(8), magnitude));
            let root = Expr::call(Func::Sqrt, under);
            if func == Func::Sin { mul(Expr::int(sign), root) } else { root }
        }
        _ => return None,
    };
    Some(mul(constant, value))
}

/// The sign and size of a in u = a·tⁿ, a a number (no letters: its sign must be decided)
/// and not 0.
fn coefficient(u: &Expr, t: &str, n: i64) -> Option<(i64, Expr)> {
    let power = Expr::bin(BinOp::Pow, var(t), Expr::Num(Number::Exact(Rational::integer(i128::from(n)))));
    let a = simplify(&div(u.clone(), power)).expr;
    if !free_vars(&a).is_empty() {
        return None;
    }
    match Canon::of(&a)?.exact_sign().or_else(|| enclose::sign(&a))? {
        Ordering::Greater => Some((1, a)),
        Ordering::Less => Some((-1, simplify(&Expr::negate(a)).expr)),
        Ordering::Equal => None,
    }
}
