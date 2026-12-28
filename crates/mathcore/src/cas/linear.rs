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

use crate::cas::field_matrix::{FieldMatrix, first};
use crate::cas::modular::{self, Crt};
use crate::exact::{Field, Integer, MAX_BITS, ModP, Rational};

/// The most unknowns a system may have.
pub const MAX_UNKNOWNS: usize = 64;

/// After this many primes modulo which the system is singular, it's left to the
/// elimination over fractions to decide (a solvable system is singular modulo p only when
/// p divides its determinant: rarely once, and almost never twice in a row).
const SINGULAR_PRIMES: usize = 2;

/// The solution u of `rows`·u = `rhs`, where `rows` is square (one row per equation, one
/// column per unknown) and `rhs` has one number per row. `None` when it isn't square, has
/// more than `MAX_UNKNOWNS` unknowns, has no single solution, or a number overflows.
#[must_use]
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

/// A basis of the solutions u of `rows`·u = 0, each row with `n` numbers (one per unknown):
/// the rows reduced to echelon form over the fractions (Gauss–Jordan), then one vector per
/// column without a pivot, that unknown 1, the other free ones 0, and each pivot's unknown
/// what its row then says. Empty when only u = 0 solves it (I3e2: the rational relations
/// among a tower's numbers, from their values at points). `None` past `MAX_UNKNOWNS`
/// unknowns or rows, for a row of another length, or on overflow.
///
/// ```text
/// u + 2v − w = 0     [1 2 −1]   →   [1 2 0]    v free: (−2, 1, 0)
/// w = 0              [0 0  1]       [0 0 1]
/// ```
#[must_use]
pub fn nullspace(rows: &[Vec<Rational>], n: usize) -> Option<Vec<Vec<Rational>>> {
    if rows.iter().any(|row| row.len() != n) {
        return None;
    }
    if n > MAX_UNKNOWNS || rows.len() > 2 * MAX_UNKNOWNS {
        return None;
    }
    FieldMatrix::new(rows.to_vec(), n, Rational::ONE).null_space(first).ok()
}

/// `rows` in reduced echelon form over the fractions (Gauss–Jordan), eliminating in their
/// first `n` columns only: the columns after them (a right-hand side, C4e's systems) are
/// carried along. With the pivot column of each reduced row, in order: row r has a 1 in
/// column `pivots[r]`, and 0 in that column everywhere else; the rows past the pivots are 0
/// in the first `n` columns. What `nullspace` and a system with no single solution
/// (`cas/system.rs`) read their answers from. `None` past `MAX_UNKNOWNS` unknowns (plus
/// one column) or 2·`MAX_UNKNOWNS` rows, for rows of different lengths or shorter than
/// `n`, or on overflow.
///
/// ```text
/// x + y = 1      [1 1 | 1]   →   [1 1 | 1]   pivots [0]: x = 1 − y, y free
/// 2x + 2y = 2    [2 2 | 2]       [0 0 | 0]
/// ```
#[must_use]
pub fn reduce(rows: &[Vec<Rational>], n: usize) -> Option<(Vec<Vec<Rational>>, Vec<usize>)> {
    let width = rows.first().map_or(n, Vec::len);
    if n > MAX_UNKNOWNS
        || width < n
        || width > MAX_UNKNOWNS + 1
        || rows.len() > 2 * MAX_UNKNOWNS
        || rows.iter().any(|row| row.len() != width)
    {
        return None;
    }
    let matrix = FieldMatrix::new(rows.to_vec(), width, Rational::ONE);
    let echelon = matrix.reduced(n, first).ok()?;
    Some((echelon.rows, echelon.columns))
}

