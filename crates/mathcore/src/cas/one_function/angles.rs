//! Sines and cosines of whole multiples of one angle v (docs/design/cas/c4-solving.md, "What
//! C4n left"): each is written in s = sin(v) and c = cos(v) (Chebyshev's polynomials), with
//! s² = 1 − c², so the equation is P(c) + s·Q(c) = 0. Then:
//!
//! ```text
//! only c, or even powers of c     a polynomial in cos(v), or in sin(v)
//! c, or s, in every term          sin(2x) = cos(x): c·(2s − 1), each factor apart
//! a·s + b·c = d                   `harmonic.rs` (d = 0 through tan)
//! ```
//!
//! and nothing else is solved. The factors' families are joined (`join.rs`), none listed
//! twice.

use std::collections::BTreeMap;

use crate::cas::canon::{Canon, expand};
use crate::cas::join::{join, within};
use crate::cas::one_function::harmonic::harmonic;
use crate::cas::one_function::{Atom, InT, Term, multiples, solved_in_t, times};
use crate::cas::solve::Solutions;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Expr, Func};
use crate::lang::number::Number;
use crate::lang::verdict::Stopped;

/// The largest multiple of v expanded.
const MAX_MULTIPLE: i64 = 12;
/// The largest degree in s and c of one term.
const MAX_WAVE_DEGREE: i64 = 64;
/// The most terms of an equation read this way.
const MAX_WAVE_TERMS: usize = 64;

/// The equation's coefficient at each sⁱ·cʲ with i ≤ 1, none 0.
pub(super) type Coefficients = BTreeMap<(u8, u32), Expr>;

/// Σ q·sⁱ·cʲ with i ≤ 1: (i, j) to q.
type Wave = BTreeMap<(u8, u32), Rational>;

/// The equation Σ terms = 0, every x in a sine or cosine of a multiple of one v, solved;
/// `None` when it isn't that, or what's left has no method.
pub(super) fn by_angles(terms: &[Term], x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let Some((v, f)) = in_sine_and_cosine(terms) else { return Ok(None) };
    // solved as if defined everywhere, and the domain checked once on the joined answer
    let Some(found) = by_factors(f, &v, x)? else { return Ok(None) };
    within(found, x, conditions)
}

/// v, and the equation's coefficient at each sⁱ·cʲ, those that are 0 left out.
fn in_sine_and_cosine(terms: &[Term]) -> Option<(Expr, Coefficients)> {
    if terms.len() > MAX_WAVE_TERMS {
        return None;
    }
    let mut arguments: Vec<&Expr> = Vec::new();
    for (atom, _) in terms.iter().flat_map(|t| &t.atoms) {
        match atom {
            Atom::Sin(v) | Atom::Cos(v) => {
                if !arguments.contains(&v) {
                    arguments.push(v);
                }
            }
            Atom::Unknown | Atom::Power { .. } | Atom::Tan(_) | Atom::Ln(_) | Atom::Sqrt(_) => return None,
        }
    }
    let parts: Vec<Canon> = arguments.iter().map(|u| Canon::of(&expand(u).ok()?)).collect::<Option<_>>()?;
    let (v, ks) = multiples(&parts)?;
    if ks.iter().any(|k| k.unsigned_abs() > MAX_MULTIPLE.unsigned_abs()) {
        return None;
    }
    let mut sum: BTreeMap<(u8, u32), Vec<Expr>> = BTreeMap::new();
    for term in terms {
        let mut product = Wave::from([((0, 0), Rational::ONE)]);
        let mut degree = 0i64;
        for (atom, power) in &term.atoms {
            let (u, sine) = match atom {
                Atom::Sin(u) => (u, true),
                Atom::Cos(u) => (u, false),
                Atom::Unknown | Atom::Power { .. } | Atom::Tan(_) | Atom::Ln(_) | Atom::Sqrt(_) => {
                    return None;
                }
            };
            let k = ks[arguments.iter().position(|a| *a == u)?];
            degree = degree.checked_add(k.checked_abs()?.checked_mul(*power)?)?;
            if degree > MAX_WAVE_DEGREE {
                return None;
            }
            let one = of_multiple(k, sine)?;
            for _ in 0..*power {
                product = multiply(&product, &one)?;
            }
        }
        for (at, q) in product {
            let q = Expr::Num(Number::Exact(q));
            sum.entry(at).or_default().push(times(term.coefficient.clone(), q));
        }
    }
    let mut f = BTreeMap::new();
    for (at, parts) in sum {
        let total = parts.into_iter().reduce(|a, b| Expr::bin(BinOp::Add, a, b))?;
        let canon = Canon::of(&expand(&total).ok()?)?;
        if canon.exact_number().is_none_or(|q| !q.is_zero()) {
            f.insert(at, canon.to_expr()?);
        }
    }
    Some((v, f))
}

/// cos(k·v) = T_k(c), sin(k·v) = s·U_{k−1}(c), and their signs for k < 0.
fn of_multiple(k: i64, sine: bool) -> Option<Wave> {
    let n = usize::try_from(k.unsigned_abs()).ok()?;
    // T_{j+1} = 2c·T_j − T_{j−1}, and U alike, from U_{−1} = 0 and U_0 = 1
    let next = |last: &[i64], before: &[i64]| -> Option<Vec<i64>> {
        let mut out = vec![0i64; last.len() + 1];
        for (j, a) in last.iter().enumerate() {
            out[j + 1] = a.checked_mul(2)?;
        }
        for (j, b) in before.iter().enumerate() {
            out[j] = out[j].checked_sub(*b)?;
        }
        Some(out)
    };
    let (mut before, mut last) = if sine { (vec![], vec![1]) } else { (vec![1], vec![0, 1]) };
    for _ in 1..n {
        let new = next(&last, &before)?;
        before = std::mem::replace(&mut last, new);
    }
    let found = if n == 0 { if sine { vec![] } else { vec![1] } } else { last };
    let sign = if sine && k < 0 { -1 } else { 1 };
    let mut wave = Wave::new();
    for (j, a) in found.into_iter().enumerate() {
        if a != 0 {
            wave.insert((u8::from(sine), u32::try_from(j).ok()?), Rational::integer(i128::from(a * sign)));
        }
    }
    Some(wave)
}

