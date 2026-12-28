//! Eigenvalues and eigenvectors (Step 9f, docs/design/vectors-matrices.md): `eigen(A)`.
//!
//! ```text
//! eigen([[2, 1], [1, 2]])    λ = 1: vector(1, -1); λ = 3: vector(1, 1)
//! eigen([[0, -1], [1, 0]])   no real eigenvalues; in ℂ: λ = -i or λ = i
//! eigen([[2, 0], [0, 2]])    λ = 2: vector(1, 0), vector(0, 1)      (every direction)
//! ```
//!
//! The characteristic polynomial det(A − λI) is worked out as `Matrix::determinant` works any
//! determinant (λ is one more symbol) and solved by `cas::solve`, so its roots,
//! their guards and the non-real ones come out, and print, as `solve`'s do. For each real
//! eigenvalue the eigenvectors are the null space of A − λI, found in one of three ways:
//!
//! - a fraction: `cas/fraction_free.rs`'s `reduce` (the one home of elimination over
//!   expressions) gives the reduced echelon form, and each free column is one basis vector;
//! - any other root, of a matrix of rationals: elimination modulo the root's factor of the
//!   characteristic polynomial (`eigen/vectors.rs`), then the root is put in. So a root may
//!   be anything `solve` writes, the cubic formula's included;
//! - a matrix with letters or other numbers (√2, π): a column of the adjugate. Here an
//!   irreducible cubic isn't solved, since nothing could see which entries are 0 at it.
//!
//! Eigenvalues that aren't real are listed, with no vectors.
//!
//! The answer is a `Verdict` (verdict.md): found, with `solve`'s coverage (a factor left
//! unsolved, or complex eigenvalues not listed), or can't tell and why (approximate numbers,
//! a matrix with letters bigger than 3×3, eigenvectors the method doesn't reach). Never
//! "none": an n×n matrix has n eigenvalues in ℂ. Bad input is a `MathError`.
//!
//! Bounded: a matrix with letters in it is for 2×2 and 3×3 (its determinant has up to n!
//! terms); one of numbers goes as far as `MAX_MATRIX`, where `reduce` and `solve` hold the
//! work down themselves and refuse with a message.

mod vectors;

use std::fmt;

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::decimals::with_decimals;
use crate::cas::solve::{
    Solutions, UNLISTED_NON_REAL, equation_solutions, judge, solve_without_cubic_formula,
};
use crate::definitions::set::Definitions;
use crate::exact::Rational;
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, Func, free_vars, size};
use crate::lang::number::Number;
use crate::lang::verdict::{Coverage, Exactness, Found, Stop, Stopped, Verdict};
use crate::matrix::eigen::vectors::Factors;
use crate::matrix::value::Matrix;
use crate::numeric::compile::compile;
use crate::settled::settled;
use crate::work_out::shape_out::parse_matrix;

/// The unknown of the characteristic polynomial.
const LAMBDA: &str = "lambda";

/// How it is written in a message: the letter (`LAMBDA` is its spelled name, one name with
/// a typed `λ`, lang/greek.rs).
const LAMBDA_LETTER: &str = "λ";

/// The biggest matrix with letters in it that `eigen` takes.
const MAX_SYMBOLIC: usize = 3;

/// One real eigenvalue and a basis of its eigenvectors (as many as the eigenspace is big: 2 for
/// the 2×2 matrix 2I, where every direction is an eigenvector).
#[derive(Debug, Clone, PartialEq)]
pub struct Eigenpair {
    pub value: Expr,
    /// Each a list of `Eigen::size` entries, the first nonzero one positive; whole numbers
    /// with no common factor where the matrix is rational and so is the eigenvalue.
    pub vectors: Vec<Vec<Expr>>,
}

