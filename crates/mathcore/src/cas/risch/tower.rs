//! The numbers of a tower of fields, ℚ ⊂ ℚ(t₁) ⊂ ℚ(t₁, t₂) ⊂ ⋯ (I3d,
//! docs/design/cas/i3-risch.md, "I3d decided", decision 4): what the Risch algorithm's
//! polynomials have as coefficients. Level 0 is ℚ; level k adds one symbol tₖ, and its
//! numbers are fractions of polynomials in tₖ whose coefficients are numbers of the levels
//! below:
//!
//! ```text
//! 3/4                    level 0   Number(3/4)
//! (t₁² + 1)/t₁           level 1   a fraction of polynomials in t₁ over ℚ
//! t₂/(t₁·t₂ + 1)         level 2   a fraction of polynomials in t₂ over level 1
//! ```
//!
//! A `Tower` is only a number: it doesn't know what its symbols stand for (x, ln x, eˣ,
//! or the t of the Rothstein–Trager resultant). That, and each symbol's derivative, is the
//! tower's description, a separate value passed to what needs it.
//!
//! One form per value, so `==` is equality of values: a number is kept at the lowest level
//! it belongs to (a fraction whose numerator and denominator are both constants is the
//! constant, one level down: (2t₁)/t₁ is 2), in lowest terms, with a monic denominator.

use crate::cas::mpoly::MPoly;
use crate::cas::poly::Poly;
use crate::exact::{Field, Rational};

/// A number at `level` as (numerator, denominator), polynomials in t_level.
pub type Parts = (Poly<Tower>, Poly<Tower>);

/// A number at some level of a tower (see the module's comment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tower {
    /// Level 0.
    Number(Rational),
    /// Level 1 or more; never a constant over the level below (that is kept one level down).
    Fraction(Box<Fraction>),
}

/// num/den at `level`: polynomials in t_level whose coefficients are below `level`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fraction {
    level: usize,
    /// Not zero, sharing no factor with `den`; `num` or `den` has degree 1 or more.
    num: Poly<Tower>,
    /// Monic.
    den: Poly<Tower>,
}

impl Tower {
    /// The level this number lives at: 0 for a rational.
    pub fn level(&self) -> usize {
        match self {
            Tower::Number(_) => 0,
            Tower::Fraction(f) => f.level,
        }
    }

    /// t_level itself.
    pub fn symbol(level: usize) -> Tower {
        assert!(level > 0, "level 0 is ℚ, which adds no symbol");
        let one = Tower::Number(Rational::ONE);
        let t = Poly::new(vec![one.zero(), one.clone()]).expect("degree 1 is within the limit");
        Tower::Fraction(Box::new(Fraction { level, num: t, den: Poly::constant(one) }))
    }

    /// p as a number at `level`, for a polynomial in t_level whose coefficients are below
    /// `level`; `None` past a bound.
    pub fn poly(level: usize, p: Poly<Tower>) -> Option<Tower> {
        Tower::of(level, p, Poly::constant(Tower::Number(Rational::ONE)))
    }

    /// num/den at `level` in lowest terms (one level down when that's a constant); `None`
    /// for den 0 or past a bound.
    pub fn of(level: usize, num: Poly<Tower>, den: Poly<Tower>) -> Option<Tower> {
        assert!(level > 0, "level 0 is ℚ, which has no fractions of polynomials");
        let below = |p: &Poly<Tower>| p.coeffs().iter().all(|c| c.level() < level);
        assert!(below(&num) && below(&den), "a fraction's coefficients are below its level");
        den.lead()?;
        if num.is_zero() {
            return Some(Tower::Number(Rational::ZERO));
        }
        // a constant shares no factor of degree 1 or more: no gcd to take (the common
        // case, and the gcd is what costs in a tall tower)
        let (num, den) = if num.degree() == Some(0) || den.degree() == Some(0) {
            (num, den)
        } else {
            let g = gcd(level, &num, &den)?;
            (exact_quotient(&num, &g)?, exact_quotient(&den, &g)?)
        };
        let (num, den) = (num.checked_scale(&den.lead()?.one().checked_div(&den.lead()?)?)?, den.monic()?);
        if num.degree() == Some(0) && den.degree() == Some(0) {
            return num.lead(); // den is 1
        }
        Some(Tower::Fraction(Box::new(Fraction { level, num, den })))
    }

    /// This number as a polynomial in t_level (a constant when it's from below), when its
    /// denominator is 1. `level` is at least this number's.
    pub fn as_poly(&self, level: usize) -> Option<Poly<Tower>> {
        let (num, den) = self.parts(level);
        (den.degree() == Some(0)).then_some(num)
    }

