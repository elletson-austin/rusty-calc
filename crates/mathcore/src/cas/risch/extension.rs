//! K(c): numbers of a tower K with one root c of an irreducible polynomial p over ℚ adjoined,
//! as polynomials in c modulo p, a `Field` (I3h; `Surd` is the degree 2 case, kept for its
//! real/complex split). The residues of a log part that are the roots of a factor of degree
//! 3 or more of the Rothstein–Trager resultant live here: gcd(d, a − c·Dd) is worked out over
//! K(c)[t], with c carried as a symbol reduced modulo p.
//!
//! A field because p stays irreducible over K: a tower's constants are ℚ (each level is
//! transcendental over the one below), so ℚ is algebraically closed in K and a root of p
//! generates a field of degree deg p over K. Every number but 0 then has an inverse, by the
//! extended Euclidean algorithm on its polynomial and p (a gcd of 1, since p has no proper
//! factor). Each number carries its p, as a `Surd` carries its w.

use crate::cas::poly::Poly;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extended {
    /// The number as a polynomial in c, of degree below p's.
    pub v: Poly<Tower>,
    /// p, monic, irreducible over ℚ, of degree 2 or more.
    p: Poly<Tower>,
}

impl Extended {
    /// c itself, for p monic and irreducible over ℚ, of degree 2 or more; `None` past a bound.
    pub fn root_of(p: &Poly<Rational>) -> Option<Extended> {
        assert!(p.degree().is_some_and(|d| d >= 2), "an extension has degree 2 or more");
        assert_eq!(p.lead(), Some(Rational::ONE), "the modulus is monic");
        let p = Poly::new(p.coeffs().iter().map(|c| Tower::Number(c.clone())).collect())?;
        Some(Extended { v: Poly::new(vec![Tower::Number(Rational::ZERO), Tower::Number(Rational::ONE)])?, p })
    }

    /// The number r of K, in K(c).
    pub fn lift(&self, r: Tower) -> Extended {
        Extended { v: Poly::constant(r), p: self.p.clone() }
    }

    fn with(&self, v: Poly<Tower>) -> Extended {
        Extended { v, p: self.p.clone() }
    }

    fn same(&self, other: &Extended) {
        assert_eq!(self.p, other.p, "numbers in different K(c) never meet");
    }
}

impl Field for Extended {
    fn zero(&self) -> Extended {
        self.with(Poly::zero())
    }

    fn one(&self) -> Extended {
        self.lift(Tower::Number(Rational::ONE))
    }

    fn is_zero(&self) -> bool {
        self.v.is_zero()
    }

    fn checked_add(&self, other: &Extended) -> Option<Extended> {
        self.same(other);
        Some(self.with(self.v.checked_add(&other.v)?))
    }

    fn checked_sub(&self, other: &Extended) -> Option<Extended> {
        self.same(other);
        Some(self.with(self.v.checked_sub(&other.v)?))
    }

    fn checked_mul(&self, other: &Extended) -> Option<Extended> {
        self.same(other);
        Some(self.with(self.v.checked_mul(&other.v)?.div_rem(&self.p)?.1))
    }

    /// Times the inverse, from s·other ≡ 1 (mod p).
    fn checked_div(&self, other: &Extended) -> Option<Extended> {
        self.same(other);
        let (s, g) = other.v.half_gcdex(&self.p)?; // None for 0
        if g.degree() != Some(0) {
            return None; // not reached: p is irreducible over K
        }
        self.checked_mul(&self.with(s))
    }

    fn negate(&self) -> Extended {
        self.with(-self.v.clone())
    }

    fn times(&self, k: i64) -> Option<Extended> {
        Some(self.with(self.v.checked_scale(&Tower::Number(Rational::integer(i128::from(k))))?))
    }

    fn size(&self) -> usize {
        self.v.size().max(self.p.size())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c³ − c − 1.
    fn c() -> Extended {
        let p = Poly::new([-1, -1, 0, 1].map(Rational::integer).to_vec()).unwrap();
        Extended::root_of(&p).unwrap()
    }

    #[test]
    fn arithmetic_modulo_c_cubed_minus_c_minus_1() {
        let c = c();
        // c³ = c + 1
        assert_eq!(c.checked_mul(&c).unwrap().checked_mul(&c).unwrap().v, c.checked_add(&c.one()).unwrap().v);
        // every nonzero number has an inverse, 1/0 doesn't
        for x in [c.clone(), c.checked_add(&c.one()).unwrap(), c.checked_mul(&c).unwrap().times(-3).unwrap()]
        {
            let inverse = c.one().checked_div(&x).unwrap();
            assert_eq!(x.checked_mul(&inverse).unwrap(), c.one());
        }
        assert_eq!(c.one().checked_div(&c.zero()), None);
    }
}