/// What `eigen(A)` found.
#[derive(Debug, Clone, PartialEq)]
pub struct Eigen {
    /// The matrix is size × size.
    pub size: usize,
    /// The real eigenvalues as `solve` lists its roots, smallest first.
    pub pairs: Vec<Eigenpair>,
    /// The eigenvalues that aren't real: exact, as `solve` prints them.
    pub non_real: Vec<Expr>,
    /// More eigenvalues in ℂ exist than are listed (the real root of λ³ = 2 came from
    /// undoing the power; `Solutions::unlisted_non_real`).
    pub unlisted_non_real: bool,
    /// Factors of the characteristic polynomial with no exact method (each `= 0`).
    pub unsolved: Vec<Expr>,
    /// What the matrix's entries (or the eigenvalues) hold under.
    pub conditions: Vec<Condition>,
    /// The decimals of the long eigenvalues (`cas/decimals.rs`), worked out once: a row is
    /// drawn every frame. Read them with `decimal_of`.
    decimals: Vec<(Expr, String)>,
}

/// An eigenvalue and directions as numbers, for drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct EigenLine {
    pub value: f64,
    /// The basis of its eigenvectors, each of `size` entries.
    pub directions: Vec<Vec<f64>>,
}

/// The eigenvalues and eigenvectors of the square matrix `matrix`, called `name` in messages.
pub fn eigen(matrix: &Matrix, name: &str) -> Result<Verdict<Eigen>> {
    Stop::into_verdict(worked(matrix, name), Verdict::Found)
}

/// `eigen`, before it is a verdict.
fn worked(matrix: &Matrix, name: &str) -> Stopped<Found<Eigen>> {
    if !matrix.is_square() {
        return Err(MathError::new(format!(
            "eigen({name}) needs a square matrix, and {name} is {}",
            matrix.shape()
        ))
        .into());
    }
    let n = matrix.row_count();
    let symbols: Vec<String> = matrix.rows().iter().flatten().flat_map(free_vars).collect();
    if symbols.iter().any(|s| s == LAMBDA) {
        return Err(MathError::new(format!(
            "eigen({name}) uses {LAMBDA_LETTER} for its unknown: rename it in {name}"
        ))
        .into());
    }
    if !symbols.is_empty() && n > MAX_SYMBOLIC {
        return Err(Cause::EigenLettersTooLarge { name: name.into(), size: n }.into());
    }
    let entries = matrix.fractions();
    let cubics = if entries.is_some() { Cubics::Formula } else { Cubics::Unsolved };
    let (polynomial, solved, coverage) = characteristic_roots(matrix, name, cubics)?;
    let solved = with_decimals(solved);
    let mut conditions = matrix.conditions().to_vec();
    let mut pairs = Vec::with_capacity(solved.roots.len());
    let mut factors: Option<Factors> = None;
    let mut adjugate: Option<Vec<Vec<Expr>>> = None;
    for root in &solved.roots {
        let (value, own) = match root {
            Expr::Guarded(value, own) => ((**value).clone(), own.as_slice()),
            value => (value.clone(), &[][..]),
        };
        for condition in own {
            if !conditions.contains(condition) {
                conditions.push(condition.clone());
            }
        }
        // see the module: by elimination, modulo the root's factor, or by the adjugate of
        // A − λI, a polynomial in λ that is the same for every eigenvalue
        let vectors = if Canon::of(&value).and_then(|c| c.exact_number()).is_some() {
            null_space(&shifted(matrix, &value)?)?
        } else if let Some(entries) = &entries {
            let factors = match &mut factors {
                Some(factors) => factors,
                None => factors.insert(Factors::new(matrix, entries, &polynomial, name)?),
            };
            factors.vectors(&value)?
        } else {
            if adjugate.is_none() {
                adjugate = Some(adjugate_of(matrix, name)?);
            }
            by_adjugate(adjugate.as_deref().unwrap_or_default(), &value)?
        };
        pairs.push(Eigenpair { value, vectors });
    }
    let value = Eigen {
        size: n,
        pairs,
        non_real: solved.non_real.iter().map(unguarded).collect(),
        unlisted_non_real: solved.unlisted_non_real,
        unsolved: solved.unsolved,
        conditions,
        decimals: solved.decimals,
    };
    Ok(Found { value, exactness: Exactness::Exact, coverage })
}

