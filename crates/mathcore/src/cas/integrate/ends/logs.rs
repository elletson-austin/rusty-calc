//! Logarithms that cancel at an end: t·ln(1 − t) − ln|t − 1| is (t − 1)·ln|1 − t|, which
//! goes to 0 though each term is infinite.

use super::{End, Limit, by_terms, is_zero, lead, sign, smooth, tidy};
use crate::lang::expr::{BinOp, Expr, Func, free_vars};

/// The most terms read.
const MAX_TERMS: usize = 32;

/// A term A·ln(u), u a zero of order n at the end: |u| is like a·xⁿ.
struct Log {
    times: Expr,
    order: Expr,
    a: Expr,
}

/// The limit of F = Σ Aᵢ·ln uᵢ + R, where ln uᵢ = nᵢ ln x + ln aᵢ + o(1), the Aᵢ have
/// derivatives at the end and Σ nᵢAᵢ is 0 there: it is then smaller than x·ln x, and F goes
/// to Σ Aᵢ(s)·ln aᵢ + lim R.
pub(super) fn limit(f: &Expr, end: &End) -> Option<Expr> {
    let mut terms = Vec::new();
    split(&tidy(crate::cas::canon::expand(f).ok()?), false, &mut terms)?;
    let (mut logs, mut rest) = (Vec::new(), Expr::int(0));
    for term in terms {
        match log_term(&term, end) {
            Some(log) => logs.push(log),
            None => rest = Expr::bin(BinOp::Add, rest, term),
        }
    }
    if logs.is_empty() {
        return None;
    }
    let mut total = Expr::int(0);
    for log in &logs {
        let part = Expr::bin(BinOp::Mul, log.order.clone(), log.times.clone());
        total = Expr::bin(BinOp::Add, total, part);
    }
    // Σ nᵢAᵢ has derivatives at the end as each Aᵢ does, so 0 there is O(x)
    if !is_zero(&end.value(&total)?) {
        return None;
    }
    let Limit::Value(mut value) = by_terms(&rest, end) else { return None };
    for log in logs {
        let ln_a = Expr::call(Func::Ln, log.a);
        let part = Expr::bin(BinOp::Mul, end.value(&log.times)?, ln_a);
        value = Expr::bin(BinOp::Add, value, part);
    }
    Some(tidy(value))
}

/// `e` as a sum of terms.
pub(super) fn split(e: &Expr, minus: bool, out: &mut Vec<Expr>) -> Option<()> {
    match e {
        Expr::Bin(BinOp::Add, a, b) => {
            split(a, minus, out)?;
            split(b, minus, out)
        }
        Expr::Bin(BinOp::Sub, a, b) => {
            split(a, minus, out)?;
            split(b, !minus, out)
        }
        Expr::Neg(a) => split(a, !minus, out),
        other => (out.len() < MAX_TERMS).then(|| {
            out.push(if minus { Expr::negate(other.clone()) } else { other.clone() });
        }),
    }
}

/// `term` as A·ln(u), when it has one logarithm as a factor, its argument 0 at the end.
fn log_term(term: &Expr, end: &End) -> Option<Log> {
    let mut found = None;
    let times = without_log(term, end, &mut found)?;
    let (order, a) = found?;
    let range = end.range(super::NEAR)?;
    // A needs a value and a derivative up to the end
    end.has_value(&times, &range)?;
    end.has_value(&super::derivative(&times, end.t)?, &range)?;
    Some(Log { times, order, a })
}

/// `e` with its logarithm of a zero replaced by 1, noting that zero's order and size in
/// `found`. Only factors and numerators are looked in; `None` on a second logarithm.
fn without_log(e: &Expr, end: &End, found: &mut Option<(Expr, Expr)>) -> Option<Expr> {
    match e {
        Expr::Neg(a) => Some(Expr::negate(without_log(a, end, found)?)),
        Expr::Bin(BinOp::Mul, a, b) => {
            let a = without_log(a, end, found)?;
            Some(Expr::bin(BinOp::Mul, a, without_log(b, end, found)?))
        }
        Expr::Bin(BinOp::Div, a, b) if !free_vars(b).contains(end.t) => {
            Some(Expr::bin(BinOp::Div, without_log(a, end, found)?, (**b).clone()))
        }
        Expr::Call(Func::Ln | Func::Log, u) => {
            let inside = match &**u {
                Expr::Call(Func::Abs, v) => v,
                other => other,
            };
            let zero = smooth(inside, end).or_else(|| lead(inside, end, 0));
            match zero {
                Some(zero) if zero.p.signum() > 0 && zero.k.is_zero() && zero.l.is_zero() => {
                    if found.is_some() || sign(&zero.c).is_none_or(|s| s.is_eq()) {
                        return None;
                    }
                    let a = tidy(Expr::call(Func::Abs, zero.c));
                    *found = Some((Expr::Num(crate::lang::number::Number::Exact(zero.p)), a));
                    Some(Expr::int(1))
                }
                Some(_) | None => Some(e.clone()),
            }
        }
        other => Some(other.clone()),
    }
}
