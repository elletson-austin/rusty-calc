//! Elimination over a field (M1, docs/design/vectors-matrices.md): a matrix whose entries
//! are numbers of one `Field`, reduced by Gauss–Jordan. The one home of it: the fractions
//! (`linear.rs`, matrices of exact fractions), numbers modulo a prime (`linear.rs`),
//! numbers modulo a polynomial (`matrix/eigen/`) and floats (`numeric/measured.rs`).
//! Matrices of formulas are `fraction_free.rs`'s: letters have no division to do this with.
//!
//! ```text
//! [2 1 | 5]   →   [1 0 | 2]
//! [1 −1 | 1]      [0 1 | 1]
//! ```
//!
//! Which entry of a column is the pivot is the caller's choice, because the fields differ
//! (the first nonzero one, the largest float, one that has an inverse). A division that
//! gives nothing is reported with the number divided by, so a caller can tell a number too
//! big from one without an inverse.
//!
//! It takes about rows × columns × rank steps and bounds nothing itself: each caller bounds
//! the size of what it gives.

use crate::exact::Field;

/// Rows of numbers of one field, all of one length.
#[derive(Debug, Clone)]
pub(crate) struct FieldMatrix<K: Field> {
    rows: Vec<Vec<K>>,
    width: usize,
    /// The field's 1: a matrix with no rows, or of zeros, still has to say what its
    /// numbers are (modulo which prime or polynomial).
    one: K,
}

/// The pivot a caller chose.
pub(crate) struct Pivot<K> {
    /// Its row: one of the candidates'.
    pub row: usize,
    /// Its inverse, where choosing it worked that out already; otherwise the row is
    /// divided by the pivot entry itself.
    pub inverse: Option<K>,
}

/// What a pivot is chosen among: the nonzero entries of one column, in the rows not used
/// yet. At least one.
#[derive(Debug)]
pub(crate) struct Column<'a, K> {
    rows: &'a [Vec<K>],
    from: usize,
    col: usize,
}

impl<'a, K: Field> Column<'a, K> {
    /// Each candidate with its row, top first.
    pub(crate) fn candidates(&self) -> impl Iterator<Item = (usize, &'a K)> {
        let (rows, col) = (self.rows, self.col);
        (self.from..rows.len()).map(move |i| (i, &rows[i][col])).filter(|(_, x)| !x.is_zero())
    }
}

/// The first candidate: what an exact field takes.
pub(crate) fn first<K: Field>(column: &Column<'_, K>) -> Pivot<K> {
    let (row, _) = column.candidates().next().expect("a column to pivot in has candidates");
    Pivot { row, inverse: None }
}

/// Why an elimination stopped.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stuck<K> {
    /// A sum or a product didn't fit.
    TooBig,
    /// The pivot entry that couldn't be divided by.
    Divisor(K),
}

/// A matrix in reduced echelon form.
#[derive(Debug, Clone)]
pub(crate) struct Echelon<K> {
    /// Row r has 1 in column `columns[r]`, and every other row 0 there; the rows past
    /// those are 0 in the columns eliminated in.
    pub rows: Vec<Vec<K>>,
    /// The pivot columns, increasing.
    pub columns: Vec<usize>,
    /// Whether the rows were swapped an odd number of times.
    pub odd: bool,
    /// Each pivot as it was when chosen, before its row was divided by it.
    pub pivots: Vec<K>,
}

/// Whether every column eliminated in must have a pivot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Any,
    Every,
}

impl<K: Field> FieldMatrix<K> {
    /// `rows`, each of `width` numbers of the field whose 1 is `one`.
    #[must_use]
    pub(crate) fn new(rows: Vec<Vec<K>>, width: usize, one: K) -> FieldMatrix<K> {
        assert!(rows.iter().all(|row| row.len() == width), "a matrix's rows are of its width");
        FieldMatrix { rows, width, one }
    }

    /// The reduced echelon form, eliminating in the first `columns` columns only: the ones
    /// after them (a right-hand side) are carried along. `choose` picks each column's pivot
    /// among its nonzero entries at or below the rows already used.
    pub(crate) fn reduced(
        self,
        columns: usize,
        choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
    ) -> Result<Echelon<K>, Stuck<K>> {
        let echelon = self.eliminate(columns, choose, Need::Any)?;
        Ok(echelon.expect("only an elimination that needs every column gives up"))
    }

