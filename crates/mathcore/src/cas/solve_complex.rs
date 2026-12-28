//! A quadratic whose coefficients are complex numbers, `x^2 = -0.8 + 0.156i` or
//! `x^2 + x = i` (docs/design/cas/c4-solving.md, "A complex quadratic"): x = h ± sqrt(w),
//! with h = −c₁/(2c₂) and w = h² − c₀/c₂, and sqrt(p + qi) written in real roots,
//! sqrt((m + p)/2) ± sqrt((m − p)/2)·i where m = sqrt(p² + q²). The unknown ranges over ℝ:
//! a root with an imaginary part is noted apart, like any non-real one (C4b).

use std::cmp::Ordering;

use crate::cas::canon::Canon;
use crate::cas::isolate::coefficients::coefficients_of;
use crate::cas::isolate::{atan_of, cosine_at, multiple_of_pi, sine_at};
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, simplify};
use crate::cas::solve::{Solutions, still_open, unguarded};
use crate::cas::solve_roots::quadratic_roots;
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, children, free_vars, size};
use crate::lang::number::Number;

/// a + b·i as two real expressions.
#[derive(Clone)]
struct Parts {
    re: Expr,
    im: Expr,
}

/// `top` = 0 solved, when it is a quadratic in x with numbers for coefficients, one of them
/// not real; `None` otherwise, or when the sign of a part can't be decided.
pub(crate) fn complex_quadratic(
    top: &Canon,
    unknown: &Canon,
    x: &str,
    conditions: &[Condition],
) -> Result<Option<Solutions>> {
    let Some(coefficients) = coefficients_of(top, unknown, x)? else { return Ok(None) };
    let [c0, c1, c2] = coefficients.as_slice() else { return Ok(None) };
    let too_big = || MathError::new("solve: the numbers got too big");
    let mut split = Vec::with_capacity(3);
    for c in [c0, c1, c2] {
        let e = c.to_expr().ok_or_else(too_big)?;
        if !free_vars(&e).is_empty() {
            return Ok(None);
        }
        let Some(parts) = parts(c) else { return Ok(None) };
        split.push(parts);
    }
    if split.iter().all(|p| p.im == Expr::int(0)) {
        return Ok(None);
    }
    let [c0, c1, c2] = [&split[0], &split[1], &split[2]];
    // h = −c₁/(2c₂), w = h² − c₀/c₂
    let two_c2 = Parts { re: times(Expr::int(2), c2.re.clone()), im: times(Expr::int(2), c2.im.clone()) };
    let Some(h) = divided(c1, &two_c2) else { return Ok(None) };
    let h = Parts { re: negated(h.re), im: negated(h.im) };
    let Some(ratio) = divided(c0, c2) else { return Ok(None) };
    let w = Parts {
        re: value(minus(minus(square(&h.re), square(&h.im)), ratio.re)),
        im: value(minus(times(Expr::int(2), times(h.re.clone(), h.im.clone())), ratio.im)),
    };
    let Some(s) = square_root(&w) else { return Ok(None) };
    // h − s first: the smaller real part
    let mut roots =
        vec![Parts { re: beside(&h.re, BinOp::Sub, &s.re), im: beside(&h.im, BinOp::Sub, &s.im) }];
    if s.re != Expr::int(0) || s.im != Expr::int(0) {
        roots.push(Parts { re: beside(&h.re, BinOp::Add, &s.re), im: beside(&h.im, BinOp::Add, &s.im) });
    }
    let mut solutions = Solutions::none(x);
    for root in roots {
        let Some(imaginary) = sign(&root.im) else { return Ok(None) };
        let shown = written(root, imaginary);
        let Some(open) = still_open(conditions, x, &shown, None)? else { continue };
        let list = if imaginary == Ordering::Equal { &mut solutions.roots } else { &mut solutions.non_real };
        list.push(Expr::guarded(shown, open));
    }
    Ok(Some(solutions))
}

