//! A value's type (R3a, docs/design/r3-typed-results.md; O3, docs/design/values.md): a
//! space → a space, each side a number set raised to a shape, as written in class.
//!
//! ```text
//! f(x, y) = x^2 + y^2       ℝ² → ℝ
//! g = grad(f)               ℝ² → ℝ²
//! P = (1, 2)                ℝ²            (no input: a value, `P ∈ ℝ²`)
//! A = [[1, 2], [3, 4]]      ℝ^(2×2)
//! J = jacobian(F)           ℝ² → ℝ^(2×2)
//! y' = t*y                  ℝ × ℝ → ℝ     (time kept apart from the state)
//! ```
//!
//! Everything is over ℝ unless something says otherwise (decision 8): today that is `i`
//! surviving in a formula, which makes its output ℂ. ℤ (decision 19) is in the model for
//! C4's periodic answers; nothing is typed ℤ yet.
//!
//! The input is a product of spaces, usually one (ℝ², the parameters of `f(x, y)`), none
//! for a value, two for a system with time on the right (ℝ × ℝ², decision 7 of R3).

use std::fmt;

use crate::cas::simplify::simplify;
use crate::lang::expr::{Constant, Expr, children, mentions};
use crate::numeric::compile::is_complex_modulus;

/// ℤ ⊂ ℝ ⊂ ℂ: what a value's entries are (values.md, decision 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NumberSet {
    Integers,
    Reals,
    Complexes,
}

impl NumberSet {
    /// ℤ, ℝ or ℂ.
    #[must_use]
    pub fn symbol(self) -> char {
        match self {
            NumberSet::Integers => 'ℤ',
            NumberSet::Reals => 'ℝ',
            NumberSet::Complexes => 'ℂ',
        }
    }
}

/// How a space's numbers are arranged: one, a list, or a grid. ℝ^(2×2) and ℝ⁴ hold the same
/// numbers, but only the first has a product and a determinant (values.md, decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    /// One number.
    Scalar,
    /// n numbers in order, n ≥ 2 (one is a `Scalar`: see `Shape::vector`).
    Vector(usize),
    /// rows × columns.
    Matrix { rows: usize, columns: usize },
    /// n × n, n given by each call: the input of a function of a matrix (R3g, `f(A) =
    /// det(A)` is ℝ^(n×n) → ℝ; `f([[1, 2], [3, 4]])` gives n = 2). Never a value's shape.
    SquareMatrix,
}

impl Shape {
    /// n numbers in a list: a scalar when n is 1. `Vector(1)` is never made, so two equal
    /// spaces are always the same value.
    ///
    /// # Panics
    /// If `n` is 0: an empty list is no space (a bug in the caller, which counts something
    /// that is never empty).
    #[must_use]
    pub fn vector(n: usize) -> Shape {
        match n {
            0 => panic!("a space has at least one number"),
            1 => Shape::Scalar,
            n => Shape::Vector(n),
        }
    }

    /// How many numbers it holds; `None` for a square matrix whose size each call gives.
    #[must_use]
    pub fn count(self) -> Option<usize> {
        match self {
            Shape::Scalar => Some(1),
            Shape::Vector(n) => Some(n),
            Shape::Matrix { rows, columns } => Some(rows * columns),
            Shape::SquareMatrix => None,
        }
    }

    /// Whether a value of shape `given` can go where this shape is asked for: the same
    /// shape, or any square matrix for `SquareMatrix` (R3g).
    #[must_use]
    pub fn admits(self, given: Shape) -> bool {
        match (self, given) {
            (Shape::SquareMatrix, Shape::Matrix { rows, columns }) => rows == columns,
            (Shape::Scalar | Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix, _) => {
                self == given
            }
        }
    }
}

/// A number set raised to a shape: ℝ, ℝ², ℂ, ℝ^(2×2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Space {
    pub set: NumberSet,
    pub shape: Shape,
}

impl Space {
    /// ℝ.
    pub const REAL: Space = Space { set: NumberSet::Reals, shape: Shape::Scalar };

    /// ℝⁿ (ℝ when n is 1).
    #[must_use]
    pub fn reals(n: usize) -> Space {
        Space { set: NumberSet::Reals, shape: Shape::vector(n) }
    }

