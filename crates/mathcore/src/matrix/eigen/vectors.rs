//! The eigenvectors of a matrix of rational numbers, found before a root is chosen
//! (docs/design/vectors-matrices.md, "Eigenvectors modulo a factor").
//!
//! Let p be an irreducible factor of the characteristic polynomial. The numbers
//! a + bλ + cλ² + … taken modulo p are a field, where whether something is 0 is decided
//! exactly. So A − λI is eliminated over it, and its null space read off: a basis whose
//! entries are polynomials in λ, as many vectors as the eigenspace is big. Each root of p
//! is then put into those entries. No test for 0 happens after that, so it doesn't matter
//! that nothing sees that an expression of cosines or cube roots is 0.
//!
//! ```text
//! A = [[2,1,0], [1,2,1], [0,1,3]], p = λ³ − 7λ² + 14λ − 7:  v = (1, λ − 2, λ² − 4λ + 3)
//! ```
//!
//! A factor of degree 6 or more may still be a product (`Poly::factor` doesn't split off
//! cubics). Elimination finds that out when a pivot has no inverse: their gcd is a proper
//! factor, and each part is taken on its own. A root belongs to the part that intervals
//! can't prove nonzero at it.

use std::cmp::Ordering;

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::enclose::sign;
use crate::cas::field_matrix::{Column, FieldMatrix, Pivot, Stuck};
use crate::cas::poly::Poly;
use crate::exact::{Field, Rational};
use crate::lang::cause::Cause;
use crate::lang::error::Result;
use crate::lang::expr::Expr;
use crate::lang::verdict::Stopped;
use crate::matrix::eigen::{LAMBDA, Squares, adjugate_of, simplest, too_big};
use crate::matrix::value::Matrix;

/// A vector of numbers modulo a factor: each entry a polynomial in λ of lower degree.
type Vector = Vec<Poly>;

/// Why elimination modulo f stopped.
enum Halt {
    /// A number with no inverse: its gcd with f, a proper factor of f.
    Split(Poly),
    /// The numbers passed a bound.
    TooBig,
}

/// `value`, or `Halt::TooBig` when arithmetic gave none.
fn fits<T>(value: Option<T>) -> std::result::Result<T, Halt> {
    value.ok_or(Halt::TooBig)
}

/// One factor of the characteristic polynomial, and what is known modulo it.
struct Piece {
    f: Poly,
    /// For each basis vector of the eigenspace, the ways of writing it, once worked out.
    basis: Option<Vec<Vec<Vector>>>,
}

impl Piece {
    fn new(f: Poly) -> Piece {
        Piece { f, basis: None }
    }
}

/// The eigenvectors of one rational matrix, worked out a factor at a time as its roots are
/// asked about.
pub(super) struct Factors<'a> {
    matrix: &'a Matrix,
    entries: &'a [Vec<Rational>],
    name: &'a str,
    pieces: Vec<Piece>,
}

