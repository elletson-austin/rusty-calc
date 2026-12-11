//! Logarithmic derivatives in a tower (I3f2, docs/design/cas/i3-risch.md, "I3f2 as built";
//! Bronstein, *Symbolic Integration I*, §5.12 and §7.3, the parametric logarithmic
//! derivative problem): which combinations Σ λᵢwᵢ of tower numbers can be in 𝓛, the ℚ-span of
//! the Dz/z for z in K_l. What the Risch differential equation's degree bounds ask, where a
//! leading term may cancel: Dz + w·z = 0 has a solution z ≠ 0 in K_l exactly when −w is Dz/z.
//!
//! ```text
//! w ∈ 𝓛 over K(t), t = t_l:      by Hermite, w = D(fractions) + a/d + p (Laurent for an exp)
//!   the fractions are 0          Dz/z has simple poles only
//!   a/d's residues are constants Σ α·Dg/g, α the residues (rational, for ℚ-combinations)
//!   p has t⁰ only                Dg/g is proper for a ln or atan, deg(g)·η + proper for an
//!                                exp, and D(t)/t = η: so p ∈ K, plus any multiple of η
//!   that t⁰ part is in 𝓛 of K    one level down, with η a free direction for an exp
//! ```
//!
//! Residues must be rational, not only constants: 1/(1 + x²) has the constants ±i/2, which
//! no ℚ-combination of Dz/z has (I3g).
//!
//! The answer is a superset, never missing a λ: residues are asked to be constants only when
//! one combination alone has a simple part (several, and the condition isn't linear in λ, so
//! it's left out). A superset is what a degree bound can use: a cancellation it allows that
//! can't happen only makes the bound bigger.

use crate::cas::poly::Poly;
use crate::cas::risch::convert::{Undecided, bounded};
use crate::cas::risch::hermite::{Split, split, t_power};
use crate::cas::risch::levels::{Levels, Monomial};
use crate::cas::risch::log_part::{all_rational, residues};
use crate::cas::risch::structure::relations;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};

/// A combination Σ λᵢwᵢ, kept as its value.
#[derive(Clone)]
struct Entry {
    lambda: Vec<Rational>,
    value: Tower,
}

/// The r for which w − r·η can be in 𝓛 of K_l (η given), or whether w can (η `None`):
/// `Ok(Some(r))` when there is one (r = 0 for η `None`), `Ok(None)` when there's none.
/// `Err(Cancellation)` when r isn't one number (the superset is a line).
pub fn cancellation(
    levels: &Levels,
    l: usize,
    w: &Tower,
    eta: Option<&Tower>,
) -> Result<Option<Rational>, Undecided> {
    let mut ws = vec![w.clone()];
    ws.extend(eta.map(Field::negate));
    let basis = span(levels, l, &ws)?;
    let Some(v) = basis.iter().find(|v| !v[0].is_zero()) else { return Ok(None) };
    if eta.is_none() {
        return Ok(Some(Rational::ZERO));
    }
    let r = bounded(v[1].checked_div(&v[0]))?;
    // every other basis vector, less its multiple of v, must have nothing left in r's place
    for u in &basis {
        let k = bounded(u[0].checked_div(&v[0]))?;
        if !bounded(u[1].checked_sub(&bounded(k.checked_mul(&v[1]))?))?.is_zero() {
            return Err(Undecided::Cancellation);
        }
    }
    Ok(Some(r))
}

/// A basis of a superset of every λ with Σ λᵢwᵢ ∈ 𝓛 of K_l (the module's comment).
fn span(levels: &Levels, l: usize, ws: &[Tower]) -> Result<Vec<Vec<Rational>>, Undecided> {
    let n = ws.len();
    let entries = ws
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let mut lambda = vec![Rational::ZERO; n];
            lambda[i] = Rational::ONE;
            Entry { lambda, value: w.clone() }
        })
        .collect();
    Ok(down(levels, l, entries)?.into_iter().map(|e| e.lambda).collect())
}

/// The entries whose combinations can be in 𝓛 of K_l, level by level from l down.
fn down(levels: &Levels, l: usize, mut entries: Vec<Entry>) -> Result<Vec<Entry>, Undecided> {
    for k in (1..=l).rev() {
        if entries.is_empty() {
            return Ok(entries);
        }
        let exp = matches!(levels.monomial(k), Monomial::Exp(_));
        if entries.iter().any(|e| e.value.level() == k) {
            entries = at_level(levels, k, entries)?;
        }
        if exp {
            // t's own power: η, with no λ of its own
            let lambda = vec![Rational::ZERO; entries.first().map_or(0, |e| e.lambda.len())];
            entries.push(Entry { lambda, value: levels.rate(k) });
        }
    }
    let values: Vec<Tower> = entries.iter().map(|e| e.value.clone()).collect();
    constrain(entries, &values) // in ℚ, D = 0: 𝓛 is {0}
}