    /// This number as a polynomial in t₁ over ℚ, when it is one (level 0 or 1, denominator
    /// 1): the way back to `Poly` for code over ℚ(t).
    pub fn as_rational_poly(&self) -> Option<Poly> {
        if self.level() > 1 {
            return None;
        }
        rational_poly(&self.as_poly(1)?)
    }

    /// A polynomial in t₁ over ℚ, as a number at level 1 (or 0 when it's a constant).
    pub fn of_rational_poly(p: &Poly) -> Option<Tower> {
        let coeffs = p.coeffs().iter().map(|c| Tower::Number(c.clone())).collect();
        Tower::poly(1, Poly::new(coeffs)?)
    }

    /// Its value where t₁, t₂, … are `point[0]`, `point[1]`, … (as if they were independent
    /// variables, which a tower's symbols are: no polynomial relation holds between them).
    /// `None` at a pole, or past a bound. `point` has a value for every level up to this
    /// number's.
    pub fn value_at(&self, point: &[Rational]) -> Option<Rational> {
        match self {
            Tower::Number(q) => Some(q.clone()),
            Tower::Fraction(f) => {
                let t = &point[f.level - 1];
                let value = |p: &Poly<Tower>| -> Option<Rational> {
                    let mut sum = Rational::ZERO;
                    for c in p.coeffs().iter().rev() {
                        sum = Field::checked_add(&Field::checked_mul(&sum, t)?, &c.value_at(point)?)?;
                    }
                    Some(sum)
                };
                Field::checked_div(&value(&f.num)?, &value(&f.den)?)
            }
        }
    }

    /// (num, den) as polynomials in t_level, for `level` at least this number's: a number
    /// from below is the constant num/1.
    pub fn parts(&self, level: usize) -> Parts {
        debug_assert!(level >= self.level(), "a number is only seen from its level or above");
        match self {
            Tower::Fraction(f) if f.level == level => (f.num.clone(), f.den.clone()),
            _ => (Poly::constant(self.clone()), Poly::constant(self.one())),
        }
    }

    /// The level two numbers are combined at, and both as (num, den) there; `None` when
    /// both are rationals.
    fn together(&self, other: &Tower) -> Option<(usize, [Parts; 2])> {
        let level = self.level().max(other.level());
        (level > 0).then(|| (level, [self.parts(level), other.parts(level)]))
    }
}

/// The monic gcd of two polynomials in t_level. Over ℚ by primes (`Poly::gcd`). Otherwise,
/// unless it's shown to be 1 first (`coprime`), as a gcd of polynomials in t₁ … t_level
/// over ℚ (`MPoly::gcd`, Brown's modular algorithm): the symbols are independent, so with
/// their denominators cleared (factors without t_level, which are numbers of the field
/// below) a and b have the same gcd there, up to such a factor. Euclid's algorithm in the
/// field below did arithmetic a level down at every step, which took gcds there, and so
/// on down: its cost multiplied level by level (nine nested ln(1/u + x²) didn't finish in
/// minutes, I3d), so it was bounded. This one doesn't nest.
fn gcd(level: usize, a: &Poly<Tower>, b: &Poly<Tower>) -> Option<Poly<Tower>> {
    if let (Some(a), Some(b)) = (rational_poly(a), rational_poly(b)) {
        let g = a.gcd(&b)?.monic()?;
        return Poly::new(g.coeffs().iter().map(|c| Tower::Number(c.clone())).collect());
    }
    if (0..COPRIME_TRIES).any(|i| coprime(a, b, i) == Some(true)) {
        return Some(Poly::constant(Tower::Number(Rational::ONE)));
    }
    let (a, b) = (flat_poly(a, level, level)?.0, flat_poly(b, level, level)?.0);
    let g = a.gcd(&b)?;
    let coeffs = g.powers_of(level - 1).iter().map(|c| unflat(c, level - 1)).collect::<Option<_>>()?;
    Poly::new(coeffs)?.monic()
}

/// A number as num/den, polynomials in t₁ … t_vars over ℚ (t_k is variable k − 1), not
/// in lowest terms.
fn flat(t: &Tower, vars: usize) -> Option<(MPoly, MPoly)> {
    match t {
        Tower::Number(q) => Some((MPoly::constant(vars, q.clone()), MPoly::constant(vars, Rational::ONE))),
        Tower::Fraction(f) => {
            let (num, num_den) = flat_poly(&f.num, f.level, vars)?;
            let (den, den_den) = flat_poly(&f.den, f.level, vars)?;
            Some((num.checked_mul(&den_den)?, den.checked_mul(&num_den)?))
        }
    }
}