/// Whether an irreducible cubic is solved by the cubic formula or listed unsolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cubics {
    Formula,
    Unsolved,
}

fn unguarded(e: &Expr) -> Expr {
    match e {
        Expr::Guarded(value, _) => (**value).clone(),
        other => other.clone(),
    }
}

/// The characteristic polynomial, its roots, and whether they are all of them. It has degree
/// n, so it has roots in ℂ: `solve`'s "none" (λ⁴ = −2, by undoing the power) says that none
/// is real, and that the others weren't looked for.
fn characteristic_roots(matrix: &Matrix, name: &str, cubics: Cubics) -> Stopped<(Expr, Solutions, Coverage)> {
    let polynomial = unguarded(&shifted(matrix, &Expr::var(LAMBDA))?.determinant(name)?);
    let zero = Expr::int(0);
    let verdict = match cubics {
        Cubics::Formula => judge(equation_solutions(&polynomial, &zero, LAMBDA)?),
        Cubics::Unsolved => solve_without_cubic_formula(&polynomial, &zero, LAMBDA)?,
    };
    match verdict {
        Verdict::Found(found) => Ok((polynomial, found.value, found.coverage)),
        Verdict::None(_) => {
            let unlisted = Solutions { unlisted_non_real: true, ..Solutions::none(LAMBDA) };
            Ok((polynomial, unlisted, Coverage::Some(Cause::UnlistedNonReal.into())))
        }
        Verdict::CantTell(why) => Err(why.into()),
    }
}

/// Every eigenvalue of a square `matrix` of numbers, exact: the real ones, then the others.
/// `None` when some has no exact form here. Without the eigenvectors, which are most of
/// `eigen`'s work when the entries are long radicals (an equilibrium lists only these), and
/// without the cubic formula: an equilibrium shows such eigenvalues as numbers.
pub(crate) fn eigenvalues(matrix: &Matrix, name: &str) -> Option<Vec<Expr>> {
    let (_, solved, _) = characteristic_roots(matrix, name, Cubics::Unsolved).ok()?;
    let every = solved.unsolved.is_empty() && !solved.unlisted_non_real;
    every.then(|| solved.roots.iter().chain(&solved.non_real).map(unguarded).collect())
}

/// `eigen(A)` as typed, read against `defs`: `Ok(None)` when `text` isn't one call of `eigen`.
pub fn eigen_call(text: &str, defs: &Definitions) -> Result<Option<Verdict<Eigen>>> {
    let Some(inside) = call_argument(text) else { return Ok(None) };
    match parse_matrix(inside, defs)? {
        Some(matrix) => eigen(&matrix, inside.trim()).map(Some),
        None => Err(MathError::new(format!("eigen takes a matrix; '{}' isn't one", inside.trim()))),
    }
}

/// What is between the parentheses of `eigen( … )`, when the whole text is that one call.
fn call_argument(text: &str) -> Option<&str> {
    let rest = text.trim().strip_prefix("eigen")?.trim_start().strip_prefix('(')?;
    let inside = rest.strip_suffix(')')?;
    let mut depth = 0usize;
    for c in inside.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            _other => {}
        }
    }
    (depth == 0).then_some(inside)
}

/// `matrix − value·I`.
fn shifted(matrix: &Matrix, value: &Expr) -> Result<Matrix> {
    let rows = matrix
        .rows()
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let entries = row.iter().enumerate().map(|(j, entry)| {
                if i == j { Expr::bin(BinOp::Sub, entry.clone(), value.clone()) } else { entry.clone() }
            });
            entries.collect()
        })
        .collect();
    Matrix::new(rows)
}

