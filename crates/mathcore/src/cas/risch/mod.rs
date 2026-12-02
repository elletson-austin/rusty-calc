//! The Risch algorithm (I3, docs/design/cas/i3-risch.md): the fallback after SIN's methods
//! (C3) and I2's reductions that decides. Rational functions of x in `rational.rs` (I3c);
//! integrands read into a tower of ln, exp and atan over ℚ(x) (`convert.rs`, I3d), and
//! decided when the top is one ln or atan over ℚ(x) (`primitive.rs`, I3e1), with Hermite
//! reduction (`hermite.rs`) shared by both. Its fields: a tower's numbers (`tower.rs`),
//! whose level 1, ℚ(t), is also where I3c's resultants are worked out, and ℚ(√w)
//! (`surd.rs`), where a quadratic's roots live.

pub(crate) mod convert;
pub(crate) mod hermite;
pub(crate) mod levels;
pub(crate) mod primitive;
pub(crate) mod rational;
mod structure;
mod surd;
pub(crate) mod tower;

use crate::cas::risch::convert::{Undecided, to_tower};
use crate::cas::risch::levels::Monomial;
use crate::cas::risch::primitive::integrate_primitive;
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

/// ∫ f dx, decided where it can be: f read into a tower (I3d), then by the top's kind. A
/// rational function of x reaching here was past I3c's bounds (the integrator runs I3c
/// itself); a ln or atan over ℚ(x) is I3e1's; an exp anywhere is I3f's, a ln or atan of
/// another is I3e2's.
pub fn decide(f: &Expr, x: &str) -> Decided {
    let (levels, t) = match to_tower(f, x) {
        Ok(read) => read,
        Err(why) => return Decided::Undecided(why),
    };
    let k = t.level();
    if k <= 1 {
        return Decided::Undecided(Undecided::TooBig);
    }
    let (num, den) = t.parts(k);
    let over_x = |level: usize| level <= 1;
    let coefficients_over_x = num.coeffs().iter().chain(den.coeffs()).all(|c| over_x(c.level()));
    let primitive = matches!(levels.monomial(k), Monomial::Log { .. } | Monomial::Atan(_));
    let dt_over_x = levels.dt(k).is_some_and(|dt| over_x(dt.level()));
    if primitive && coefficients_over_x && dt_over_x {
        return match integrate_primitive(&levels, &t, k) {
            Ok(Some(found)) => Decided::Found(found),
            Ok(None) => Decided::None,
            Err(why) => Decided::Undecided(why),
        };
    }
    let has_exp = (2..=k).any(|j| matches!(levels.monomial(j), Monomial::Exp(_)));
    Decided::Undecided(if has_exp { Undecided::Exp } else { Undecided::Nested })
}