    /// ℝ^(rows×columns).
    #[must_use]
    pub fn real_matrices(rows: usize, columns: usize) -> Space {
        Space { set: NumberSet::Reals, shape: Shape::Matrix { rows, columns } }
    }

    /// The same shape over `set`.
    #[must_use]
    pub fn over(self, set: NumberSet) -> Space {
        Space { set, shape: self.shape }
    }
}

/// ℝ, ℝ², ℝ^(2×2): exponents as superscripts where Unicode has them, a matrix's as `^(m×n)`
/// (as decision 8 of R3 writes it; the app typesets it).
impl fmt::Display for Space {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = self.set.symbol();
        match self.shape {
            Shape::Scalar => write!(f, "{set}"),
            Shape::Vector(n) => write!(f, "{set}{}", superscript(n)),
            Shape::Matrix { rows, columns } => write!(f, "{set}^({rows}×{columns})"),
            Shape::SquareMatrix => write!(f, "{set}^(n×n)"),
        }
    }
}

/// `n` in superscript digits: ² for 2, ¹⁰ for 10.
fn superscript(n: usize) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string().chars().map(|d| DIGITS[d.to_digit(10).map_or(0, |d| d as usize)]).collect()
}

/// A value's type: its input spaces (a product; none for a value) → its output space.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Type {
    input: Vec<Space>,
    output: Space,
}

impl Type {
    /// A value with no input: a number, a point, a matrix (ℝ⁰ → `output`).
    #[must_use]
    pub fn value(output: Space) -> Type {
        Type { input: Vec::new(), output }
    }

    /// A map from one space: `f : ℝ² → ℝ`.
    #[must_use]
    pub fn map(input: Space, output: Space) -> Type {
        Type { input: vec![input], output }
    }

    /// A map from a product of spaces: `ℝ × ℝ² → ℝ²` for a system with time apart. An
    /// empty `input` is a value.
    #[must_use]
    pub fn from_product(input: Vec<Space>, output: Space) -> Type {
        Type { input, output }
    }

    /// The input spaces, in order; empty for a value.
    #[must_use]
    pub fn input(&self) -> &[Space] {
        &self.input
    }

    #[must_use]
    pub fn output(&self) -> Space {
        self.output
    }

    /// Whether it has no input: a number, point, vector or matrix, written `P ∈ ℝ²`.
    #[must_use]
    pub fn is_value(&self) -> bool {
        self.input.is_empty()
    }

    /// How many numbers go in (all input spaces together): 2 for ℝ², 3 for ℝ × ℝ²; `None`
    /// when a square matrix's size comes from each call (R3g).
    #[must_use]
    pub fn input_count(&self) -> Option<usize> {
        self.input.iter().map(|space| space.shape.count()).sum()
    }
}

/// `ℝ² → ℝ`, `ℝ × ℝ² → ℝ²`; a value is its output space alone, `ℝ²` (a caption writes
/// `P ∈ ℝ²` for it and `f : ℝ² → ℝ` for a map).
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.input.is_empty() {
            return write!(f, "{}", self.output);
        }
        for (i, space) in self.input.iter().enumerate() {
            if i > 0 {
                write!(f, " × ")?;
            }
            write!(f, "{space}")?;
        }
        write!(f, " → {}", self.output)
    }
}

/// ℂ if `i` is left in any of `exprs` once simplified (values.md, decision 8: everything is
/// over ℝ unless something says otherwise; (i·x)² = −x² is real, and so is |3 + 4i|), else ℝ.
/// Only a formula that mentions `i` is simplified.
pub(crate) fn set_of<'a>(exprs: impl IntoIterator<Item = &'a Expr>) -> NumberSet {
    let complex = |e: &Expr| mentions(e, Constant::I) && leaves_i(&simplify(e).expr);
    if exprs.into_iter().any(complex) { NumberSet::Complexes } else { NumberSet::Reals }
}

/// Whether `i` is in `expr` anywhere but under an absolute value with no variables.
fn leaves_i(expr: &Expr) -> bool {
    !is_complex_modulus(expr)
        && (*expr == Expr::Const(Constant::I) || children(expr).into_iter().any(leaves_i))
}
