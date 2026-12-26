//! Substitutions that make an integrand with roots a rational function of t
//! (docs/design/cas/c3-integration.md):
//!
//! ```text
//! roots of one Q = (av + b)/(cv + d), v = x or e^(rx)    t = Q^(1/n), n the roots' common index
//! an odd power of √(ax² + k), the rest in x² alone        t = x/√(ax² + k)
//! ∫ √((k − mx)/(k + mx))                                 = (k/|m|)·asin(|m|x/k) + √(k² − m²x²)/m
//! ```
//!
//! t is the root itself, so the answer holds wherever the integrand does.

use super::substitution::replace;
use super::trig_substitution::{Read, read};
use super::*;
use crate::cas::risch::rational::MAX_RATIONAL_DEGREE;

/// The largest common index of the roots.
const MAX_INDEX: i64 = 12;

/// The largest whole power rewritten: of t for a root, or of a part of the integrand.
const MAX_POWER: i64 = 24;

/// The largest integrand rewritten (`size`): it is simplified over one denominator.
const MAX_REWRITTEN: usize = 100;

/// ∫ e dx as ∫ `integrand` dt at t = `t` (of x).
pub(super) struct Rationalized {
    pub(super) integrand: Expr,
    /// The higher of the degrees of its numerator and denominator.
    pub(super) degree: usize,
    pub(super) t: Expr,
}

/// (u, p, whether it is `cbrt`) when e is u to a power p that isn't whole, u with x in it.
fn root<'a>(e: &'a Expr, x: &str) -> Option<(&'a Expr, Rational, bool)> {
    let found = match e {
        Expr::Call(Func::Sqrt, u) => (&**u, Rational::new(1, 2)?, false),
        Expr::Call(Func::Cbrt, u) => (&**u, Rational::new(1, 3)?, true),
        Expr::Bin(BinOp::Pow, u, p) => match &**p {
            Expr::Num(Number::Exact(p)) if !p.is_integer() => (&**u, p.clone(), false),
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
            | Expr::Guarded(..) => return None,
        },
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
        | Expr::Guarded(..) => return None,
    };
    depends_on(found.0, x).then_some(found)
}

/// The roots of `e`, outermost only (a root inside one isn't rewritten).
fn roots<'a>(e: &'a Expr, x: &str, found: &mut Vec<(&'a Expr, Rational, bool)>) {
    match root(e, x) {
        Some(r) => found.push(r),
        None => children(e).into_iter().for_each(|c| roots(c, x, found)),
    }
}

/// r when e is e^(rx).
fn rate(e: &Expr, x: &str) -> Option<Rational> {
    let u = match e {
        Expr::Bin(BinOp::Pow, b, u) if **b == Expr::Const(Constant::E) => u,
        Expr::Call(Func::Exp, u) => u,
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
        | Expr::Guarded(..) => return None,
    };
    linear(u, x).filter(|(_, c)| c.is_zero()).map(|(r, _)| r)
}

fn first_rate(e: &Expr, x: &str) -> Option<Rational> {
    rate(e, x).or_else(|| children(e).into_iter().find_map(|c| first_rate(c, x)))
}

/// `e` with `at` applied: `Some(found)` for a part it answers (`None` inside: it can't be
/// written), else the parts of + − × ÷ and whole powers. `None` where x would stay.
fn rewritten(e: &Expr, x: &str, at: &impl Fn(&Expr) -> Option<Option<Expr>>) -> Option<Expr> {
    if let Some(found) = at(e) {
        return found;
    }
    if !depends_on(e, x) {
        return Some(e.clone());
    }
    match e {
        Expr::Bin(BinOp::Pow, _, k) => {
            let Expr::Num(Number::Exact(k)) = &**k else { return None };
            let k = k.to_integer()?.to_i64()?;
            (k.unsigned_abs() <= MAX_POWER.unsigned_abs()).then_some(())?;
        }
        Expr::Neg(_) | Expr::Bin(..) => {}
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
        | Expr::Guarded(..) => return None,
    }
    let parts: Option<Vec<Expr>> = children(e).into_iter().map(|c| rewritten(c, x, at)).collect();
    Some(e.with_children(parts?))
}

