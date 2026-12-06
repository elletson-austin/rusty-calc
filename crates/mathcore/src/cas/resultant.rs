//! Resultants (docs/design/critical-points.md, "Exact critical points"): the polynomial in
//! x that vanishes where two polynomials in x and y share a root in y.
//!
//! ```text
//! Res_y(x² − y, y² − x)   the determinant of the Sylvester matrix
//!   [ 0  -1  x² ]  rows: f's coefficients in y, shifted once per degree of g
//!   [ 1   0  -x ]        g's coefficients, shifted once per degree of f
//!   [ ...       ]  = ±(x⁴ − x)
//! ```
//!
//! The determinant is not written here: `fraction_free::reduce` is its one home (Bareiss's
//! method over the symbols), and with every column a pivot its `determinant` is the matrix's,
//! up to sign. A column with no pivot means the matrix is singular for every x: the
//! resultant is 0 (the polynomials share a factor).
//!
//! Bounded: the matrix has `deg_y f + deg_y g` rows, at most `fraction_free::MAX_ROWS`; past
//! it, or past the elimination's own work limit, an error (never a wrong answer).

use crate::cas::canon::Canon;
use crate::cas::fraction_free::{MAX_ROWS, reduce};
use crate::cas::isolate::coefficients::coefficients_of;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, Var};

/// The most rows of a Sylvester matrix, the sum of the two degrees in the variable.
pub const MAX_SYLVESTER: usize = MAX_ROWS;

/// Res_v(f, g), up to sign: f and g polynomials in `v` whose coefficients are expressions in
/// the other variables. 0 exactly when they share a factor with `v` in it (or one is 0).
/// An error when either isn't a polynomial in `v`, or the degrees add up to more than
/// `MAX_SYLVESTER`.
pub fn resultant(f: &Expr, g: &Expr, v: &str) -> Result<Expr> {
    Var::new(v)?;
    let too_big = || MathError::new("resultant: the numbers got too big");
    let canon = |e: &Expr| Canon::of(e).ok_or_else(too_big);
    let atom = canon(&Expr::var(v))?;
    let result = resultant_canon(&canon(f)?, &canon(g)?, &atom, v)?;
    result.to_expr().ok_or_else(too_big)
}

/// `resultant` on canonical forms, `atom` being v as a canonical form.
pub(crate) fn resultant_canon(f: &Canon, g: &Canon, atom: &Canon, v: &str) -> Result<Canon> {
    let too_big = || MathError::new("resultant: the numbers got too big");
    let not_polynomial = || MathError::new(format!("resultant needs polynomials in {v}"));
    let coefficients = |c: &Canon| -> Result<Vec<Canon>> {
        coefficients_of(c, atom, v)?.ok_or_else(not_polynomial).map(|mut low_first| {
            low_first.reverse(); // the leading coefficient first
            low_first
        })
    };
    let (a, b) = (coefficients(f)?, coefficients(g)?);
    let zero = Canon::of(&Expr::int(0)).ok_or_else(too_big)?;
    if a.is_empty() || b.is_empty() {
        return Ok(zero);
    }
    let (m, n) = (a.len() - 1, b.len() - 1);
    let size = m + n;
    if size > MAX_SYLVESTER {
        return Err(MathError::new(format!(
            "resultant: the degrees in {v} ({m} and {n}) are over the limit (they may add up to {MAX_SYLVESTER})"
        )));
    }
    if size == 0 {
        return Canon::of(&Expr::int(1)).ok_or_else(too_big);
    }
    let mut matrix = vec![vec![zero; size]; size];
    for i in 0..n {
        for (j, c) in a.iter().enumerate() {
            matrix[i][i + j].clone_from(c);
        }
    }
    for i in 0..m {
        for (j, c) in b.iter().enumerate() {
            matrix[n + i][i + j].clone_from(c);
        }
    }
    let reduced = reduce(&matrix, size)?;
    if reduced.pivots.len() < size {
        return Canon::of(&Expr::int(0)).ok_or_else(too_big);
    }
    Ok(reduced.determinant)
}
