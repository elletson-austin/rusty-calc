//! Implicit differentiation (D5, docs/design/derivatives.md): the slope of the curve
//! F(x, y) = 0, where it defines y as a function of x.
//!
//! ```text
//! implicitdiff(x^2 + y^2 - 1, x, y)   -x/y {y ≠ 0}        the unit circle
//! implicitdiff(x^2 + y^2 - 1, y, x)   -y/x {x ≠ 0}        dx/dy, the other way round
//! ```
//!
//! By the implicit function theorem: where F is differentiable and F_y ≠ 0 near a point of
//! F = 0, the equation defines y(x) there, and differentiating F(x, y(x)) = 0 by the chain
//! rule gives F_x + F_y·y′ = 0, so
//!
//! ```text
//! dy/dx = −F_x / F_y
//! ```
//!
//! The guard F_y ≠ 0 is what the theorem asks for, and it is carried as a `Condition`
//! (C2c′), so the answer says where it holds instead of pretending to hold everywhere. At a
//! point where F_y = 0 the curve has a vertical tangent and the quotient has no value, which
//! is the honest answer rather than a convention.
//!
//! Written out while parsing, like `hessdet` (CLAUDE.md, "Adding things"): `diff` and the
//! compiler never see a call, so nothing downstream needs a rule for it.

use crate::cas::calculus::diff;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr};

pub(crate) const USAGE: &str =
    "implicitdiff() is written implicitdiff(F, x, y): dy/dx where F(x, y) = 0, which is -F_x/F_y";

/// dy/dx where `f` = 0, by the implicit function theorem. `f` is what is 0, written
/// without an `=`, as `solve`'s one-argument form reads it. An error when the two variables
/// are the same, or a derivative can't be taken.
pub fn implicit_slope(f: &Expr, x: &str, y: &str) -> Result<Expr> {
    if x == y {
        return Err(MathError::new(format!("implicitdiff needs two different variables, not {x} twice")));
    }
    let (fx, fy) = (diff(f, x)?, diff(f, y)?);
    let slope = Expr::Neg(Box::new(Expr::bin(BinOp::Div, fx, fy.clone())));
    // the theorem's own condition: y is a function of x only where F_y isn't 0
    Ok(Expr::guarded(slope, vec![Condition::NonZero(fy)]))
}
