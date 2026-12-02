//! Hermite reduction (I3c over ℚ(x); I3e over K(t), docs/design/cas/i3-risch.md): the
//! rational part of ∫ a/d, by gcds alone, no factoring. Written once for any field and any
//! derivation D: over ℚ(x) D is d/dx; over a tower's K(t) it's D of the tower (`Levels`),
//! with t a monomial, so D of a polynomial in t is one again.
//!
//! ```text
//! ∫ 1/(x² + 1)²   = x/(2(x² + 1)) + ∫ 1/(2(x² + 1))     over ℚ(x)
//! ∫ −(1/x)/(t+1)² = 1/(t + 1)     + ∫ 0                  t = ln x, over ℚ(x)(t)
//! ```

use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::convert::{Undecided, bounded};
use crate::cas::risch::levels::Levels;
use crate::cas::risch::rational::MAX_LOG_DEGREE;
use crate::cas::risch::tower::Tower;
use crate::exact::Field;

/// f in K(t), t level j's symbol, split by Hermite reduction for the tower's integrators
/// (I3e): f = D(Σ fractions) + a/d + p, with a/d proper, d square-free (in t) and monic, and
/// p a polynomial in t. Over a primitive t (ln or atan; x at level 1) every square-free d is
/// normal, so the reduction always goes through.
pub struct Split {
    pub fractions: Vec<Tower>,
    pub a: Poly<Tower>,
    pub d: Poly<Tower>,
    pub p: Poly<Tower>,
}

/// f split at level j (see `Split`); `TooBig` past a bound (a denominator of degree past
/// `MAX_LOG_DEGREE` among them).
pub fn split(levels: &Levels, j: usize, f: &Tower) -> Result<Split, Undecided> {
    let (num, den) = f.parts(j);
    if den.degree().is_none_or(|d| d > MAX_LOG_DEGREE) {
        return Err(Undecided::TooBig);
    }
    let (p, remainder) = bounded(num.div_rem(&den))?;
    let derive = |q: &Poly<Tower>| levels.derivative_poly(j, q);
    let gcd = |a: &Poly<Tower>, b: &Poly<Tower>| a.monic_gcd(b);
    let Reduced { fractions, a, d } = bounded(hermite(&remainder, &den, gcd, derive))?;
    let fractions = fractions.into_iter().map(|(b, under)| Tower::of(j, b, under)).collect();
    // Hermite's remainder may have a polynomial part (D of the fractions' numerators)
    let (extra, a) = bounded(a.div_rem(&d))?;
    Ok(Split { fractions: bounded(fractions)?, a, d, p: bounded(p.checked_add(&extra))? })
}

/// What Hermite reduction gives for ∫ a/d: the rational part as fractions bᵢ/dᵢ, and what's
/// left, a*/d* with d* square-free (with respect to t), so ∫ a/d = Σ bᵢ/dᵢ + ∫ a*/d*.
pub struct Reduced<K: Field> {
    pub fractions: Vec<(Poly<K>, Poly<K>)>,
    pub a: Poly<K>,
    pub d: Poly<K>,
}

