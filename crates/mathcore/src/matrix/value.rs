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
//! `det`, `inverse`, `rref` and `rank` of exact fractions are `cas/field_matrix.rs`'s
//! elimination over the fractions (M1). With a letter or a root in an entry, and where a
//! number gets too big there, they are `cas/fraction_free.rs`'s `reduce` (the one home of
//! elimination over expressions) plus a reading of what it returns: for entries with
//! parameters the answer holds where the pivot determinant D isn't 0, and says so
//! (`{a*d - b*c ≠ 0}`), as `solve` does. A matrix carries those conditions with it, so that
//! `A*inverse(A)` and `inverse(A)[1, 1]` are guarded too. Entries are polynomials in their
//! symbols for elimination (`x/a` is refused there), and without `i`.
//!
//! This file is the arithmetic; reading the text is `work_out/shape_out.rs`.

use std::fmt;

use crate::cas::canon::Canon;
use crate::cas::field_matrix::{FieldMatrix, first};
use crate::cas::fraction_free::{Reduced, reduce};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, mentions, size};
use crate::lang::number::Number;
use crate::lang::syntax::MAX_MATRIX;
use crate::settled::{check_divisor, settled};
use crate::types::value::{Space, Type, set_of};

/// An m × n matrix of scalar entries, 1 to `MAX_MATRIX` each way, and the conditions its
/// entries hold under (`inverse`'s `{det ≠ 0}`).
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    rows: Vec<Vec<Expr>>,
    conditions: Vec<Condition>,
}

/// The largest whole exponent `A^n` takes (n or -n): repeated squaring does about 2·log₂ n
/// products, and the entries' size is bounded by the products' own work limits.
pub const MAX_POWER: u64 = 1024;

/// The most nodes an entry of a matrix power may have between products.
const MAX_POWER_ENTRY: usize = 1000;

/// What the two sides of an operation are: their names where they are names. A message names
/// an operand that has a name, and describes one that hasn't by its kind and shape.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Labels<'a> {
    pub left: Option<&'a str>,
    pub right: Option<&'a str>,
}

impl Labels<'_> {
    /// The left operand's name, or `kind` (`a matrix`) when it has none.
    pub(crate) fn left_or(&self, kind: &str) -> String {
        self.left.map_or_else(|| kind.to_string(), str::to_string)
    }

    /// The right operand's name, or `kind` when it has none.
    pub(crate) fn right_or(&self, kind: &str) -> String {
        self.right.map_or_else(|| kind.to_string(), str::to_string)
    }
}