/// The integrand in t, simplified, when it is a rational function of t within the bounds.
fn finished(integrand: Expr, t: Expr, name: &str) -> Option<Rationalized> {
    let integrand = simplify(&integrand).to_expr();
    let (top, bottom) = over_one_denominator(&Canon::of(&integrand)?)?;
    let degree_of = |c: Canon| poly_in(&c.to_expr()?, name)?.degree();
    let degree = degree_of(top)?.max(degree_of(bottom)?);
    (degree <= MAX_RATIONAL_DEGREE).then_some(Rationalized { integrand, degree, t })
}

/// t = Q^(1/n) for the roots' common Q, a quotient of two lines in x or in e^(rx).
pub(super) fn roots_of_a_quotient(e: &Expr, x: &str, name: &str) -> Option<Rationalized> {
    (size(e) <= MAX_REWRITTEN).then_some(())?;
    let mut found = Vec::new();
    roots(e, x, &mut found);
    let &(q, ..) = found.first()?;
    let canon = Canon::of(q)?;
    let mut index: i64 = 1;
    for (u, p, _) in &found {
        if Canon::of(u)? != canon {
            return None;
        }
        let below = Rational::from(p.denom().clone()).to_integer()?.to_i64()?;
        (below <= MAX_INDEX).then_some(())?;
        let common = (1..=below).rev().find(|d| below % d == 0 && index % d == 0)?;
        index = index.checked_mul(below / common)?;
        (index <= MAX_INDEX).then_some(())?;
    }
    // v = x, or e^(rx) when Q has one
    let r = first_rate(q, x);
    let v = Expr::var(name);
    let in_v = match &r {
        Some(r) => rewritten(q, x, &|part| rate(part, x).map(|k| whole_ratio(&k, r, &v)))?,
        None => replace(q, &var(x), &v),
    };
    let (top, bottom) = over_one_denominator(&Canon::of(&in_v)?)?;
    let line = |c: Canon| -> Option<(Rational, Rational)> {
        let p = poly_in(&c.to_expr()?, name)?;
        (p.degree()? <= 1).then_some(())?;
        let at = |k: usize| p.coeffs().get(k).cloned().unwrap_or(Rational::ZERO);
        Some((at(1), at(0)))
    };
    let ((a, b), (c, d)) = (line(top)?, line(bottom)?);
    let det = a.checked_mul(&d)?.checked_sub(&b.checked_mul(&c)?)?;
    (!det.is_zero()).then_some(())?;
    // Q = (av + b)/(cv + d), so v = (d·tⁿ − b)/(a − c·tⁿ)
    let t = Expr::var(name);
    let tn = power_of(t.clone(), index);
    let below = Expr::bin(BinOp::Sub, rational(a), mul(rational(c), tn.clone()));
    let value = div(Expr::bin(BinOp::Sub, mul(rational(d), tn), rational(b)), below.clone());
    let speed = mul(
        rational(det.checked_mul(&Rational::integer(i128::from(index)))?),
        power_of(t.clone(), index - 1),
    );
    let mut derivative = div(speed, power_of(below, 2));
    if let Some(r) = &r {
        // dx = dv/(r·v)
        derivative = div(derivative, mul(rational(r.clone()), value.clone()));
    }
    let at = |part: &Expr| -> Option<Option<Expr>> {
        if let Some((_, p, _)) = root(part, x) {
            let k =
                p.checked_mul(&Rational::integer(i128::from(index))).and_then(|k| k.to_integer()?.to_i64());
            return Some(
                k.filter(|k| k.unsigned_abs() <= MAX_POWER.unsigned_abs()).map(|k| power_of(t.clone(), k)),
            );
        }
        match &r {
            Some(r) => rate(part, x).map(|k| whole_ratio(&k, r, &value)),
            None => (*part == var(x)).then(|| Some(value.clone())),
        }
    };
    let integrand = mul(rewritten(e, x, &at)?, derivative);
    let back = if found.iter().all(|(.., cube)| *cube) && index == 3 {
        Expr::call(Func::Cbrt, q.clone())
    } else if index == 2 {
        Expr::call(Func::Sqrt, q.clone())
    } else {
        Expr::bin(BinOp::Pow, q.clone(), rational(Rational::new(1, i128::from(index))?))
    };
    finished(integrand, back, name)
}