/// A basis of the vectors `matrix` sends to 0: one per column the elimination has no pivot
/// in, with a 1 there and the pivot columns' entries read off the reduced rows (`-c/D`).
fn null_space(matrix: &Matrix) -> Stopped<Vec<Vec<Expr>>> {
    let n = matrix.column_count();
    let reduced = matrix.reduced(n)?;
    let d = reduced.determinant.to_expr().ok_or_else(too_big)?;
    let mut basis = Vec::new();
    for free in (0..n).filter(|c| !reduced.pivots.contains(c)) {
        let mut vector = vec![Expr::int(0); n];
        vector[free] = Expr::int(1);
        for (row, &pivot) in reduced.pivots.iter().enumerate() {
            let c = reduced.rows[row][free].to_expr().ok_or_else(too_big)?;
            vector[pivot] = settled(Expr::negate(Expr::bin(BinOp::Div, c, d.clone())))?;
        }
        basis.push(whole_numbers(vector)?);
    }
    if basis.is_empty() {
        // an eigenvalue has an eigenvector: the matrix is singular exactly at it. Elimination
        // saw a pivot in every column only because two roots that are equal weren't seen so
        return Err(Cause::NoEigenvector.into());
    }
    Ok(basis)
}

/// The adjugate of A − λI, λ a symbol, as a plain grid (its guards dropped: λ is a symbol
/// standing for a value yet to be substituted, not a parameter the result should carry a
/// condition on). Where A − λI has rank n − 1 every nonzero column of it is an eigenvector.
/// `Matrix::adjugate` is the one home of the cofactor loop (also Jacobi's formula's).
fn adjugate_of(matrix: &Matrix, name: &str) -> Result<Vec<Vec<Expr>>> {
    let generic = shifted(matrix, &Expr::var(LAMBDA))?;
    let adjugate = generic.adjugate(name)?;
    Ok(adjugate
        .rows()
        .iter()
        .map(|row| {
            row.iter()
                .map(|entry| match entry.clone() {
                    Expr::Guarded(value, _) => *value,
                    value => value,
                })
                .collect()
        })
        .collect())
}

/// An eigenvector of the eigenvalue `value` from the adjugate: its simplest nonzero column.
fn by_adjugate(adjugate: &[Vec<Expr>], value: &Expr) -> Stopped<Vec<Vec<Expr>>> {
    let columns: Vec<Vec<Expr>> =
        (0..adjugate.len()).map(|j| adjugate.iter().map(|row| row[j].clone()).collect()).collect();
    let Some(vector) = simplest(&columns, value, Squares::Kept)? else {
        return Err(Cause::RepeatedEigenvalueNotRational.into());
    };
    Ok(vec![vector])
}

/// Whether an entry with a cos² is also tried written with the double angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Squares {
    Kept,
    AlsoHalved,
}

/// The shortest of `columns`, vectors in λ, with `value` put in for it (those that become all
/// 0 left out), signed so that its first nonzero entry is positive where they are numbers.
/// With `Squares::AlsoHalved`, each is also tried with cos²φ written (1 + cos 2φ)/2 in the
/// entries that get shorter so (M2); a tie keeps the entries as they were.
fn simplest(columns: &[Vec<Expr>], value: &Expr, squares: Squares) -> Stopped<Option<Vec<Expr>>> {
    let mut all = Vec::with_capacity(columns.len());
    for column in columns {
        let mut put = Vec::with_capacity(column.len());
        for entry in column {
            put.push(settled(substitute(entry, LAMBDA, value)?)?);
        }
        if !put.iter().all(is_zero) {
            all.push(put);
        }
    }
    if squares == Squares::AlsoHalved {
        // after every column as it was, so that only a shorter one is taken instead
        for at in 0..all.len() {
            let mut other = all[at].clone();
            for entry in &mut other {
                let halved = halved_squares(entry);
                if halved != *entry {
                    let halved = settled(halved)?;
                    if size(&halved) < size(entry) {
                        *entry = halved;
                    }
                }
            }
            all.push(other);
        }
    }
    // the first of the shortest
    let Some(mut vector) = all.into_iter().min_by_key(|v| v.iter().map(size).sum::<usize>()) else {
        return Ok(None);
    };
    let numbers: Option<Vec<f64>> =
        vector.iter().map(|e| compile(e, &[]).ok().map(|c| c.eval(&[]))).collect();
    if let Some(first) = numbers.and_then(|n| n.into_iter().find(|v| v.abs() > 1e-12))
        && first < 0.0
    {
        vector = vector.into_iter().map(|e| settled(Expr::negate(e))).collect::<Result<_>>()?;
    }
    Ok(Some(vector))
}

