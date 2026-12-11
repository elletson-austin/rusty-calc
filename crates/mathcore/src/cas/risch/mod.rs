//! The Risch algorithm (I3, docs/design/cas/i3-risch.md): the fallback after SIN's methods
//! (C3) and I2's reductions that decides. Rational functions of x in `rational.rs` (I3c);
//! integrands read into a tower of ln, exp and atan over ℚ(x) (`convert.rs`, I3d), and
//! decided when the tower they reach is of ln and atan (`primitive.rs`, I3e), with the
//! parametric problem in `parametric.rs` and Hermite reduction (`hermite.rs`) shared by
//! all. Its fields: a tower's numbers (`tower.rs`), whose level 1, ℚ(t), is also where
//! I3c's resultants are worked out, and K(√w) (`surd.rs`), where a quadratic's roots live.

pub(crate) mod convert;
pub(crate) mod exponential;
mod extension;
pub(crate) mod hermite;
pub(crate) mod levels;
pub(crate) mod log_part;
pub(crate) mod logderivative;
pub(crate) mod parametric;
pub(crate) mod primitive;
pub(crate) mod rational;
pub(crate) mod rde;
mod structure;
mod surd;
pub(crate) mod tower;

use crate::cas::risch::convert::{Undecided, to_tower};
use crate::cas::risch::primitive::integrate_tower;
use crate::lang::expr::Expr;

/// What the Risch algorithm decides about ∫ f dx.
#[derive(Debug, Clone, PartialEq)]
pub enum Decided {
    /// An antiderivative.
    Found(Expr),
    /// Proved: no elementary antiderivative.
    None,
    /// Outside what's decided so far, and why.
    Undecided(Undecided),
}

/// ∫ f dx, decided where it can be: f read into a tower (I3d), then integrated level by
/// level from its top (I3e): a ln or atan is decided, an exp that the integrand reaches is
/// I3f's. A rational function of x reaching here was past I3c's bounds (the integrator runs
/// I3c itself).
pub fn decide(f: &Expr, x: &str) -> Decided {
    let (levels, t) = match to_tower(f, x) {
        Ok(read) => read,
        Err(why) => return Decided::Undecided(why),
    };
    if t.level() <= 1 {
        return Decided::Undecided(Undecided::TooBig);
    }
    match integrate_tower(&levels, &t) {
        Ok(Some(found)) => Decided::Found(found),
        Ok(None) => Decided::None,
        Err(why) => Decided::Undecided(why),
    }
}
