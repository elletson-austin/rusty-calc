//! A linear u times roots of it, integrated as one power; and a polynomial times a
//! fractional power of a linear u, by the substitution t = u.

use super::*;
use crate::cas::canon::{Canon, expand};
use crate::cas::identities::radicand;

/// The largest degree of the polynomial `linear_root` rewrites in u.
const MAX_ROOT_DEGREE: usize = 24;

/// A root or a fractional power f = √q·uʳ, as (u, r, q): √u is (u, 1/2, 1), and √(c·vⁿ)
/// for an odd n (however it's written: `-1/(3x - 2)`) is read by `odd_power`.
fn rooted(f: &Expr) -> Option<(Expr, Rational, Rational)> {
    // multiplied out, so that -3*(x + 1) is read as ax + b
    let plain = |u: &Expr, r: Rational| Some((expand(u).ok()?, r, Rational::ONE));
    if let Some(u) = radicand(f) {
        return odd_power(u).or_else(|| plain(u, Rational::new(1, 2)?));
    }
    if let Expr::Call(Func::Cbrt, u) = f {
        return plain(u, Rational::new(1, 3)?);
    }
    if let Expr::Bin(BinOp::Pow, u, r) = f
        && let Expr::Num(Number::Exact(r)) = &**r
        && !r.is_integer()
    {
        return plain(u, r.clone());
    }
    None
}

/// (u, n/2, q) with √q·u^(n/2) the root, when what's under it is c·vⁿ for an odd n: for
/// n = ±1, u = c^(±1)·v and q = 1; else u = ±v and q = |c|. Where either has a value,
/// u ≥ 0, they're equal.
fn odd_power(u: &Expr) -> Option<(Expr, Rational, Rational)> {
    // vⁿ as written: v stays as it is, (2x + 1)³ and not 8·(x + 1/2)³
    if let Expr::Bin(BinOp::Pow, v, n) = u
        && let Expr::Num(Number::Exact(n)) = &**n
        && n.is_integer()
    {
        let half = n.checked_mul(&Rational::new(1, 2)?)?;
        return (!half.is_integer()).then(|| Some((expand(v).ok()?, half, Rational::ONE)))?;
    }
    let views = Canon::of(u)?.term_views();
    let [(Number::Exact(c), factors)] = &views[..] else { return None };
    let [(v, n)] = &factors[..] else { return None };
    if n % 2 == 0 {
        return None;
    }
    let (s, q) = if n.unsigned_abs() == 1 {
        (if *n == 1 { c.clone() } else { c.recip()? }, Rational::ONE)
    } else if c.signum() < 0 {
        (Rational::integer(-1), -c)
    } else {
        (Rational::ONE, c.clone())
    };
    // multiplied out, so that it's read as ax + b
    let base = expand(&mul(rational(s), v.to_expr()?)).ok()?;
    Some((base, Rational::new(i128::from(*n), 2)?, q))
}

/// k·√q·e.
fn scaled(e: Expr, k: Rational, q: Rational) -> Expr {
    let e = if k == Rational::ONE { e } else { mul(rational(k), e) };
    if q == Rational::ONE { e } else { mul(sqrt_of(q), e) }
}

/// c, when f = c·u for u = ax + b: 2x + 1 is printed as it is under a root, but is
/// 2·(x + 1/2) as a factor.
fn multiple_of(f: &Expr, (a, b): &(Rational, Rational), x: &str) -> Option<Rational> {
    let (a2, b2) = linear(f, x)?;
    let c = a2.checked_div(a)?;
    (b.checked_mul(&c)? == b2).then_some(c)
}

