//! Fraction-free elimination (C4g, docs/design/cas/c4-solving.md): the reduced echelon form
//! of a matrix whose entries are canonical forms, polynomials in some symbols (parameters),
//! with no division but the exact one Bareiss's method promises.
//!
//! ```text
//! [ a 1 | 1 ]        [ a+1  0 | b+1  ]     x = (b + 1)/(a + 1)
//! [ 1 -1| b ]   →    [  0  a+1| 1-a·b]     y = (1 - a·b)/(a + 1)     {a + 1 ≠ 0}
//! ```
//!
//! Every pivot entry of the result is the same polynomial, the determinant of the pivot
//! columns' submatrix: dividing a row by it is the one division left, and where it isn't 0
//! the rows say what the matrix's rows say. The step on a pivot p (previous pivot q) is
//! `row_i ← (p·row_i − a_ic·row_pivot)/q` for every other row, every entry a minor of the
//! matrix, so q divides it exactly: nothing grows beyond the minors' size.
//!
//! This is the one home of the elimination over expressions: `system.rs` reads equations
//! into a matrix and calls it; matrices of expressions (Step 9d: rref, determinant, rank)
//! are for it too. It works on `MPoly`s (the entries' atoms, the unknowns of a polynomial
//! ring, over the rationals) and goes back to `Canon` at the end; an entry that isn't a
//! polynomial in its atoms (a parameter in a denominator) is refused. The atoms are taken as
//! independent: `sin(a)` and `cos(a)` are two symbols, so a pivot that is 0 only because
//! sin² + cos² = 1 would be a pivot "that can vanish" (its guard then never holds: honest,
//! only wordy).
//!
//! Bounded: at most `MAX_ROWS` rows and `MAX_COLUMNS` columns, and `MPoly` refuses past its
//! `MAX_TERMS` terms: both are an error, never a wrong answer.

use crate::cas::canon::Canon;
use crate::cas::factor::factors_of;
use crate::cas::mpoly::{MPoly, Monomial};
use crate::cas::simplify::decided;
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, free_vars};
use crate::lang::number::Number;

/// The most rows a matrix may have: the entries of a k×k elimination are k×k minors, with
/// up to k! terms in symbols.
pub(crate) const MAX_ROWS: usize = 12;

/// The most columns (the unknowns and what's carried along).
pub(crate) const MAX_COLUMNS: usize = 13;

/// The most work an elimination may take, in pairs of terms multiplied: about a second in a
/// debug build (a 4×4 matrix of 16 different symbols, whose answer has 24-term minors, takes
/// a tenth of it).
pub(crate) const MAX_WORK: usize = 3_000_000;

/// A matrix in reduced echelon form, fraction-free.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reduced {
    /// The rows: the pivot rows first, in the order of their columns; then the rest, whose
    /// entries in the reduced columns are 0 (`0 = c` rows: what they carry decides whether
    /// the system has solutions).
    pub rows: Vec<Vec<Canon>>,
    /// The pivot columns, increasing; row k's pivot entry is in column `pivots[k]`.
    pub pivots: Vec<usize>,
    /// For each row of `rows`, its index in the matrix given (a permutation: the sign of a
    /// determinant is that of this order).
    pub order: Vec<usize>,
    /// The common value of every pivot entry (1 with no pivots): the determinant, up to
    /// sign, of the pivot columns of the pivot rows. Where it isn't 0, row k says
    /// `determinant·x_k + Σ a·(free) = b`.
    pub determinant: Canon,
}

impl Reduced {
    /// Where the elimination holds: `≠ 0` for each irreducible factor of `determinant`
    /// (`a*(a + 1)` gives `{a ≠ 0}{a + 1 ≠ 0}`), none when it's a constant, and none that
    /// decides true. Solved systems (C4g) and matrices (9d) both read their guards here.
    pub(crate) fn guards(&self) -> Result<Vec<Condition>> {
        let d = self.determinant.to_expr().ok_or_else(too_big)?;
        if self.determinant.exact_number().is_some() || free_vars(&d).is_empty() {
            return Ok(Vec::new());
        }
        let mut guards = Vec::new();
        for f in factors_of(&self.determinant).ok_or_else(too_big)? {
            let guard = Condition::NonZero(f.to_expr().ok_or_else(too_big)?);
            if decided(&guard) != Some(true) && !guards.contains(&guard) {
                guards.push(guard);
            }
        }
        Ok(guards)
    }
}

fn too_big() -> MathError {
    MathError::new("the entries got too big to eliminate exactly")
}