/// The k roots of x^k = t for a number t that isn't real, by de Moivre in real functions,
/// so no branch of a complex root is needed: |t|^(1/k)·(cos α + sin α·i) with
/// α = (θ + 2πm)/k and θ in (−π, π) the angle of t. Smallest real part first. `None` when t
/// has a variable, is real, or its parts or their signs aren't decided.
pub(crate) fn roots_of_a_number(t: &Expr, k: u32) -> Option<Vec<Expr>> {
    if !free_vars(t).is_empty() {
        return None;
    }
    let Parts { re: a, im: b } = parts(&Canon::of(t)?)?;
    let upper = match sign(&b)? {
        Ordering::Equal => return None,
        s => s == Ordering::Greater,
    };
    // θ = angle + turns·π: atan(b/a), moved into b's half plane when a < 0
    let turn = if upper { 1 } else { -1 };
    let real_part = sign(&a)?;
    // t = b·i: |t| is b or −b, with no square under a root to undo (sqrt(pi^2))
    let modulus = if real_part == Ordering::Equal {
        let size = if upper { b.clone() } else { negated(b.clone()) };
        match Canon::of(&size).and_then(|c| c.exact_number()) {
            Some(q) => modulus_root(&Expr::Num(Number::Exact(q.checked_mul(&q)?)), k)?,
            None => Expr::bin(BinOp::Pow, size, Expr::Num(Number::Exact(Rational::new(1, i128::from(k))?))),
        }
    } else {
        modulus_root(&value(plus(square(&a), square(&b))), k)?
    };
    let (angle, turns) = match real_part {
        Ordering::Equal => (None, Rational::new(turn, 2)?),
        side => {
            let angle = atan_of(value(Expr::bin(BinOp::Div, b, a)));
            let shift = Rational::integer(if side == Ordering::Less { turn } else { 0 });
            match multiple_of_pi(&angle) {
                Some(r) => (None, r.checked_add(&shift)?),
                None => (Some(angle), shift),
            }
        }
    };
    // the m of smallest |α| first, so the largest real part: 0, then −1, 1, −2, … with θ above
    // 0, and its mirror below
    let mut roots = Vec::new();
    for j in 0..i128::from(k) {
        let size = (j + 1) / 2;
        let m = if j % 2 == 1 { -turn * size } else { turn * size };
        let above = m > 0 || (m == 0 && upper);
        let pis = turns.checked_add(&Rational::integer(2 * m))?;
        let (cos, sin) = match &angle {
            None => cos_sin(&pis.checked_div(&Rational::integer(i128::from(k)))?)?,
            Some(angle) => {
                let whole = pis.to_integer()?.to_i64()?;
                let pi = |n: i64| {
                    let pi = Expr::Const(Constant::Pi);
                    if n == 1 { pi } else { times(Expr::int(n), pi) }
                };
                let top = match whole.cmp(&0) {
                    Ordering::Equal => angle.clone(),
                    Ordering::Greater => plus(angle.clone(), pi(whole)),
                    Ordering::Less => minus(angle.clone(), pi(-whole)),
                };
                let alpha = Expr::bin(BinOp::Div, top, Expr::int(i64::from(k)));
                (Expr::call(Func::Cos, alpha.clone()), Expr::call(Func::Sin, alpha))
            }
        };
        let scaled = |v: Expr| if modulus == Expr::int(1) { v } else { value(times(modulus.clone(), v)) };
        let imaginary = if above { Ordering::Greater } else { Ordering::Less };
        roots.push(over_whole(Parts { re: scaled(cos), im: scaled(sin) }, imaginary));
    }
    roots.reverse();
    Some(roots)
}

/// `written`, with a fraction as a textbook writes it: `-1/2`, `sqrt(3)/2 - i/2`, not
/// `0.5*i`.
fn over_whole(z: Parts, imaginary: Ordering) -> Expr {
    let number = |n: Integer| Expr::Num(Number::Exact(Rational::from(n)));
    let fraction = |e: &Expr| {
        let Expr::Num(Number::Exact(q)) = e else { return None };
        (q.denom().to_i64() != Some(1)).then(|| q.clone())
    };
    let re = match fraction(&z.re) {
        Some(q) => Expr::bin(BinOp::Div, number(q.numer().clone()), number(q.denom().clone())),
        None => z.re.clone(),
    };
    let size = if imaginary == Ordering::Less { negated(z.im.clone()) } else { z.im.clone() };
    let Some(q) = fraction(&size) else { return written(Parts { re, im: z.im }, imaginary) };
    let i = Expr::Const(Constant::I);
    let top = if q.numer().to_i64() == Some(1) { i } else { times(number(q.numer().clone()), i) };
    let term = Expr::bin(BinOp::Div, top, number(q.denom().clone()));
    let zero = re == Expr::int(0);
    match imaginary {
        Ordering::Less if zero => Expr::negate(term),
        Ordering::Less => minus(re, term),
        Ordering::Equal | Ordering::Greater if zero => term,
        Ordering::Equal | Ordering::Greater => plus(re, term),
    }
}

