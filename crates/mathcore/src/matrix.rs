//! Matrices as values (Step 9d, docs/design/vectors-matrices.md): `A = [[1, 2], [3, 4]]`.
//! A matrix is m × n scalar `Expr`s, each simplified (as a point's coordinates are), above
//! `Expr` like `shaped.rs`; `Expr` itself doesn't change.
//!
//! ```text
//! A*B, A + B, 2*A     entry by entry, each entry simplified
//! A*v, A*P            a vector, a point (shape_out.rs gives them their tag)
//! det(A), rank(A)     numbers;  A[1, 2] an entry
//! inverse(A), rref(A) matrices; the pivots' determinant D, where it can be 0, is a guard
//! ```
//!
//! `det`, `inverse`, `rref` and `rank` are `cas/fraction_free.rs`'s `reduce` (the one home of
//! elimination over expressions) plus a reading of what it returns: for entries with
//! parameters the answer holds where the pivot determinant D isn't 0, and says so
//! (`{a*d - b*c ≠ 0}`), as `solve` does. A matrix carries those conditions with it, so that
//! `A*inverse(A)` and `inverse(A)[1, 1]` are guarded too. Entries are polynomials in their
//! symbols for elimination (`x/a` is refused there), and without `i`.
//!
//! This file is the arithmetic; reading the text is `work_out/shape_out.rs`.

use std::fmt;

use crate::cas::canon::Canon;
use crate::cas::factor::factors_of;
use crate::cas::fraction_free::{Reduced, reduce};
use crate::cas::simplify::decided;
use crate::field_ops::settled;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, free_vars, mentions};
use crate::lang::syntax::MAX_MATRIX;

/// An m × n matrix of scalar entries, 1 to `MAX_MATRIX` each way, and the conditions its
/// entries hold under (`inverse`'s `{det ≠ 0}`).
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    rows: Vec<Vec<Expr>>,
    conditions: Vec<Condition>,
}

/// What the two sides of an operation are called in a message: names where they are names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Labels<'a> {
    pub left: &'a str,
    pub right: &'a str,
}

fn too_big() -> MathError {
    MathError::new("the numbers got too big to work out the matrix")
}

impl Matrix {
    /// A matrix of `rows` (all of one length), each entry simplified. A guarded entry gives
    /// its conditions to the matrix.
    pub fn new(rows: Vec<Vec<Expr>>) -> Result<Matrix> {
        Matrix::with_conditions(rows, Vec::new())
    }

