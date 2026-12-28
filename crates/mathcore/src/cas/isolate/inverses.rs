//! The periodic families and the functions undone by an inverse (C4d).

use super::steps::Needs;
use super::undoing::{Inverse, Wave};
use super::{
    acos_of, add, asin_of, atan_of, between, compare, cos_of, cosine_at, div, exact, fold, mul,
    multiple_of_pi, pi, pi_times, sin_of, sine_at, sub, tan_of, tangent_at,
};
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{Condition, Expr, Func, Rel};

/// The families where `wave`(u) = t: offset + period·n. sin and cos need −1 ≤ t ≤ 1; at
/// t = ±1 and 0 their two families are one.
pub(super) fn periodic(wave: Wave, t: Expr, n: &str, needs: &mut Needs) -> Vec<Expr> {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    if let Wave::Sin | Wave::Cos = wave {
        needs.need_real(between(Expr::int(-1), Rel::LessEq, t.clone(), Rel::LessEq, Expr::int(1)));
        if needs.fails {
            return Vec::new();
        }
    }
    let value = exact(&t);
    let is = |k: i128| value.as_ref() == Some(&Rational::integer(k));
    match wave {
        Wave::Sin if is(1) => vec![family(pi_times(half), 2, n)],
        Wave::Sin if is(-1) => vec![family(pi_times(-&half), 2, n)],
        Wave::Sin if is(0) => vec![family(Expr::int(0), 1, n)],
        Wave::Sin => {
            let a = asin_of(t);
            vec![family(a.clone(), 2, n), family(sub(pi(), a), 2, n)]
        }
        Wave::Cos if is(1) => vec![family(Expr::int(0), 2, n)],
        Wave::Cos if is(-1) => vec![family(pi(), 2, n)],
        Wave::Cos if is(0) => vec![family(pi_times(half), 1, n)],
        Wave::Cos => {
            let a = acos_of(t);
            vec![family(Expr::negate(a.clone()), 2, n), family(a, 2, n)]
        }
        Wave::Tan => vec![family(atan_of(t), 1, n)],
        Wave::Cot if is(0) => vec![family(pi_times(half), 1, n)],
        Wave::Cot => {
            needs.need(Condition::NonZero(t.clone()));
            vec![family(atan_of(fold(div(Expr::int(1), t))), 1, n)]
        }
    }
}

/// offset + period·π·n, simplified.
pub(super) fn family(offset: Expr, period: i64, n: &str) -> Expr {
    let offset = simplify(&offset).expr;
    let step = simplify(&mul(mul(Expr::int(period), pi()), Expr::var(n))).expr;
    if offset == Expr::int(0) { step } else { add(offset, step) }
}

/// An inverse undone, where t is in the range of `f`.
pub(super) fn inverse(f: Inverse, t: Expr, needs: &mut Needs) -> Vec<(Expr, Vec<Condition>)> {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    let (zero, half_pi, minus_half_pi) = (Expr::int(0), pi_times(half.clone()), pi_times(-&half));
    let one = |e: Expr| vec![(e, Vec::new())];
    let call = |f: Func, t: Expr| Expr::call(f, t);
    let reciprocal = |v: Option<Expr>, f: Func, t: Expr| match v {
        Some(v) => div(Expr::int(1), v),
        None => call(f, t),
    };
    match f {
        Inverse::Asin => {
            needs.need(between(minus_half_pi, Rel::LessEq, t.clone(), Rel::LessEq, half_pi));
            one(sin_of(t))
        }
        Inverse::Acos => {
            needs.need(between(zero, Rel::LessEq, t.clone(), Rel::LessEq, pi()));
            one(cos_of(t))
        }
        Inverse::Atan => {
            needs.need(between(minus_half_pi, Rel::Less, t.clone(), Rel::Less, half_pi));
            one(tan_of(t))
        }
        Inverse::Acot => {
            needs.need(between(zero, Rel::Less, t.clone(), Rel::Less, pi()));
            // cot(t) = tan(π/2 − t)
            let value = multiple_of_pi(&t).and_then(|r| tangent_at(&half.checked_sub(&r)?));
            one(value.unwrap_or_else(|| call(Func::Cot, t)))
        }
        Inverse::Asec => {
            needs.need(between(zero, Rel::LessEq, t.clone(), Rel::LessEq, pi()));
            needs.need(Condition::NonZero(sub(t.clone(), half_pi)));
            let value = multiple_of_pi(&t).and_then(|r| cosine_at(&r));
            one(reciprocal(value, Func::Sec, t))
        }
        Inverse::Acsc => {
            needs.need(between(minus_half_pi, Rel::LessEq, t.clone(), Rel::LessEq, half_pi));
            needs.need(Condition::NonZero(t.clone()));
            let value = multiple_of_pi(&t).and_then(|r| sine_at(&r));
            one(reciprocal(value, Func::Csc, t))
        }
        Inverse::Sinh => one(call(Func::Asinh, t)),
        Inverse::Asinh => one(call(Func::Sinh, t)),
        Inverse::Atanh => one(call(Func::Tanh, t)),
        Inverse::Acosh => {
            needs.need(compare(t.clone(), Rel::GreaterEq, zero));
            one(call(Func::Cosh, t))
        }
        Inverse::Tanh => {
            needs.need_real(between(Expr::int(-1), Rel::Less, t.clone(), Rel::Less, Expr::int(1)));
            one(call(Func::Atanh, t))
        }
        Inverse::Cosh => {
            needs.need_real(compare(t.clone(), Rel::GreaterEq, Expr::int(1)));
            if exact(&t) == Some(Rational::ONE) {
                return one(zero);
            }
            let a = call(Func::Acosh, t);
            vec![(Expr::negate(a.clone()), Vec::new()), (a, Vec::new())]
        }
    }
}