impl<'a> Factors<'a> {
    /// `entries` are `matrix`'s, and `polynomial` its characteristic polynomial in λ.
    pub(super) fn new(
        matrix: &'a Matrix,
        entries: &'a [Vec<Rational>],
        polynomial: &Expr,
        name: &'a str,
    ) -> Stopped<Factors<'a>> {
        let lambda = lambda()?;
        let polynomial = Canon::of(polynomial).and_then(|c| Poly::of(&c, &lambda)).ok_or_else(too_big)?;
        let factors = polynomial.factor().ok_or_else(too_big)?;
        let pieces = factors.factors.into_iter().filter(|(f, _)| f.degree() >= Some(2));
        Ok(Factors { matrix, entries, name, pieces: pieces.map(|(f, _)| Piece::new(f)).collect() })
    }

    /// A basis of the eigenvectors of `value`, a root (not a fraction) of one of the factors.
    pub(super) fn vectors(&mut self, value: &Expr) -> Stopped<Vec<Vec<Expr>>> {
        // each split makes a factor of lower degree, and their degrees add to the size
        for _ in 0..=self.entries.len() {
            let at = self.owner(value)?;
            if self.pieces[at].basis.is_none() {
                match self.basis(&self.pieces[at].f)? {
                    Ok(basis) => self.pieces[at].basis = Some(basis),
                    Err(Halt::TooBig) => return Err(too_big()),
                    Err(Halt::Split(part)) => {
                        let rest = self.pieces[at].f.exact_quotient(&part).ok_or_else(too_big)?;
                        self.pieces[at] = Piece::new(part);
                        self.pieces.push(Piece::new(rest));
                        continue;
                    }
                }
            }
            let piece = &self.pieces[at];
            // a cubic's roots are cosines where all three are real: λ² is then a cos²
            let squares = if piece.f.degree() == Some(3) { Squares::AlsoHalved } else { Squares::Kept };
            let basis = piece.basis.as_deref().unwrap_or_default();
            return basis.iter().map(|ways| chosen(ways, value, squares)).collect();
        }
        unreachable!("a factor splits at most once for each degree")
    }

    /// Which factor `value` is a root of: the only one not proven nonzero at it.
    fn owner(&self, value: &Expr) -> Stopped<usize> {
        if self.pieces.len() == 1 {
            return Ok(0);
        }
        let mut open = Vec::new();
        for (at, piece) in self.pieces.iter().enumerate() {
            let at_value = substitute(&expression(&piece.f)?, LAMBDA, value)?;
            if !matches!(sign(&at_value), Some(Ordering::Less | Ordering::Greater)) {
                open.push(at);
            }
        }
        let [at] = open[..] else {
            return Err(Cause::EigenvalueFactorUnknown.into());
        };
        Ok(at)
    }

    /// The null space of A − λI modulo `f`, each basis vector in the ways it can be written.
    fn basis(&self, f: &Poly) -> Result<std::result::Result<Vec<Vec<Vector>>, Halt>> {
        let kernel = match kernel(self.entries, f) {
            Ok(kernel) => kernel,
            Err(halt) => return Ok(Err(halt)),
        };
        // up to 3×3 a line of eigenvectors is also a column of the adjugate, often the
        // shortest way to write it (bigger adjugates cost too much)
        let columns =
            if kernel.len() == 1 && self.entries.len() <= 3 { self.adjugate_columns(f)? } else { Vec::new() };
        let all = kernel.into_iter().map(|v| {
            let mut all = ways(self.entries, f, &columns, &v)?;
            if self.entries.len() > 3 {
                // putting a root into every way costs too much for long vectors (20 s for
                // an 8×8 with large entries): keep the one that is shortest in λ
                all = all.into_iter().min_by_key(|way| written(way)).into_iter().collect();
            }
            Ok(all)
        });
        Ok(all.collect())
    }

    /// The columns of adj(A − λI) modulo `f` that have an entry with an inverse: nonzero at
    /// every root of `f`.
    fn adjugate_columns(&self, f: &Poly) -> Result<Vec<Vector>> {
        let adjugate = adjugate_of(self.matrix, self.name)?;
        let lambda = Canon::of(&Expr::var(LAMBDA));
        let reduced = |e: &Expr| -> Option<Poly> {
            let p = Poly::of(&Canon::of(e)?, lambda.as_ref()?)?;
            Some(p.div_rem(f)?.1)
        };
        let columns = (0..adjugate.len()).filter_map(|j| {
            let column: Vector = adjugate.iter().map(|row| reduced(&row[j])).collect::<Option<_>>()?;
            column.iter().any(|e| inverse(e, f).is_ok()).then_some(column)
        });
        Ok(columns.collect())
    }
}

fn lambda() -> Stopped<Canon> {
    Canon::of(&Expr::var(LAMBDA)).ok_or_else(too_big)
}

/// `p` as a formula in λ.
fn expression(p: &Poly) -> Stopped<Expr> {
    p.to_canon(&lambda()?).and_then(|c| c.to_expr()).ok_or_else(too_big)
}

/// The shortest of the `ways` of writing one eigenvector, once the eigenvalue is put in.
fn chosen(ways: &[Vector], value: &Expr, squares: Squares) -> Stopped<Vec<Expr>> {
    let columns: Vec<Vec<Expr>> =
        ways.iter().map(|way| way.iter().map(expression).collect()).collect::<Stopped<_>>()?;
    simplest(&columns, value, squares)?.ok_or_else(too_big)
}

/// How long the coefficients of `v` are, written out.
fn written(v: &[Poly]) -> usize {
    let coefficients = v.iter().flat_map(Poly::coeffs).filter(|c| !c.is_zero());
    coefficients.map(|c| c.to_string().len()).sum()
}

/// a·b modulo f.
fn times(a: &Poly, b: &Poly, f: &Poly) -> Option<Poly> {
    Some(a.checked_mul(b)?.div_rem(f)?.1)
}

/// 1/a modulo f, by the extended Euclidean algorithm; a ≠ 0.
fn inverse(a: &Poly, f: &Poly) -> std::result::Result<Poly, Halt> {
    if a.is_zero() {
        return Err(Halt::TooBig);
    }
    let (s, g) = fits(a.half_gcdex(f))?;
    if g.degree() == Some(0) { Ok(s) } else { Err(Halt::Split(g)) }
}

