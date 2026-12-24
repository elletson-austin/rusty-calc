//! What was written, before anything is worked out (O2a, docs/design/organization.md).
//!
//! The parser reads text into a `Syntax` tree and stops there: a call is a name and its
//! arguments, a name is just a name. `work_out` (work_out.rs) gives it its meaning: it
//! looks names up in the definitions, writes out calls to defined functions and works out
//! operations like `expand(…)`, giving an `Expr`. So an `Expr` never holds an operation
//! that hasn't been worked out, and reading needs nothing but the names to tokenize by.

use crate::lang::expr::{BinOp, Constant, Rel};
use crate::lang::number::Number;

/// The most rows, and the most columns, a matrix may be written with (Step 9d): 8 × 8 = 64
/// entries, far past a linear algebra course, and what elimination over expressions can bear.
pub const MAX_MATRIX: usize = 8;

/// An expression as written. `pos` is where the name starts in the text, for errors.
#[derive(Debug, Clone, PartialEq)]
pub enum Syntax {
    Num(Number),
    Const(Constant),
    /// A variable, a parameter or a defined constant: which one is decided by `work_out`.
    Name {
        name: String,
        pos: usize,
    },
    Neg(Box<Syntax>),
    Bin(BinOp, Box<Syntax>, Box<Syntax>),
    /// A call to a built-in name: a function (`sin`), or an operation (`expand`, `diff`).
    Call {
        name: String,
        args: Vec<Syntax>,
        pos: usize,
    },
    /// A call to a defined function, written out by `work_out`.
    UserCall {
        name: String,
        args: Vec<Syntax>,
        pos: usize,
    },
    /// `x!`
    Factorial(Box<Syntax>),
    /// `|x|`
    Abs(Box<Syntax>),
    /// `(2, 1)`: two or more entries in parentheses (Step 9c). `work_out` says what it is: a
    /// point, where a value is wanted.
    Tuple(Vec<Syntax>),
    /// `[[1, 2], [3, 4]]` or `[1, 2; 3, 4]` (Step 9d): rows of equal length, at least 1×1
    /// and at most `MAX_MATRIX` each way.
    Matrix(Vec<Vec<Syntax>>),
    /// `A[1, 2]`: the entry in a row and a column (counted from 1).
    Entry {
        matrix: Box<Syntax>,
        row: usize,
        column: usize,
        pos: usize,
    },
    /// A value and the conditions written in braces after it: `x {x ≠ 0}`. Never empty.
    Guarded(Box<Syntax>, Vec<SyntaxCondition>),
    /// `{x < 0: -x, x}` (7d): braces where a value starts. Never without pieces.
    Piecewise {
        pieces: Vec<(SyntaxCondition, Syntax)>,
        otherwise: Option<Box<Syntax>>,
    },
}

/// The inside of `{…}`, as written.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxCondition {
    /// `{a ≠ b}`
    NotEqual(Syntax, Syntax),
    /// `{e defined}`
    Defined(Syntax),
    /// `{-1 ≤ x < 1}`: `ops[i]` between `sides[i]` and `sides[i + 1]`.
    Compare { sides: Vec<Syntax>, ops: Vec<Rel> },
    /// `{n in Z}` or `{n ∈ ℤ}` (C4c).
    Integer(Syntax),
    /// `{x not in Z}` or `{x ∉ ℤ}` (D3): not a whole number.
    NotInteger(Syntax),
}

impl Syntax {
    /// `left op right`. Out of line: the parser's recursive frames, where it's built, stay
    /// small without the boxing in them.
    #[inline(never)]
    #[must_use]
    pub fn bin(op: BinOp, left: Syntax, right: Syntax) -> Syntax {
        Syntax::Bin(op, Box::new(left), Box::new(right))
    }
}
