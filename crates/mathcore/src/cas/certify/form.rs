//! The function as the search reads it (`cas/certify.rs`): a polynomial's square-free
//! part, or a numerator over a denominator, with a derivative that has intervals.

use crate::cas::canon::Canon;
use crate::cas::poly::Poly;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Constant, Expr, Func, children, size};
use crate::lang::number::Number;

use super::{MAX_DEGREE, MAX_NODES, MAX_POLY_WORK};

/// The square-free part of `f` and its derivative, when `f` as written is a polynomial in
/// `var` (no division but by a number, so nothing it could be undefined at).
pub(super) fn square_free_part(f: &Expr, var: &str) -> Option<(Poly, Poly)> {
    degree_bound(f, var)?;
    let multiplied_out = Canon::of(f)?.expanded_on_top().ok()?;
    let p = Poly::of(&multiplied_out, &Canon::of(&Expr::var(var))?)?;
    if p.work() > MAX_POLY_WORK {
        return None;
    }
    let shared = p.gcd(&p.derivative()?)?;
    let p = p.exact_quotient(&shared)?.primitive()?.1;
    let slope = p.derivative()?;
    Some((p, slope))
}

/// The most `e`'s degree in `var` can be, when `e` as written is a polynomial in it (no
/// division but by a number, so nothing it could be undefined at) of at most `MAX_DEGREE`:
/// checked before anything is multiplied out.
pub(super) fn degree_bound(e: &Expr, var: &str) -> Option<usize> {
    let bound = match e {
        Expr::Num(Number::Exact(_)) => 0,
        Expr::Var(v) => (v.as_str() == var).then_some(1)?,
        Expr::Neg(a) => degree_bound(a, var)?,
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => degree_bound(a, var)?.max(degree_bound(b, var)?),
        Expr::Bin(BinOp::Mul, a, b) => degree_bound(a, var)? + degree_bound(b, var)?,
        Expr::Bin(BinOp::Div, a, b) => {
            let by_number = matches!(&**b, Expr::Num(Number::Exact(q)) if !q.is_zero());
            by_number.then(|| degree_bound(a, var))??
        }
        Expr::Bin(BinOp::Pow, a, b) => {
            let k = usize::try_from(whole_exponent(b)?).ok().filter(|&k| k <= MAX_DEGREE)?;
            degree_bound(a, var)? * k
        }
        Expr::Num(Number::Approx(_))
        | Expr::Const(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => return None,
    };
    (bound <= MAX_DEGREE).then_some(bound)
}

/// A whole number written as an exponent: `3`, `-2`.
fn whole_exponent(e: &Expr) -> Option<i64> {
    if let Expr::Neg(a) = e {
        whole_exponent(a)?.checked_neg()
    } else if let Expr::Num(Number::Exact(q)) = e {
        q.to_integer()?.to_i64()
    } else {
        None
    }
}

/// A quotient, (num, den). Boxed: the recursion below holds one per level.
type Quotient = Box<(Expr, Expr)>;

/// `e` as one quotient, (num, den): e = num/den wherever e has a value, and den isn't 0
/// there. Nothing is cancelled or dropped, so every part of `e` is still in one of the two.
/// Quotients inside a function stay as they are. `None` past `MAX_NODES`: a common
/// denominator writes parts twice, which nested sums of quotients would double at each level.
///
/// It only dispatches, and builds in other functions: a level's frame in a debug build holds
/// every temporary of its function (`derivatives.md`, "derivative's stack").
pub(super) fn fraction(e: &Expr) -> Option<Quotient> {
    match e {
        Expr::Neg(a) => fraction(a).map(negated),
        Expr::Bin(BinOp::Pow, a, b) => match whole_exponent(b) {
            Some(k) if k != 0 => raised(fraction(a)?, k),
            Some(_) | None => Some(over_one(e)),
        },
        Expr::Bin(op, a, b) => combined(*op, fraction(a)?, fraction(b)?),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Some(over_one(e)),
    }
}

/// A part that isn't a quotient of others: over 1, or `tan` and its like written as theirs.
#[inline(never)]
fn over_one(e: &Expr) -> Quotient {
    let one = || Expr::int(1);
    if let Expr::Call(f, u) = e {
        let of = |f: Func| Expr::Call(f, u.clone());
        if *f == Func::Tan {
            return Box::new((of(Func::Sin), of(Func::Cos)));
        } else if *f == Func::Cot {
            return Box::new((of(Func::Cos), of(Func::Sin)));
        } else if *f == Func::Sec {
            return Box::new((one(), of(Func::Cos)));
        } else if *f == Func::Csc {
            return Box::new((one(), of(Func::Sin)));
        }
    }
    Box::new((e.clone(), one()))
}

#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn negated(q: Quotient) -> Quotient {
    let (n, d) = *q;
    Box::new((Expr::Neg(Box::new(n)), d))
}

/// a·b, with a factor 1 left out.
fn times(a: Expr, b: Expr) -> Expr {
    if matches!(&a, Expr::Num(n) if n.is_int(1)) {
        b
    } else if matches!(&b, Expr::Num(n) if n.is_int(1)) {
        a
    } else {
        Expr::bin(BinOp::Mul, a, b)
    }
}

#[inline(never)]
fn bounded(num: Expr, den: Expr) -> Option<Quotient> {
    (size(&num) + size(&den) <= MAX_NODES).then(|| Box::new((num, den)))
}