/// What eliminating in `rows` (one per equation, a right-hand side included or not) may
/// cost, in steps on i128s (`Field::size`, I3a): a step for each entry of each row against
/// each pivot, each the size² of the numbers on the way. Those are minors of the rows (as
/// fractions of them), so their size is at most the sum over the rows of each row's
/// largest entry (Hadamard's bound, in words), and at most `MAX_BITS` (past it a number
/// overflows). For a caller to refuse a system before the work, as C4e's `solve` does:
/// thirty-two unknowns with entries of thousands of bits took half a minute in a debug
/// build to overflow.
#[must_use]
pub fn elimination_work(rows: &[Vec<Rational>]) -> usize {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let largest = |row: &Vec<Rational>| row.iter().map(Field::size).max().unwrap_or(1);
    let words = rows.iter().map(largest).fold(0usize, usize::saturating_add);
    // a fraction counts three times its words (`Field::size`), and none passes MAX_BITS
    let cap = usize::try_from(MAX_BITS.div_ceil(128)).unwrap_or(usize::MAX).saturating_mul(3);
    let size = words.clamp(1, cap);
    rows.len().saturating_mul(width).saturating_mul(width).saturating_mul(size.saturating_mul(size))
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
/// equation, the right-hand side last), by `gauss_jordan` over `ModP`; `None` when A is
/// singular modulo p.
fn solve_mod(m: &[Vec<Integer>], p: u64) -> Option<Vec<u64>> {
    let (rows, rhs): (Vec<Vec<ModP>>, Vec<ModP>) = m
        .iter()
        .map(|row| {
            let mut residues: Vec<ModP> = row.iter().map(|c| ModP::of(c, p)).collect();
            let b = residues.pop().expect("an augmented row ends with its right-hand side");
            (residues, b)
        })
        .unzip();
    Some(gauss_jordan(&rows, &rhs)?.into_iter().map(ModP::value).collect())
}

/// The solution by Gauss–Jordan elimination, over any field (the fractions, or numbers
/// modulo a prime for `solve_mod`): `None` when singular or on overflow.
fn gauss_jordan<K: Field>(rows: &[Vec<K>], rhs: &[K]) -> Option<Vec<K>> {
    let n = rows.len();
    // the augmented matrix [A | b]
    let mut m: Vec<Vec<K>> =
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

#[cfg(test)]
mod tests {
    //! The eliminations as they were written here before `FieldMatrix` (M1), kept as the
    //! reference the public behaviour is held against.
    use super::*;
    use proptest::prelude::*;

    type Rows<K> = Vec<Vec<K>>;

    fn old_reduce(rows: &[Vec<Rational>], n: usize) -> Option<(Rows<Rational>, Vec<usize>)> {
        let mut m = rows.to_vec();
        let mut pivots = Vec::new();
        for col in 0..n {
            let r = pivots.len();
            let Some(pivot) = (r..m.len()).find(|&i| !m[i][col].is_zero()) else { continue };
            m.swap(r, pivot);
            let lead = m[r][col].clone();
            for entry in m[r].iter_mut() {
                *entry = entry.checked_div(&lead)?;
            }
            let pivot_row = m[r].clone();
            for (i, row) in m.iter_mut().enumerate() {
                let factor = row[col].clone();
                if i == r || factor.is_zero() {
                    continue;
                }
                for (entry, p) in row.iter_mut().zip(&pivot_row) {
                    *entry = entry.checked_sub(&factor.checked_mul(p)?)?;
                }
            }
            pivots.push(col);
        }
        Some((m, pivots))
    }

    fn old_solve<K: Field>(rows: &[Vec<K>], rhs: &[K]) -> Option<Vec<K>> {
        let n = rows.len();
        let mut m: Rows<K> =
            rows.iter().zip(rhs).map(|(row, b)| [row.as_slice(), std::slice::from_ref(b)].concat()).collect();
        for col in 0..n {
            let pivot = (col..n).find(|&r| !m[r][col].is_zero())?;
            m.swap(col, pivot);
            let lead = m[col][col].clone();
            for entry in m[col].iter_mut() {
                *entry = entry.checked_div(&lead)?;
            }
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

    fn old_nullspace(rows: &[Vec<Rational>], n: usize) -> Option<Rows<Rational>> {
        let (m, pivots) = old_reduce(rows, n)?;
        let basis = (0..n).filter(|c| !pivots.contains(c)).map(|free| {
            let mut u = vec![Rational::ZERO; n];
            u[free] = Rational::ONE;
            for (row, &col) in pivots.iter().enumerate() {
                u[col] = -&m[row][free];
            }
            u
        });
        Some(basis.collect())
    }

    /// Mostly small, often 0 (so that matrices are singular often), sometimes a fraction
    /// or a number past 2^100.
    fn entry() -> impl Strategy<Value = Rational> {
        prop_oneof![
            4 => Just(Rational::ZERO),
            6 => (-9i128..=9).prop_map(Rational::integer),
            2 => (-9i128..=9, 1i128..=9).prop_map(|(a, b)| Rational::new(a, b).expect("b is positive")),
            1 => (-3i128..=3).prop_map(|k| Rational::integer(k << 100)),
        ]
    }

    /// Up to 7 rows and 8 columns, the last row sometimes a copy of the first.
    fn matrix() -> impl Strategy<Value = Rows<Rational>> {
        (1usize..=7, 1usize..=8).prop_flat_map(|(rows, width)| {
            (prop::collection::vec(prop::collection::vec(entry(), width), rows), any::<bool>()).prop_map(
                |(mut m, repeat)| {
                    if repeat && m.len() > 1 {
                        let first = m[0].clone();
                        *m.last_mut().expect("two rows or more") = first;
                    }
                    m
                },
            )
        })
    }

    fn square() -> impl Strategy<Value = (Rows<Rational>, Vec<Rational>)> {
        (0usize..=7).prop_flat_map(|n| {
            (
                prop::collection::vec(prop::collection::vec(entry(), n), n),
                prop::collection::vec(entry(), n),
            )
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn reduce_and_nullspace_are_as_before(m in matrix(), keep in 0usize..=8) {
            let width = m[0].len();
            let keep = keep.min(width);
            prop_assert_eq!(reduce(&m, keep), old_reduce(&m, keep));
            prop_assert_eq!(nullspace(&m, width), old_nullspace(&m, width));
        }

        #[test]
        fn square_systems_are_solved_as_before((rows, rhs) in square()) {
            prop_assert_eq!(solve_linear(&rows, &rhs), old_solve(&rows, &rhs));
        }

        #[test]
        fn modulo_a_prime_as_before(
            (rows, rhs) in square(),
            p in prop::sample::select(vec![3u64, 5, 101, 2_147_483_647]),
        ) {
            // 2520 makes every fraction `entry` draws whole
            let times = Rational::integer(2520);
            let whole: Vec<Vec<Integer>> = rows
                .iter()
                .zip(&rhs)
                .map(|(row, b)| {
                    let scaled = row.iter().chain([b]).map(|q| q.checked_mul(&times)?.to_integer());
                    scaled.collect::<Option<_>>().expect("whole")
                })
                .collect();
            let (m, b): (Rows<ModP>, Vec<ModP>) = whole
                .iter()
                .map(|row| {
                    let mut residues: Vec<ModP> = row.iter().map(|c| ModP::of(c, p)).collect();
                    let b = residues.pop().expect("augmented");
                    (residues, b)
                })
                .unzip();
            let old = old_solve(&m, &b).map(|u| u.into_iter().map(ModP::value).collect::<Vec<_>>());
            prop_assert_eq!(solve_mod(&whole, p), old);
        }
    }

    #[test]
    fn a_number_too_big_is_none_as_before() {
        let huge = Rational::integer(2).pow(20_000).expect("within MAX_BITS");
        let full = vec![vec![Rational::ONE, -huge.clone()], vec![huge.clone(), Rational::ONE]];
        let upper = vec![vec![Rational::ONE, -huge.clone()], vec![Rational::ZERO, Rational::ONE]];
        for m in [&full, &upper] {
            assert_eq!(reduce(m, 2), old_reduce(m, 2));
            assert_eq!(nullspace(m, 2), old_nullspace(m, 2));
        }
        let rhs = [Rational::ZERO, huge];
        assert_eq!(solve_linear(&upper, &rhs), old_solve(&upper, &rhs));
        assert_eq!(solve_linear(&upper, &rhs), None);
    }
}

