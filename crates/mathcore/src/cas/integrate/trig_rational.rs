//! Rational functions of the sine and cosine of one linear angle u = ax + b
//! (docs/design/cas/c3-integration.md): tan, cot, sec and csc are written in them, and a
//! substitution t makes ∫ R(sin u, cos u) du the integral of a rational function of t,
//! chosen by Bioche's rules, simplest first:
//!
//! ```text
//! R(−s, c) = −R        t = cos u
//! R(s, −c) = −R        t = sin u
//! R(−s, −c) = R        t = tan u
//! else                 t = tan(u/2)
//! ```
//!
//! The rules are tested in ℚ[s, c]/(s² + c² − 1), where they're exact.
//!
//! An answer through tan u or tan(u/2) jumps where the integrand needn't be undefined
//! (1/(2 + cos x) at x = π): it is right on each interval between. The tan call stays
//! written in it, so it must be defined, and a definite integral across a jump is left as
//! the integral (`definite`).

use super::*;
use crate::cas::mpoly::MPoly;
use crate::cas::risch::rational::MAX_RATIONAL_DEGREE;

/// The highest degree in sin and cos of the numerator or denominator; t = tan(u/2) doubles
/// it, up to `MAX_RATIONAL_DEGREE`.
pub(super) const MAX_TRIG_RATIONAL_DEGREE: u32 = 12;

/// Where s = sin u and c = cos u are in an `MPoly`.
const SIN: usize = 0;
const COS: usize = 1;

/// R = top/bottom in s and c.
struct Ratio {
    top: MPoly,
    bottom: MPoly,
}

/// The integrand in t: ∫ e dx = scale·∫ integrand dt at t = `t` (of x).
pub(super) struct InT {
    pub(super) integrand: Expr,
    /// The higher of the degrees of its numerator and denominator.
    pub(super) degree: usize,
    pub(super) scale: Rational,
    pub(super) t: Expr,
    /// For t = tan(v), v: atan(t) is v up to a constant on each interval, so it's an
    /// antiderivative as well, and written so.
    pub(super) angle: Option<Expr>,
}

/// ∫ e dx as ∫ of a rational function of t = `name`, or `None` when e isn't a rational
/// function of the sine and cosine of one linear angle with a denominator, or is past the
/// bounds.
pub(super) fn trig_rational(e: &Expr, x: &str, name: &str) -> Option<InT> {
    let mut angle = None;
    let found = read(e, x, &mut angle)?;
    let u = angle?;
    let (a, _) = linear(&u, x)?;
    // a polynomial in sin and cos is the reductions' (`trig_integrals`)
    if found.bottom.is_constant() || found.top.is_zero() {
        return None;
    }
    let call = |f: Func| Expr::call(f, u.clone());
    let (top, bottom, t, sign) = if odd_under(&found, SIN)? {
        let (top, bottom) = in_the_other(&found, SIN)?;
        (top, bottom, call(Func::Cos), Rational::integer(-1))
    } else if odd_under(&found, COS)? {
        let (top, bottom) = in_the_other(&found, COS)?;
        (top, bottom, call(Func::Sin), Rational::ONE)
    } else if even_under_both(&found)? {
        let (top, bottom) = in_tan(&found)?;
        (top, bottom, call(Func::Tan), Rational::ONE)
    } else {
        let (top, bottom) = in_half_tan(&found)?;
        let half = Expr::call(Func::Tan, div(u.clone(), Expr::int(2)));
        (top, bottom, half, Rational::ONE)
    };
    let common = top.gcd(&bottom)?;
    let (top, bottom) = (top.exact_quotient(&common)?, bottom.exact_quotient(&common)?);
    if bottom.degree()? > MAX_RATIONAL_DEGREE || top.degree()? > MAX_RATIONAL_DEGREE {
        return None;
    }
    let (content, bottom) = bottom.primitive()?;
    let top = top.checked_scale(&content.recip()?)?;
    let (scale, top) = top.primitive()?;
    let above = poly_expr(&top, name)?;
    let degree = top.degree()?.max(bottom.degree()?);
    let integrand = if bottom.degree()? == 0 { above } else { div(above, poly_expr(&bottom, name)?) };
    let scale = scale.checked_mul(&sign)?.checked_div(&a)?;
    let angle = match &t {
        Expr::Call(Func::Tan, v) => Some((**v).clone()),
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
        | Expr::Guarded(..) => None,
    };
    Some(InT { integrand, degree, scale, t, angle })
}

