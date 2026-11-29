//! Exact numbers: whole numbers (`Integer`) and fractions (`Rational`), the numbers of the
//! CAS (docs/design/numbers.md, O4a).
//!
//! Only this folder knows how they're stored: an `i64` inline, or the limbs of a big
//! magnitude (`nat.rs`, since I3a, docs/design/cas/i3-risch.md), up to `MAX_BITS`.
//! Everything else uses their methods.

mod integer;
mod nat;
mod rational;

pub use integer::{Integer, MAX_BITS};
pub use rational::Rational;
