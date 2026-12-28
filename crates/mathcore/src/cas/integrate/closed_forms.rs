//! Integrals a second calculus course does by parts until a pattern shows
//! (docs/design/cas/c3-integration.md), written from the pattern:
//!
//! ```text
//! ∫ P(x)·e^(ax+c)·sin(bx+d)   = e^(ax+c)·(Q sin + R cos),  Q + iR = Σ (−1)ᵏP⁽ᵏ⁾/(a + bi)^(k+1)
//! ∫ wʳ·sin(b·ln w + d), w linear = w^(r+1)·((r+1) sin − b cos)/(a((r+1)² + b²))
//! ∫ asin(w)ᵏ (acos, asinh, acosh), by θ = asin w and k times by parts
//! ```

use std::collections::BTreeMap;

use super::*;
use crate::cas::canon::expand;
use crate::cas::enclose;
use crate::cas::trig_integrals::{MAX_TRIG_PARTS_DEGREE, as_waves};

/// The largest power of an inverse function (the answer has that many terms).
pub(super) const MAX_INVERSE_POWER: i64 = 12;

/// The u of a factor e^u or b^u, b a positive number, and b (`None` for e).
fn exponential<'a>(f: &'a Expr, x: &str) -> Option<(&'a Expr, Option<&'a Expr>)> {
    if let Expr::Call(Func::Exp, u) = f {
        return Some((u, None));
    }
    let Expr::Bin(BinOp::Pow, b, u) = f else { return None };
    if **b == Expr::Const(Constant::E) {
        return Some((u, None));
    }
    let positive = free_vars(b).is_empty() && enclose::sign(b) == Some(std::cmp::Ordering::Greater);
    (positive && depends_on(u, x)).then_some((u, Some(b)))
}

/// e^u or b^u times powers of sines and cosines: those written as single waves (product to
/// sum, power reduction), each term then `exp_wave`'s or parts'.
pub(super) fn exp_times_waves(factors: &[Factor], x: &str) -> Option<Expr> {
    let is_exponential = |(f, k): &&Factor| *k == 1 && exponential(f, x).is_some();
    let [(e, _)] = factors.iter().filter(is_exponential).collect::<Vec<_>>()[..] else { return None };
    let others: Vec<Factor> = factors.iter().filter(|f| !is_exponential(f)).cloned().collect();
    let (waves, rest) = as_waves(&others, x)?;
    poly_in(&rest, x)?;
    let front = mul(rest, e.clone());
    waves.into_iter().map(|wave| mul(front.clone(), wave)).reduce(add)
}