/// A − λI modulo f.
fn shifted(entries: &[Vec<Rational>]) -> Option<Vec<Vector>> {
    let mut rows = Vec::with_capacity(entries.len());
    for (i, row) in entries.iter().enumerate() {
        let entry = |(j, q): (usize, &Rational)| {
            let minus_lambda = if i == j { -Rational::ONE } else { Rational::ZERO };
            // lower than f's degree, which is at least 2
            Poly::new(vec![q.clone(), minus_lambda])
        };
        rows.push(row.iter().enumerate().map(entry).collect::<Option<Vector>>()?);
    }
    Some(rows)
}

/// A number modulo `f`: a polynomial in λ of lower degree. A field when `f` is
/// irreducible; otherwise some numbers have no inverse, and `checked_div` gives none.
#[derive(Debug, Clone, PartialEq)]
struct Residue<'a> {
    value: Poly,
    f: &'a Poly,
}

impl<'a> Residue<'a> {
    fn with(&self, value: Option<Poly>) -> Option<Residue<'a>> {
        Some(Residue { value: value?, f: self.f })
    }

    fn inverted(&self) -> Option<Residue<'a>> {
        self.with(inverse(&self.value, self.f).ok())
    }
}

impl Field for Residue<'_> {
    fn zero(&self) -> Self {
        Residue { value: Poly::zero(), f: self.f }
    }

    fn one(&self) -> Self {
        Residue { value: Poly::constant(Rational::ONE), f: self.f }
    }

    fn is_zero(&self) -> bool {
        self.value.is_zero()
    }

    fn checked_add(&self, other: &Self) -> Option<Self> {
        self.with(self.value.checked_add(&other.value))
    }

    fn checked_sub(&self, other: &Self) -> Option<Self> {
        self.with(self.value.checked_sub(&other.value))
    }

    fn checked_mul(&self, other: &Self) -> Option<Self> {
        self.with(times(&self.value, &other.value, self.f))
    }

    fn checked_div(&self, other: &Self) -> Option<Self> {
        self.checked_mul(&other.inverted()?)
    }

    fn negate(&self) -> Self {
        Residue { value: -self.value.clone(), f: self.f }
    }

    fn times(&self, k: i64) -> Option<Self> {
        self.with(self.value.checked_scale(&Rational::integer(i128::from(k))))
    }

    fn size(&self) -> usize {
        self.value.size()
    }
}

/// A basis of the null space of A − λI over the numbers modulo `f` (of degree 2 or more).
fn kernel(entries: &[Vec<Rational>], f: &Poly) -> std::result::Result<Vec<Vector>, Halt> {
    let residue = |value| Residue { value, f };
    let rows = fits(shifted(entries))?.into_iter().map(|row| row.into_iter().map(residue).collect());
    let one = residue(Poly::constant(Rational::ONE));
    let matrix = FieldMatrix::new(rows.collect(), entries.len(), one);
    let basis = matrix.null_space(pivot).map_err(|stuck| match stuck {
        Stuck::TooBig => Halt::TooBig,
        // no inverse, or too big to find
        Stuck::Divisor(d) => inverse(&d.value, f).err().unwrap_or(Halt::TooBig),
    })?;
    Ok(basis.into_iter().map(|v| v.into_iter().map(|x| x.value).collect()).collect())
}

/// Which of a column's entries to pivot on, with its inverse: a number if there is one,
/// else any entry that has an inverse. Where none has, the last: dividing by it then fails,
/// and its gcd with `f` is the split.
fn pivot<'a>(column: &Column<'_, Residue<'a>>) -> Pivot<Residue<'a>> {
    if let Some((row, number)) = column.candidates().find(|(_, e)| e.value.degree() == Some(0)) {
        return Pivot { row, inverse: number.inverted() };
    }
    let invertible =
        column.candidates().find_map(|(row, e)| Some(Pivot { row, inverse: Some(e.inverted()?) }));
    invertible.unwrap_or_else(|| {
        let (row, _) = column.candidates().last().expect("a column to pivot in has candidates");
        Pivot { row, inverse: None }
    })
}

/// `v` scaled by a fraction so that all its coefficients are whole, with no common factor.
fn primitive(v: &[Poly]) -> Option<Vector> {
    let coefficients: Vec<Rational> = v.iter().flat_map(|p| p.coeffs().iter().cloned()).collect();
    let content = Rational::content(&coefficients).filter(|c| !c.is_zero())?;
    let scale = Rational::ONE.checked_div(&content)?;
    v.iter().map(|p| p.checked_scale(&scale)).collect()
}

