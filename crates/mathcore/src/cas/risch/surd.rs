//! K(√w): numbers a + b√w over a field K, for one rational w that isn't a square, a `Field`
//! (I3c over ℚ; I3e2 over a tower). The roots of a quadratic factor of the Rothstein–Trager
//! resultant live here, and so do the polynomials Rioboo's conversion to atan works on when
//! those roots are complex (α = u ± i√w: the real and imaginary parts of S(α, x)). Each
//! number carries its w, as a `ModP` carries its p.
//!
//! A field because w isn't a square in K: a² − b²w = 0 only for a = b = 0, so every number
//! but 0 has an inverse, (a − b√w)/(a² − b²w). Over ℚ that's checked; over a tower it holds
//! because a tower's constants are ℚ (each level is transcendental), and √w is a constant.

use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surd<K = Rational> {
    pub a: K,
    pub b: K,
    w: K,
}

impl Surd {
    /// a + b√w; `None` when w is a square (then √w is rational, and this isn't a field).
    pub fn new(a: Rational, b: Rational, w: Rational) -> Option<Surd> {
        (w.sqrt_exact().is_none()).then_some(Surd { a, b, w })
    }
}

impl Surd<Tower> {
    /// a + b√w over a tower, for a rational w; `None` when w is a square.
    pub fn over_tower(a: Tower, b: Tower, w: &Rational) -> Option<Surd<Tower>> {
        (w.sqrt_exact().is_none()).then(|| Surd { a, b, w: Tower::Number(w.clone()) })
    }
}

impl<K: Field> Surd<K> {
    /// The number r of K, in K(√w).
    pub fn lift(&self, r: K) -> Surd<K> {
        Surd { b: r.zero(), a: r, w: self.w.clone() }
    }

    pub fn w(&self) -> &K {
        &self.w
    }

    fn with(&self, a: K, b: K) -> Surd<K> {
        Surd { a, b, w: self.w.clone() }
    }

    fn same(&self, other: &Surd<K>) {
        assert_eq!(self.w, other.w, "numbers in different K(√w) never meet");
    }
}

impl<K: Field> Field for Surd<K> {
    fn zero(&self) -> Surd<K> {
        self.lift(self.a.zero())
    }

    fn one(&self) -> Surd<K> {
        self.lift(self.a.one())
    }

    fn is_zero(&self) -> bool {
        self.a.is_zero() && self.b.is_zero()
    }

    fn checked_add(&self, other: &Surd<K>) -> Option<Surd<K>> {
        self.same(other);
        Some(self.with(self.a.checked_add(&other.a)?, self.b.checked_add(&other.b)?))
    }

    fn checked_sub(&self, other: &Surd<K>) -> Option<Surd<K>> {
        self.same(other);
        Some(self.with(self.a.checked_sub(&other.a)?, self.b.checked_sub(&other.b)?))
    }

    /// (a + b√w)(c + d√w) = (ac + bdw) + (ad + bc)√w.
    fn checked_mul(&self, other: &Surd<K>) -> Option<Surd<K>> {
        self.same(other);
        let (a, b, c, d) = (&self.a, &self.b, &other.a, &other.b);
        let rational = a.checked_mul(c)?.checked_add(&b.checked_mul(d)?.checked_mul(&self.w)?)?;
        let surd = a.checked_mul(d)?.checked_add(&b.checked_mul(c)?)?;
        Some(self.with(rational, surd))
    }

    /// Times the conjugate over the norm: 1/(c + d√w) = (c − d√w)/(c² − d²w).
    fn checked_div(&self, other: &Surd<K>) -> Option<Surd<K>> {
        self.same(other);
        let (c, d) = (&other.a, &other.b);
        let norm = c.checked_mul(c)?.checked_sub(&d.checked_mul(d)?.checked_mul(&self.w)?)?;
        if norm.is_zero() {
            return None; // other is 0 (w isn't a square)
        }
        let conjugate = self.with(c.checked_div(&norm)?, d.negate().checked_div(&norm)?);
        self.checked_mul(&conjugate)
    }

    fn negate(&self) -> Surd<K> {
        self.with(self.a.negate(), self.b.negate())
    }

    fn times(&self, k: i64) -> Option<Surd<K>> {
        Some(self.with(self.a.times(k)?, self.b.times(k)?))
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