/// u·√u, x/∛x, …: a linear u times roots of it is one power of u (simplify writes √(x³)
/// as x·√x, c5-trig-identities.md). A factor outside the roots may be a multiple of u:
/// 2x + 1 is printed there as it is, but is 2·(x + 1/2) as a factor.
pub(super) fn one_base(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    // square and cube roots: other powers are `linear_root`'s
    let root =
        |f: &Expr| rooted(f).filter(|_| radicand(f).is_some() || matches!(f, Expr::Call(Func::Cbrt, _)));
    let (u, ..) = factors.iter().find_map(|(f, _)| root(f))?;
    if factors.len() < 2 {
        return None;
    }
    let (a, b) = linear(&u, x)?;
    let line = (a.clone(), b);
    let (mut r, mut constant, mut under) = (Rational::ZERO, Rational::ONE, Rational::ONE);
    for (f, k) in factors {
        let power = match root(f) {
            Some((base, power, front)) if base == u => {
                under = under.checked_mul(&front.pow(i32::try_from(*k).ok()?)?)?;
                power
            }
            Some(_) => return None,
            None => {
                let c = multiple_of(f, &line, x)?;
                constant = constant.checked_mul(&c.pow(i32::try_from(*k).ok()?)?)?;
                Rational::ONE
            }
        };
        r = r.checked_add(&power.checked_mul(&Rational::integer(i128::from(*k)))?)?;
    }
    let found = power_rule(u, r, a)?;
    let found = scaled(found, constant, under);
    Some((found, Step::Table("power")))
}

/// ∫ P(x)·(ax + b)^r dx for a polynomial P and r not whole (a root of a linear u, perhaps
/// to a power, below the bar or above): P written in u = ax + b, then term by term,
/// ∫ Σ cₖu^(k+r) = Σ cₖu^(k+r+1)/((k + r + 1)·a). ∫ x·√(2x + 1) dx. `None` for anything
/// else, or P past `MAX_ROOT_DEGREE`.
pub(super) fn linear_root(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    // not `cbrt`: `(x + 1)^(4/3)` has no value below -1, where `cbrt(x + 1)` has one
    let rooted = |f: &Expr| rooted(f).filter(|_| !matches!(f, Expr::Call(Func::Cbrt, _)));
    let (u, ..) = factors.iter().find_map(|(f, _)| rooted(f))?;
    let (a, b) = linear(&u, x)?;
    let (mut r, mut constant, mut under) = (Rational::ZERO, Rational::ONE, Rational::ONE);
    let line = (a.clone(), b.clone());
    let mut p = Poly::constant(Rational::ONE);
    for (f, k) in factors {
        if let Some((base, power, front)) = rooted(f) {
            if base != u {
                return None;
            }
            r = r.checked_add(&power.checked_mul(&Rational::integer(i128::from(*k)))?)?;
            under = under.checked_mul(&front.pow(i32::try_from(*k).ok()?)?)?;
        } else if let Some(c) = multiple_of(f, &line, x) {
            constant = constant.checked_mul(&c.pow(i32::try_from(*k).ok()?)?)?;
            r = r.checked_add(&Rational::integer(i128::from(*k)))?;
        } else {
            let base = poly_in(f, x)?;
            let k = usize::try_from(*k).ok()?;
            if base.degree()?.checked_mul(k)? > MAX_ROOT_DEGREE {
                return None;
            }
            for _ in 0..k {
                p = p.checked_mul(&base)?;
                if p.degree()? > MAX_ROOT_DEGREE {
                    return None;
                }
            }
        }
    }
    if r.is_integer() {
        return None;
    }
    // x = (u − b)/a, by Horner's rule
    let inverse = Poly::new(vec![(-&b).checked_div(&a)?, a.recip()?])?;
    let mut in_u = Poly::zero();
    for c in p.coeffs().iter().rev() {
        in_u = in_u.checked_mul(&inverse)?.checked_add(&Poly::constant(c.clone()))?;
    }
    let mut terms = Vec::new();
    for (k, c) in in_u.coeffs().iter().enumerate().rev() {
        if c.is_zero() {
            continue;
        }
        let power = r.checked_add(&Rational::integer(i128::try_from(k).ok()?))?;
        let term = power_rule(u.clone(), power, a.clone())?;
        terms.push(if *c == Rational::ONE { term } else { mul(rational(c.clone()), term) });
    }
    let step = if p.degree()? == 0 { Step::Table("power") } else { Step::Substitution { u } };
    Some((scaled(terms.into_iter().reduce(add)?, constant, under), step))
}
