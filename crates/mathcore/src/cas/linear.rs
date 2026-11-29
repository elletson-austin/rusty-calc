//! Exact linear systems (docs/design/cas/c2-polynomials.md, C2e): A·u = b over the rationals.
//! What `apart` matches its unknown numerators with, and ready for Step 9's matrices.
//!
//! ```text
//! 2u + v = 5        [2 1 | 5]   →   [1 0 | 2]   u = 2
//!  u − v = 1        [1 −1 | 1]       [0 1 | 1]   v = 1
//! ```
//!
//! Two ways, the first that answers (docs/design/numbers.md, O4c):
//!
//! 1. **Modulo primes** (`solve_by_primes`): eliminate modulo a few primes, rebuild each
//!    unknown as a fraction, and keep it if it solves the system exactly. The numbers on
//!    the way are only ever the answer's size, so this reaches much further: eliminating
//!    over fractions overflowed i128 for `apart` with 15 distinct roots, whose answer has
//!    denominators near 14!.
//! 2. **Gauss–Jordan over the fractions** (`gauss_jordan`): what decides that a system is
//!    singular (modulo a prime it only looks singular), and answers with fractions too big
//!    to rebuild from four primes (past about 2⁶²).
//!
//! Exact or nothing, like `Rational` and `Poly`: `None` when the system has no single
//! solution (singular) or a number overflows, never a wrong answer. Bounded: at most
//! `MAX_UNKNOWNS` unknowns, so each elimination takes at most that many cubed steps, and
//! at most `modular::MAX_PRIMES` of them modulo primes.

use crate::cas::modular::{self, Crt};
use crate::exact::{Integer, Rational};

/// The most unknowns a system may have.
pub const MAX_UNKNOWNS: usize = 64;

/// After this many primes modulo which the system is singular, it's left to the
/// elimination over fractions to decide (a solvable system is singular modulo p only when
/// p divides its determinant: rarely once, and almost never twice in a row).
const SINGULAR_PRIMES: usize = 2;

/// The solution u of `rows`·u = `rhs`, where `rows` is square (one row per equation, one
/// column per unknown) and `rhs` has one number per row. `None` when it isn't square, has
/// more than `MAX_UNKNOWNS` unknowns, has no single solution, or a number overflows.
pub fn solve_linear(rows: &[Vec<Rational>], rhs: &[Rational]) -> Option<Vec<Rational>> {
    let n = rows.len();
    if n > MAX_UNKNOWNS || rhs.len() != n || rows.iter().any(|row| row.len() != n) {
        return None;
    }
    solve_by_primes(rows, rhs).or_else(|| gauss_jordan(rows, rhs))
}

/// The solution worked out modulo primes, when one is found and checked. Each equation is
/// first made whole (divided by its content, which doesn't change what solves it); then,
/// for each prime: eliminate modulo it, add the residues to what's known (Chinese
/// remainders), rebuild every unknown as a fraction, and return it if it solves the system
/// exactly. A solution checked that way is the solution: the system isn't singular, since
/// it wasn't modulo the prime. `None` when that doesn't happen within `MAX_PRIMES` primes.
fn solve_by_primes(rows: &[Vec<Rational>], rhs: &[Rational]) -> Option<Vec<Rational>> {
    let mut whole: Vec<Vec<Integer>> = Vec::with_capacity(rows.len());
    for (row, b) in rows.iter().zip(rhs) {
        let equation = [row.as_slice(), std::slice::from_ref(b)].concat();
        let content = Rational::content(&equation)?;
        if content.is_zero() {
            return None; // 0 = 0: no single solution, for the elimination to say
        }
        whole.push(equation.iter().map(|q| q.checked_div(&content)?.to_integer()).collect::<Option<_>>()?);
    }
    let mut known: Option<Crt> = None;
    let mut singular = 0;
    for p in modular::primes().take(modular::MAX_PRIMES) {
        let Some(residues) = solve_mod(&whole, p) else {
            singular += 1;
            if singular == SINGULAR_PRIMES {
                return None;
            }
            continue;
        };
        match known.as_mut() {
            Some(crt) => crt.add(&residues, p)?, // full: no more primes fit
            None => known = Some(Crt::new(&residues, p)),
        }
        let crt = known.as_ref().expect("set above");
        let Some(candidate) = (0..rows.len()).map(|i| crt.rational(i)).collect::<Option<Vec<_>>>() else {
            continue; // some fraction isn't rebuilt yet: more primes
        };
        if solves(rows, rhs, &candidate) == Some(true) {
            return Some(candidate);
        }
    }
    None
}

/// Whether `u` solves `rows`·u = `rhs` exactly; `None` on overflow.
fn solves(rows: &[Vec<Rational>], rhs: &[Rational], u: &[Rational]) -> Option<bool> {
    for (row, b) in rows.iter().zip(rhs) {
        let mut sum = Rational::ZERO;
        for (a, x) in row.iter().zip(u) {
            sum = sum.checked_add(&a.checked_mul(x)?)?;
        }
        if sum != *b {
            return Some(false);
        }
    }
    Some(true)
}

/// The solution modulo a prime p of the whole augmented system `m` = [A | b] (one row per
/// equation, the right-hand side last), by Gauss–Jordan elimination; `None` when A is
/// singular modulo p.
fn solve_mod(m: &[Vec<Integer>], p: u64) -> Option<Vec<u64>> {
    let n = m.len();
    let mut m: Vec<Vec<u64>> =
        m.iter().map(|row| row.iter().map(|c| modular::residue(c, p)).collect()).collect();
    for col in 0..n {
        let pivot = (col..n).find(|&r| m[r][col] != 0)?;
        m.swap(col, pivot);
        let inverse = modular::inv_mod(m[col][col], p);
        for entry in m[col].iter_mut() {
            *entry = modular::mul_mod(*entry, inverse, p);
        }
        let pivot_row = m[col].clone();
        for (r, row) in m.iter_mut().enumerate() {
            let factor = row[col];
            if r == col || factor == 0 {
                continue;
            }
            for (entry, &c) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                *entry = modular::sub_mod(*entry, modular::mul_mod(factor, c, p), p);
            }
        }
    }
    Some(m.into_iter().map(|mut row| row.swap_remove(n)).collect())
}

/// The solution by Gauss–Jordan elimination over the fractions: `None` when singular or on
/// overflow.
fn gauss_jordan(rows: &[Vec<Rational>], rhs: &[Rational]) -> Option<Vec<Rational>> {
    let n = rows.len();
    // the augmented matrix [A | b]
    let mut m: Vec<Vec<Rational>> =
        rows.iter().zip(rhs).map(|(row, b)| [row.as_slice(), std::slice::from_ref(b)].concat()).collect();
    for col in 0..n {
        // a row at or below the diagonal with a number in this column: none means singular
        let pivot = (col..n).find(|&r| !m[r][col].is_zero())?;
        m.swap(col, pivot);
        let lead = m[col][col].clone();
        for entry in m[col].iter_mut() {
            *entry = entry.checked_div(&lead)?;
        }
        // clear the column everywhere else (Gauss–Jordan: no back substitution needed)
        let pivot_row = m[col].clone();
        for (r, row) in m.iter_mut().enumerate() {
            let factor = row[col].clone();
            if r == col || factor.is_zero() {
                continue;
            }
            for (entry, p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                *entry = entry.checked_sub(&factor.checked_mul(p)?)?;
            }
        }
    }
    Some(m.into_iter().map(|mut row| row.swap_remove(n)).collect())
}
