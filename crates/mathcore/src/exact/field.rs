//! What a polynomial's coefficients must be (I3b, docs/design/cas/i3-risch.md, decision 5):
//! a field, where every number but 0 divides. `Poly<K>` is written once over any `Field`
//! and used over four: `Rational` (the CAS's polynomials), `ModP` (the modular gcd and
//! solver's work modulo a prime), and the Risch algorithm's `Tower` (a tower of fields,
//! cas/risch/tower.rs) and `Surd` (ℚ(√w), cas/risch/surd.rs).
//!
//! Exact or nothing, like `Rational`: an operation returns `None` when its result doesn't
//! fit (past `MAX_BITS`), never a wrong answer. Modulo a prime nothing overflows.
//!
//! `zero` and `one` are asked of a number, not of the type: the zero of *its* field. A
//! number modulo p knows its p, and a tower element its level; the type alone knows
//! neither. A `Poly<K>` always has a coefficient at hand where it needs one (the zero
//! polynomial needs none: it has no coefficients).

use std::fmt::Debug;

pub trait Field: Clone + PartialEq + Debug {
    /// 0 in this number's field.
    #[must_use]
    fn zero(&self) -> Self;
    /// 1 in this number's field.
    #[must_use]
    fn one(&self) -> Self;
    fn is_zero(&self) -> bool;
    fn checked_add(&self, other: &Self) -> Option<Self>;
    fn checked_sub(&self, other: &Self) -> Option<Self>;
    fn checked_mul(&self, other: &Self) -> Option<Self>;
    /// `None` when `other` is 0, or the result doesn't fit.
    fn checked_div(&self, other: &Self) -> Option<Self>;
    /// −self, which always fits.
    #[must_use]
    fn negate(&self) -> Self;
    /// k·self, for a whole number k (the whole numbers are in every field, as 1 + 1 + ⋯):
    /// what a derivative's coefficients are multiplied by.
    fn times(&self, k: i64) -> Option<Self>;
    /// How many i128s it takes, at least 1: what one step of arithmetic on it costs, for
    /// bounds on work (`Poly::work`). Numbers modulo a prime are 1.
    fn size(&self) -> usize;

    /// self^n for any whole n (a negative n divides), by repeated squaring; 0^0 is 1.
    /// `None` for 0 to a negative power, or on overflow.
    fn power(&self, n: i64) -> Option<Self> {
        let mut base = if n < 0 { self.one().checked_div(self)? } else { self.clone() };
        let mut k = n.unsigned_abs();
        let mut result = self.one();
        while k > 0 {
            if k & 1 == 1 {
                result = result.checked_mul(&base)?;
            }
            k >>= 1;
            if k > 0 {
                base = base.checked_mul(&base)?;
            }
        }
        Some(result)
    }
}