    /// `reduced`, but when `need` says so `Ok(None)` at the first column without a pivot.
    fn eliminate(
        self,
        columns: usize,
        mut choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
        need: Need,
    ) -> Result<Option<Echelon<K>>, Stuck<K>> {
        let mut m = self.rows;
        let steps = m.len().min(columns);
        let mut used = Vec::with_capacity(steps); // the pivot column of each reduced row
        let mut pivots = Vec::with_capacity(steps);
        let mut odd = false;
        for col in 0..columns {
            let r = used.len();
            let column = Column { rows: &m, from: r, col };
            if column.candidates().next().is_none() {
                if need == Need::Every {
                    return Ok(None);
                }
                continue;
            }
            let pivot = choose(&column);
            if pivot.row != r {
                m.swap(r, pivot.row);
                odd = !odd;
            }
            // left of `col` the row is 0: a column before had a pivot, which cleared it, or
            // had nothing to clear
            let lead = m[r][col].clone();
            for entry in &mut m[r][col..] {
                *entry = match &pivot.inverse {
                    Some(inverse) => entry.checked_mul(inverse).ok_or(Stuck::TooBig)?,
                    None => entry.checked_div(&lead).ok_or_else(|| Stuck::Divisor(lead.clone()))?,
                };
            }
            // taken out while the other rows are worked on, and put back
            let pivot_row = std::mem::take(&mut m[r]);
            for (i, row) in m.iter_mut().enumerate() {
                if i == r || row[col].is_zero() {
                    continue;
                }
                let factor = row[col].clone();
                for (entry, p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                    let product = factor.checked_mul(p).ok_or(Stuck::TooBig)?;
                    *entry = entry.checked_sub(&product).ok_or(Stuck::TooBig)?;
                }
            }
            m[r] = pivot_row;
            used.push(col);
            pivots.push(lead);
        }
        Ok(Some(Echelon { rows: m, columns: used, odd, pivots }))
    }

    /// The determinant of a square matrix.
    pub(crate) fn determinant(
        self,
        choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
    ) -> Result<K, Stuck<K>> {
        assert_eq!(self.rows.len(), self.width, "a determinant is of a square matrix");
        let (width, one) = (self.width, self.one.clone());
        let Some(echelon) = self.eliminate(width, choose, Need::Every)? else { return Ok(one.zero()) };
        let product = echelon.pivots.iter().try_fold(one, |d, p| d.checked_mul(p)).ok_or(Stuck::TooBig)?;
        Ok(if echelon.odd { product.negate() } else { product })
    }

    /// The inverse of a square matrix, as rows; `None` for a singular one.
    pub(crate) fn inverse(
        self,
        choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
    ) -> Result<Option<Vec<Vec<K>>>, Stuck<K>> {
        assert_eq!(self.rows.len(), self.width, "an inverse is of a square matrix");
        let (n, one) = (self.width, self.one.clone());
        let mut augmented = self;
        for (i, row) in augmented.rows.iter_mut().enumerate() {
            row.reserve_exact(n);
            row.extend((0..n).map(|j| if i == j { one.clone() } else { one.zero() }));
        }
        augmented.width = 2 * n;
        let echelon = augmented.eliminate(n, choose, Need::Every)?;
        Ok(echelon.map(|e| e.rows.into_iter().map(|mut row| row.split_off(n)).collect()))
    }

    /// The number of independent rows.
    pub(crate) fn rank(self, choose: impl FnMut(&Column<'_, K>) -> Pivot<K>) -> Result<usize, Stuck<K>> {
        let width = self.width;
        Ok(self.reduced(width, choose)?.columns.len())
    }

    /// A basis of the vectors the matrix sends to 0: one for each column without a pivot,
    /// with 1 there and 0 at the other such columns.
    pub(crate) fn null_space(
        self,
        choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
    ) -> Result<Vec<Vec<K>>, Stuck<K>> {
        let (width, one) = (self.width, self.one.clone());
        let echelon = self.reduced(width, choose)?;
        let free = (0..width).filter(|c| !echelon.columns.contains(c));
        let basis = free.map(|free| {
            let mut v = vec![one.zero(); width];
            v[free] = one.clone();
            for (row, &col) in echelon.columns.iter().enumerate() {
                v[col] = echelon.rows[row][free].negate();
            }
            v
        });
        Ok(basis.collect())
    }

    /// The one u with `self`·u = `rhs`, for a square matrix; `None` for a singular one.
    pub(crate) fn solve(
        self,
        rhs: &[K],
        choose: impl FnMut(&Column<'_, K>) -> Pivot<K>,
    ) -> Result<Option<Vec<K>>, Stuck<K>> {
        assert_eq!(self.rows.len(), self.width, "a system with one solution is square");
        assert_eq!(self.rows.len(), rhs.len(), "a right-hand side has a number for each row");
        let n = self.width;
        let mut augmented = self;
        for (row, b) in augmented.rows.iter_mut().zip(rhs) {
            row.push(b.clone());
        }
        augmented.width = n + 1;
        let echelon = augmented.eliminate(n, choose, Need::Every)?;
        Ok(echelon.map(|e| e.rows.into_iter().map(|mut row| row.swap_remove(n)).collect()))
    }
}