/// A polynomial in t_level as num/den over ℚ (`flat`): den is the product of its
/// coefficients' different denominators, so it has no t_level.
fn flat_poly(p: &Poly<Tower>, level: usize, vars: usize) -> Option<(MPoly, MPoly)> {
    let (mut num, mut den) = (MPoly::zero(vars), MPoly::constant(vars, Rational::ONE));
    for (k, c) in p.coeffs().iter().enumerate().filter(|(_, c)| !c.is_zero()) {
        let (n, d) = flat(c, vars)?;
        let term = n.times_power(level - 1, u32::try_from(k).ok()?)?;
        if d == den {
            num = num.checked_add(&term)?;
        } else {
            num = num.checked_mul(&d)?.checked_add(&term.checked_mul(&den)?)?;
            den = den.checked_mul(&d)?;
        }
    }
    Some((num, den))
}

/// A polynomial in t₁ … t_level over ℚ as a number at `level` (or below, when it is).
fn unflat(m: &MPoly, level: usize) -> Option<Tower> {
    if level == 0 {
        return Some(Tower::Number(m.lead().map_or(Rational::ZERO, |(_, c)| c.clone())));
    }
    let coeffs = m.powers_of(level - 1).iter().map(|c| unflat(c, level - 1)).collect::<Option<_>>()?;
    Tower::poly(level, Poly::new(coeffs)?)
}

/// How many points `coprime` tries before `MPoly::gcd` is left to decide.
const COPRIME_TRIES: usize = 2;

/// Whether a and b (polynomials in t_k, coefficients from below) are shown to have gcd 1
/// at the i-th point: the symbols below t_k given rational values (`point`), so a and b
/// become polynomials over ℚ, whose gcd is cheap. A common factor g of degree d ≥ 1 would
/// still divide both there, with degree d where its lead isn't 0, and its lead divides a's;
/// so if both leads are nonzero there and the gcd there is 1, the gcd is 1. `Some(false)`
/// when the gcd there isn't 1 (there may be a common factor, or the point is unlucky);
/// `None` at a pole.
fn coprime(a: &Poly<Tower>, b: &Poly<Tower>, i: usize) -> Option<bool> {
    let below = a.coeffs().iter().chain(b.coeffs()).map(Tower::level).max().unwrap_or(0);
    let p = point(i, below)?;
    let at = |poly: &Poly<Tower>| -> Option<Poly> {
        Poly::new(poly.coeffs().iter().map(|c| c.value_at(&p)).collect::<Option<_>>()?)
    };
    let (a_p, b_p) = (at(a)?, at(b)?);
    if a_p.degree() != a.degree() || b_p.degree() != b.degree() {
        return Some(false); // a lead is 0 there
    }
    Some(a_p.gcd(&b_p)?.degree() == Some(0))
}

/// The i-th of a sequence of points, a value for each of t₁ … t_levels: small fractions
/// that differ from point to point and from level to level (any would do; these keep the
/// numbers small). For evaluating a tower's numbers where its symbols are independent:
/// here and in the structure theorems' linear systems.
pub fn point(i: usize, levels: usize) -> Option<Vec<Rational>> {
    (0..levels)
        .map(|k| {
            let (i, k) = (i128::try_from(i).ok()?, i128::try_from(k).ok()?);
            Rational::new((7 * i + 13 * k + 3) % 29 - 11, (5 * i + 3 * k) % 7 + 2)
        })
        .collect()
}

/// The same polynomial over ℚ, when every coefficient is a rational.
fn rational_poly(p: &Poly<Tower>) -> Option<Poly> {
    let coeffs = p.coeffs().iter().map(|c| match c {
        Tower::Number(q) => Some(q.clone()),
        Tower::Fraction(_) => None,
    });
    Poly::new(coeffs.collect::<Option<_>>()?)
}

/// a/b when b divides a exactly.
fn exact_quotient(a: &Poly<Tower>, b: &Poly<Tower>) -> Option<Poly<Tower>> {
    let (q, r) = a.div_rem(b)?;
    r.is_zero().then_some(q)
}

impl Field for Tower {
    fn zero(&self) -> Tower {
        Tower::Number(Rational::ZERO)
    }

    fn one(&self) -> Tower {
        Tower::Number(Rational::ONE)
    }

    fn is_zero(&self) -> bool {
        matches!(self, Tower::Number(q) if q.is_zero())
    }

