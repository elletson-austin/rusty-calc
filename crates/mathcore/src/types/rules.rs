//! Operations as rules on shapes (R3b, docs/design/r3-typed-results.md; values.md,
//! "Settled earlier"): the one table that says what type each operation gives from its
//! operands' types, and the one form of message when they don't fit.
//!
//! ```text
//! grad       ℝⁿ → ℝ                    ↦ ℝⁿ → ℝⁿ
//! div        ℝⁿ → ℝⁿ                   ↦ ℝⁿ → ℝ
//! curl       ℝ³ → ℝ³ ↦ ℝ³ → ℝ³;  ℝ² → ℝ² ↦ ℝ² → ℝ (the scalar Q_x − P_y)
//! jacobian   ℝⁿ → ℝᵐ                   ↦ ℝⁿ → ℝ^(m×n)
//! norm       X → ℝᵐ                    ↦ X → ℝ
//! dot        X → ℝᵐ, X → ℝᵐ            ↦ X → ℝ
//! cross      X → ℝ³, X → ℝ³            ↦ X → ℝ³
//! det, rank  X → ℝ^(n×n), X → ℝ^(m×n)  ↦ X → ℝ
//! inverse    X → ℝ^(n×n)               ↦ X → ℝ^(n×n)   (rref: any m×n, the same)
//! transpose  X → ℝ^(m×n)               ↦ X → ℝ^(n×m)
//! A*B, A*v   ℝ^(m×k), ℝ^(k×n) or ℝᵏ    ↦ ℝ^(m×n), ℝᵐ   (a number times anything: that)
//! A ± B      two of one shape          ↦ that shape
//! f(P)       ℝⁿ → Y, P ∈ ℝⁿ            ↦ Y
//! tangent    ℝⁿ → ℝ, P ∈ ℝⁿ            ↦ ℝⁿ → ℝ
//! hessdet    ℝ² → ℝ                    ↦ ℝ² → ℝ
//! ```
//!
//! X is any input (none for a value): an operation on outputs keeps it, and a value goes
//! with a map as a constant one (`dot(F, vector(1, 0))` is F's first component). The
//! message names what the operation needs and what each operand is: "div needs a field
//! ℝⁿ → ℝⁿ; f is ℝ² → ℝ" (O3, decision 14). How an operation is worked out is elsewhere
//! (`field_ops.rs`, `matrix.rs`, `tangent.rs`, …); each asks this table first, so the type
//! it gives is the table's. What a method can't do (grad in more than 3 variables) is its
//! own message, not a rule here.

use std::fmt;

use crate::types::value::{NumberSet, Shape, Space, Type};

/// An operation the table has a rule for: the rule's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeRule {
    Grad,
    Div,
    Curl,
    Jacobian,
    Norm,
    Dot,
    Cross,
    Det,
    Rank,
    Inverse,
    Transpose,
    Rref,
    /// `A*B`, `A*v`, `2*A`.
    Product,
    /// `A + B`, `P + v`.
    Sum,
    /// `A - B`, `P - Q`.
    Difference,
    /// `f(P)`: a map at a point of its input.
    Evaluate,
    Tangent,
    Hessdet,
}

impl TypeRule {
    /// How it is named in a message, when it isn't written with its operands' names.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TypeRule::Grad => "grad",
            TypeRule::Div => "div",
            TypeRule::Curl => "curl",
            TypeRule::Jacobian => "jacobian",
            TypeRule::Norm => "norm",
            TypeRule::Dot => "dot",
            TypeRule::Cross => "cross",
            TypeRule::Det => "det",
            TypeRule::Rank => "rank",
            TypeRule::Inverse => "inverse",
            TypeRule::Transpose => "transpose",
            TypeRule::Rref => "rref",
            TypeRule::Product => "a product",
            TypeRule::Sum => "a sum",
            TypeRule::Difference => "a difference",
            TypeRule::Evaluate => "a value at a point",
            TypeRule::Tangent => "tangent",
            TypeRule::Hessdet => "hessdet",
        }
    }

    /// How many operands it takes.
    #[must_use]
    pub fn arity(self) -> usize {
        match self {
            TypeRule::Dot
            | TypeRule::Cross
            | TypeRule::Product
            | TypeRule::Sum
            | TypeRule::Difference
            | TypeRule::Evaluate
            | TypeRule::Tangent => 2,
            TypeRule::Grad
            | TypeRule::Div
            | TypeRule::Curl
            | TypeRule::Jacobian
            | TypeRule::Norm
            | TypeRule::Det
            | TypeRule::Rank
            | TypeRule::Inverse
            | TypeRule::Transpose
            | TypeRule::Rref
            | TypeRule::Hessdet => 1,
        }
    }

    /// The sign it's written with between its operands, for the ones written that way.
    fn sign(self) -> Option<&'static str> {
        match self {
            TypeRule::Product => Some("*"),
            TypeRule::Sum => Some(" + "),
            TypeRule::Difference => Some(" - "),
            TypeRule::Grad
            | TypeRule::Div
            | TypeRule::Curl
            | TypeRule::Jacobian
            | TypeRule::Norm
            | TypeRule::Dot
            | TypeRule::Cross
            | TypeRule::Det
            | TypeRule::Rank
            | TypeRule::Inverse
            | TypeRule::Transpose
            | TypeRule::Rref
            | TypeRule::Evaluate
            | TypeRule::Tangent
            | TypeRule::Hessdet => None,
        }
    }
}

