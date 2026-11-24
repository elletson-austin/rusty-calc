//! Exact linear systems (docs/design/cas/c2-polynomials.md, C2e): A·u = b over the rationals, by Gaussian
//! elimination. What `apart` matches its unknown numerators with, and ready for Step 9's
//! matrices.
//!
//! ```text
//! 2u + v = 5        [2 1 | 5]   →   [1 0 | 2]   u = 2
//!  u − v = 1        [1 −1 | 1]       [0 1 | 1]   v = 1
//! ```
//!
//! Exact or nothing, like `Rational` and `Poly`: `None` when the system has no single
//! solution (singular) or a number overflows, never a wrong answer. Bounded: at most
//! `MAX_UNKNOWNS` unknowns, so at most that many cubed steps.

use crate::rational::Rational;

/// The most unknowns a system may have.
pub const MAX_UNKNOWNS: usize = 64;

/// The solution u of `rows`·u = `rhs`, where `rows` is square (one row per equation, one
/// column per unknown) and `rhs` has one number per row. `None` when it isn't square, has
/// more than `MAX_UNKNOWNS` unknowns, has no single solution, or a number overflows.
pub fn solve_linear(rows: &[Vec<Rational>], rhs: &[Rational]) -> Option<Vec<Rational>> {
    let n = rows.len();
    if n > MAX_UNKNOWNS || rhs.len() != n || rows.iter().any(|row| row.len() != n) {
        return None;
    }
    // the augmented matrix [A | b]
    let mut m: Vec<Vec<Rational>> =
        rows.iter().zip(rhs).map(|(row, &b)| [row.as_slice(), &[b]].concat()).collect();
    for col in 0..n {
        // a row at or below the diagonal with a number in this column: none means singular
        let pivot = (col..n).find(|&r| !m[r][col].is_zero())?;
        m.swap(col, pivot);
        let lead = m[col][col];
        for entry in m[col].iter_mut() {
            *entry = entry.checked_div(lead)?;
        }
        // clear the column everywhere else (Gauss–Jordan: no back substitution needed)
        let pivot_row = m[col].clone();
        for (r, row) in m.iter_mut().enumerate() {
            let factor = row[col];
            if r == col || factor.is_zero() {
                continue;
            }
            for (entry, &p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                *entry = entry.checked_sub(factor.checked_mul(p)?)?;
            }
        }
    }
    Some(m.into_iter().map(|row| row[n]).collect())
}
