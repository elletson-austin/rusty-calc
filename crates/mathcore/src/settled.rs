//! What every operation that builds a new expression does to it before returning it: check
//! that it isn't too big, then simplify (`settled`), and add terms (`sum_of`). Split out of
//! `field_ops.rs` (D2) so that `derivative_paths.rs`, which `field_ops.rs` uses, can share it.

use crate::cas::simplify::simplify_keeping_holes;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, MAX_DEPTH, MAX_SIZE, depth, size};

/// `expr` simplified, after checking that it isn't too big for that.
pub(crate) fn settled(expr: Expr) -> Result<Expr> {
    if depth(&expr) > MAX_DEPTH || size(&expr) > MAX_SIZE {
        return Err(MathError::new(format!(
            "The result got too big to work with (more than {MAX_SIZE} nodes or {MAX_DEPTH} levels)"
        )));
    }
    Ok(simplify_keeping_holes(expr))
}

/// `terms` added, left to right.
pub(crate) fn sum_of(terms: Vec<Expr>) -> Expr {
    let mut terms = terms.into_iter();
    let first = terms.next().unwrap_or_else(|| Expr::int(0));
    terms.fold(first, |sum, term| Expr::bin(BinOp::Add, sum, term))
}