/// An operand of a rule: its type, its name when it has one, and the word for its kind
/// (for the message: an operand with no name is "the matrix", "the point").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argument {
    pub name: Option<String>,
    pub ty: Type,
    /// "number", "vector", "matrix", "function", "field", "map": its type's, unless the
    /// caller knows better (`as_a("point")`).
    pub word: &'static str,
}

impl Argument {
    /// An operand with a name if `name` has one, called by its type's kind.
    #[must_use]
    pub fn new(name: Option<&str>, ty: Type) -> Argument {
        let word = kind_word(&ty);
        Argument { name: name.map(str::to_string), ty, word }
    }

    /// The same, called `word` when it has no name ("point" for a point, which its type,
    /// ℝⁿ, doesn't tell from a vector).
    #[must_use]
    pub fn as_a(self, word: &'static str) -> Argument {
        Argument { word, ..self }
    }
}

/// The word for a type's kind.
fn kind_word(ty: &Type) -> &'static str {
    match (ty.is_value(), ty.output().shape) {
        (true, Shape::Scalar) => "number",
        (true, Shape::Vector(_)) => "vector",
        (_, Shape::Matrix { .. } | Shape::SquareMatrix) => "matrix",
        (false, Shape::Scalar) => "function",
        (false, Shape::Vector(_)) if field(ty).is_some() => "field",
        (false, Shape::Vector(_)) => "map",
    }
}

/// Operands that don't fit an operation: what it needs, and what each one is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// The operation, as written: `div`, `A*B`, `a product`.
    pub what: String,
    /// "a field ℝⁿ → ℝⁿ", "A's columns to be v's size".
    pub needs: String,
    /// Each operand, described: "f is ℝ² → ℝ"; one with no name is "the first is ℝ²" (or
    /// "it is ℝ²" alone).
    pub got: Vec<String>,
}

/// "div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ".
impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} needs {}", self.what, self.needs)?;
        if !self.got.is_empty() {
            write!(f, "; {}", self.got.join(", "))?;
        }
        Ok(())
    }
}

impl From<Mismatch> for crate::lang::error::MathError {
    fn from(mismatch: Mismatch) -> Self {
        crate::lang::error::MathError::new(mismatch.to_string())
    }
}