/// ∫ P·e^u·sin v (or cos v), b^u too, for a polynomial P and u, v linear in x, their slopes constants,
/// perhaps letters: then a² + b² ≠ 0 is a guard. The complex form of undetermined
/// coefficients: deg Q, deg R ≤ deg P.
pub(super) fn exp_wave(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let (mut power, mut wave, mut rest) = (None, None, Vec::new());
    for (f, k) in factors {
        if *k == 1
            && let Some((u, base)) = exponential(f, x)
        {
            power.replace((f, u, base)).is_none().then_some(())?;
            continue;
        }
        match f {
            Expr::Call(func @ (Func::Sin | Func::Cos), v) if *k == 1 => {
                wave.replace((*func, v.as_ref())).is_none().then_some(())?;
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
            | Expr::Guarded(..) => rest.push(power_of(f.clone(), *k)),
        }
    }
    let ((written, u, base), (func, v)) = (power?, wave?);
    let (mut a, b) = (slope(u, x)?, slope(v, x)?);
    if let Some(base) = base {
        a = simplify(&mul(Expr::call(Func::Ln, base.clone()), a)).expr;
    }
    let p = rest.into_iter().reduce(mul).unwrap_or(Expr::int(1));
    let mut derivative = poly_in(&p, x)?;
    if derivative.degree()? > MAX_TRIG_PARTS_DEGREE {
        return None;
    }
    let letters = !free_vars(&a).is_empty() || !free_vars(&b).is_empty();
    let norm = simplify(&add(power_of(a.clone(), 2), power_of(b.clone(), 2))).expr;
    if norm == Expr::int(0) {
        return None;
    }
    // (a − bi)^(k+1) as re + im·i; (a + bi)^−(k+1) is it over normᵏ⁺¹
    let (mut re, mut im) = (Expr::int(1), Expr::int(0));
    let (mut q, mut r) = (Vec::new(), Vec::new());
    for k in 1..=MAX_TRIG_PARTS_DEGREE + 1 {
        if derivative.is_zero() {
            break;
        }
        let minus = |l: Expr, r: Expr| Expr::bin(BinOp::Sub, l, r);
        let next_re = add(mul(re.clone(), a.clone()), mul(im.clone(), b.clone()));
        let next_im = minus(mul(im, a.clone()), mul(re, b.clone()));
        (re, im) = (simplify(&next_re).expr, simplify(&next_im).expr);
        let below = power_of(norm.clone(), i64::try_from(k).ok()?);
        let sign = if k % 2 == 1 { Rational::ONE } else { Rational::integer(-1) };
        let p = poly_expr(&derivative.checked_scale(&sign)?, x)?;
        q.push(div(mul(re.clone(), p.clone()), below.clone()));
        r.push(div(mul(im.clone(), p), below));
        derivative = derivative.derivative()?;
    }
    let whole = |terms: Vec<Expr>| terms.into_iter().reduce(add).map(|e| simplify(&e).to_expr());
    let (q, r) = (whole(q)?, whole(r)?);
    let (sin, cos) = (Expr::call(Func::Sin, v.clone()), Expr::call(Func::Cos, v.clone()));
    // the numbers' common factor goes outside, so the answer reads (Q sin + R cos)/D
    let (q, r, scale) = over_common(q, r, x);
    let inside = if func == Func::Cos {
        Expr::bin(BinOp::Sub, mul(q, cos), mul(r, sin))
    } else {
        add(mul(q, sin), mul(r, cos))
    };
    let front = match base {
        Some(_) => written.clone(),
        None => Expr::bin(BinOp::Pow, Expr::Const(Constant::E), u.clone()),
    };
    let result = mul(front, inside);
    let result = if scale == Rational::ONE { result } else { mul(rational(scale), result) };
    let guards = if letters { vec![Condition::NonZero(norm)] } else { Vec::new() };
    Some((Expr::guarded(result, guards), Step::Undetermined))
}

/// q = k·q′ and r = k·r′ with q′ and r′ of whole coefficients with no common factor, when
/// they're polynomials with number coefficients; else as they are, with k = 1.
fn over_common(q: Expr, r: Expr, x: &str) -> (Expr, Expr, Rational) {
    let split = || {
        let (p, s) = (poly_in(&q, x)?, poly_in(&r, x)?);
        let all: Vec<Rational> = p.coeffs().iter().chain(s.coeffs()).cloned().collect();
        let k = Rational::content(&all)?;
        let inverse = k.recip()?;
        let of = |p: &Poly| poly_expr(&p.checked_scale(&inverse)?, x);
        Some((of(&p)?, of(&s)?, k))
    };
    split().unwrap_or((q, r, Rational::ONE))
}

/// a when u is ax + c, a and c without x, a not 0.
fn slope(u: &Expr, x: &str) -> Option<Expr> {
    if let Some((a, _)) = linear(u, x) {
        return Some(rational(a));
    }
    let a = simplify(&diff(u, x).ok()?).expr;
    (!depends_on(&a, x) && a != Expr::int(0)).then_some(a)
}

/// ∫ wʳ·sin(b·ln w + d) or cos, for a linear w: with w = eᵗ it is ∫ e^((r+1)t)·sin(bt + d).
pub(super) fn wave_of_log(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let (mut wave, mut rest) = (None, Vec::new());
    for (f, k) in factors {
        match f {
            Expr::Call(func @ (Func::Sin | Func::Cos), v) if *k == 1 => {
                wave.replace((*func, v.as_ref())).is_none().then_some(())?;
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
            | Expr::Guarded(..) => rest.push((f, *k)),
        }
    }
    let (func, v) = wave?;
    let ln = find_ln(v, x)?;
    let Expr::Call(Func::Ln, w) = &ln else { return None };
    let (a, c) = linear(w, x)?;
    // v = b·ln w + d
    let name = Var::new("t").ok()?;
    let mut taken = free_vars(v);
    taken.insert(x.to_string());
    let name = if taken.contains("t") { fresh_name(&taken).ok()? } else { name };
    let in_t = replace(v, &ln, &Expr::Var(name.clone()));
    if depends_on(&in_t, x) {
        return None;
    }
    let (b, _) = linear(&in_t, name.as_str())?;
    // the other factors: (a multiple of) w to a number
    let (mut r, mut constant) = (Rational::ZERO, Rational::ONE);
    for (f, k) in rest {
        let (base, power) = match f {
            Expr::Bin(BinOp::Pow, base, q) => match &**q {
                Expr::Num(Number::Exact(q)) => (&**base, q.clone()),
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
            // √w is w^(1/2), which the canonical form writes so
            Expr::Call(Func::Sqrt, base) => (&**base, Rational::new(1, 2)?),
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
            | Expr::Guarded(..) => (f, Rational::ONE),
        };
        let (a2, c2) = linear(base, x)?;
        let multiple = a2.checked_div(&a)?;
        if c.checked_mul(&multiple)? != c2 {
            return None;
        }
        let power = power.checked_mul(&Rational::integer(i128::from(k)))?;
        // (m·w)^(p/q) is m^(p/q)·w^(p/q) only for a positive m
        if multiple != Rational::ONE {
            constant =
                constant.checked_mul(&multiple.pow(i32::try_from(power.to_integer()?.to_i64()?).ok()?)?)?;
        }
        r = r.checked_add(&power)?;
    }
    let up = r.checked_add(&Rational::ONE)?;
    let norm = up.checked_mul(&up)?.checked_add(&b.checked_mul(&b)?)?.checked_mul(&a)?;
    let (sin, cos) = (Expr::call(Func::Sin, v.clone()), Expr::call(Func::Cos, v.clone()));
    let times = |k: &Rational, e: Expr| mul(rational(k.clone()), e);
    let inside = if func == Func::Sin {
        Expr::bin(BinOp::Sub, times(&up, sin), times(&b, cos))
    } else {
        add(times(&up, cos), times(&b, sin))
    };
    let outer = power_of_rational((**w).clone(), &up);
    let result = times(&constant.checked_div(&norm)?, mul(outer, inside));
    Some((result, Step::Substitution { u: ln }))
}

fn power_of_rational(base: Expr, r: &Rational) -> Expr {
    if *r == Rational::ONE { base } else { Expr::bin(BinOp::Pow, base, rational(r.clone())) }
}

/// The first ln of something with x in `e`.
fn find_ln(e: &Expr, x: &str) -> Option<Expr> {
    if matches!(e, Expr::Call(Func::Ln, w) if depends_on(w, x)) {
        return Some(e.clone());
    }
    children(e).into_iter().find_map(|c| find_ln(c, x))
}

/// ∫ asin(w)ᵏ, acos, asinh or acosh, w linear and k ≥ 2 (k = 1 is by parts). With θ the
/// inverse function, ∫ θᵏ·g′(θ) dθ for w = g(θ) is Σ k!/(k−j)!·θ^(k−j)·gⱼ(θ), gⱼ the j-th
/// antiderivative of g′ with its sign: w and the root in turn.
pub(super) fn inverse_power(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let [(theta @ Expr::Call(f, w), k)] = factors else { return times_inverse_power(factors, x) };
    let k = *k;
    if !(2..=MAX_INVERSE_POWER).contains(&k) {
        return None;
    }
    let (a, _) = linear(w, x)?;
    let w = (**w).clone();
    let square = power_of(w.clone(), 2);
    let root = |of: Expr| Expr::call(Func::Sqrt, of);
    // g(θ) and the other function (g′ up to sign), with the signs of the four terms in turn
    let (root, signs) = match f {
        Func::Asin => (root(Expr::bin(BinOp::Sub, Expr::int(1), square)), [1, 1, -1, -1]),
        Func::Acos => (root(Expr::bin(BinOp::Sub, Expr::int(1), square)), [1, -1, -1, 1]),
        Func::Asinh => (root(add(square, Expr::int(1))), [1, -1, 1, -1]),
        Func::Acosh => (root(Expr::bin(BinOp::Sub, square, Expr::int(1))), [1, -1, 1, -1]),
        Func::Sin
        | Func::Cos
        | Func::Tan
        | Func::Atan
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Atanh
        | Func::Sec
        | Func::Csc
        | Func::Cot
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
    let mut falling = Rational::ONE;
    let mut terms = Vec::new();
    for j in 0..=k {
        let sign = Rational::integer(signs[usize::try_from(j % 4).ok()?]);
        let value = if j % 2 == 0 { w.clone() } else { root.clone() };
        let coefficient = falling.checked_mul(&sign)?;
        let term = match k - j {
            0 => value,
            left => mul(power_of(theta.clone(), left), value),
        };
        terms.push(if coefficient == Rational::ONE { term } else { mul(rational(coefficient), term) });
        falling = falling.checked_mul(&Rational::integer(i128::from(k - j)))?;
    }
    let result = divide(terms.into_iter().reduce(add)?, &a);
    Some((result, Step::Substitution { u: theta.clone() }))
}

/// The inverse functions θ = asin w, acos w, asinh w, acosh w: w = g(θ), with g″ = σg and
/// g′² = ε + σg², and g′ = `turn`·√(ε + σw²).
struct Inverse {
    sigma: i64,
    epsilon: i64,
    turn: i64,
}

impl Inverse {
    fn of(f: Func) -> Option<Inverse> {
        let rows = [
            (Func::Asin, (-1, 1, 1)),
            (Func::Acos, (-1, 1, -1)),
            (Func::Asinh, (1, 1, 1)),
            (Func::Acosh, (1, -1, 1)),
        ];
        let (_, (sigma, epsilon, turn)) = rows.into_iter().find(|(g, _)| *g == f)?;
        Some(Inverse { sigma, epsilon, turn })
    }

    /// √(ε + σw²), written as its own derivative has it.
    fn root(&self, w: &Expr) -> Expr {
        let square = power_of(w.clone(), 2);
        let under = if self.sigma < 0 {
            Expr::bin(BinOp::Sub, Expr::int(1), square)
        } else if self.epsilon < 0 {
            Expr::bin(BinOp::Sub, square, Expr::int(1))
        } else {
            add(square, Expr::int(1))
        };
        Expr::call(Func::Sqrt, under)
    }
}

/// A sum of θ^j·wⁿ, times the root or not: (j, root) → the coefficients of wⁿ.
#[derive(Clone, Default)]
struct InTheta(BTreeMap<(i64, bool), Vec<Rational>>);

impl InTheta {
    fn add(&mut self, j: i64, root: bool, n: usize, c: Rational) -> Option<()> {
        let row = self.0.entry((j, root)).or_default();
        if row.len() <= n {
            row.resize(n + 1, Rational::ZERO);
        }
        row[n] = row[n].checked_add(&c)?;
        Some(())
    }

    fn add_scaled(&mut self, other: &InTheta, by: &Rational) -> Option<()> {
        for ((j, root), row) in &other.0 {
            for (n, c) in row.iter().enumerate() {
                self.add(*j, *root, n, c.checked_mul(by)?)?;
            }
        }
        Some(())
    }
}

/// J(n, j) = ∫ θʲ gⁿ dθ, by
/// J(n, j) = σ/n·θʲgⁿ⁻¹g′ − σj/n²·θʲ⁻¹gⁿ + σj(j − 1)/n²·J(n, j − 2) − σε(n − 1)/n·J(n − 2, j),
/// J(0, j) = θʲ⁺¹/(j + 1). Each is worked out once: n and j are at most `MAX_INVERSE_POWER`
/// and one more.
fn theta_integral(
    of: &Inverse,
    n: usize,
    j: i64,
    known: &mut BTreeMap<(usize, i64), InTheta>,
) -> Option<InTheta> {
    if let Some(found) = known.get(&(n, j)) {
        return Some(found.clone());
    }
    let mut sum = InTheta::default();
    if n == 0 {
        sum.add(j + 1, false, 0, Rational::new(1, i128::from(j + 1))?)?;
    } else {
        let down = i128::try_from(n).ok()?;
        let by = |top: i64, bottom: i128| Rational::new(i128::from(top), bottom);
        sum.add(j, true, n - 1, by(of.sigma * of.turn, down)?)?;
        if j >= 1 {
            sum.add(j - 1, false, n, by(-of.sigma * j, down * down)?)?;
        }
        if j >= 2 {
            let lower = theta_integral(of, n, j - 2, known)?;
            sum.add_scaled(&lower, &by(of.sigma * j * (j - 1), down * down)?)?;
        }
        if n >= 2 {
            let lower = theta_integral(of, n - 2, j, known)?;
            sum.add_scaled(&lower, &by(-of.sigma * of.epsilon * i64::try_from(n - 1).ok()?, down)?)?;
        }
    }
    known.insert((n, j), sum.clone());
    Some(sum)
}

/// ∫ P(x)·θᵏ dx for a polynomial P, θ the asin, acos, asinh or acosh of a linear w and
/// k ≥ 2. Term by term in w: ∫ wᵐθᵏ dw = wᵐ⁺¹θᵏ/(m + 1) − k/(m + 1)·J(m + 1, k − 1).
fn times_inverse_power(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let inverse = |(f, k): &&Factor| {
        (2..=MAX_INVERSE_POWER).contains(k) && matches!(f, Expr::Call(g, _) if Inverse::of(*g).is_some())
    };
    let [(theta @ Expr::Call(f, w), k)] = factors.iter().filter(inverse).collect::<Vec<_>>()[..] else {
        return None;
    };
    let of = Inverse::of(*f)?;
    let k = *k;
    let (a, c) = linear(w, x)?;
    let p = factors.iter().filter(|f| !inverse(f)).map(|(base, k)| power_of(base.clone(), *k)).reduce(mul)?;
    let p = poly_in(&expand(&p).ok()?, x)?;
    if p.degree()? > usize::try_from(MAX_INVERSE_POWER).ok()? {
        return None;
    }
    // P(x) with x = (w − c)/a, in powers of w
    let x_of_w = Poly::new(vec![(-&c).checked_div(&a)?, a.recip()?])?;
    let mut in_w = Poly::new(Vec::new())?;
    for coefficient in p.coeffs().iter().rev() {
        in_w = in_w.checked_mul(&x_of_w)?.checked_add(&Poly::new(vec![coefficient.clone()])?)?;
    }
    let mut known = BTreeMap::new();
    let mut total = InTheta::default();
    for (m, coefficient) in in_w.coeffs().iter().enumerate() {
        if coefficient.is_zero() {
            continue;
        }
        let up = i128::try_from(m).ok()? + 1;
        // dx = dw/a
        let scale = coefficient.checked_div(&a)?.checked_div(&Rational::integer(up))?;
        total.add(k, false, m + 1, scale.clone())?;
        let rest = theta_integral(&of, m + 1, k - 1, &mut known)?;
        total.add_scaled(&rest, &(-&scale.checked_mul(&Rational::integer(i128::from(k)))?))?;
    }
    let mut terms = Vec::new();
    for ((j, root), row) in total.0.into_iter().rev() {
        let poly = Poly::new(row)?;
        if poly.is_zero() {
            continue;
        }
        let mut term = replace(&poly_expr(&poly, x)?, &var(x), w);
        if j > 0 {
            term = mul(term, power_of(theta.clone(), j));
        }
        if root {
            term = mul(term, of.root(w));
        }
        terms.push(term);
    }
    let result = terms.into_iter().reduce(add)?;
    Some((result, Step::Substitution { u: theta.clone() }))
}