/// The product, with s² = 1 − c².
fn multiply(a: &Wave, b: &Wave) -> Option<Wave> {
    let mut out = Wave::new();
    let mut add = |at: (u8, u32), q: Rational| -> Option<()> {
        let old = out.remove(&at).unwrap_or(Rational::ZERO);
        let new = old.checked_add(&q)?;
        if !new.is_zero() {
            out.insert(at, new);
        }
        Some(())
    };
    for (&(i, j), p) in a {
        for (&(k, l), q) in b {
            let product = p.checked_mul(q)?;
            let c = j.checked_add(l)?;
            if i + k < 2 {
                add((i + k, c), product)?;
            } else {
                add((0, c + 2), -&product)?;
                add((0, c), product)?;
            }
        }
    }
    Some(out)
}

/// P(c) + s·Q(c) = 0 solved, taking factors s and c off while there is no single method.
fn by_factors(mut f: Coefficients, v: &Expr, x: &str) -> Stopped<Option<Solutions>> {
    let mut solutions = Solutions::none(x);
    if f.is_empty() {
        solutions.everything = Some(Vec::new());
        return Ok(Some(solutions));
    }
    // each factor taken off lowers the degree: at most that many rounds
    for _ in 0..=MAX_WAVE_DEGREE {
        if let Some(t) = as_one_function(&f, v, x) {
            let Some(found) = solved_in_t(&t, x, &[])? else { return Ok(None) };
            return Ok(join(&mut solutions, found).map(|()| solutions));
        }
        let (factor, rest) = if f.keys().all(|&(_, j)| j > 0) {
            (Func::Cos, f.into_iter().map(|((i, j), e)| ((i, j - 1), e)).collect())
        } else if let Some(rest) = without_sine(&f) {
            (Func::Sin, rest)
        } else {
            let Some(found) = harmonic(&f, v, x)? else { return Ok(None) };
            return Ok(join(&mut solutions, found).map(|()| solutions));
        };
        let zero = InT::new(Expr::call(factor, v.clone()), x, vec![(1, Expr::int(1))]);
        let Some(found) = solved_in_t(&zero, x, &[])? else { return Ok(None) };
        if join(&mut solutions, found).is_none() {
            return Ok(None);
        }
        f = rest;
        // what's left is a number: it has no more zeros
        if f.keys().all(|&at| at == (0, 0)) {
            return Ok(Some(solutions));
        }
    }
    Ok(None)
}

/// A polynomial in cos(v) (no s at all), or in sin(v) (c to even powers only).
fn as_one_function(f: &Coefficients, v: &Expr, x: &str) -> Option<InT> {
    if f.keys().all(|&(i, _)| i == 0) {
        let terms = f.iter().map(|(&(_, j), e)| (i64::from(j), e.clone())).collect();
        return Some(InT::new(Expr::call(Func::Cos, v.clone()), x, terms));
    }
    if f.keys().any(|&(_, j)| j % 2 != 0) {
        return None;
    }
    let mut terms = Vec::new();
    for (&(i, j), e) in f {
        // c^j = (1 − s²)^(j/2)
        let half = j / 2;
        let mut binomial = 1i128;
        for m in 0..=half {
            let signed = if m % 2 == 0 { binomial } else { -binomial };
            let n = Expr::Num(Number::Exact(Rational::integer(signed)));
            terms.push((i64::from(i) + 2 * i64::from(m), times(n, e.clone())));
            binomial = binomial.checked_mul(i128::from(half - m))? / i128::from(m + 1);
        }
    }
    Some(InT::new(Expr::call(Func::Sin, v.clone()), x, terms))
}

/// f/s, when s divides it: P(c) is 0 where c² = 1, and then P = (1 − c²)·P′ = s²·P′, so
/// f = s·(Q + s·P′).
fn without_sine(f: &Coefficients) -> Option<Coefficients> {
    let top = f.keys().filter(|&&(i, _)| i == 0).map(|&(_, j)| j).max();
    let mut rest: Coefficients =
        f.iter().filter(|&(&(i, _), _)| i == 1).map(|(&(_, j), e)| ((0, j), e.clone())).collect();
    let Some(top) = top else { return Some(rest) };
    // P = (1 − c²)·P′ from the lowest power up: P′ⱼ = Pⱼ + P′ⱼ₋₂
    let mut quotient: Vec<Expr> = Vec::new();
    for j in 0..=top {
        let own = f.get(&(0, j)).cloned().unwrap_or_else(|| Expr::int(0));
        let before = quotient.len().checked_sub(2).map(|k| quotient[k].clone());
        let sum = match before {
            Some(q) => Expr::bin(BinOp::Add, own, q),
            None => own,
        };
        quotient.push(Canon::of(&expand(&sum).ok()?)?.to_expr()?);
    }
    // the last two are what's left over: both must be 0
    let kept = quotient.len().saturating_sub(2);
    if quotient[kept..].iter().any(|q| *q != Expr::int(0)) {
        return None;
    }
    for (j, q) in quotient.into_iter().take(kept).enumerate() {
        if q != Expr::int(0) {
            rest.insert((1, u32::try_from(j).ok()?), q);
        }
    }
    Some(rest)
}