    fn with_conditions(rows: Vec<Vec<Expr>>, mut conditions: Vec<Condition>) -> Result<Matrix> {
        let width = rows.first().map_or(0, Vec::len);
        if rows.is_empty() || width == 0 {
            return Err(MathError::new("a matrix has at least one row and one column"));
        }
        if rows.len() > MAX_MATRIX || width > MAX_MATRIX {
            return Err(MathError::new(format!(
                "a matrix has at most {MAX_MATRIX} rows and {MAX_MATRIX} columns, not {} × {width}",
                rows.len()
            )));
        }
        if let Some(index) = rows.iter().position(|row| row.len() != width) {
            return Err(MathError::new(format!(
                "the rows of a matrix are the same length: row 1 has {width} entries and row {} has {}",
                index + 1,
                rows[index].len()
            )));
        }
        let mut settled_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let mut entries = Vec::with_capacity(width);
            for entry in row {
                match settled(entry)? {
                    Expr::Guarded(value, own) => {
                        add_all(&mut conditions, own);
                        entries.push(*value);
                    }
                    value => entries.push(value),
                }
            }
            settled_rows.push(entries);
        }
        Ok(Matrix { rows: settled_rows, conditions })
    }

    /// The rows, each a list of entries.
    #[must_use]
    pub fn rows(&self) -> &[Vec<Expr>] {
        &self.rows
    }

    /// How many rows.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// How many columns.
    #[must_use]
    pub fn column_count(&self) -> usize {
        self.rows[0].len()
    }

    /// The conditions the entries hold under: `{a*d - b*c ≠ 0}` for a symbolic inverse.
    #[must_use]
    pub fn conditions(&self) -> &[Condition] {
        &self.conditions
    }

    /// `2×3`: rows × columns, for messages.
    #[must_use]
    pub fn shape(&self) -> String {
        format!("{}×{}", self.row_count(), self.column_count())
    }

    /// Whether it is as wide as it is tall.
    #[must_use]
    pub fn is_square(&self) -> bool {
        self.row_count() == self.column_count()
    }

    /// The entry in row `row` and column `column`, counted from 1, under the matrix's
    /// conditions. `name` is for the message when there is no such entry.
    pub fn entry(&self, name: &str, row: usize, column: usize) -> Result<Expr> {
        let found = row.checked_sub(1).zip(column.checked_sub(1)).and_then(|(r, c)| self.rows.get(r)?.get(c));
        match found {
            Some(entry) => Ok(Expr::guarded(entry.clone(), self.conditions.clone())),
            None => Err(MathError::new(format!(
                "{name} is {} (rows × columns): it has no entry {name}[{row}, {column}]",
                self.shape()
            ))),
        }
    }

    /// `self + other` or `self - other`: entry by entry, the same shape.
    pub(crate) fn sum(&self, other: &Matrix, op: BinOp, labels: Labels) -> Result<Matrix> {
        if self.shape() != other.shape() {
            let sign = if op == BinOp::Add { '+' } else { '-' };
            return Err(MathError::new(format!(
                "{} {sign} {} needs two matrices of the same shape: {} and {}",
                labels.left,
                labels.right,
                self.shape(),
                other.shape()
            )));
        }
        let rows = self
            .rows
            .iter()
            .zip(&other.rows)
            .map(|(a, b)| a.iter().zip(b).map(|(x, y)| Expr::bin(op, x.clone(), y.clone())).collect())
            .collect();
        Matrix::with_conditions(rows, joined(&self.conditions, &other.conditions))
    }

    /// `self * other`: the columns of the first are the rows of the second.
    pub(crate) fn product(&self, other: &Matrix, labels: Labels) -> Result<Matrix> {
        if self.column_count() != other.row_count() {
            return Err(MathError::new(format!(
                "{0}*{1} needs {0}'s columns = {1}'s rows: {2} times {3}",
                labels.left,
                labels.right,
                self.shape(),
                other.shape()
            )));
        }
        let mut rows = Vec::with_capacity(self.row_count());
        for row in &self.rows {
            let mut entries = Vec::with_capacity(other.column_count());
            for c in 0..other.column_count() {
                let terms =
                    row.iter().zip(&other.rows).map(|(x, other_row)| (x.clone(), other_row[c].clone()));
                entries.push(dot(terms));
            }
            rows.push(entries);
        }
        Matrix::with_conditions(rows, joined(&self.conditions, &other.conditions))
    }

    /// `self * v`, `v` a column of `v.len()` entries: the entries of the vector it gives.
    pub(crate) fn apply(&self, v: &[Expr], labels: Labels) -> Result<Vec<Expr>> {
        if self.column_count() != v.len() {
            return Err(MathError::new(format!(
                "{0}*{1} needs {0}'s columns = {1}'s size: {2} times a {3}-entry {1}",
                labels.left,
                labels.right,
                self.shape(),
                v.len()
            )));
        }
        let entries = self.rows.iter().map(|row| dot(row.iter().cloned().zip(v.iter().cloned())));
        entries.map(settled).collect()
    }

    /// Every entry times `factor` (or divided by it).
    pub(crate) fn scaled(&self, factor: &Expr, op: BinOp) -> Result<Matrix> {
        let rows = self
            .rows
            .iter()
            .map(|row| row.iter().map(|x| Expr::bin(op, x.clone(), factor.clone())).collect())
            .collect();
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// `factor * self`, written with the factor first.
    pub(crate) fn scaled_by(&self, factor: &Expr) -> Result<Matrix> {
        let rows = self
            .rows
            .iter()
            .map(|row| row.iter().map(|x| Expr::bin(BinOp::Mul, factor.clone(), x.clone())).collect())
            .collect();
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// `-self`.
    pub(crate) fn negated(&self) -> Result<Matrix> {
        let rows = self.rows.iter().map(|row| row.iter().cloned().map(Expr::negate).collect()).collect();
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// Rows and columns swapped.
    pub(crate) fn transposed(&self) -> Result<Matrix> {
        let rows =
            (0..self.column_count()).map(|c| self.rows.iter().map(|row| row[c].clone()).collect()).collect();
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// The determinant of a square matrix: the pivot determinant of the elimination with the
    /// sign of the rows' permutation, or 0 when the matrix has fewer pivots than rows.
    pub(crate) fn determinant(&self, name: &str) -> Result<Expr> {
        self.need_square("det", name)?;
        let reduced = self.reduced(self.column_count())?;
        let n = self.row_count();
        let det = if reduced.pivots.len() < n {
            Expr::int(0)
        } else {
            let d = reduced.determinant.to_expr().ok_or_else(too_big)?;
            settled(if odd(&reduced.order) { Expr::negate(d) } else { d })?
        };
        Ok(Expr::guarded(det, self.conditions.clone()))
    }

    /// The inverse of a square matrix with a determinant that isn't 0: where the matrix has
    /// parameters, under the condition that it isn't (`{a*d - b*c ≠ 0}`).
    pub(crate) fn inverse(&self, name: &str) -> Result<Matrix> {
        self.need_square("inverse", name)?;
        let n = self.row_count();
        let mut augmented = self.canons()?;
        for (i, row) in augmented.iter_mut().enumerate() {
            for j in 0..n {
                row.push(Canon::of(&Expr::int(i64::from(i == j))).ok_or_else(too_big)?);
            }
        }
        let reduced = reduce(&augmented, n).map_err(|e| MathError::new(format!("inverse: {e}")))?;
        if reduced.pivots.len() < n {
            return Err(MathError::new(format!("{name} has no inverse: its determinant is 0")));
        }
        let d = reduced.determinant.to_expr().ok_or_else(too_big)?;
        let rows = reduced
            .rows
            .iter()
            .map(|row| {
                row[n..]
                    .iter()
                    .map(|c| Ok(Expr::bin(BinOp::Div, c.to_expr().ok_or_else(too_big)?, d.clone())))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        let mut conditions = self.conditions.clone();
        add_all(&mut conditions, pivot_guards(&reduced.determinant)?);
        Matrix::with_conditions(rows, conditions)
    }

    /// The reduced row echelon form: pivots 1, zero rows last. For parameters it is the
    /// generic one, under the condition that the pivots' determinant isn't 0.
    pub(crate) fn rref(&self) -> Result<Matrix> {
        let reduced = self.reduced(self.column_count())?;
        let d = reduced.determinant.to_expr().ok_or_else(too_big)?;
        let mut rows = Vec::with_capacity(self.row_count());
        for (i, row) in reduced.rows.iter().enumerate() {
            let mut entries = Vec::with_capacity(row.len());
            for (j, c) in row.iter().enumerate() {
                entries.push(if i < reduced.pivots.len() && reduced.pivots[i] == j {
                    Expr::int(1)
                } else if is_zero(c) || i >= reduced.pivots.len() {
                    Expr::int(0)
                } else {
                    Expr::bin(BinOp::Div, c.to_expr().ok_or_else(too_big)?, d.clone())
                });
            }
            rows.push(entries);
        }
        let mut conditions = self.conditions.clone();
        add_all(&mut conditions, pivot_guards(&reduced.determinant)?);
        Matrix::with_conditions(rows, conditions)
    }

    /// The number of pivots: the rank (for parameters, the generic one, under the
    /// condition that the pivots' determinant isn't 0).
    pub(crate) fn rank(&self) -> Result<Expr> {
        let reduced = self.reduced(self.column_count())?;
        let mut conditions = self.conditions.clone();
        add_all(&mut conditions, pivot_guards(&reduced.determinant)?);
        let count = i64::try_from(reduced.pivots.len()).expect("at most MAX_MATRIX pivots");
        Ok(Expr::guarded(Expr::int(count), conditions))
    }

    fn need_square(&self, word: &str, name: &str) -> Result<()> {
        if self.is_square() {
            return Ok(());
        }
        Err(MathError::new(format!("{word}({name}) needs a square matrix, and {name} is {}", self.shape())))
    }

    /// The entries as canonical forms, multiplied out, for elimination.
    fn canons(&self) -> Result<Vec<Vec<Canon>>> {
        let mut canons = Vec::with_capacity(self.row_count());
        for row in &self.rows {
            let mut entries = Vec::with_capacity(row.len());
            for entry in row {
                if mentions(entry, Constant::I) {
                    return Err(MathError::new(
                        "det, inverse, rref and rank of a matrix with i in it aren't worked out yet",
                    ));
                }
                entries.push(Canon::of(entry).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?);
            }
            canons.push(entries);
        }
        Ok(canons)
    }

    fn reduced(&self, columns: usize) -> Result<Reduced> {
        reduce(&self.canons()?, columns).map_err(|e| MathError::new(format!("matrix: {e}")))
    }
}

impl fmt::Display for Matrix {
    /// Nested rows, `[[1, 2], [3, 4]]`, and its conditions after it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for (i, row) in self.rows.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str("[")?;
            for (j, entry) in row.iter().enumerate() {
                if j > 0 {
                    f.write_str(", ")?;
                }
                write!(f, "{entry}")?;
            }
            f.write_str("]")?;
        }
        f.write_str("]")?;
        for condition in &self.conditions {
            write!(f, " {condition}")?;
        }
        Ok(())
    }
}

/// Σ aᵢ·bᵢ over `terms`.
fn dot(terms: impl Iterator<Item = (Expr, Expr)>) -> Expr {
    let mut sum: Option<Expr> = None;
    for (a, b) in terms {
        let product = Expr::bin(BinOp::Mul, a, b);
        sum = Some(match sum {
            Some(total) => Expr::bin(BinOp::Add, total, product),
            None => product,
        });
    }
    sum.unwrap_or_else(|| Expr::int(0))
}

/// `a`'s conditions and `b`'s, each once.
fn joined(a: &[Condition], b: &[Condition]) -> Vec<Condition> {
    let mut all = a.to_vec();
    add_all(&mut all, b.to_vec());
    all
}

fn add_all(into: &mut Vec<Condition>, more: Vec<Condition>) {
    for condition in more {
        if !into.contains(&condition) {
            into.push(condition);
        }
    }
}

fn is_zero(c: &Canon) -> bool {
    c.exact_number().is_some_and(|q| q.is_zero())
}

/// Whether the permutation `order` of 0..n is odd (an odd number of pairs out of order).
fn odd(order: &[usize]) -> bool {
    let mut inversions = 0;
    for (i, a) in order.iter().enumerate() {
        inversions += order[i + 1..].iter().filter(|b| *b < a).count();
    }
    inversions % 2 == 1
}

/// `{f ≠ 0}` for each irreducible factor of the pivots' determinant `d`, except the ones
/// that are known to hold: where `d` is 0 the elimination's steps aren't valid. None for a
/// number or for entries with no variables.
fn pivot_guards(d: &Canon) -> Result<Vec<Condition>> {
    let as_expr = d.to_expr().ok_or_else(too_big)?;
    if d.exact_number().is_some() || free_vars(&as_expr).is_empty() {
        return Ok(Vec::new());
    }
    let mut guards = Vec::new();
    for f in factors_of(d).ok_or_else(too_big)? {
        let guard = Condition::NonZero(f.to_expr().ok_or_else(too_big)?);
        if decided(&guard) != Some(true) && !guards.contains(&guard) {
            guards.push(guard);
        }
    }
    Ok(guards)
}