/// The ways of writing the eigenvector `v`: the adjugate's `columns` (when they span the
/// same line), `v` itself, and `v` scaled so that one of its entries is 1; each with whole
/// coefficients. `None` past a bound.
fn ways(
    entries: &[Vec<Rational>],
    f: &Poly,
    columns: &[Vector],
    v: &[Poly],
) -> std::result::Result<Vec<Vector>, Halt> {
    let mut all: Vec<Vector> = Vec::new();
    let scaled = v.iter().filter(|e| !e.is_zero()).filter_map(|e| inverse(e, f).ok());
    let scaled = scaled.map(|s| v.iter().map(|e| times(e, &s, f)).collect::<Option<Vector>>());
    let given = columns.iter().cloned().chain([v.to_vec()]).map(Some);
    for way in given.chain(scaled) {
        let way = fits(way.and_then(|w| primitive(&w)))?;
        debug_assert!(
            sent_to_zero(entries, f, &way),
            "(A − λI)·v is 0 modulo p for every eigenvector v found modulo p"
        );
        if !all.contains(&way) {
            all.push(way);
        }
    }
    Ok(all)
}

/// Whether (A − λI)·v is 0 modulo f.
fn sent_to_zero(entries: &[Vec<Rational>], f: &Poly, v: &[Poly]) -> bool {
    let Some(rows) = shifted(entries) else { return false };
    rows.iter().all(|row| {
        let sum = row.iter().zip(v).try_fold(Poly::zero(), |sum, (a, x)| sum.checked_add(&times(a, x, f)?));
        sum.is_some_and(|s| s.is_zero())
    })
}

#[cfg(test)]
mod tests {
    //! The elimination modulo a factor as it was written here before `FieldMatrix` (M1),
    //! kept as the reference: the same basis, and the same split where a pivot has no
    //! inverse.
    use super::*;
    use proptest::prelude::*;

    /// What an elimination gave, comparable.
    #[derive(Debug, PartialEq)]
    enum Gave {
        Basis(Vec<Vector>),
        Split(Poly),
        TooBig,
    }

    fn gave(result: std::result::Result<Vec<Vector>, Halt>) -> Gave {
        match result {
            Ok(basis) => Gave::Basis(basis),
            Err(Halt::Split(part)) => Gave::Split(part),
            Err(Halt::TooBig) => Gave::TooBig,
        }
    }

    fn old_kernel(entries: &[Vec<Rational>], f: &Poly) -> std::result::Result<Vec<Vector>, Halt> {
        let n = entries.len();
        let mut m = fits(shifted(entries))?;
        let mut pivots = Vec::new();
        for col in 0..n {
            let r = pivots.len();
            let Some((pivot, scale)) = old_pivot(&m, r, col, f)? else { continue };
            m.swap(r, pivot);
            for entry in &mut m[r] {
                *entry = fits(times(entry, &scale, f))?;
            }
            let pivot_row = m[r].clone();
            for (i, row) in m.iter_mut().enumerate() {
                if i == r || row[col].is_zero() {
                    continue;
                }
                let factor = row[col].clone();
                for (entry, p) in row.iter_mut().zip(&pivot_row) {
                    *entry = fits(times(&factor, p, f).and_then(|product| entry.checked_sub(&product)))?;
                }
            }
            pivots.push(col);
        }
        let free = (0..n).filter(|c| !pivots.contains(c));
        let basis = free.map(|free| {
            let mut v = vec![Poly::zero(); n];
            v[free] = Poly::constant(Rational::ONE);
            for (row, &col) in pivots.iter().enumerate() {
                v[col] = -m[row][free].clone();
            }
            v
        });
        Ok(basis.collect())
    }

    fn old_pivot(
        m: &[Vector],
        from: usize,
        col: usize,
        f: &Poly,
    ) -> std::result::Result<Option<(usize, Poly)>, Halt> {
        let nonzero = || (from..m.len()).filter(|&i| !m[i][col].is_zero());
        if let Some(i) = nonzero().find(|&i| m[i][col].degree() == Some(0)) {
            return Ok(Some((i, inverse(&m[i][col], f)?)));
        }
        let mut split = None;
        for i in nonzero() {
            match inverse(&m[i][col], f) {
                Ok(scale) => return Ok(Some((i, scale))),
                Err(halt) => split = Some(halt),
            }
        }
        split.map_or(Ok(None), Err)
    }

