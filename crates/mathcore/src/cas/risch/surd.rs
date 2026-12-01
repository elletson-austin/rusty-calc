//! ℚ(√w): numbers a + b√w for one rational w that isn't a square, a `Field` (I3c). The roots
//! of a quadratic factor of the Rothstein–Trager resultant live here, and so do the
//! polynomials Rioboo's conversion to atan works on when those roots are complex
//! (α = u ± i√w: the real and imaginary parts of S(α, x)). Each number carries its w, as
//! a `ModP` carries its p.
//!
//! A field because w isn't a square: a² − b²w = 0 only for a = b = 0, so every number but
//! 0 has an inverse, (a − b√w)/(a² − b²w).

use crate::exact::{Field, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surd {
    pub a: Rational,
    pub b: Rational,
    w: Rational,
}

impl Surd {
    /// a + b√w; `None` when w is a square (then √w is rational, and this isn't a field).
    pub fn new(a: Rational, b: Rational, w: Rational) -> Option<Surd> {
        (w.sqrt_exact().is_none()).then_some(Surd { a, b, w })
    }

    /// The rational number r, in ℚ(√w).
    pub fn rational(&self, r: Rational) -> Surd {
        Surd { a: r, b: Rational::ZERO, w: self.w.clone() }
    }

    pub fn w(&self) -> &Rational {
        &self.w
    }

    fn with(&self, a: Rational, b: Rational) -> Surd {
        Surd { a, b, w: self.w.clone() }
    }

    fn same(&self, other: &Surd) {
        assert_eq!(self.w, other.w, "numbers in different ℚ(√w) never meet");
    }
}

impl Field for Surd {
    fn zero(&self) -> Surd {
        self.rational(Rational::ZERO)
    }

    fn one(&self) -> Surd {
        self.rational(Rational::ONE)
    }

    fn is_zero(&self) -> bool {
        self.a.is_zero() && self.b.is_zero()
    }

    fn checked_add(&self, other: &Surd) -> Option<Surd> {
        self.same(other);
        Some(self.with(self.a.checked_add(&other.a)?, self.b.checked_add(&other.b)?))
    }

    fn checked_sub(&self, other: &Surd) -> Option<Surd> {
        self.same(other);
        Some(self.with(self.a.checked_sub(&other.a)?, self.b.checked_sub(&other.b)?))
    }

    /// (a + b√w)(c + d√w) = (ac + bdw) + (ad + bc)√w.
    fn checked_mul(&self, other: &Surd) -> Option<Surd> {
        self.same(other);
        let (a, b, c, d) = (&self.a, &self.b, &other.a, &other.b);
        let rational = a.checked_mul(c)?.checked_add(&b.checked_mul(d)?.checked_mul(&self.w)?)?;
        let surd = a.checked_mul(d)?.checked_add(&b.checked_mul(c)?)?;
        Some(self.with(rational, surd))
    }

    /// Times the conjugate over the norm: 1/(c + d√w) = (c − d√w)/(c² − d²w).
    fn checked_div(&self, other: &Surd) -> Option<Surd> {
        self.same(other);
        let (c, d) = (&other.a, &other.b);
        let norm = c.checked_mul(c)?.checked_sub(&d.checked_mul(d)?.checked_mul(&self.w)?)?;
        if norm.is_zero() {
            return None; // other is 0 (w isn't a square)
        }
        let conjugate = self.with(c.checked_div(&norm)?, (-d).checked_div(&norm)?);
        self.checked_mul(&conjugate)
    }

    fn negate(&self) -> Surd {
        self.with(-&self.a, -&self.b)
    }

    fn times(&self, k: i64) -> Option<Surd> {
        let k = Rational::integer(i128::from(k));
        Some(self.with(self.a.checked_mul(&k)?, self.b.checked_mul(&k)?))
    }

    fn size(&self) -> usize {
        self.a.size().max(self.b.size()).max(self.w.size())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(a: i128, b: i128) -> Surd {
        Surd::new(Rational::integer(a), Rational::integer(b), Rational::integer(3)).unwrap()
    }

    #[test]
    fn arithmetic_in_q_of_root_3() {
        // (1 + 2√3)(1 − 2√3) = 1 − 12 = −11
        assert_eq!(s(1, 2).checked_mul(&s(1, -2)), Some(s(-11, 0)));
        // every nonzero number has an inverse: x·(1/x) = 1
        for (a, b) in [(1, 2), (0, 1), (5, -3), (-7, 0)] {
            let x = s(a, b);
            assert_eq!(x.checked_mul(&x.one().checked_div(&x).unwrap()), Some(x.one()), "{x:?}");
        }
        assert_eq!(s(1, 1).checked_div(&s(0, 0)), None);
        // √4 is rational: not a field
        assert!(Surd::new(Rational::ONE, Rational::ONE, Rational::integer(4)).is_none());
    }
}