/// `e`, a polynomial in cosines as an eigenvector's entry is, with every cos²φ written
/// (1 + cos 2φ)/2.
fn halved_squares(e: &Expr) -> Expr {
    match e {
        Expr::Bin(BinOp::Pow, base, exponent) => match &**base {
            Expr::Call(Func::Cos, angle) if **exponent == Expr::int(2) => {
                let twice = Expr::bin(BinOp::Mul, Expr::int(2), (**angle).clone());
                let top = Expr::bin(BinOp::Add, Expr::int(1), Expr::call(Func::Cos, twice));
                Expr::bin(BinOp::Div, top, Expr::int(2))
            }
            _other => e.clone(),
        },
        Expr::Bin(op, a, b) => Expr::bin(*op, halved_squares(a), halved_squares(b)),
        Expr::Neg(a) => Expr::negate(halved_squares(a)),
        // a cosine's square isn't inside these: its angle holds numbers alone
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => e.clone(),
    }
}

fn is_zero(e: &Expr) -> bool {
    Canon::of(e).and_then(|c| c.exact_number()).is_some_and(|q| q.is_zero())
}

/// `vector` scaled to whole numbers with no common factor, its first nonzero entry positive,
/// when all its entries are rational; as it is otherwise.
fn whole_numbers(vector: Vec<Expr>) -> Stopped<Vec<Expr>> {
    let numbers: Option<Vec<Rational>> =
        vector.iter().map(|e| Canon::of(e).and_then(|c| c.exact_number())).collect();
    let Some(numbers) = numbers else { return Ok(vector) };
    let Some(content) = Rational::content(&numbers).filter(|c| !c.is_zero()) else { return Ok(vector) };
    let first = numbers.iter().find(|q| !q.is_zero()).map_or(1, |q| q.signum());
    let sign = Rational::integer(i128::from(first));
    let scaled: Option<Vec<Expr>> = numbers
        .iter()
        .map(|q| {
            let q = q.checked_div(&content)?.checked_mul(&sign)?;
            Some(Expr::Num(Number::Exact(q)))
        })
        .collect();
    scaled.ok_or_else(too_big)
}

fn too_big() -> Stop {
    Cause::EigenNumbersTooBig.into()
}

impl Eigen {
    /// The decimals beside the eigenvalue `value`, when it is long: `-1.87939`.
    #[must_use]
    pub fn decimal_of(&self, value: &Expr) -> Option<&str> {
        self.decimals.iter().find(|(e, _)| e == value).map(|(_, text)| text.as_str())
    }

    /// The real eigenvalues and their directions as numbers (`compile`d, so a sliders' value
    /// and `sqrt(5)` are numbers), for drawing.
    pub fn lines(&self) -> Result<Vec<EigenLine>> {
        let number = |e: &Expr| -> Result<f64> {
            let value = compile(e, &[])?.eval(&[]);
            if value.is_finite() {
                Ok(value)
            } else {
                Err(MathError::new("an eigenvalue is not a finite number"))
            }
        };
        self.pairs
            .iter()
            .map(|pair| {
                let directions: Result<Vec<Vec<f64>>> =
                    pair.vectors.iter().map(|v| v.iter().map(number).collect()).collect();
                Ok(EigenLine { value: number(&pair.value)?, directions: directions? })
            })
            .collect()
    }
}

