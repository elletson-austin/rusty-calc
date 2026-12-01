//! ℚ(t): fractions of polynomials in one variable t, a `Field` (I3c): the coefficients of
//! the polynomials in x that the Rothstein–Trager resultant and the Lazard–Rioboo–Trager
//! subresultants are worked out over (D and A − t·D′ have coefficients in ℚ[t]).
//! The subresultants' divisions are exact in ℚ[t], so what comes out has denominator 1;
//! the field is only the room the algorithm works in.
//!
//! Kept in lowest terms with a monic denominator, so each value has one form and `==` is
//! equality of values.

use crate::cas::poly::Poly;
use crate::exact::{Field, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatFn {
    num: Poly,
    /// Monic, and sharing no factor with `num`; 1 when `num` is 0.
    den: Poly,
}

impl RatFn {
    /// The polynomial p, as a fraction p/1.
    pub fn poly(p: Poly) -> RatFn {
        RatFn { num: p, den: one() }
    }

    /// num/den in lowest terms; `None` for den 0 or past a bound.
    pub fn of(num: Poly, den: Poly) -> Option<RatFn> {
        let lead = den.lead()?;
        if num.is_zero() {
            return Some(RatFn::poly(num));
        }
        let g = num.gcd(&den)?;
        let (num, den) = (exact_quotient(&num, &g)?, exact_quotient(&den, &g)?);
        let lead = den.lead().unwrap_or(lead);
        let inverse = Rational::ONE.checked_div(&lead)?;
        Some(RatFn { num: num.checked_scale(&inverse)?, den: den.checked_scale(&inverse)? })
    }

    /// The polynomial this is, when its denominator is 1.
    pub fn as_poly(&self) -> Option<&Poly> {
        (self.den == one()).then_some(&self.num)
    }
}

fn one() -> Poly {
    Poly::constant(Rational::ONE)
}

/// a/b when b divides a exactly.
fn exact_quotient(a: &Poly, b: &Poly) -> Option<Poly> {
    let (q, r) = a.div_rem(b)?;
    r.is_zero().then_some(q)
}

impl Field for RatFn {
    fn zero(&self) -> RatFn {
        RatFn::poly(Poly::zero())
    }

    fn one(&self) -> RatFn {
        RatFn::poly(one())
    }

    fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    fn checked_add(&self, other: &RatFn) -> Option<RatFn> {
        if self.den == other.den {
            return RatFn::of(self.num.checked_add(&other.num)?, self.den.clone());
        }
        let num = self.num.checked_mul(&other.den)?.checked_add(&other.num.checked_mul(&self.den)?)?;
        RatFn::of(num, self.den.checked_mul(&other.den)?)
    }

    fn checked_sub(&self, other: &RatFn) -> Option<RatFn> {
        self.checked_add(&other.negate())
    }

    fn checked_mul(&self, other: &RatFn) -> Option<RatFn> {
        RatFn::of(self.num.checked_mul(&other.num)?, self.den.checked_mul(&other.den)?)
    }

    fn checked_div(&self, other: &RatFn) -> Option<RatFn> {
        RatFn::of(self.num.checked_mul(&other.den)?, self.den.checked_mul(&other.num)?)
    }

    fn negate(&self) -> RatFn {
        RatFn { num: -self.num.clone(), den: self.den.clone() }
    }

    fn times(&self, k: i64) -> Option<RatFn> {
        RatFn::of(self.num.checked_scale(&Rational::integer(i128::from(k)))?, self.den.clone())
    }

    /// Each operation multiplies polynomials and takes a gcd: about (terms × number size)²
    /// steps on i128s.
    fn size(&self) -> usize {
        let terms = self.num.coeffs().len().max(self.den.coeffs().len()).max(1);
        terms.saturating_mul(self.num.size().max(self.den.size()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(coeffs: &[i128]) -> Poly {
        Poly::new(coeffs.iter().map(|&c| Rational::integer(c)).collect()).unwrap()
    }

    #[test]
    fn fractions_are_kept_in_lowest_terms() {
        // (t² − 1)/(2t − 2) = (t + 1)/2, written with a monic denominator: (t/2 + 1/2)/1
        let f = RatFn::of(p(&[-1, 0, 1]), p(&[-2, 2])).unwrap();
        assert_eq!(f.as_poly(), Some(&p(&[1, 1]).checked_scale(&Rational::new(1, 2).unwrap()).unwrap()));
        // 1/t + 1/(t + 1) = (2t + 1)/(t² + t), and back: minus 1/t is 1/(t + 1)
        let (a, b) = (RatFn::of(p(&[1]), p(&[0, 1])).unwrap(), RatFn::of(p(&[1]), p(&[1, 1])).unwrap());
        let sum = a.checked_add(&b).unwrap();
        assert_eq!(sum, RatFn::of(p(&[1, 2]), p(&[0, 1, 1])).unwrap());
        assert_eq!(sum.checked_sub(&a), Some(b.clone()));
        assert_eq!(a.checked_div(&a), Some(a.one()));
        assert!(a.checked_div(&a.zero()).is_none());
    }
}