    fn checked_add(&self, other: &Tower) -> Option<Tower> {
        let Some((level, [(a, b), (c, d)])) = self.together(other) else {
            return Field::checked_add(self.as_number(), other.as_number()).map(Tower::Number);
        };
        if b == d {
            return Tower::of(level, a.checked_add(&c)?, b);
        }
        Tower::of(level, a.checked_mul(&d)?.checked_add(&c.checked_mul(&b)?)?, b.checked_mul(&d)?)
    }

    fn checked_sub(&self, other: &Tower) -> Option<Tower> {
        self.checked_add(&other.negate())
    }

    fn checked_mul(&self, other: &Tower) -> Option<Tower> {
        let Some((level, [(a, b), (c, d)])) = self.together(other) else {
            return Field::checked_mul(self.as_number(), other.as_number()).map(Tower::Number);
        };
        Tower::of(level, a.checked_mul(&c)?, b.checked_mul(&d)?)
    }

    fn checked_div(&self, other: &Tower) -> Option<Tower> {
        let Some((level, [(a, b), (c, d)])) = self.together(other) else {
            return Field::checked_div(self.as_number(), other.as_number()).map(Tower::Number);
        };
        Tower::of(level, a.checked_mul(&d)?, b.checked_mul(&c)?)
    }

    fn negate(&self) -> Tower {
        match self {
            Tower::Number(q) => Tower::Number(q.negate()),
            Tower::Fraction(f) => Tower::Fraction(Box::new(Fraction {
                level: f.level,
                num: -f.num.clone(),
                den: f.den.clone(),
            })),
        }
    }

    fn times(&self, k: i64) -> Option<Tower> {
        match self {
            Tower::Number(q) => q.times(k).map(Tower::Number),
            Tower::Fraction(f) => {
                let k = Tower::Number(Rational::integer(i128::from(k)));
                Tower::of(f.level, f.num.checked_scale(&k)?, f.den.clone())
            }
        }
    }

    /// Each operation multiplies polynomials and takes a gcd: about (terms × coefficient
    /// size)² steps on i128s, the coefficients' sizes counted the same way one level down.
    fn size(&self) -> usize {
        match self {
            Tower::Number(q) => q.size(),
            Tower::Fraction(f) => {
                let terms = f.num.coeffs().len().max(f.den.coeffs().len()).max(1);
                terms.saturating_mul(f.num.size().max(f.den.size()))
            }
        }
    }
}

