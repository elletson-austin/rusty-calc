//! Exact numbers: whole numbers (`Integer`) and fractions (`Rational`), the numbers of the
//! CAS (docs/design/numbers.md, O4a).
//!
//! Only this folder knows how they're stored (an `i128` today). Everything else uses their
//! methods, so moving to arbitrarily large integers later changes these two files and
//! nothing outside them. The one exception: both are `Copy`, which a big integer wouldn't
//! be; dropping `Copy` would be part of that move, with the compiler pointing at each
//! place that relies on it.

mod integer;
mod rational;

pub use integer::Integer;
pub use rational::Rational;