/// a + b, a − b, a·b or a/b of two quotients.
#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn combined(op: BinOp, a: Quotient, b: Quotient) -> Option<Quotient> {
    let ((an, ad), (bn, bd)) = (*a, *b);
    match op {
        BinOp::Add | BinOp::Sub => {
            let num = Expr::bin(op, times(an, bd.clone()), times(bn, ad.clone()));
            bounded(num, times(ad, bd))
        }
        BinOp::Mul => bounded(times(an, bn), times(ad, bd)),
        // a/(c/d) has no value where d = 0, though a·d/c would: d stays in the denominator
        BinOp::Div => bounded(times(an, bd.clone()), times(times(ad, bn), bd)),
        BinOp::Pow => unreachable!("a power is raised, not combined"),
    }
}

/// (n/d)ᵏ for a whole k ≠ 0.
#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn raised(q: Quotient, k: i64) -> Option<Quotient> {
    let (n, d) = *q;
    let magnitude = k.unsigned_abs();
    let power = |x: Expr| {
        if magnitude == 1 || matches!(&x, Expr::Num(n) if n.is_int(1)) {
            x
        } else {
            let k = Expr::Num(Number::Exact(Rational::integer(magnitude.into())));
            Expr::bin(BinOp::Pow, x, k)
        }
    };
    if k > 0 {
        bounded(power(n), power(d))
    } else {
        // (n/d)^-k = d^k/n^k, with no value where d = 0 either
        let den = times(power(n), d.clone());
        bounded(power(d), den)
    }
}

/// `e^u` written `exp(u)`: the same function, enclosed with one series instead of three.
pub(super) fn with_exp(e: &Expr) -> Expr {
    if let Expr::Bin(BinOp::Pow, base, exponent) = e
        && matches!(**base, Expr::Const(Constant::E))
    {
        return Expr::Call(Func::Exp, Box::new(with_exp(exponent)));
    }
    let parts: Vec<Expr> = children(e).into_iter().map(with_exp).collect();
    if parts.is_empty() { e.clone() } else { e.with_children(parts) }
}

/// A derivative made enclosable: sign(u) written u/|u| (it has a value only where u isn't 0,
/// which is where it is one), and the guards taken off (where the function has no derivative
/// is what `smooth` and the intervals themselves check).
pub(super) fn with_sign(e: &Expr) -> Expr {
    if let Expr::Guarded(value, _) = e {
        return with_sign(value);
    }
    if let Expr::Call(Func::Sign, u) = e {
        let u = with_sign(u);
        return Expr::bin(BinOp::Div, u.clone(), Expr::Call(Func::Abs, Box::new(u)));
    }
    let parts: Vec<Expr> = children(e).into_iter().map(with_sign).collect();
    if parts.is_empty() { e.clone() } else { e.with_children(parts) }
}

/// `e` without the exponential factors that every one of its terms has: they are never 0, so
/// it has the same zeros where `e` has a value. A sum too big to take apart stays as it is.
pub(super) fn without_exp_factor(e: &Expr) -> Expr {
    let mut terms = Vec::new();
    if !terms_of(e, false, &mut terms) {
        return e.clone();
    }
    let mut shared: Option<Vec<&Expr>> = None;
    for (_, term) in &terms {
        let mut exps = Vec::new();
        exponentials(term, &mut exps);
        shared = Some(match shared {
            Some(before) => before.into_iter().filter(|x| exps.contains(x)).collect(),
            None => exps,
        });
    }
    let shared = shared.unwrap_or_default();
    if shared.is_empty() {
        return e.clone();
    }
    let mut sum: Option<Expr> = None;
    for (negative, term) in terms {
        let mut left: Vec<&Expr> = shared.clone();
        let mut rest = without_factors(term, &mut left);
        if negative {
            rest = Expr::Neg(Box::new(rest));
        }
        sum = Some(match sum {
            Some(before) => Expr::bin(BinOp::Add, before, rest),
            None => rest,
        });
    }
    sum.unwrap_or_else(|| e.clone())
}

/// The most terms a sum is taken apart into.
const MAX_TERMS: usize = 64;

/// `e`'s terms, each with whether it is taken off; `false` past `MAX_TERMS`.
fn terms_of<'a>(e: &'a Expr, negative: bool, terms: &mut Vec<(bool, &'a Expr)>) -> bool {
    match e {
        Expr::Bin(BinOp::Add, a, b) => terms_of(a, negative, terms) && terms_of(b, negative, terms),
        Expr::Bin(BinOp::Sub, a, b) => terms_of(a, negative, terms) && terms_of(b, !negative, terms),
        Expr::Neg(a) => terms_of(a, !negative, terms),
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
            terms.push((negative, e));
            terms.len() <= MAX_TERMS
        }
    }
}

/// The calls of `exp` a product has as factors (above the line).
fn exponentials<'a>(e: &'a Expr, found: &mut Vec<&'a Expr>) {
    if let Expr::Bin(BinOp::Mul, a, b) = e {
        exponentials(a, found);
        exponentials(b, found);
    } else if let Expr::Bin(BinOp::Div, a, _) = e {
        exponentials(a, found);
    } else if let Expr::Neg(a) = e {
        exponentials(a, found);
    } else if matches!(e, Expr::Call(Func::Exp, _)) {
        found.push(e);
    }
}

/// The product `e` with each of `left` taken out once (1 in its place).
fn without_factors(e: &Expr, left: &mut Vec<&Expr>) -> Expr {
    if let Expr::Bin(BinOp::Mul, a, b) = e {
        let a = without_factors(a, left);
        times(a, without_factors(b, left))
    } else if let Expr::Bin(BinOp::Div, a, b) = e {
        Expr::bin(BinOp::Div, without_factors(a, left), (**b).clone())
    } else if let Expr::Neg(a) = e {
        Expr::Neg(Box::new(without_factors(a, left)))
    } else if let Some(at) = left.iter().position(|x| *x == e) {
        left.remove(at);
        Expr::int(1)
    } else {
        e.clone()
    }
}