/// An operand in a message: `A (2×3)` for a name, `a 2×3 matrix` for anything else.
fn described(name: Option<&str>, shape: &str, kind: &str) -> String {
    match name {
        Some(name) => format!("{name} ({shape})"),
        None => format!("a {shape} {kind}"),
    }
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

    /// The Jacobian of `parts` in `vars` (D2): row i the partials of `parts[i]`, the entries
    /// simplified and the guards of every one collected for the whole matrix, so that `det`
    /// of it can't drop an `x ≠ 0`. At least one function and one variable.
    pub fn jacobian(parts: &[Expr], vars: &[String]) -> Result<Matrix> {
        if parts.is_empty() || vars.is_empty() {
            return Err(MathError::new("jacobian needs at least one function and one variable"));
        }
        Matrix::new(crate::derivatives::jacobian::partials(parts, vars)?)
    }

    /// The rows, each a list of entries.
    #[must_use]
    pub fn rows(&self) -> &[Vec<Expr>] {
        &self.rows
    }

    /// How many rows.
    /// The same matrix with `rows` (of the same shape) as its entries: entries worked out
    /// to numbers, the conditions kept.
    #[must_use]
    pub fn with_rows(&self, rows: Vec<Vec<Expr>>) -> Matrix {
        let shape = |rows: &[Vec<Expr>]| (rows.len(), rows.first().map_or(0, Vec::len));
        assert_eq!(shape(&rows), shape(&self.rows), "a matrix keeps its shape");
        Matrix { rows, conditions: self.conditions.clone() }
    }

    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// How many columns.
    #[must_use]
    pub fn column_count(&self) -> usize {
        self.rows[0].len()
    }

    /// Its type (R3a): a value ℝ^(m×n), or, for a Jacobian, a map of the `inputs` variables
    /// it took partials in (as many as there are: 0 for any other matrix).
    #[must_use]
    pub fn ty(&self, inputs: usize) -> Type {
        let output = Space::real_matrices(self.row_count(), self.column_count())
            .over(set_of(self.rows.iter().flatten()));
        if inputs == 0 { Type::value(output) } else { Type::map(Space::reals(inputs), output) }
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
            return Err(MathError::new(match labels {
                Labels { left: Some(l), right: Some(r) } => format!(
                    "{l} {sign} {r} needs two matrices of the same shape: {} and {}",
                    self.shape(),
                    other.shape()
                ),
                Labels { left, right } => format!(
                    "{} {sign} {} needs two matrices of the same shape",
                    described(left, &self.shape(), "matrix"),
                    described(right, &other.shape(), "matrix")
                ),
            }));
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
            return Err(MathError::new(match labels {
                Labels { left: Some(l), right: Some(r) } => format!(
                    "{l}*{r} needs {l}'s columns = {r}'s rows: {} times {}",
                    self.shape(),
                    other.shape()
                ),
                Labels { left, right } => format!(
                    "{} times {}: the second needs {} rows",
                    described(left, &self.shape(), "matrix"),
                    described(right, &other.shape(), "matrix"),
                    self.column_count()
                ),
            }));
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

    /// `self * v`, `v` a column of `v.len()` entries (`word`: a vector or a point): the
    /// entries of the vector it gives.
    pub(crate) fn apply(&self, v: &[Expr], word: &str, labels: Labels) -> Result<Vec<Expr>> {
        if self.column_count() != v.len() {
            let count = v.len();
            return Err(MathError::new(match labels {
                Labels { left: Some(l), right: Some(r) } => format!(
                    "{l}*{r} needs {l}'s columns = {r}'s size: {} times a {count}-entry {r}",
                    self.shape()
                ),
                Labels { left, right } => format!(
                    "{} times {}: the {word} needs {}",
                    described(left, &self.shape(), "matrix"),
                    match right {
                        Some(name) => format!("{name} ({count} entries)"),
                        None => format!("a {word} with {count} entries"),
                    },
                    self.column_count()
                ),
            }));
        }
        let entries = self.rows.iter().map(|row| dot(row.iter().cloned().zip(v.iter().cloned())));
        entries.map(settled).collect()
    }

    /// Every entry times `factor` (or divided by it).
    pub(crate) fn scaled(&self, factor: &Expr, op: BinOp) -> Result<Matrix> {
        check_divisor(factor, op)?;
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
        let n = self.row_count();
        if let Some(det) = self.over_fractions().and_then(|m| m.determinant(first).ok()) {
            return Ok(Expr::guarded(number(det), self.conditions.clone()));
        }
        let reduced = match self.reduced(self.column_count()) {
            Ok(reduced) => reduced,
            // entries that aren't polynomials (a Jacobian's -1/x²): 2×2 and 3×3 by cofactors
            Err(_) if n <= 3 && !self.rows.iter().flatten().any(|e| mentions(e, Constant::I)) => {
                return Ok(Expr::guarded(self.cofactor_determinant()?, self.conditions.clone()));
            }
            Err(e) => return Err(e),
        };
        let det = if reduced.pivots.len() < n {
            Expr::int(0)
        } else {
            let d = reduced.determinant.to_expr().ok_or_else(too_big)?;
            settled(if odd(&reduced.order) { Expr::negate(d) } else { d })?
        };
        Ok(Expr::guarded(det, self.conditions.clone()))
    }

    /// The determinant of a 1×1, 2×2 or 3×3 matrix by cofactors, entries of any kind: ad − bc,
    /// the rule of Sarrus. For `jacobian.rs`'s entries too, which needn't be polynomials.
    pub(crate) fn cofactor_determinant(&self) -> Result<Expr> {
        let e = |i: usize, j: usize| self.rows[i][j].clone();
        let times = |a: Expr, b: Expr| Expr::bin(BinOp::Mul, a, b);
        let minus = |a: Expr, b: Expr| Expr::bin(BinOp::Sub, a, b);
        let two =
            |a: usize, b: usize, c: usize, d: usize| minus(times(e(a, b), e(c, d)), times(e(a, d), e(c, b)));
        let det = match self.row_count() {
            1 => e(0, 0),
            2 => two(0, 0, 1, 1),
            3 => {
                let part = |col: usize, c1: usize, c2: usize| times(e(0, col), two(1, c1, 2, c2));
                // expansion along the first row
                Expr::bin(BinOp::Add, minus(part(0, 1, 2), part(1, 0, 2)), part(2, 0, 1))
            }
            n => return Err(MathError::new(format!("cofactors are for up to 3×3, not {n}×{n}"))),
        };
        settled(det)
    }

    /// The inverse of a square matrix with a determinant that isn't 0: where the matrix has
    /// parameters, under the condition that it isn't (`{a*d - b*c ≠ 0}`).
    pub(crate) fn inverse(&self, name: &str) -> Result<Matrix> {
        self.need_square("inverse", name)?;
        let singular = || MathError::new(format!("{name} has no inverse: its determinant is 0"));
        if let Some(Ok(found)) = self.over_fractions().map(|m| m.inverse(first)) {
            return Matrix::with_conditions(numbers(found.ok_or_else(singular)?), self.conditions.clone());
        }
        let n = self.row_count();
        let mut augmented = self.canons()?;
        for (i, row) in augmented.iter_mut().enumerate() {
            for j in 0..n {
                row.push(Canon::of(&Expr::int(i64::from(i == j))).ok_or_else(too_big)?);
            }
        }
        let reduced = reduce(&augmented, n).map_err(|e| MathError::new(format!("inverse: {e}")))?;
        if reduced.pivots.len() < n {
            return Err(singular());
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
        add_all(&mut conditions, reduced.guards()?);
        Matrix::with_conditions(rows, conditions)
    }

    /// The trace of a square matrix: the sum of its diagonal entries, simplified, under the
    /// matrix's own conditions.
    pub(crate) fn trace(&self, name: &str) -> Result<Expr> {
        self.need_square("trace", name)?;
        let sum = (1..self.row_count())
            .fold(self.rows[0][0].clone(), |acc, i| Expr::bin(BinOp::Add, acc, self.rows[i][i].clone()));
        Ok(Expr::guarded(settled(sum)?, self.conditions.clone()))
    }

    /// The adjugate of a square matrix: entry (i, j) is (−1)^(i+j) times the minor that
    /// leaves out row j and column i. `adj(A)·A = det(A)·I` even where A has no inverse
    /// (det A = 0), which is why Jacobi's formula (`determinant_derivative`, below) is
    /// written with it rather than with the inverse. The one home of eigenvectors
    /// (`eigen.rs`'s `adjugate_of`, the adjugate of A − λI) calls this on the shifted matrix
    /// rather than repeating the cofactor loop.
    pub(crate) fn adjugate(&self, name: &str) -> Result<Matrix> {
        self.need_square("adjugate", name)?;
        let n = self.row_count();
        if n == 1 {
            return Matrix::with_conditions(vec![vec![Expr::int(1)]], self.conditions.clone());
        }
        let mut rows = vec![vec![Expr::int(0); n]; n];
        for (i, row) in rows.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate() {
                let minor_rows: Vec<Vec<Expr>> = self
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(r, _)| *r != j)
                    .map(|(_, row)| {
                        row.iter().enumerate().filter(|(c, _)| *c != i).map(|(_, e)| e.clone()).collect()
                    })
                    .collect();
                let minor = Matrix::new(minor_rows)?.determinant(name)?;
                *entry = if (i + j) % 2 == 0 { minor } else { Expr::negate(minor) };
            }
        }
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// The entrywise derivative of a matrix of formulas in `var` (the open item in
    /// derivatives.md: d/dθ of R(θ) : ℝ → ℝ^(2×2)): `diff` on every entry. The calculus
    /// stays `diff`'s one home (`cas/calculus.rs`); this only arranges its answers into the
    /// matrix shape, as `jacobian` arranges a vector's.
    pub(crate) fn entrywise_diff(&self, var: &str) -> Result<Matrix> {
        let mut rows = Vec::with_capacity(self.row_count());
        for row in &self.rows {
            let mut entries = Vec::with_capacity(row.len());
            for entry in row {
                entries.push(crate::cas::calculus::diff(entry, var)?);
            }
            rows.push(entries);
        }
        Matrix::with_conditions(rows, self.conditions.clone())
    }

    /// Jacobi's formula, d/dt det A = tr(adj(A)·A′) (the open item in derivatives.md): the
    /// adjugate form, which needs no guard that A is invertible, unlike the equivalent
    /// det(A)·tr(A⁻¹A′). Checked against expanding the determinant and differentiating that
    /// formula directly (`tests/matrix.rs`'s `jacobis_formula_agrees_with_the_expanded_determinant`).
    /// `pub`, not `pub(crate)` like the other matrix arithmetic: it has no spelling in the
    /// document language yet (derivatives.md's "as built" note), so a test can only reach
    /// it as a library call.
    pub fn determinant_derivative(&self, var: &str, name: &str) -> Result<Expr> {
        self.need_square("the determinant's derivative", name)?;
        let adjugate = self.adjugate(name)?;
        let derivative = self.entrywise_diff(var)?;
        let product = adjugate.product(&derivative, Labels { left: None, right: None })?;
        product.trace(name)
    }

    /// `self^n` for a square matrix and a whole `n` (`exponent`, a scalar): `A^0` is the
    /// identity, `A^n` repeated squaring, `A^-1` the inverse and `A^-n` the inverse's `n`th
    /// power. A symbolic or fractional exponent, a non-square matrix and `|n|` over
    /// `MAX_POWER` are messages.
    pub(crate) fn power(&self, exponent: &Expr, labels: Labels) -> Result<Matrix> {
        let name = labels.left_or("the matrix");
        let n = whole_exponent(exponent).ok_or_else(|| {
            MathError::new(format!(
                "a matrix is raised only to a whole number: {name}^2, {name}^-1 (not {exponent})"
            ))
        })?;
        if !self.is_square() {
            return Err(MathError::new(format!(
                "{name}^{n} needs a square matrix, and {name} is {}",
                self.shape()
            )));
        }
        if n.unsigned_abs() > MAX_POWER {
            return Err(MathError::new(format!("a matrix power is at most {MAX_POWER} either way, not {n}")));
        }
        let size = self.row_count();
        let identity = (0..size)
            .map(|i| (0..size).map(|j| Expr::int(i64::from(i == j))).collect())
            .collect::<Vec<Vec<Expr>>>();
        let mut base = if n < 0 { self.inverse(&name)? } else { self.clone() };
        let mut result = Matrix::with_conditions(identity, Vec::new())?;
        let mut left = n.unsigned_abs();
        // squaring only while a bit is left, so `A^2` is one product and `A^3` two
        let both = Labels { left: Some(&name), right: Some(&name) };
        while left > 0 {
            if left & 1 == 1 {
                result = if result.is_identity() {
                    base.clone()
                } else {
                    result.product(&base, both)?.limited()?
                };
            }
            left >>= 1;
            if left > 0 {
                base = base.product(&base, both)?.limited()?;
            }
        }
        Ok(result)
    }

    /// `self`, unless an entry grew past `MAX_POWER_ENTRY` nodes (symbols multiplied out, or
    /// numbers past the exact limit, which stay written as products): a power's entries
    /// grow with the exponent, so each product is checked.
    fn limited(self) -> Result<Matrix> {
        if self.rows.iter().flatten().any(|entry| size(entry) > MAX_POWER_ENTRY) {
            return Err(MathError::new(format!(
                "the matrix power got too big to work out (an entry of more than {MAX_POWER_ENTRY} nodes)"
            )));
        }
        Ok(self)
    }

    /// Whether it is the identity, exactly (the start of a power's product).
    fn is_identity(&self) -> bool {
        self.is_square()
            && self.rows.iter().enumerate().all(|(i, row)| {
                row.iter().enumerate().all(|(j, e)| matches!(e, Expr::Num(n) if n.is_int(i64::from(i == j))))
            })
    }

    /// The reduced row echelon form: pivots 1, zero rows last. For parameters it is the
    /// generic one, under the condition that the pivots' determinant isn't 0.
    pub(crate) fn rref(&self) -> Result<Matrix> {
        let width = self.column_count();
        if let Some(Ok(echelon)) = self.over_fractions().map(|m| m.reduced(width, first)) {
            return Matrix::with_conditions(numbers(echelon.rows), self.conditions.clone());
        }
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
        add_all(&mut conditions, reduced.guards()?);
        Matrix::with_conditions(rows, conditions)
    }

    /// The number of pivots: the rank (for parameters, the generic one, under the
    /// condition that the pivots' determinant isn't 0).
    pub(crate) fn rank(&self) -> Result<Expr> {
        let count = |pivots: usize| i64::try_from(pivots).expect("at most MAX_MATRIX pivots");
        if let Some(Ok(rank)) = self.over_fractions().map(|m| m.rank(first)) {
            return Ok(Expr::guarded(Expr::int(count(rank)), self.conditions.clone()));
        }
        let reduced = self.reduced(self.column_count())?;
        let mut conditions = self.conditions.clone();
        add_all(&mut conditions, reduced.guards()?);
        Ok(Expr::guarded(Expr::int(count(reduced.pivots.len())), conditions))
    }

    /// The entries, when every one is an exact fraction.
    pub(crate) fn fractions(&self) -> Option<Vec<Vec<Rational>>> {
        let number = |e: &Expr| Canon::of(e).and_then(|c| c.exact_number());
        self.rows.iter().map(|row| row.iter().map(number).collect()).collect()
    }

    /// `fractions`, to eliminate in.
    fn over_fractions(&self) -> Option<FieldMatrix<Rational>> {
        Some(FieldMatrix::new(self.fractions()?, self.column_count(), Rational::ONE))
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

    pub(crate) fn reduced(&self, columns: usize) -> Result<Reduced> {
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

fn number(q: Rational) -> Expr {
    Expr::Num(Number::Exact(q))
}

fn numbers(rows: Vec<Vec<Rational>>) -> Vec<Vec<Expr>> {
    rows.into_iter().map(|row| row.into_iter().map(number).collect()).collect()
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

/// The whole number `exponent` is (`2`, `-1`), if it is one that fits an `i64`.
fn whole_exponent(exponent: &Expr) -> Option<i64> {
    if let Expr::Num(n) = exponent {
        return n.exact_integer()?.to_i64();
    }
    if let Expr::Neg(inner) = exponent {
        return whole_exponent(inner)?.checked_neg();
    }
    None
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

#[cfg(test)]
mod tests {
    //! `det`, `inverse`, `rref` and `rank` of exact fractions as `fraction_free` alone gave
    //! them, before `FieldMatrix` (M1): the reference.
    use super::*;
    use proptest::prelude::*;

    fn matrix_of(entries: &[Vec<Rational>]) -> Matrix {
        Matrix::new(numbers(entries.to_vec())).expect("a small matrix")
    }

    fn old_determinant(m: &Matrix) -> Expr {
        let reduced = m.reduced(m.column_count()).expect("small numbers");
        if reduced.pivots.len() < m.row_count() {
            return Expr::int(0);
        }
        let d = reduced.determinant.to_expr().expect("a number");
        settled(if odd(&reduced.order) { Expr::negate(d) } else { d }).expect("a number")
    }

    /// `None` for a singular matrix. Up to 6×6: [A | I] of more doesn't fit.
    fn old_inverse(m: &Matrix) -> Option<Matrix> {
        let n = m.row_count();
        let mut augmented = m.canons().expect("numbers");
        for (i, row) in augmented.iter_mut().enumerate() {
            row.extend((0..n).map(|j| Canon::of(&Expr::int(i64::from(i == j))).expect("a number")));
        }
        let reduced = reduce(&augmented, n).expect("small numbers");
        if reduced.pivots.len() < n {
            return None;
        }
        let d = reduced.determinant.to_expr().expect("a number");
        let entry = |c: &Canon| Expr::bin(BinOp::Div, c.to_expr().expect("a number"), d.clone());
        let rows = reduced.rows.iter().map(|row| row[n..].iter().map(entry).collect()).collect();
        Some(Matrix::new(rows).expect("the same shape"))
    }

    fn old_rref(m: &Matrix) -> (Matrix, usize) {
        let reduced = m.reduced(m.column_count()).expect("small numbers");
        let d = reduced.determinant.to_expr().expect("a number");
        let rank = reduced.pivots.len();
        let rows = reduced.rows.iter().enumerate().map(|(i, row)| {
            let entries = row.iter().enumerate().map(|(j, c)| {
                if i < rank && reduced.pivots[i] == j {
                    Expr::int(1)
                } else if is_zero(c) || i >= rank {
                    Expr::int(0)
                } else {
                    Expr::bin(BinOp::Div, c.to_expr().expect("a number"), d.clone())
                }
            });
            entries.collect()
        });
        (Matrix::new(rows.collect()).expect("the same shape"), rank)
    }

    /// Entries ±9 and fractions, 0 often; a row sometimes a copy, so that it is singular.
    fn entries(rows: usize, columns: usize) -> impl Strategy<Value = Vec<Vec<Rational>>> {
        let entry = prop_oneof![
            2 => Just(Rational::ZERO),
            5 => (-9i128..=9).prop_map(Rational::integer),
            2 => (-9i128..=9, 2i128..=9).prop_map(|(a, b)| Rational::new(a, b).expect("positive")),
        ];
        (prop::collection::vec(prop::collection::vec(entry, columns), rows), any::<bool>()).prop_map(
            |(mut m, repeat)| {
                if repeat && m.len() > 1 {
                    let first = m[0].clone();
                    *m.last_mut().expect("two rows or more") = first;
                }
                m
            },
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn det_and_inverse_of_fractions_are_as_before(e in (1usize..=6).prop_flat_map(|n| entries(n, n))) {
            let m = matrix_of(&e);
            prop_assert_eq!(m.determinant("A").expect("square"), old_determinant(&m));
            match old_inverse(&m) {
                Some(old) => prop_assert_eq!(m.inverse("A").expect("invertible"), old),
                None => prop_assert_eq!(
                    m.inverse("A").expect_err("singular").message,
                    "A has no inverse: its determinant is 0"
                ),
            }
        }

        #[test]
        fn rref_and_rank_of_fractions_are_as_before(
            e in (1usize..=6, 1usize..=8).prop_flat_map(|(r, c)| entries(r, c))
        ) {
            let m = matrix_of(&e);
            let (rref, rank) = old_rref(&m);
            prop_assert_eq!(m.rref().expect("numbers"), rref);
            prop_assert_eq!(m.rank().expect("numbers"), Expr::int(i64::try_from(rank).expect("small")));
        }
    }

    /// Past `MAX_BITS` both eliminations overflow: a small determinant is then written by
    /// cofactors, and the rest say what `fraction_free` says.
    #[test]
    fn a_number_too_big_is_as_before() {
        let huge = Rational::integer(2).pow(20_000).expect("within MAX_BITS");
        let diagonal = |n: usize| -> Matrix {
            let entry = |i, j| if i == j { huge.clone() } else { Rational::ZERO };
            matrix_of(&(0..n).map(|i| (0..n).map(|j| entry(i, j)).collect()).collect::<Vec<_>>())
        };
        let two = diagonal(2);
        assert_eq!(two.determinant("A").expect("cofactors"), two.cofactor_determinant().expect("2×2"));
        let four = diagonal(4);
        let message = four.determinant("A").expect_err("too big").message;
        assert_eq!(message, "matrix: the entries got too big to eliminate exactly");
    }
}