/// cos(q·π) and sin(q·π) for q in (−1, 1): textbook values, or the calls.
fn cos_sin(q: &Rational) -> Option<(Expr, Expr)> {
    let negative = q.signum() < 0;
    let q = if negative { -q } else { q.clone() };
    let call = |f: Func| Expr::call(f, pi_times(&q));
    let cos = cosine_at(&q).unwrap_or_else(|| call(Func::Cos));
    // sin(qπ) = sin((1 − q)·π), and the table stops at π/2
    let folded = q.clone().min(Rational::ONE.checked_sub(&q)?);
    let sin = sine_at(&folded).unwrap_or_else(|| call(Func::Sin));
    Some((cos, if negative { negated(sin) } else { sin }))
}

/// r·π as it reads: `pi/12`, `5*pi/12`.
fn pi_times(r: &Rational) -> Expr {
    let number = |n: &Integer| Expr::Num(Number::Exact(Rational::from(n.clone())));
    let pi = Expr::Const(Constant::Pi);
    let top = if r.numer().to_i64() == Some(1) { pi } else { times(number(r.numer()), pi) };
    if r.denom().to_i64() == Some(1) { top } else { Expr::bin(BinOp::Div, top, number(r.denom())) }
}

/// |t|^(1/k) from |t|² = `square_of_it`: a fraction that is a whole power is taken down
/// (8^(1/6) is sqrt(2)).
fn modulus_root(square_of_it: &Expr, k: u32) -> Option<Expr> {
    let power = |base: Expr, d: u32| {
        if d == 1 {
            return Some(base);
        }
        if d == 2 {
            return Some(value(Expr::call(Func::Sqrt, base)));
        }
        let exponent = Expr::Num(Number::Exact(Rational::new(1, i128::from(d))?));
        Some(Expr::bin(BinOp::Pow, base, exponent))
    };
    let Some(q) = Canon::of(square_of_it).and_then(|c| c.exact_number()) else {
        return power(value(Expr::call(Func::Sqrt, square_of_it.clone())), k);
    };
    let whole = 2 * k;
    for d in (2..=whole).rev().filter(|d| whole.is_multiple_of(*d)) {
        if let Some(base) = q.root_exact(d) {
            let number = Expr::Num(Number::Exact(base));
            return power(number, whole / d);
        }
    }
    power(Expr::Num(Number::Exact(q)), whole)
}

/// The real and imaginary parts of a coefficient; `None` when they aren't both known to be
/// real (an i under a root or in a denominator).
fn parts(c: &Canon) -> Option<Parts> {
    let c = c.expanded_on_top().ok()?;
    let (mut re, mut im) = (Vec::new(), Vec::new());
    for (number, factors) in c.term_views() {
        let mut rest = Vec::new();
        let mut i = 0;
        for (factor, k) in factors {
            if factor.to_expr()? == Expr::Const(Constant::I) {
                i = k;
            } else {
                rest.push((factor, k));
            }
        }
        let term = Canon::product(number, &rest)?;
        if i == 0 {
            re.push(term);
        } else if i == 1 {
            im.push(term);
        } else {
            return None;
        }
    }
    let part = |terms: Vec<Canon>| {
        let e = Canon::sum(&terms)?.to_expr()?;
        (!holds_i(&e) && sign(&e).is_some()).then_some(e)
    };
    Some(Parts { re: part(re)?, im: part(im)? })
}

/// Whether i is anywhere in `e`; trees are at most `MAX_DEPTH` deep.
fn holds_i(e: &Expr) -> bool {
    matches!(e, Expr::Const(Constant::I)) || children(e).into_iter().any(holds_i)
}

/// The sign of the real number `e`, when it's decided.
fn sign(e: &Expr) -> Option<Ordering> {
    if let Some(known) = Canon::of(e).and_then(|c| c.exact_sign()) {
        return Some(known);
    }
    let compared =
        |op: Rel| decided(&Condition::Compare { sides: vec![e.clone(), Expr::int(0)], ops: vec![op] });
    if compared(Rel::Greater)? {
        Some(Ordering::Greater)
    } else {
        compared(Rel::Less)?.then_some(Ordering::Less)
    }
}

/// a/b for complex a and b: a·conj(b)/|b|². `None` when b is 0 or that isn't decided.
fn divided(a: &Parts, b: &Parts) -> Option<Parts> {
    let norm = value(plus(square(&b.re), square(&b.im)));
    if sign(&norm)? != Ordering::Greater {
        return None;
    }
    let over = |top: Expr| value(Expr::bin(BinOp::Div, top, norm.clone()));
    Some(Parts {
        re: over(plus(times(a.re.clone(), b.re.clone()), times(a.im.clone(), b.im.clone()))),
        im: over(minus(times(a.im.clone(), b.re.clone()), times(a.re.clone(), b.im.clone()))),
    })
}