/// The answer as `solve` prints a root: `λ = 1: vector(1, -1); λ = 3: vector(1, 1)`, the
/// eigenvalues that aren't real after (`; in ℂ also: λ = …`), what has no exact method last.
impl fmt::Display for Eigen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let vector = |v: &[Expr]| {
            let entries: Vec<String> = v.iter().map(ToString::to_string).collect();
            format!("vector({})", entries.join(", "))
        };
        let lambda = |value: &Expr| match self.decimal_of(value) {
            Some(decimal) => format!("{LAMBDA_LETTER} = {value} ≈ {decimal}"),
            None => format!("{LAMBDA_LETTER} = {value}"),
        };
        let real: Vec<String> = self
            .pairs
            .iter()
            .map(|pair| {
                let vectors: Vec<String> = pair.vectors.iter().map(|v| vector(v)).collect();
                format!("{}: {}", lambda(&pair.value), vectors.join(", "))
            })
            .collect();
        let mut text = real.join("; ");
        if !self.non_real.is_empty() {
            let listed: Vec<String> = self.non_real.iter().map(&lambda).collect();
            let listed = listed.join(" or ");
            text = match (self.pairs.is_empty(), self.unsolved.is_empty()) {
                (true, true) => format!("no real eigenvalues; in ℂ: {listed}"),
                (true, false) => format!("in ℂ: {listed}"),
                (false, _) => format!("{text}; in ℂ also: {listed}"),
            };
        }
        if self.unlisted_non_real {
            if text.is_empty() && self.unsolved.is_empty() {
                text.push_str("no real eigenvalues");
            }
            if !text.is_empty() {
                text.push_str("; ");
            }
            text.push_str(UNLISTED_NON_REAL);
        }
        if !self.unsolved.is_empty() {
            if !text.is_empty() {
                text.push_str("; ");
            }
            let factors: Vec<String> = self.unsolved.iter().map(|u| format!("{u} = 0")).collect();
            text.push_str(&format!("not solved exactly: {}", factors.join(", ")));
        }
        if text.is_empty() {
            text.push_str("no eigenvalues");
        }
        for condition in &self.conditions {
            text.push_str(&format!(" {condition}"));
        }
        f.write_str(&text)
    }
}

// ---- a 3×3 matrix of numbers (equilibria in space, docs/design/equilibria.md) ----------

/// Bisection steps for the cubic's real root: enough to reach two adjacent floats.
const MAX_BISECTIONS: usize = 200;
/// A value this small, in a matrix scaled to entries of at most 1, is rounding.
const ROUNDING: f64 = 1e-13;
/// A cross product of two rows of A − λI this short (entries scaled to at most 1) says the
/// rows are parallel: the rank is at most 1.
const PARALLEL: f64 = 1e-7;

/// The largest entry's size; 1 for the zero matrix.
fn entry_size(m: &[[f64; 3]; 3]) -> f64 {
    let size = m.iter().flatten().fold(0.0f64, |s, e| s.max(e.abs()));
    if size > 0.0 { size } else { 1.0 }
}

/// The eigenvalues of a 3×3 matrix of numbers, (real part, imaginary part) each: the real
/// ones first, smallest first, then a complex pair with its negative imaginary part first.
/// All NaN when an entry isn't finite.
///
/// The roots of λ³ − T λ² + M λ − D (trace, principal minors, determinant), on the matrix
/// scaled to entries of at most 1: a repeated root from the derivative's zeros (where it
/// is exact to rounding), else one real root by bisection and the other two from the
/// quadratic left over.
#[must_use]
pub fn eigenvalues3(matrix: &[[f64; 3]; 3]) -> [(f64, f64); 3] {
    if !matrix.iter().flatten().all(|e| e.is_finite()) {
        return [(f64::NAN, 0.0); 3];
    }
    let size = entry_size(matrix);
    let m = matrix.map(|row| row.map(|e| e / size));
    let minor = |i: usize, j: usize| m[i][i] * m[j][j] - m[i][j] * m[j][i];
    let determinant = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    // λ³ + a λ² + b λ + c
    let a = -(m[0][0] + m[1][1] + m[2][2]);
    let b = minor(0, 1) + minor(0, 2) + minor(1, 2);
    let c = -determinant;
    cubic_roots(a, b, c).map(|(re, im)| (re * size, im * size))
}