/// One level, k, of `down`: the fractions vanish, the simple parts' residues are constants
/// (when one entry alone has one), no power of t but t⁰; what's left is each entry's t⁰
/// coefficient, a number of K_(k−1).
fn at_level(levels: &Levels, k: usize, entries: Vec<Entry>) -> Result<Vec<Entry>, Undecided> {
    let splits = entries.iter().map(|e| split(levels, k, &e.value)).collect::<Result<Vec<Split>, _>>()?;
    let mut fractions = Vec::with_capacity(splits.len());
    for s in &splits {
        let mut sum = Tower::Number(Rational::ZERO);
        for g in &s.fractions {
            sum = bounded(sum.checked_add(g))?;
        }
        fractions.push(sum);
    }
    let mut entries = constrain(entries, &fractions)?;
    // the rest of each entry, now that the fractions cancel
    let splits = entries.iter().map(|e| split(levels, k, &e.value)).collect::<Result<Vec<Split>, _>>()?;
    let simple: Vec<usize> = (0..splits.len()).filter(|&i| !splits[i].a.is_zero()).collect();
    if let [only] = simple[..] {
        let s = &splits[only];
        let dd = bounded(levels.derivative_poly(k, &s.d))?;
        let rational = match residues(&s.a, &s.d, &dd)? {
            Some(r) => all_rational(&r)?,
            None => false,
        };
        if !rational {
            // its residues aren't rational numbers (a combination of Dz/z has only those): no
            // combination may use it
            let others: Vec<usize> = (0..entries.len()).filter(|&i| i != only).collect();
            entries = others.iter().map(|&i| entries[i].clone()).collect();
            let kept: Vec<Split> =
                splits.into_iter().enumerate().filter(|(i, _)| *i != only).map(|(_, s)| s).collect();
            return polynomial_parts(k, entries, &kept);
        }
    }
    polynomial_parts(k, entries, &splits)
}

/// The powers of t but t⁰ vanish; each entry becomes its t⁰ coefficient.
fn polynomial_parts(k: usize, entries: Vec<Entry>, splits: &[Split]) -> Result<Vec<Entry>, Undecided> {
    let zero = Tower::Number(Rational::ZERO);
    let mut others = Vec::with_capacity(splits.len());
    let mut kept = Vec::with_capacity(splits.len());
    for (e, s) in entries.into_iter().zip(splits) {
        // the Laurent part without t⁰, as one number: Σ pᵢ·t^(i+s) / tˢ
        let mut laurent: Vec<Tower> = s.special.iter().rev().cloned().collect();
        laurent.extend(s.p.coeffs().iter().cloned());
        let s_len = s.special.len();
        if let Some(c) = laurent.get_mut(s_len) {
            *c = zero.clone();
        }
        let num = bounded(Poly::new(laurent))?;
        others.push(bounded(Tower::of(k, num, bounded(t_power(s_len))?))?);
        kept.push(Entry { lambda: e.lambda, value: s.p.coeffs().first().cloned().unwrap_or(zero.clone()) });
    }
    constrain(kept, &others)
}

/// The combinations of `entries` (as a basis) with Σ μₑ·xₑ = 0, x one tower number per entry,
/// each entry's λ and value combined alike.
fn constrain(entries: Vec<Entry>, xs: &[Tower]) -> Result<Vec<Entry>, Undecided> {
    if entries.is_empty() {
        return Ok(entries);
    }
    let basis = bounded(relations(xs))?;
    let mut out = Vec::with_capacity(basis.len());
    for mu in basis {
        let n = entries[0].lambda.len();
        let (mut lambda, mut value) = (vec![Rational::ZERO; n], Tower::Number(Rational::ZERO));
        for (m, e) in mu.iter().zip(&entries).filter(|(m, _)| !m.is_zero()) {
            for (l, el) in lambda.iter_mut().zip(&e.lambda) {
                *l = bounded(l.checked_add(&bounded(m.checked_mul(el))?))?;
            }
            value = bounded(value.checked_add(&bounded(e.value.checked_mul(&Tower::Number(m.clone())))?))?;
        }
        out.push(Entry { lambda, value });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    fn div(a: &Tower, b: &Tower) -> Tower {
        a.checked_div(b).unwrap()
    }

    #[test]
    fn logarithmic_derivatives_are_recognized() {
        // ℚ(x, eˣ): 1/x = D(x)/x; 3 − 2/(x + 1) = D(e^(3x)/(x + 1)²)/…; 1/x² is no Dz/z
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let e = levels.push(Monomial::Exp(x.clone())).unwrap();
        let eta = levels.rate(e);
        assert_eq!(cancellation(&levels, 1, &div(&q(1), &x), None), Ok(Some(Rational::ZERO)));
        assert_eq!(cancellation(&levels, 1, &div(&q(1), &x.checked_mul(&x).unwrap()), None), Ok(None));
        assert_eq!(cancellation(&levels, 1, &x, None), Ok(None));
        // with η = 1 free: 3 − 2/(x + 1) − r·1 is Dz/z for r = 3
        let w = q(3).checked_sub(&div(&q(2), &x.checked_add(&q(1)).unwrap())).unwrap();
        assert_eq!(cancellation(&levels, 1, &w, Some(&eta)), Ok(Some(Rational::integer(3))));
        // over ℚ(x, eˣ) itself: eˣ/(eˣ + 1) = D(eˣ + 1)/(eˣ + 1), and x isn't one
        let t = Tower::symbol(e);
        let w = div(&t, &t.checked_add(&q(1)).unwrap());
        assert_eq!(cancellation(&levels, e, &w, None), Ok(Some(Rational::ZERO)));
        assert_eq!(cancellation(&levels, e, &x, None), Ok(None));
        // 1 is D(eˣ)/eˣ
        assert_eq!(cancellation(&levels, e, &q(1), None), Ok(Some(Rational::ZERO)));
    }

    #[test]
    fn residues_must_be_rational_not_only_constant() {
        // I3g: 1/(x² + 1) has the constant residues ±i/2, so it's an atan's derivative, no
        // ℚ-combination of Dz/z; 2x/(x² + 1) = D(x² + 1)/(x² + 1) is one
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let _ = levels.push(Monomial::Atan(x.clone())).unwrap();
        let d = x.checked_mul(&x).unwrap().checked_add(&q(1)).unwrap();
        assert_eq!(cancellation(&levels, 1, &div(&q(1), &d), None), Ok(None));
        assert_eq!(cancellation(&levels, 1, &div(&x.times(2).unwrap(), &d), None), Ok(Some(Rational::ZERO)));
    }
}