/// v^(k/r), for a whole k/r.
fn whole_ratio(k: &Rational, r: &Rational, v: &Expr) -> Option<Expr> {
    let n = k.checked_div(r)?.to_integer()?.to_i64()?;
    (n.unsigned_abs() <= MAX_POWER.unsigned_abs()).then(|| power_of(v.clone(), n))
}

/// t = x/√Q for Q = ax² + k under an odd power, the other factors in x² alone: then
/// x² = kt²/(1 − at²), Q = k/(1 − at²) and dx/√Q = dt/(1 − at²).
pub(super) fn over_an_even_quadratic(factors: &[Factor], x: &str, name: &str) -> Option<Rationalized> {
    let Read { radicand, quadratic, half, scale, rest } = read(factors, x)?;
    let quadratic = quadratic?;
    let [k, b, a] = quadratic.coeffs() else { return None };
    (b.is_zero() && !k.is_zero()).then_some(())?;
    let t = Expr::var(name);
    let below = Expr::bin(BinOp::Sub, Expr::int(1), mul(rational(a.clone()), power_of(t.clone(), 2)));
    let square = div(mul(rational(k.clone()), power_of(t, 2)), below.clone());
    let at = |part: &Expr| -> Option<Option<Expr>> {
        let Expr::Bin(BinOp::Pow, base, n) = part else { return None };
        let Expr::Num(Number::Exact(n)) = &**n else { return None };
        if **base != var(x) {
            return None;
        }
        let half = n.to_integer()?.to_i64()?;
        let even = half % 2 == 0 && half.unsigned_abs() <= MAX_POWER.unsigned_abs();
        Some(even.then(|| power_of(square.clone(), half / 2)))
    };
    let mut integrand = div(power_of(div(rational(k.clone()), below.clone()), (half + 1) / 2), below);
    for (f, power) in rest {
        let whole = power_of(f, power);
        (size(&whole) <= MAX_REWRITTEN).then_some(())?;
        integrand = mul(integrand, rewritten(&whole, x, &at)?);
    }
    (size(&integrand) <= MAX_REWRITTEN).then_some(())?;
    if scale != Rational::ONE {
        integrand = mul(sqrt_of(scale), integrand);
    }
    let back = div(var(x), Expr::call(Func::Sqrt, radicand));
    finished(integrand, back, name)
}

/// ∫ √((k − mx)/(k + mx)) dx, k > 0, which the substitution would write through atan.
pub(super) fn root_of_opposite_lines(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let [(f, 1)] = factors else { return None };
    let (q, p, _) = root(f, x)?;
    (p == Rational::new(1, 2)?).then_some(())?;
    let (top, bottom) = over_one_denominator(&Canon::of(q)?)?;
    let (top, bottom) = (poly_in(&top.to_expr()?, x)?, poly_in(&bottom.to_expr()?, x)?);
    let ([b, a], [d, c]) = (top.coeffs(), bottom.coeffs()) else { return None };
    // the same k above and below, the slopes opposite
    let sign = Rational::integer(i128::from(d.signum()));
    let (k, m) = (d.checked_mul(&sign)?, c.checked_mul(&sign)?);
    (b.checked_mul(&sign)? == k && a.checked_mul(&sign)? == -&m && !k.is_zero()).then_some(())?;
    let size_of_m = if m.signum() < 0 { -&m } else { m.clone() };
    let line = mul(rational(size_of_m.checked_div(&k)?), var(x));
    let asin = Expr::call(Func::Asin, line);
    let square = mul(rational(m.checked_mul(&m)?), power_of(var(x), 2));
    let under = Expr::bin(BinOp::Sub, rational(k.checked_mul(&k)?), square);
    let front = k.checked_div(&size_of_m)?;
    let asin = if front == Rational::ONE { asin } else { mul(rational(front), asin) };
    let result = add(asin, divide(Expr::call(Func::Sqrt, under), &m));
    Some((result, Step::Table("sqrt((k - mx)/(k + mx))")))
}