/// The reduced echelon form of `matrix` in its first `columns` columns (the remaining ones
/// are carried along, like a right-hand side). Which entry is the pivot of a column: a
/// nonzero number if any row below has one, else the entry with the fewest terms, the
/// first such row; a column with no nonzero entry left has no pivot. An error when the
/// matrix is too big, an entry isn't a polynomial in its symbols, or a number overflows.
pub(crate) fn reduce(matrix: &[Vec<Canon>], columns: usize) -> Result<Reduced> {
    let width = matrix.first().map_or(0, Vec::len);
    if matrix.len() > MAX_ROWS || width > MAX_COLUMNS || matrix.iter().any(|row| row.len() != width) {
        return Err(MathError::new(format!(
            "elimination takes a matrix of at most {MAX_ROWS} rows and {MAX_COLUMNS} columns"
        )));
    }
    let columns = columns.min(width);
    let (atoms, entries) = polynomials(matrix)?;
    let vars = atoms.len();
    let one = MPoly::constant(vars, Rational::ONE);
    let mut a = entries;
    let mut previous = one.clone();
    let mut work = 0usize;
    let weight = vars / 8 + 1; // a monomial is a vector of `vars` exponents
    let mut used = vec![false; a.len()];
    let mut pivots = Vec::new();
    let mut order = Vec::new();
    for c in 0..columns {
        let Some(r) = (0..a.len())
            .filter(|&r| !used[r] && !a[r][c].is_zero())
            .min_by_key(|&r| (!a[r][c].is_constant(), a[r][c].terms().count(), r))
        else {
            continue;
        };
        let pivot = a[r][c].clone();
        for i in (0..a.len()).filter(|&i| i != r) {
            let factor = a[i][c].clone();
            let mut row = Vec::with_capacity(width);
            for (j, (old, from_pivot)) in a[i].iter().zip(&a[r]).enumerate() {
                row.push(if j == c {
                    MPoly::zero(vars)
                } else {
                    charge(&mut work, weight, &pivot, old)?;
                    let scaled = pivot.checked_mul(old).ok_or_else(too_big)?;
                    let taken = if factor.is_zero() || from_pivot.is_zero() {
                        scaled
                    } else {
                        charge(&mut work, weight, &factor, from_pivot)?;
                        let other = factor.checked_mul(from_pivot).ok_or_else(too_big)?;
                        scaled.checked_sub(&other).ok_or_else(too_big)?
                    };
                    if taken.is_zero() || previous == one {
                        taken
                    } else {
                        charge(&mut work, weight, &taken, &previous)?;
                        taken.div_exact(&previous).ok_or_else(too_big)?
                    }
                });
            }
            a[i] = row;
        }
        used[r] = true;
        pivots.push(c);
        order.push(r);
        previous = pivot;
    }
    // pivot rows first, in their columns' order
    order.extend((0..a.len()).filter(|&r| !used[r]));
    let rows = order
        .iter()
        .map(|&r| a[r].iter().map(|p| canon_of(p, &atoms)).collect::<Result<Vec<_>>>())
        .collect::<Result<Vec<_>>>()?;
    Ok(Reduced { rows, pivots, order, determinant: canon_of(&previous, &atoms)? })
}

/// Counts the work of a product (or of the division, about as much): the pairs of terms.
/// An error past `MAX_WORK`: `MPoly`'s own term limit comes too late to bound the time
/// (a 6×6 matrix of different symbols took a second to overflow it, a 12×12 fifteen).
fn charge(work: &mut usize, weight: usize, a: &MPoly, b: &MPoly) -> Result<()> {
    *work = work.saturating_add(a.terms().count().saturating_mul(b.terms().count()).saturating_mul(weight));
    if *work > MAX_WORK { Err(too_big()) } else { Ok(()) }
}

/// Every entry as a polynomial in the atoms found in them all: the atoms (each a canonical
/// form alone), and the entries as `MPoly`s in that many variables.
pub(crate) fn polynomials(matrix: &[Vec<Canon>]) -> Result<(Vec<Canon>, Vec<Vec<MPoly>>)> {
    let mut atoms: Vec<Canon> = Vec::new();
    let mut read = Vec::with_capacity(matrix.len());
    for row in matrix {
        let mut read_row = Vec::with_capacity(row.len());
        for entry in row {
            let top = entry.expanded_on_top().map_err(|_| too_big())?;
            let mut terms: Vec<(Rational, Vec<(usize, u32)>)> = Vec::new();
            for (c, factors) in top.term_views() {
                let Number::Exact(c) = c else {
                    return Err(MathError::new("elimination needs exact numbers"));
                };
                let mut powers = Vec::new();
                for (factor, k) in factors {
                    let k = u32::try_from(k).ok().filter(|&k| k > 0).ok_or_else(|| {
                        MathError::new(
                            "an entry with a symbol in a denominator or a negative power isn't a polynomial",
                        )
                    })?;
                    let i = atoms.iter().position(|a| *a == factor).unwrap_or_else(|| {
                        atoms.push(factor);
                        atoms.len() - 1
                    });
                    powers.push((i, k));
                }
                terms.push((c, powers));
            }
            read_row.push(terms);
        }
        read.push(read_row);
    }
    let vars = atoms.len();
    let mut entries = Vec::with_capacity(read.len());
    for row in read {
        let mut polys = Vec::with_capacity(row.len());
        for terms in row {
            let mut poly = MPoly::zero(vars);
            for (c, powers) in terms {
                let mut m: Monomial = vec![0; vars];
                for (i, k) in powers {
                    m[i] = m[i].checked_add(k).ok_or_else(too_big)?;
                }
                poly = poly.checked_add(&MPoly::term(m, c)).ok_or_else(too_big)?;
            }
            polys.push(poly);
        }
        entries.push(polys);
    }
    Ok((atoms, entries))
}

/// A polynomial back as a canonical form.
pub(crate) fn canon_of(poly: &MPoly, atoms: &[Canon]) -> Result<Canon> {
    let mut parts = Vec::new();
    for (m, c) in poly.terms() {
        let factors: Vec<(Canon, i64)> =
            m.iter().zip(atoms).filter(|(k, _)| **k > 0).map(|(k, a)| (a.clone(), i64::from(*k))).collect();
        parts.push(Canon::product(Number::Exact(c.clone()), &factors).ok_or_else(too_big)?);
    }
    Canon::sum(&parts).ok_or_else(too_big)
}
