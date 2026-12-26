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
use crate::lang::cause::Cause;
use crate::lang::expr::Expr;
use crate::lang::verdict::{Proof, Verdict};

/// What the Risch algorithm decides about ∫ f dx (O9a, docs/design/verdict.md): an
/// antiderivative, exact; none, by its proof; or can't tell, `Undecided`'s reason.
#[must_use]
pub fn decide(f: &Expr, x: &str) -> Verdict<Expr> {
    match decided(f, x) {
        Ok(Some(found)) => Verdict::exact(found),
        Ok(None) => Verdict::None(Proof::Risch),
        Err(why) => Verdict::CantTell(Cause::Risch(why).into()),
    }
}

/// ∫ f dx, decided where it can be: f read into a tower (I3d), then integrated level by
/// level from its top (I3e): a ln or atan is decided, an exp that the integrand reaches is
/// I3f's. A rational function of x reaching here was past I3c's bounds (the integrator runs
/// I3c itself). `Ok(None)`: proved, no elementary antiderivative; `Err`: why it's undecided,
/// precisely (what `decide` and the checks of `risch_checks.rs` read).
pub(crate) fn decided(f: &Expr, x: &str) -> Result<Option<Expr>, Undecided> {
    let (levels, t) = to_tower(f, x)?;
    if t.level() <= 1 {
        return Err(Undecided::TooBig);
    }
    integrate_tower(&levels, &t)
}
