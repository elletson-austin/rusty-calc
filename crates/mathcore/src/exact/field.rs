//! What a polynomial's coefficients must be (I3b, docs/design/cas/i3-risch.md, decision 5):
//! a field, where every number but 0 divides. `Poly<K>` is written once over any `Field`
//! and used over three: `Rational` (the CAS's polynomials), `ModP` (the modular gcd and
//! solver's work modulo a prime), and later `Tower` (the Risch algorithm's coefficients).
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
    fn zero(&self) -> Self;
    /// 1 in this number's field.
    fn one(&self) -> Self;
    fn is_zero(&self) -> bool;
    fn checked_add(&self, other: &Self) -> Option<Self>;
    fn checked_sub(&self, other: &Self) -> Option<Self>;
    fn checked_mul(&self, other: &Self) -> Option<Self>;
    /// `None` when `other` is 0, or the result doesn't fit.
    fn checked_div(&self, other: &Self) -> Option<Self>;
    /// −self, which always fits.
    fn negate(&self) -> Self;
    /// k·self, for a whole number k (the whole numbers are in every field, as 1 + 1 + ⋯):
    /// what a derivative's coefficients are multiplied by.
    fn times(&self, k: i64) -> Option<Self>;
    /// How many i128s it takes, at least 1: what one step of arithmetic on it costs, for
    /// bounds on work (`Poly::work`). Numbers modulo a prime are 1.
    fn size(&self) -> usize;
}