/// The one table: the type `operation` gives from `operands`, or why they don't fit.
pub fn result_type(operation: TypeRule, operands: &[Argument]) -> Result<Type, Mismatch> {
    let mismatch =
        |needs: String| Mismatch { what: written(operation, operands), needs, got: described(operands) };
    let fail = |needs: &str| Err(mismatch(needs.to_string()));
    let (Some(a), true) = (operands.first(), operands.len() == operation.arity()) else {
        return fail(if operation.arity() == 1 { "one operand" } else { "two operands" });
    };
    let a = &a.ty;
    // the second operand, for the operations of two (the arity was checked)
    let b = operands.get(1).map_or(a, |o| &o.ty);
    match operation {
        TypeRule::Grad => match scalar_map(a) {
            Some(input) => Ok(Type::map(input, input)),
            None => fail("a function ℝⁿ → ℝ"),
        },
        TypeRule::Div => match field(a) {
            Some(input) => Ok(Type::map(input, Space::REAL)),
            None => fail("a field ℝⁿ → ℝⁿ"),
        },
        TypeRule::Curl => match field(a).map(|input| input.shape) {
            Some(Shape::Vector(3)) => Ok(a.clone()),
            Some(Shape::Vector(2)) => Ok(keeping_input(a, Space::REAL)),
            Some(Shape::Scalar | Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix) | None => {
                fail("a field ℝ² → ℝ² or ℝ³ → ℝ³")
            }
        },
        TypeRule::Jacobian => {
            let ([input], Shape::Scalar | Shape::Vector(_)) = (a.input(), a.output().shape) else {
                return fail("a map ℝⁿ → ℝᵐ");
            };
            let (Some(rows), Some(columns)) = (a.output().shape.count(), input.shape.count()) else {
                return fail("a map ℝⁿ → ℝᵐ");
            };
            let entries = Space::real_matrices(rows, columns);
            Ok(Type::map(*input, entries.over(a.output().set)))
        }
        TypeRule::Norm => match a.output().shape {
            Shape::Vector(_) => Ok(keeping_input(a, Space::REAL)),
            Shape::Scalar | Shape::Matrix { .. } | Shape::SquareMatrix => fail("a vector or a field"),
        },
        TypeRule::Dot => match (joined_input(a, b), same_vectors(a, b)) {
            (Some(input), Some(_)) => Ok(Type::from_product(input, Space::REAL.over(a.output().set))),
            (None, _) | (_, None) => fail("two vectors or fields of one size, in the same variables"),
        },
        TypeRule::Cross => match (joined_input(a, b), same_vectors(a, b)) {
            (Some(input), Some(3)) => Ok(Type::from_product(input, a.output())),
            (Some(_) | None, Some(_) | None) => fail("two vectors or fields in ℝ³, in the same variables"),
        },
        TypeRule::Det | TypeRule::Inverse => {
            let Shape::Matrix { rows, columns } = a.output().shape else {
                return fail("a square matrix ℝ^(n×n)");
            };
            match (rows == columns, operation == TypeRule::Det) {
                (true, true) => Ok(keeping_input(a, Space::REAL.over(a.output().set))),
                (true, false) => Ok(a.clone()),
                (false, true | false) => fail("a square matrix ℝ^(n×n)"),
            }
        }
        TypeRule::Rank | TypeRule::Rref | TypeRule::Transpose => {
            let Shape::Matrix { rows, columns } = a.output().shape else {
                return fail("a matrix ℝ^(m×n)");
            };
            Ok(if operation == TypeRule::Rank {
                keeping_input(a, Space::REAL)
            } else if operation == TypeRule::Transpose {
                keeping_input(a, Space::real_matrices(columns, rows).over(a.output().set))
            } else {
                a.clone()
            })
        }
        TypeRule::Product => product(a, b).map_err(|needs| mismatch(needs(operands))),
        TypeRule::Sum | TypeRule::Difference => {
            match (joined_input(a, b), a.output().shape == b.output().shape) {
                (Some(input), true) => {
                    Ok(Type::from_product(input, a.output().over(a.output().set.max(b.output().set))))
                }
                (Some(_) | None, true | false) => Err(mismatch(sum_needs(operands))),
            }
        }
        TypeRule::Evaluate => {
            let ([input], true) = (a.input(), b.is_value()) else {
                return fail("a map ℝⁿ → Y and a point of ℝⁿ");
            };
            // a function of a square matrix takes one of any size (R3g)
            if b.output().set == input.set && input.shape.admits(b.output().shape) {
                Ok(Type::value(a.output()))
            } else if input.shape == Shape::SquareMatrix {
                Err(mismatch(format!("a square matrix {input}")))
            } else {
                Err(mismatch(format!("a point of {input}")))
            }
        }
        TypeRule::Tangent => match (scalar_map(a), b.is_value()) {
            (Some(input), true) if b.output() == input => Ok(a.clone()),
            (Some(input), true | false) => Err(mismatch(format!("a point of {input}"))),
            (None, true | false) => fail("a function ℝⁿ → ℝ and a point of ℝⁿ"),
        },
        TypeRule::Hessdet => match scalar_map(a).map(|input| input.shape) {
            Some(Shape::Vector(2)) => Ok(a.clone()),
            Some(Shape::Scalar | Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix) | None => {
                fail("a function ℝ² → ℝ")
            }
        },
    }
}

/// The operation as written: `A*B` when both operands have names, `f(…)` for a named
/// function at a point, else its name.
fn written(operation: TypeRule, operands: &[Argument]) -> String {
    if let (Some(sign), [Argument { name: Some(a), .. }, Argument { name: Some(b), .. }]) =
        (operation.sign(), operands)
    {
        return format!("{a}{sign}{b}");
    }
    if let (TypeRule::Evaluate, [Argument { name: Some(f), .. }, ..]) = (operation, operands) {
        return format!("{f}(…)");
    }
    operation.name().to_string()
}

/// Each operand, described: "f is ℝ² → ℝ", "the matrix is ℝ^(3×3)".
fn described(operands: &[Argument]) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    for (i, operand) in operands.iter().enumerate() {
        let one = format!("{} is {}", label(operands, i), operand.ty);
        // `w*w` says what w is once
        if !said.contains(&one) {
            said.push(one);
        }
    }
    said
}

/// What the `i`th operand is called: its name, else "the matrix", or "the first matrix"
/// when two have no name and the same word.
fn label(operands: &[Argument], i: usize) -> String {
    let Some(operand) = operands.get(i) else { return "another".to_string() };
    if let Some(name) = &operand.name {
        return name.clone();
    }
    let alike = operands.iter().filter(|o| o.name.is_none() && o.word == operand.word).count();
    match (alike, i) {
        (0 | 1, _) => format!("the {}", operand.word),
        (_, 0) => format!("the first {}", operand.word),
        (_, _) => format!("the second {}", operand.word),
    }
}