/// The square root of w with a real part ≥ 0 (and, where that is 0, an imaginary part ≥ 0).
fn square_root(w: &Parts) -> Option<Parts> {
    let root = |e: Expr| {
        let e = value(e);
        match Canon::of(&e).and_then(|c| c.exact_number()) {
            Some(q) if q.is_zero() => Some(Expr::int(0)),
            Some(q) => fraction_root(&q),
            None => Some(value(Expr::call(Func::Sqrt, e))),
        }
    };
    let q = sign(&w.im)?;
    if q == Ordering::Equal {
        return Some(match sign(&w.re)? {
            Ordering::Less => Parts { re: Expr::int(0), im: root(negated(w.re.clone()))? },
            Ordering::Equal | Ordering::Greater => Parts { re: root(w.re.clone())?, im: Expr::int(0) },
        });
    }
    // sqrt(q²) is |q|
    let m = match sign(&w.re)? {
        Ordering::Equal if q == Ordering::Less => negated(w.im.clone()),
        Ordering::Equal => w.im.clone(),
        Ordering::Less | Ordering::Greater => root(plus(square(&w.re), square(&w.im)))?,
    };
    let half = |e: Expr| root(Expr::bin(BinOp::Div, e, Expr::int(2)));
    let re = half(plus(m.clone(), w.re.clone()))?;
    let im = half(minus(m, w.re.clone()))?;
    Some(Parts { re, im: if q == Ordering::Less { negated(im) } else { im } })
}

/// sqrt(q) for a fraction q > 0 as `solve` writes a quadratic's roots: `2`, `sqrt(2)/2`.
fn fraction_root(q: &Rational) -> Option<Expr> {
    // the roots of d·x² − n, the positive one last
    let n = Rational::from((-q).numer().clone());
    let square = Poly::new(vec![n, Rational::ZERO, Rational::from(q.denom().clone())])?;
    quadratic_roots(&square)?.pop()?.to_expr()
}

/// `u`, `u + v*i`, `u - v*i`, `v*i`; `imaginary` is v's sign.
fn written(z: Parts, imaginary: Ordering) -> Expr {
    let zero = z.re == Expr::int(0);
    let times_i = |v: Expr| {
        if v == Expr::int(1) {
            Expr::Const(Constant::I)
        } else {
            Expr::bin(BinOp::Mul, v, Expr::Const(Constant::I))
        }
    };
    match imaginary {
        Ordering::Equal => z.re,
        Ordering::Greater if zero => times_i(z.im),
        Ordering::Less if zero => Expr::negate(times_i(negated(z.im))),
        Ordering::Greater => Expr::bin(BinOp::Add, z.re, times_i(z.im)),
        Ordering::Less => Expr::bin(BinOp::Sub, z.re, times_i(negated(z.im))),
    }
}

/// h + s or h − s as it reads, without a 0: `1 - sqrt(2)/2`, `-sqrt(2)/2`.
fn beside(h: &Expr, op: BinOp, s: &Expr) -> Expr {
    let zero = Expr::int(0);
    let turned = op == BinOp::Sub;
    if *s == zero {
        h.clone()
    } else if *h == zero {
        if turned { negated(s.clone()) } else { s.clone() }
    } else if let Some(q) = Canon::of(&Expr::bin(op, h.clone(), s.clone())).and_then(|c| c.exact_number()) {
        Expr::Num(Number::Exact(q))
    } else {
        // s's own sign joins the one between them: h - sqrt(2), not h + -sqrt(2)
        match Canon::of(s).and_then(|c| c.exact_sign()) {
            Some(Ordering::Less) => {
                let other = if turned { BinOp::Add } else { BinOp::Sub };
                Expr::bin(other, h.clone(), negated(s.clone()))
            }
            Some(Ordering::Equal | Ordering::Greater) | None => Expr::bin(op, h.clone(), s.clone()),
        }
    }
}

/// `e` simplified when that's no bigger (sqrt(1/2) is sqrt(2)/2); a number as itself.
fn value(e: Expr) -> Expr {
    if let Some(q) = Canon::of(&e).and_then(|c| c.exact_number()) {
        return Expr::Num(Number::Exact(q));
    }
    let simplified = unguarded(simplify(&e).expr).0;
    if size(&simplified) <= size(&e) { simplified } else { e }
}

fn negated(e: Expr) -> Expr {
    unguarded(simplify(&Expr::negate(e)).expr).0
}

fn square(e: &Expr) -> Expr {
    times(e.clone(), e.clone())
}

fn plus(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}

fn minus(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

fn times(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}