impl Tower {
    /// The rational this is, for arithmetic at level 0 (both numbers are rationals there).
    fn as_number(&self) -> &Rational {
        match self {
            Tower::Number(q) => q,
            Tower::Fraction(_) => unreachable!("only called when both numbers are at level 0"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    /// A polynomial in t_level with these coefficients, lowest power first.
    fn p(coeffs: Vec<Tower>) -> Poly<Tower> {
        Poly::new(coeffs).unwrap()
    }

    fn frac(level: usize, num: Vec<Tower>, den: Vec<Tower>) -> Tower {
        Tower::of(level, p(num), p(den)).unwrap()
    }

    #[test]
    fn fractions_are_kept_in_lowest_terms() {
        // (t² − 1)/(2t − 2) = (t + 1)/2, written with a monic denominator: (t/2 + 1/2)/1
        let f = frac(1, vec![q(-1), q(0), q(1)], vec![q(-2), q(2)]);
        let half = Tower::Number(Rational::new(1, 2).unwrap());
        assert_eq!(f, Tower::poly(1, p(vec![half.clone(), half])).unwrap());
        // 1/t + 1/(t + 1) = (2t + 1)/(t² + t), and back: minus 1/t is 1/(t + 1)
        let (a, b) = (frac(1, vec![q(1)], vec![q(0), q(1)]), frac(1, vec![q(1)], vec![q(1), q(1)]));
        let sum = a.checked_add(&b).unwrap();
        assert_eq!(sum, frac(1, vec![q(1), q(2)], vec![q(0), q(1), q(1)]));
        assert_eq!(sum.checked_sub(&a), Some(b.clone()));
        assert_eq!(a.checked_div(&a), Some(a.one()));
        assert!(a.checked_div(&a.zero()).is_none());
    }

    #[test]
    fn a_number_lives_at_the_lowest_level_it_belongs_to() {
        let (t1, t2) = (Tower::symbol(1), Tower::symbol(2));
        // 2t₁/t₁ is 2, at level 0
        assert_eq!(t1.times(2).unwrap().checked_div(&t1), Some(q(2)));
        // (t₁·t₂)/t₂ is t₁, at level 1
        let product = t1.checked_mul(&t2).unwrap();
        assert_eq!(product.level(), 2);
        assert_eq!(product.checked_div(&t2), Some(t1.clone()));
        // t₂ − t₂ + t₁ is t₁
        assert_eq!(t2.checked_sub(&t2).unwrap().checked_add(&t1), Some(t1.clone()));
        // a polynomial in t₂ whose coefficients mix levels 0 and 1: t₁·t₂ + 3, over t₁
        let mixed = Tower::poly(2, p(vec![q(3), t1.clone()])).unwrap();
        assert_eq!(mixed.checked_sub(&q(3)).unwrap().checked_div(&t1), Some(t2));
    }

    #[test]
    fn common_factors_cancel_high_in_a_tall_tower() {
        // (a·b)/(c·b) is a/c, b a factor of degree 2 in t₆ whose coefficients run down to
        // t₁: Euclid's algorithm in the field below took gcds a level down at every step,
        // and so on down (bounded, it refused this); the gcd over ℚ in t₁ … t₆ doesn't nest
        let t: Vec<Tower> = (1..=6).map(Tower::symbol).collect();
        let sum = |xs: &[Tower]| xs.iter().fold(q(0), |s, x| s.checked_add(x).unwrap());
        let mul = |x: &Tower, y: &Tower| x.checked_mul(y).unwrap();
        let over = |x: &Tower, y: &Tower| x.checked_div(y).unwrap();
        let b = sum(&[mul(&t[5], &t[5]), mul(&mul(&t[4], &t[3]), &t[5]), over(&q(1), &t[0]), t[2].clone()]);
        let a = sum(&[mul(&t[5], &t[1]), over(&t[4], &t[2]), q(3)]);
        let c = sum(&[t[5].clone(), mul(&t[3], &t[3]), over(&q(-1), &sum(&[t[0].clone(), q(1)]))]);
        let quotient = over(&mul(&a, &b), &mul(&c, &b));
        assert_eq!(quotient, over(&a, &c));
    }

    #[test]
    fn the_way_back_to_rational_polynomials() {
        let r = |c: &[i128]| Poly::new(c.iter().map(|&n| Rational::integer(n)).collect()).unwrap();
        let t = Tower::of_rational_poly(&r(&[1, 0, 3])).unwrap();
        assert_eq!(t.as_rational_poly(), Some(r(&[1, 0, 3])));
        assert_eq!(q(5).as_rational_poly(), Some(r(&[5])));
        assert_eq!(Tower::of_rational_poly(&r(&[7])), Some(q(7)));
        assert_eq!(t.checked_div(&Tower::symbol(1)).unwrap().as_rational_poly(), None);
        assert_eq!(Tower::symbol(2).as_rational_poly(), None);
    }

    /// A number at level 0, 1 or 2 with small coefficients, built by arithmetic (so in its
    /// one form), from a list of small whole numbers.
    fn element() -> impl Strategy<Value = Tower> {
        (0..3usize, prop::collection::vec(-3i128..=3, 1..=6)).prop_map(|(level, ns)| {
            let mut value = q(0);
            for (k, n) in ns.into_iter().enumerate() {
                // n · t_level^k, or n · t₁^k·t₂ for alternate terms at level 2
                let symbol = if level == 0 { q(1) } else { Tower::symbol(1 + k % level) };
                let mut term = q(n);
                for _ in 0..k.min(2) {
                    term = term.checked_mul(&symbol).unwrap();
                }
                value = if k % 3 == 2 && !term.is_zero() {
                    value.checked_add(&q(1).checked_div(&term).unwrap()).unwrap()
                } else {
                    value.checked_add(&term).unwrap()
                };
            }
            value
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

        /// The field laws, on numbers of mixed levels: each value has one form, so the
        /// two sides are equal as data.
        #[test]
        fn towers_obey_the_field_laws(a in element(), b in element(), c in element()) {
            let add = |x: &Tower, y: &Tower| x.checked_add(y).unwrap();
            let mul = |x: &Tower, y: &Tower| x.checked_mul(y).unwrap();
            prop_assert_eq!(add(&a, &b), add(&b, &a));
            prop_assert_eq!(mul(&a, &b), mul(&b, &a));
            prop_assert_eq!(add(&add(&a, &b), &c), add(&a, &add(&b, &c)));
            prop_assert_eq!(mul(&mul(&a, &b), &c), mul(&a, &mul(&b, &c)));
            prop_assert_eq!(mul(&a, &add(&b, &c)), add(&mul(&a, &b), &mul(&a, &c)));
            prop_assert_eq!(a.checked_sub(&a).unwrap(), a.zero());
            if !b.is_zero() {
                prop_assert_eq!(mul(&a, &b).checked_div(&b).unwrap(), a.clone());
            }
            prop_assert_eq!(a.times(3).unwrap(), add(&add(&a, &a), &a));
        }
    }
}