/// The input of a real function ℝⁿ → ℝ.
fn scalar_map(ty: &Type) -> Option<Space> {
    let [input] = ty.input() else { return None };
    (ty.output() == Space::REAL && input.set == NumberSet::Reals).then_some(*input)
}

/// The input of a real field ℝⁿ → ℝⁿ, n ≥ 2.
fn field(ty: &Type) -> Option<Space> {
    let [input] = ty.input() else { return None };
    let vector = matches!(input.shape, Shape::Vector(_));
    (*input == ty.output() && input.set == NumberSet::Reals && vector).then_some(*input)
}

/// The size of two vectors (or fields) of one size.
fn same_vectors(a: &Type, b: &Type) -> Option<usize> {
    let (Shape::Vector(n), Shape::Vector(m)) = (a.output().shape, b.output().shape) else { return None };
    (n == m).then_some(n)
}

/// The input two operands share: the same, or one's when the other is a value (a constant).
fn joined_input(a: &Type, b: &Type) -> Option<Vec<Space>> {
    if a.input() == b.input() || b.is_value() {
        Some(a.input().to_vec())
    } else if a.is_value() {
        Some(b.input().to_vec())
    } else {
        None
    }
}

/// `ty`'s input → `output`: an operation on outputs keeps the input.
fn keeping_input(ty: &Type, output: Space) -> Type {
    Type::from_product(ty.input().to_vec(), output)
}

/// What a product's operands need, said with their names when they don't fit.
type Needs = fn(&[Argument]) -> String;

/// `a*b`: a matrix times a matrix or a vector, a number times anything.
fn product(a: &Type, b: &Type) -> Result<Type, Needs> {
    let Some(input) = joined_input(a, b) else {
        return Err(|_| "its operands in the same variables".to_string());
    };
    let set = a.output().set.max(b.output().set);
    let shape = match (a.output().shape, b.output().shape) {
        (Shape::Scalar, other) | (other, Shape::Scalar) => other,
        (Shape::Matrix { rows, columns }, Shape::Matrix { rows: k, columns: n }) if columns == k => {
            Shape::Matrix { rows, columns: n }
        }
        (Shape::Matrix { rows, columns }, Shape::Vector(k)) if columns == k => Shape::vector(rows),
        (Shape::Matrix { .. }, Shape::Matrix { .. }) => {
            return Err(|o| format!("{}'s columns to be {}'s rows", label(o, 0), label(o, 1)));
        }
        (Shape::Matrix { .. }, Shape::Vector(_)) => {
            return Err(|o| format!("{}'s columns to be {}'s size", label(o, 0), label(o, 1)));
        }
        (Shape::Vector(_), Shape::Matrix { .. }) => {
            return Err(|o| format!("the matrix first: {}*{}", written_as(o, 1), written_as(o, 0)));
        }
        // a square matrix of each call's size is only ever a function's input (R3g)
        (Shape::SquareMatrix, _) | (_, Shape::SquareMatrix) => {
            return Err(|_| "values of known sizes".to_string());
        }
        (Shape::Vector(_), Shape::Vector(_)) => {
            return Err(|o| {
                let (u, v) = (written_as(o, 0), written_as(o, 1));
                format!("a matrix or a number on one side (for two vectors: dot({u}, {v}), cross({u}, {v}))")
            });
        }
    };
    Ok(Type::from_product(input, Space { set, shape }))
}

/// What a sum or a difference needs, with a hint when it is a matrix and a vector (which
/// multiply instead).
fn sum_needs(operands: &[Argument]) -> String {
    let shape = |i: usize| operands.get(i).map(|o| o.ty.output().shape);
    match (shape(0), shape(1)) {
        (Some(Shape::Matrix { .. }), Some(Shape::Vector(_))) => {
            format!(
                "two values of the same shape (to multiply them: {}*{})",
                written_as(operands, 0),
                written_as(operands, 1),
            )
        }
        (Some(Shape::Vector(_)), Some(Shape::Matrix { .. })) => {
            format!(
                "two values of the same shape (to multiply them: {}*{})",
                written_as(operands, 1),
                written_as(operands, 0),
            )
        }
        (
            Some(Shape::Scalar | Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix) | None,
            Some(_) | None,
        ) => "two values of the same shape".to_string(),
    }
}

/// How the `i`th operand is written in a hint: its name, else its word (`A*point`).
fn written_as(operands: &[Argument], i: usize) -> String {
    operands
        .get(i)
        .map_or_else(|| "another".to_string(), |o| o.name.clone().unwrap_or_else(|| o.word.to_string()))
}