/// `e` as a ratio in s and c of the angle `angle` (found at the first trig call). Bounded
/// by the tree and by `MAX_TRIG_RATIONAL_DEGREE`.
fn read(e: &Expr, x: &str, angle: &mut Option<Expr>) -> Option<Ratio> {
    match e {
        Expr::Num(Number::Exact(q)) => Some(Ratio::number(q.clone())),
        Expr::Neg(a) => {
            let a = read(a, x, angle)?;
            Some(Ratio { top: a.top.negate(), bottom: a.bottom })
        }
        Expr::Bin(BinOp::Pow, base, exponent) => {
            let Expr::Num(Number::Exact(k)) = &**exponent else { return None };
            let k = k.to_integer()?.to_i64()?;
            read(base, x, angle)?.power(k)
        }
        Expr::Bin(op, a, b) => {
            let a = read(a, x, angle)?;
            let b = read(b, x, angle)?;
            a.combine(*op, b)
        }
        Expr::Call(f, u) => trig_call(*f, u, x, angle),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// One of the six circular functions of the angle, in s and c.
#[inline(never)]
fn trig_call(f: Func, u: &Expr, x: &str, angle: &mut Option<Expr>) -> Option<Ratio> {
    if !depends_on(u, x) || angle.as_ref().is_some_and(|seen| seen != u) {
        return None;
    }
    *angle = Some(u.clone());
    let one = MPoly::constant(2, Rational::ONE);
    let s = MPoly::term(vec![1, 0], Rational::ONE);
    let c = MPoly::term(vec![0, 1], Rational::ONE);
    let (top, bottom) = match f {
        Func::Sin => (s, one),
        Func::Cos => (c, one),
        Func::Tan => (s, c),
        Func::Cot => (c, s),
        Func::Sec => (one, c),
        Func::Csc => (one, s),
        Func::Asin
        | Func::Acos
        | Func::Atan
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Acot
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Exp
        | Func::Log
        | Func::Ln
        | Func::Sqrt
        | Func::Cbrt
        | Func::Abs
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => return None,
    };
    Some(Ratio { top, bottom })
}

/// `p` when its total degree is within the bound.
fn bounded(p: MPoly) -> Option<MPoly> {
    let within = p.terms().all(|(m, _)| m.iter().sum::<u32>() <= MAX_TRIG_RATIONAL_DEGREE);
    within.then_some(p)
}

impl Ratio {
    fn number(q: Rational) -> Ratio {
        Ratio { top: MPoly::constant(2, q), bottom: MPoly::constant(2, Rational::ONE) }
    }

    fn times(&self, other: &Ratio) -> Option<Ratio> {
        let top = bounded(self.top.checked_mul(&other.top)?)?;
        let bottom = bounded(self.bottom.checked_mul(&other.bottom)?)?;
        Some(Ratio { top, bottom })
    }

    /// `None` for a division by 0.
    fn inverse(self) -> Option<Ratio> {
        (!reduced(&self.top, SIN)?.is_zero()).then_some(Ratio { top: self.bottom, bottom: self.top })
    }

    fn power(self, k: i64) -> Option<Ratio> {
        if k.unsigned_abs() > u64::from(MAX_TRIG_RATIONAL_DEGREE) {
            return None;
        }
        let base = if k < 0 { self.inverse()? } else { self };
        let mut product = Ratio::number(Rational::ONE);
        for _ in 0..k.unsigned_abs() {
            product = product.times(&base)?;
        }
        Some(product)
    }

    fn combine(self, op: BinOp, other: Ratio) -> Option<Ratio> {
        match op {
            BinOp::Mul => self.times(&other),
            BinOp::Div => self.times(&other.inverse()?),
            BinOp::Add | BinOp::Sub => {
                let other_top = if op == BinOp::Sub { other.top.negate() } else { other.top };
                // the same denominator isn't squared
                if self.bottom == other.bottom {
                    return Some(Ratio { top: self.top.checked_add(&other_top)?, bottom: self.bottom });
                }
                let top = self
                    .top
                    .checked_mul(&other.bottom)?
                    .checked_add(&other_top.checked_mul(&self.bottom)?)?;
                let bottom = bounded(self.bottom.checked_mul(&other.bottom)?)?;
                Some(Ratio { top: bounded(top)?, bottom })
            }
            BinOp::Pow => None,
        }
    }
}

/// `p` with v² written 1 − w² (w the other one) until v's power is 0 or 1.
fn reduced(p: &MPoly, v: usize) -> Option<MPoly> {
    let w = 1 - v;
    let mut square = MPoly::constant(2, Rational::ONE);
    let mut w2 = vec![0, 0];
    w2[w] = 2;
    square = square.checked_sub(&MPoly::term(w2, Rational::ONE))?;
    let mut found = MPoly::zero(2);
    for (m, c) in p.terms() {
        let mut rest = m.clone();
        rest[v] %= 2;
        let mut term = MPoly::term(rest, c.clone());
        for _ in 0..m[v] / 2 {
            term = term.checked_mul(&square)?;
        }
        found = found.checked_add(&term)?;
    }
    Some(found)
}

/// p with v's sign changed.
fn flipped(p: &MPoly, v: usize) -> Option<MPoly> {
    p.terms().try_fold(MPoly::zero(2), |sum, (m, c)| {
        let c = if m[v] % 2 == 1 { -c } else { c.clone() };
        sum.checked_add(&MPoly::term(m.clone(), c))
    })
}

/// Whether a = b where s² + c² = 1.
fn equal(a: &MPoly, b: &MPoly) -> Option<bool> {
    Some(reduced(&a.checked_sub(b)?, SIN)?.is_zero())
}

/// Whether R changes its sign with v's.
fn odd_under(r: &Ratio, v: usize) -> Option<bool> {
    let left = flipped(&r.top, v)?.checked_mul(&r.bottom)?;
    let right = r.top.checked_mul(&flipped(&r.bottom, v)?)?.negate();
    equal(&left, &right)
}

/// Whether R(−s, −c) = R.
fn even_under_both(r: &Ratio) -> Option<bool> {
    let both = |p: &MPoly| flipped(&flipped(p, SIN)?, COS);
    let left = both(&r.top)?.checked_mul(&r.bottom)?;
    let right = r.top.checked_mul(&both(&r.bottom)?)?;
    equal(&left, &right)
}

/// R odd in v is v·M(w)/Q(w): (M, Q) as polynomials in t = w.
fn in_the_other(r: &Ratio, v: usize) -> Option<(Poly, Poly)> {
    let w = 1 - v;
    let bottom = reduced(&r.bottom, v)?;
    // times the conjugate, the denominator has no v
    let conjugate = flipped(&bottom, v)?;
    let bottom = reduced(&bottom.checked_mul(&conjugate)?, v)?;
    let top = reduced(&r.top.checked_mul(&conjugate)?, v)?;
    let in_w = |p: &MPoly, of_v: u32| -> Option<Poly> {
        let mut coefficients = vec![Rational::ZERO; p.degree_in(w) as usize + 1];
        for (m, c) in p.terms() {
            if m[v] != of_v {
                return None;
            }
            coefficients[m[w] as usize] = c.clone();
        }
        Poly::new(coefficients)
    };
    let bottom = in_w(&bottom, 0)?;
    (!bottom.is_zero()).then_some(())?;
    Some((in_w(&top, 1)?, bottom))
}

/// R(−s, −c) = R at t = tan u, with du = dt/(1 + t²): top and bottom made of even degrees
/// alone (or odd alone), then homogeneous by s² + c² = 1, where c's powers cancel.
fn in_tan(r: &Ratio) -> Option<(Poly, Poly)> {
    let degree_parity = |m: &[u32]| (m[SIN] + m[COS]) % 2;
    let parity = r.bottom.terms().next().map(|(m, _)| degree_parity(m))?;
    let (top, bottom) = if r.bottom.terms().all(|(m, _)| degree_parity(m) == parity) {
        (r.top.clone(), r.bottom.clone())
    } else {
        let other = flipped(&flipped(&r.bottom, SIN)?, COS)?;
        (r.top.checked_mul(&other)?, r.bottom.checked_mul(&other)?)
    };
    // R is even under the sign change, so what of the top has the other parity is 0
    let parity = bottom.terms().next().map(|(m, _)| degree_parity(m))?;
    let degree = [&top, &bottom].into_iter().flat_map(|p| p.terms()).map(|(m, _)| m[SIN] + m[COS]);
    let mut degree = degree.max()?;
    degree += (degree + parity) % 2;
    let one_and_t2 = Poly::new(vec![Rational::ONE, Rational::ZERO, Rational::ONE])?;
    let at_t = |p: &MPoly| -> Option<Poly> {
        let mut found = Poly::zero();
        for (m, c) in p.terms().filter(|(m, _)| degree_parity(m) == parity) {
            let mut coefficients = vec![Rational::ZERO; m[SIN] as usize];
            coefficients.push(c.clone());
            let mut term = Poly::new(coefficients)?;
            for _ in 0..(degree - m[SIN] - m[COS]) / 2 {
                term = term.checked_mul(&one_and_t2)?;
            }
            found = found.checked_add(&term)?;
        }
        Some(found)
    };
    let bottom = at_t(&bottom)?;
    (!bottom.is_zero()).then_some(())?;
    Some((at_t(&top)?, bottom.checked_mul(&one_and_t2)?))
}

/// Any R at t = tan(u/2): s = 2t/(1 + t²), c = (1 − t²)/(1 + t²), du = 2 dt/(1 + t²).
fn in_half_tan(r: &Ratio) -> Option<(Poly, Poly)> {
    let degree = [&r.top, &r.bottom].into_iter().flat_map(|p| p.terms()).map(|(m, _)| m[SIN] + m[COS]);
    let degree = degree.max()?;
    let [one, zero, two] = [1, 0, 2].map(Rational::integer);
    let above_s = Poly::new(vec![zero.clone(), two.clone()])?;
    let above_c = Poly::new(vec![one.clone(), zero.clone(), -one.clone()])?;
    let below = Poly::new(vec![one.clone(), zero, one])?;
    let at_t = |p: &MPoly| -> Option<Poly> {
        let mut found = Poly::zero();
        for (m, c) in p.terms() {
            let mut term = Poly::constant(c.clone());
            let powers = [(&above_s, m[SIN]), (&above_c, m[COS]), (&below, degree - m[SIN] - m[COS])];
            for (factor, k) in powers {
                for _ in 0..k {
                    term = term.checked_mul(factor)?;
                }
            }
            found = found.checked_add(&term)?;
        }
        Some(found)
    };
    let bottom = at_t(&r.bottom)?;
    (!bottom.is_zero()).then_some(())?;
    Some((at_t(&r.top)?.checked_scale(&two)?, bottom.checked_mul(&below)?))
}