    fn poly(coefficients: &[i128]) -> Poly {
        Poly::new(coefficients.iter().map(|&c| Rational::integer(c)).collect()).expect("short")
    }

    /// The companion matrices of the monic polynomials `blocks` (their lower coefficients)
    /// down the diagonal, `above` added over the blocks, rows and columns reordered by
    /// `order`: its characteristic polynomial is the product of the blocks'.
    fn blocks_matrix(blocks: &[Vec<i128>], above: &[i128], order: &[usize]) -> Vec<Vec<Rational>> {
        let n: usize = blocks.iter().map(Vec::len).sum();
        let mut m = vec![vec![0i128; n]; n];
        let mut at = 0;
        let mut spare = above.iter().cycle();
        for block in blocks {
            let d = block.len();
            for (i, &c) in block.iter().enumerate() {
                m[at + i][at + d - 1] = -c;
                if i + 1 < d {
                    m[at + i + 1][at + i] = 1;
                }
                for entry in &mut m[at + i][at + d..] {
                    *entry = *spare.next().unwrap_or(&0);
                }
            }
            at += d;
        }
        let mut order: Vec<usize> = order.iter().copied().filter(|&i| i < n).collect();
        order.truncate(n);
        order.iter().map(|&i| order.iter().map(|&j| Rational::integer(m[i][j])).collect()).collect()
    }

    proptest! {
        #![proptest_config(ProptestConfig::default())]

        /// Factors that are products: eigenvalues shared with the matrix make pivots
        /// without an inverse.
        #[test]
        fn a_reducible_factor_splits_as_before(
            blocks in prop::collection::vec(prop::collection::vec(-3i128..=3, 1..=3), 1..=3),
            above in prop::collection::vec(prop_oneof![3 => Just(0i128), 1 => -3i128..=3], 1..=12),
            order in Just((0..9usize).collect::<Vec<_>>()).prop_shuffle(),
            taken in prop::collection::vec(any::<bool>(), 3),
            other in prop::collection::vec(-3i128..=3, 0..=3),
        ) {
            let entries = blocks_matrix(&blocks, &above, &order);
            let monic = |low: &[i128]| poly(&[low, &[1]].concat());
            let mut f = if other.is_empty() { poly(&[1]) } else { monic(&other) };
            for (block, &take) in blocks.iter().zip(&taken) {
                if take {
                    f = f.checked_mul(&monic(block)).expect("small");
                }
            }
            // a factor has degree 2 or more
            if f.degree() < Some(2) {
                f = f.checked_mul(&poly(&[-2, 0, 1])).expect("small");
            }
            prop_assert_eq!(gave(kernel(&entries, &f)), gave(old_kernel(&entries, &f)));
        }

        /// Any matrix, singular ones often, with any factor.
        #[test]
        fn a_random_matrix_has_the_same_kernel(
            entries in (1usize..=6).prop_flat_map(|n| {
                let entry = prop_oneof![
                    2 => Just(Rational::ZERO),
                    3 => (-9i128..=9).prop_map(Rational::integer),
                    1 => (-9i128..=9, 2i128..=5).prop_map(|(a, b)| Rational::new(a, b).expect("positive")),
                ];
                prop::collection::vec(prop::collection::vec(entry, n), n)
            }),
            low in prop::collection::vec(-5i128..=5, 2..=5),
        ) {
            let f = poly(&[low.as_slice(), &[1]].concat());
            prop_assert_eq!(gave(kernel(&entries, &f)), gave(old_kernel(&entries, &f)));
        }
    }

    #[test]
    fn a_pivot_without_an_inverse_names_the_factor() {
        // f = (λ² − 2)(λ² − 3), and A has the eigenvalues ±√2 only
        let f = poly(&[6, 0, -5, 0, 1]);
        let entries = blocks_matrix(&[vec![-2, 0]], &[0], &[0, 1]);
        let found = gave(kernel(&entries, &f));
        assert_eq!(found, gave(old_kernel(&entries, &f)));
        assert_eq!(found, Gave::Split(poly(&[-2, 0, 1])));
    }

    #[test]
    fn a_number_too_big_stays_too_big() {
        let huge = Rational::integer(2).pow(20_000).expect("within MAX_BITS");
        let f = poly(&[-2, 0, 1]);
        let entries = vec![vec![huge.clone(), huge.clone()], vec![huge.clone(), Rational::ONE]];
        let found = gave(kernel(&entries, &f));
        assert_eq!(found, gave(old_kernel(&entries, &f)));
        assert_eq!(found, Gave::TooBig);
    }
}