/// Hermite reduction, Mack's linear version (Bronstein §2.2 over ℚ(x), HermiteReduce in
/// §5.3 over K(t)): each round peels one multiplicity off d⁻ = gcd(d, d′) (′ = d/dt, which
/// splits d by multiplicity): with d* = d/d⁻ and d⁻* = d⁻/gcd(d⁻, d⁻′), solve
/// b·(−d*·Dd⁻/d⁻) + c·d⁻* = a; then ∫ a/(d*·d⁻) = b/d⁻ + ∫ (c − Db·d*/d⁻*)/(d*·gcd(d⁻, d⁻′)).
/// Why: D(b/d⁻) = Db/d⁻ − b·Dd⁻/d⁻², and the second term is where the solve puts a; the
/// solve has a solution because d⁻* is coprime to d*·Dd⁻/d⁻ (d is normal: each factor is
/// coprime to its D, which over K(t) needs t a monomial and d with no special factor).
///
/// `gcd` is a gcd of polynomials (any multiple of the monic one) and `derive` is D on them.
/// `None` when the solve fails (d isn't normal) or past a bound.
pub fn hermite<K: Field>(
    a: &Poly<K>,
    d: &Poly<K>,
    gcd: impl Fn(&Poly<K>, &Poly<K>) -> Option<Poly<K>>,
    derive: impl Fn(&Poly<K>) -> Option<Poly<K>>,
) -> Option<Reduced<K>> {
    let mut minus = gcd(d, &d.derivative()?)?;
    let star = d.exact_quotient(&minus)?;
    let mut a = a.clone();
    let mut fractions = Vec::new();
    // one round per multiplicity: at most deg d
    for _ in 0..=MAX_POLY_DEGREE {
        if minus.degree()? == 0 {
            return Some(Reduced { fractions, a, d: star });
        }
        let minus2 = gcd(&minus, &minus.derivative()?)?;
        let minus_star = minus.exact_quotient(&minus2)?;
        let left = -star.checked_mul(&derive(&minus)?)?.exact_quotient(&minus)?;
        let (b, c) = left.solve_bezout(&minus_star, &a)?;
        a = c.checked_sub(&derive(&b)?.checked_mul(&star.exact_quotient(&minus_star)?)?)?;
        fractions.push((b, minus));
        minus = minus2;
    }
    unreachable!("Hermite reduction takes one round per multiplicity")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::risch::levels::{Levels, Monomial};
    use crate::cas::risch::tower::Tower;
    use crate::exact::Rational;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    #[test]
    fn the_rational_part_over_a_tower() {
        // t = ln x: D(1/(t + 1)) = −(1/x)/(t + 1)², whose reduction is 1/(t + 1) and nothing
        // left; and D(x/t²) + 1/t, whose reduction leaves 1/t
        let mut levels = Levels::new("x");
        let t = levels.push(Monomial::Log { arg: Tower::symbol(1), abs: false }).unwrap();
        let p = |cs: Vec<Tower>| Poly::new(cs).unwrap();
        let gcd = |a: &Poly<Tower>, b: &Poly<Tower>| a.monic_gcd(b);
        let derive = |p: &Poly<Tower>| levels.derivative_poly(t, p);
        let value = |fractions: &[(Poly<Tower>, Poly<Tower>)]| {
            fractions
                .iter()
                .fold(q(0), |s, (b, d)| s.checked_add(&Tower::of(t, b.clone(), d.clone()).unwrap()).unwrap())
        };
        let minus_one_over_x = q(-1).checked_div(&Tower::symbol(1)).unwrap();
        let t_plus_one_squared = p(vec![q(1), q(2), q(1)]);
        let reduced = hermite(&p(vec![minus_one_over_x]), &t_plus_one_squared, gcd, derive).unwrap();
        assert_eq!(value(&reduced.fractions), Tower::of(t, p(vec![q(1)]), p(vec![q(1), q(1)])).unwrap());
        assert!(reduced.a.is_zero());
        // D(x/t²) = 1/t² − 2/t³, plus 1/t: (t² + t − 2)/t³
        let f = Tower::of(t, p(vec![q(-2), q(1), q(1)]), p(vec![q(0), q(0), q(0), q(1)])).unwrap();
        let (num, den) = f.parts(t);
        let reduced = hermite(&num, &den, gcd, derive).unwrap();
        assert_eq!(
            value(&reduced.fractions),
            Tower::of(t, p(vec![Tower::symbol(1)]), p(vec![q(0), q(0), q(1)])).unwrap()
        );
        assert_eq!(
            Tower::of(t, reduced.a, reduced.d).unwrap(),
            Tower::of(t, p(vec![q(1)]), p(vec![q(0), q(1)])).unwrap()
        );
    }
}
