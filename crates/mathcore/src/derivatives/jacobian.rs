//! The Jacobian (D2, docs/design/derivatives.md): for F: ℝⁿ → ℝᵐ the m × n matrix of partials,
//! row i the partials of output i, column j the partials in variable j.
//!
//! ```text
//! partials(parts, vars)         the raw grid of `diff`s: each entry keeps its own guards
//! Matrix::jacobian(parts, vars) the same as a `Matrix` (a value: det, A^n, *), the guards of
//!                               every entry collected for the whole matrix
//! at(parts, vars, point)        J(p) as numbers: one dual pass per entry's output and input
//! ```
//!
//! `jacobian(F)` and `jacobian(f1, f2, x, y)` are read in `work_out/jacobian_out.rs`; the
//! operations that can be had from J (div, curl, the Hessian, …) are in
//! `derivative_paths.rs`, which also says when to use J and when not to. The calculus has
//! one home, `diff`: every entry here is one of its answers, and the numbers are the dual
//! numbers' (`numeric/dual.rs`), which take their rules from it.

use crate::cas::calculus::diff;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_SIZE, size};
use crate::numeric::compile::compile;

/// The most nodes the `diff`s of one Jacobian may add up to before it is refused: a bigger
/// one is a message, not a wait (the entries are then simplified one by one, each within
/// `MAX_SIZE` of its own).
pub const MAX_JACOBIAN_NODES: usize = MAX_SIZE;

/// The raw grid of partials, `grid[i][j]` = ∂`parts[i]`/∂`vars[j]`, as `diff` returns them
/// (a guarded entry keeps its guards). Refused when the entries add up to more than
/// `MAX_JACOBIAN_NODES` nodes.
pub fn partials(parts: &[Expr], vars: &[String]) -> Result<Vec<Vec<Expr>>> {
    let mut total = 0usize;
    let mut grid = Vec::with_capacity(parts.len());
    for part in parts {
        let mut row = Vec::with_capacity(vars.len());
        for var in vars {
            let entry = diff(part, var)?;
            total = total.saturating_add(size(&entry));
            if total > MAX_JACOBIAN_NODES {
                return Err(MathError::new(format!(
                    "the Jacobian got too big to work out (more than {MAX_JACOBIAN_NODES} nodes in its partials)"
                )));
            }
            row.push(entry);
        }
        grid.push(row);
    }
    Ok(grid)
}

/// J(p) as numbers, row i for `parts[i]`: forward dual numbers, one pass per variable for
/// each output (no derivative formula is built). A partial is NaN where there is none (a
/// kink) and ±∞ where it is infinite, as `Compiled::gradient_at` says.
pub fn at(parts: &[Expr], vars: &[&str], point: &[f64]) -> Result<Vec<Vec<f64>>> {
    if point.len() != vars.len() {
        return Err(MathError::new(format!(
            "the point has {} coordinate(s) and there are {} variable(s)",
            point.len(),
            vars.len()
        )));
    }
    parts.iter().map(|part| Ok(compile(part, vars)?.gradient_at(point))).collect()
}