/// The roots of x³ + a x² + b x + c, in `eigenvalues3`'s order.
fn cubic_roots(a: f64, b: f64, c: f64) -> [(f64, f64); 3] {
    let p = |x: f64| ((x + a) * x + b) * x + c;
    let sorted = |mut roots: [f64; 3]| {
        roots.sort_by(f64::total_cmp);
        roots.map(|r| (r, 0.0))
    };
    // a repeated root is a root of p′ = 3x² + 2a x + b too
    let spread = a * a - 3.0 * b;
    if spread.abs() <= ROUNDING {
        let x = -a / 3.0;
        if p(x).abs() <= ROUNDING {
            return sorted([x; 3]);
        }
    } else if spread > 0.0 {
        for x in [(-a - spread.sqrt()) / 3.0, (-a + spread.sqrt()) / 3.0] {
            if p(x).abs() <= ROUNDING {
                return sorted([x, x, -a - 2.0 * x]);
            }
        }
    }
    // Cauchy's bound: p(−bound) < 0 < p(bound)
    let bound = 1.0 + a.abs().max(b.abs()).max(c.abs());
    let (mut lo, mut hi) = (-bound, bound);
    for _ in 0..MAX_BISECTIONS {
        let middle = 0.5 * (lo + hi);
        if middle <= lo || middle >= hi {
            break;
        }
        if p(middle) < 0.0 {
            lo = middle;
        } else {
            hi = middle;
        }
    }
    let r = 0.5 * (lo + hi);
    // x² + s x + q is what (x − r) leaves
    let s = a + r;
    let q = b + r * s;
    let discriminant = s * s - 4.0 * q;
    if discriminant >= 0.0 {
        // the root away from cancellation, then the other from the product
        let far = -0.5 * (s + discriminant.sqrt().copysign(s));
        let near = if far == 0.0 { 0.0 } else { q / far };
        sorted([r, far, near])
    } else {
        let (re, im) = (-0.5 * s, 0.5 * (-discriminant).sqrt());
        [(r, 0.0), (re, -im), (re, im)]
    }
}

/// Unit vectors spanning the eigenvectors of the real eigenvalue `value` of a 3×3 matrix of
/// numbers: one for a line, two for a plane, the three axes when the matrix is `value`·I.
#[must_use]
pub fn eigenvectors3(matrix: &[[f64; 3]; 3], value: f64) -> Vec<[f64; 3]> {
    if !(matrix.iter().flatten().all(|e| e.is_finite()) && value.is_finite()) {
        return Vec::new();
    }
    let size = entry_size(matrix).max(value.abs());
    let mut rows = matrix.map(|row| row.map(|e| e / size));
    for (i, row) in rows.iter_mut().enumerate() {
        row[i] -= value / size;
    }
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    };
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let unit = |v: [f64; 3]| {
        let n = length(v);
        v.map(|e| e / n)
    };
    let longest = |vectors: [[f64; 3]; 3]| {
        vectors.into_iter().fold([0.0; 3], |best, v| if length(v) > length(best) { v } else { best })
    };
    // two independent rows: the eigenvector is at right angles to both
    let across = longest([cross(rows[0], rows[1]), cross(rows[0], rows[2]), cross(rows[1], rows[2])]);
    if length(across) > PARALLEL {
        return vec![unit(across)];
    }
    let row = longest(rows);
    if length(row) <= PARALLEL {
        return vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    // rank 1: the plane at right angles to the row, from the axis least along it
    let least = (0..3).min_by(|&i, &j| row[i].abs().total_cmp(&row[j].abs())).unwrap_or(0);
    let mut axis = [0.0; 3];
    axis[least] = 1.0;
    let first = unit(cross(row, axis));
    vec![first, unit(cross(row, first))]
}
