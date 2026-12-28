//! Exact numbers: whole numbers (`Integer`), fractions (`Rational`) and numbers modulo a
//! prime (`ModP`), the numbers of the CAS (docs/design/numbers.md, O4a), and `Field`, what
//! a polynomial's coefficients must be (I3b).
//!
//! Only this folder knows how they're stored: an `i64` inline, or the limbs of a big
//! magnitude (`nat.rs`, since I3a, docs/design/cas/i3-risch.md), up to `MAX_BITS`.
//! Everything else uses their methods.

mod dyadic;
mod field;
mod integer;
mod interval;
mod modp;
mod nat;
mod rational;

pub use dyadic::{Dyadic, Span};
pub use field::Field;
pub use integer::{Integer, MAX_BITS, SQUARE_PART_LIMIT};
pub use interval::{Interval, Precision};
pub use modp::{ModP, mul_mod, pow_mod};
pub use rational::Rational;
