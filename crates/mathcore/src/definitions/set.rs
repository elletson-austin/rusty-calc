//! A set of resolved definitions, and what reading text asks of it (O7b): `Definitions`, its
//! queries (is this name a constant, a function, a vector field; its value or body; a call
//! written out), and `Constants`, whether a constant becomes its value or its name.
//!
//! Split out of `definitions.rs` so that `work_out.rs`, which inlines definitions while
//! parsing, sits above this file and below `definitions.rs`, which parses each definition's
//! body with `work_out` to build the set (`Definitions::new`, `resolve_each`: there).

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::calculus::substitute_all;
use crate::cas::simplify::simplify;
use crate::definitions::grid::PointGrid;
use crate::lang::cause::{Cause, IntegralStop};
use crate::lang::components::{component_name, rewrite_values, visible_name};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, MAX_DEPTH, MAX_SIZE, depth, mentions, size};
use crate::lang::number::Number;
use crate::lang::tokenizer::{Tok, tokenize_with};
use crate::lang::verdict::Verdict;
use crate::matrix::value::Matrix;
use crate::numeric::bounded::{Estimate, estimate_constant};
use crate::numeric::compile::{compile, compile_complex};
use crate::numeric::complex::Complex;
use crate::types::value::{NumberSet, Shape, Space, Type, set_of};
use crate::vectors::shaped::Shaped;

/// A constant's value from its worked-out body: exact when its arithmetic is (`a = 1/3`,
/// `a = 0.1 + 0.2`), otherwise the approximate value (`a = sqrt(2)`, `a = 2*pi`). A body
/// that doesn't work out to a finite number is an error.
///
/// With a numeric integral in it, the value is the adaptive rule's (`numeric/bounded.rs`), and
/// an integral that can't tell is the error, with its reason. Its error estimate isn't kept:
/// what uses the constant takes the value as it is.
pub(crate) fn constant_value(body: &Expr, text: &str) -> Result<Number> {
    let value = match simplify(body).expr {
        Expr::Num(n) => n,
        Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            let compiled = compile(body, &[])?;
            Number::Approx(if compiled.integrates() {
                integral_value(body, false)?.re
            } else {
                compiled.eval(&[])
            })
        }
    };
    if !value.to_f64().is_finite() {
        return Err(MathError::new(format!("{text} isn't a number (it works out to {})", value.to_f64())));
    }
    Ok(value)
}

/// A constant from its worked-out body: real (`constant_value`), or complex when `i` is left in
/// it. A complex one is exact when its arithmetic is (`c = -0.8 + 0.156i`, `(1 + i)^2`), else
/// approximate; one whose imaginary part comes out 0 is real (`|3 + 4i|`, `e^(i*pi)`).
pub(crate) fn constant(body: &Expr, text: &str) -> Result<Resolved> {
    if !mentions(body, Constant::I) {
        return Ok(Resolved::Constant(constant_value(body, text)?));
    }
    let exact = exact_complex(&simplify(body).expr).filter(|parts| parts.iter().all(Number::is_exact));
    let [re, im] = match exact {
        Some(parts) => parts,
        // the body as written, which takes each function's principal branch
        None => {
            let compiled = compile_complex(body, &[])?;
            let z = if compiled.integrates() { integral_value(body, true)? } else { compiled.eval(&[]) };
            let z = z.without_rounding();
            [Number::Approx(z.re), Number::Approx(z.im)]
        }
    };
    let z = Complex::new(re.to_f64(), im.to_f64());
    if !(z.re.is_finite() && z.im.is_finite()) {
        return Err(MathError::new(format!("{text} isn't a number (it works out to {} + {}i)", z.re, z.im)));
    }
    Ok(if im.to_f64() == 0.0 { Resolved::Constant(re) } else { Resolved::ComplexConstant { re, im } })
}

/// The value of a constant with a numeric integral in it: the estimate, or why there is
/// none. Out of the frames of a constant without one.
#[inline(never)]
fn integral_value(body: &Expr, complex: bool) -> Result<Complex> {
    let why = match estimate_constant(body, complex)? {
        Some(Verdict::Found(found)) => {
            let Estimate { value, error } = found.value;
            // 0 to within an error that is itself about 0
            if value.abs() <= error && error <= 1e-9 {
                return Ok(Complex::new(0.0, 0.0));
            }
            // a value that isn't a number is the caller's to report
            if error <= 0.05 * value.abs() || !value.abs().is_finite() {
                return Ok(value);
            }
            Cause::NumericIntegral(IntegralStop::NoDigits).to_string()
        }
        Some(Verdict::CantTell(why)) => why.cause.to_string(),
        Some(Verdict::None(proof)) => proof.to_string(),
        None => unreachable!("the body was compiled and has an integral"),
    };
    Err(MathError::new(format!("can't tell: {why}")))
}

/// `[a, b]` when `expr` is a + b·i by arithmetic alone: numbers and `i`, added, multiplied
/// and divided (by a number), as Canon writes a complex number. `None` for anything with a
/// function, a variable or another constant in it.
#[must_use]
pub fn exact_complex(expr: &Expr) -> Option<[Number; 2]> {
    let zero = || Number::int(0);
    let fold = |op, a: &Number, b: &Number| Number::fold(op, a, b);
    match expr {
        Expr::Num(n) => Some([n.clone(), zero()]),
        Expr::Const(Constant::I) => Some([zero(), Number::int(1)]),
        Expr::Neg(a) => {
            let [re, im] = exact_complex(a)?;
            Some([-re, -im])
        }
        Expr::Bin(op, a, b) => {
            let ([a, b], [c, d]) = (exact_complex(a)?, exact_complex(b)?);
            match op {
                BinOp::Add | BinOp::Sub => Some([fold(*op, &a, &c)?, fold(*op, &b, &d)?]),
                BinOp::Mul => {
                    let re = fold(BinOp::Sub, &fold(BinOp::Mul, &a, &c)?, &fold(BinOp::Mul, &b, &d)?)?;
                    let im = fold(BinOp::Add, &fold(BinOp::Mul, &a, &d)?, &fold(BinOp::Mul, &b, &c)?)?;
                    Some([re, im])
                }
                // by a real number only: Canon writes no other quotient
                BinOp::Div if d.to_f64() == 0.0 => {
                    Some([fold(BinOp::Div, &a, &c)?, fold(BinOp::Div, &b, &c)?])
                }
                BinOp::Div | BinOp::Pow => None,
            }
        }
        Expr::Const(Constant::Pi | Constant::E | Constant::Inf)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// re + i·im written out: `-0.8 + 0.156*i`, `2 - i`, `3*i`. Built directly, since it's
/// written at every use of the constant.
fn complex_expr(re: &Number, im: &Number) -> Expr {
    let (negative, size) = (im.is_negative(), if im.is_negative() { -im.clone() } else { im.clone() });
    let i = Expr::Const(Constant::I);
    let imaginary = if size.is_int(1) { i } else { Expr::bin(BinOp::Mul, Expr::Num(size), i) };
    if re.to_f64() == 0.0 {
        return if negative { Expr::negate(imaginary) } else { imaginary };
    }
    let op = if negative { BinOp::Sub } else { BinOp::Add };
    Expr::bin(op, Expr::Num(re.clone()), imaginary)
}

/// What a defined constant becomes when it's worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Constants {
    /// Its value: what every plot, `diff` and the CAS get.
    Values,
    /// Its name, a variable: for the GPU's text, which reads constants as inputs, so a new
    /// value doesn't change the text (G4, docs/design/gpu-compute.md). In functions' bodies
    /// too (`Definitions::call`).
    Names,
}

/// A definition worked out: a constant's value, or a function's body with every
/// definition it uses already inlined.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Resolved {
    Constant(Number),
    /// A constant with an imaginary part that isn't 0: `c = -0.8 + 0.156i`.
    ComplexConstant {
        re: Number,
        im: Number,
    },
    Function {
        params: Vec<String>,
        body: Expr,
        /// The body with each constant left as its name, for the GPU's text
        /// (`Constants::Names`, G4).
        naming_constants: Expr,
    },
    /// A vector field `F(x, y, z) = (…, …, …)` (Step 9a): its parameters and, for each
    /// component, its body and its body with constants left as names. Each component is
    /// also a function of its own, under `component_name` (so `F(1, 2, 3).x` is written out
    /// like any call).
    Vector {
        params: Vec<String>,
        parts: Vec<(Expr, Expr)>,
    },
    /// A point or vector `P = (2, 1)`, `v = vector(2, 1)` (Step 9c). Each coordinate is also
    /// a constant of its own, under `component_name` (so `P.x` is a number like any other).
    Shaped(Shaped),
    /// A matrix `A = [[1, 2], [3, 4]]` (Step 9d). Its entries are numbers (constants worked
    /// out); `A[1, 2]` is read by the parser as an entry. A Jacobian's are formulas in
    /// `inputs`, the variables it took partials in (empty for any other matrix: R3a).
    Matrix {
        matrix: Matrix,
        inputs: Vec<String>,
    },
    /// A function giving a matrix, `R(theta) = [[cos(theta), -sin(theta)], [sin(theta),
    /// cos(theta)]]` (R3g): its parameters and its entries, formulas in them. Called, it is
    /// a matrix (`R(pi/4)*v`); it draws nothing (the user, 2026-12-11).
    MatrixFunction {
        params: Vec<String>,
        matrix: Matrix,
    },
    /// A function of matrices, `f(A) = det(A)` (R3g): its parameters, each a number or a
    /// square matrix whose size each call gives, and its body as typed. A call works the
    /// body out for its matrices' sizes, naming their entries as numbers (`of_matrices.rs`),
    /// so `Expr` never holds a matrix. Gives a number, or a square matrix the size of
    /// its matrices (`g(A) = transpose(A)*A`).
    OfMatrices {
        params: Vec<(String, Input)>,
        body: String,
        gives: Gives,
    },
    /// Points, `c = grid(a, b, n)` (docs/design/maps.md).
    Grid(PointGrid),
    /// A value at every point of a grid in ℂ, `w = c^2 + 1` (maps.md): the grid's name,
    /// the body in it (and with constants left as names, for the GPU's text), and the body
    /// as typed. `plot colormap` under it colors the points (`maps/coloring.rs`).
    OnGrid {
        points: String,
        body: Expr,
        naming_constants: Expr,
        text: String,
    },
}

/// What a parameter of a function of matrices (`Resolved::OfMatrices`) takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Input {
    Number,
    /// A square matrix, its size from the call: `A` in `f(A) = det(A)`.
    SquareMatrix,
}

/// A function of matrices' parameters, each with what it takes.
pub(crate) type MatrixParameters = Vec<(String, Input)>;

/// What a function of matrices (`Resolved::OfMatrices`) gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gives {
    Number,
    /// A square matrix the size of its matrix arguments: `g(A) = transpose(A)*A`.
    SquareMatrix,
}

impl Resolved {
    /// Its type (R3a, `types.rs`): a constant's is its value's space; a function's,
    /// field's or Jacobian's input is its parameters (or variables), in order.
    pub(crate) fn ty(&self) -> Type {
        match self {
            Resolved::Constant(_) => Type::value(Space::REAL),
            Resolved::ComplexConstant { .. } => Type::value(Space::REAL.over(NumberSet::Complexes)),
            Resolved::Function { params, body, .. } => {
                Type::map(Space::reals(params.len()), Space::REAL.over(set_of([body])))
            }
            Resolved::Vector { params, parts } => Type::map(
                Space::reals(params.len()),
                Space::reals(parts.len()).over(set_of(parts.iter().map(|(body, _)| body))),
            ),
            Resolved::Shaped(shaped) => shaped.ty(),
            // a set of points, which nothing draws by its type: its caption says how many
            Resolved::Grid(grid) => Type::value(Space::REAL.over(if grid.is_complex() {
                NumberSet::Complexes
            } else {
                NumberSet::Reals
            })),
            // one of its values
            Resolved::OnGrid { .. } => Type::value(Space::REAL.over(NumberSet::Complexes)),
            Resolved::Matrix { matrix, inputs } => matrix.ty(inputs.len()),
            Resolved::MatrixFunction { params, matrix } => {
                Type::map(Space::reals(params.len()), matrix.ty(0).output())
            }
            // ℝ^(n×n) → ℝ or ℝ^(n×n): each matrix's size is the call's
            Resolved::OfMatrices { params, gives, .. } => Type::from_product(
                params
                    .iter()
                    .map(|(_, input)| match input {
                        Input::Number => Space::REAL,
                        Input::SquareMatrix => Space { set: NumberSet::Reals, shape: Shape::SquareMatrix },
                    })
                    .collect(),
                match gives {
                    Gives::Number => Space::REAL,
                    Gives::SquareMatrix => Space { set: NumberSet::Reals, shape: Shape::SquareMatrix },
                },
            ),
        }
    }
}

/// A set of definitions, resolved and ready to inline. Empty by default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Definitions {
    pub(crate) resolved: BTreeMap<String, Resolved>,
    /// Constant names, resolved or broken (so a broken one still reads as a name).
    pub(crate) constants: BTreeSet<String>,
    /// Function names, resolved or broken.
    pub(crate) functions: BTreeSet<String>,
    /// Names whose definition has a problem (only from `resolve_each`): reading one is an
    /// error saying so, rather than "unknown variable".
    pub(crate) broken: BTreeSet<String>,
    /// Every resolved name, each after the names it uses.
    pub(crate) order: Vec<String>,
    /// Vector fields, resolved or broken, and how many components each is written with.
    pub(crate) vectors: BTreeMap<String, usize>,
    /// Points and vectors (Step 9c), resolved, and how many coordinates each has.
    pub(crate) points: BTreeMap<String, usize>,
    /// Matrices (Step 9d), resolved, and their (rows, columns).
    pub(crate) matrices: BTreeMap<String, (usize, usize)>,
    /// Each ordinary function's body as typed: a call with a square matrix for a parameter
    /// works it out again with that parameter a matrix (R3g, the shape from the call site).
    pub(crate) bodies: BTreeMap<String, String>,
}

impl Definitions {
    /// Keeps a definition's body as typed when it resolved to an ordinary function of its
    /// parameters (`bodies`).
    pub(crate) fn note_body(&mut self, name: &str, def_params: &[String], body: &str) {
        if !def_params.is_empty()
            && matches!(self.resolved.get(name), Some(Resolved::Function { params, .. }) if params.as_slice() == def_params)
        {
            self.bodies.insert(name.to_string(), body.to_string());
        }
    }

    /// An ordinary function's parameters and its body as typed (`bodies`).
    pub(crate) fn function_body(&self, name: &str) -> Option<(&[String], &str)> {
        let body = self.bodies.get(name)?;
        match self.resolved.get(name)? {
            Resolved::Function { params, .. } => Some((params, body)),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// Records `value` as `name`'s: in the set of its kind of name, and for a vector field
    /// also its components, each a function.
    pub(crate) fn add(&mut self, name: &str, value: Resolved) {
        match &value {
            Resolved::Shaped(shaped) => {
                self.constants.insert(name.to_string());
                self.points.insert(name.to_string(), shaped.dimension());
                for (index, part) in shaped.parts().iter().enumerate() {
                    let component = component_name(name, index);
                    self.constants.insert(component.clone());
                    if let Ok(value) = constant(part, &part.to_string()) {
                        self.resolved.insert(component, value);
                    }
                }
            }
            Resolved::Matrix { matrix, .. } => {
                self.constants.insert(name.to_string());
                self.matrices.insert(name.to_string(), (matrix.row_count(), matrix.column_count()));
            }
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => {
                self.constants.insert(name.to_string());
            }
            Resolved::Function { .. } | Resolved::MatrixFunction { .. } | Resolved::OfMatrices { .. } => {
                self.functions.insert(name.to_string());
            }
            Resolved::Vector { params, parts } => {
                self.functions.insert(name.to_string());
                self.vectors.insert(name.to_string(), parts.len());
                for (index, (body, naming)) in parts.iter().enumerate() {
                    let part = component_name(name, index);
                    self.functions.insert(part.clone());
                    let function = Resolved::Function {
                        params: params.clone(),
                        body: body.clone(),
                        naming_constants: naming.clone(),
                    };
                    self.resolved.insert(part, function);
                }
            }
        }
        self.resolved.insert(name.to_string(), value);
    }

    /// A vector field's parameters and its components (`F(x, y, z) = (…, …, …)`, Step 9a),
    /// each with every definition it uses written out.
    pub(crate) fn vector(&self, name: &str) -> Option<(&[String], Vec<&Expr>)> {
        self.vector_as(name, Constants::Values)
    }

    /// `vector` (and `function_as`), with constants as `constants` says.
    pub(crate) fn vector_as(&self, name: &str, constants: Constants) -> Option<(&[String], Vec<&Expr>)> {
        match self.resolved.get(name)? {
            Resolved::Vector { params, parts } => Some((
                params,
                parts
                    .iter()
                    .map(|(body, naming)| if constants == Constants::Values { body } else { naming })
                    .collect(),
            )),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// A function's parameters and body, with constants as `constants` says.
    pub(crate) fn function_as(&self, name: &str, constants: Constants) -> Option<(&[String], &Expr)> {
        match self.resolved.get(name)? {
            Resolved::Function { params, body, naming_constants } => {
                Some((params, if constants == Constants::Values { body } else { naming_constants }))
            }
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// The vector fields (resolved or broken) and how many components each is written with.
    #[must_use]
    pub fn vectors(&self) -> &BTreeMap<String, usize> {
        &self.vectors
    }

    /// The defined points and vectors (Step 9c) and how many coordinates each has.
    #[must_use]
    pub fn points(&self) -> &BTreeMap<String, usize> {
        &self.points
    }

    /// The defined matrices (Step 9d) and their (rows, columns).
    #[must_use]
    pub fn matrices(&self) -> &BTreeMap<String, (usize, usize)> {
        &self.matrices
    }

    /// The matrix `name`, if it is one.
    #[must_use]
    pub fn matrix(&self, name: &str) -> Option<&Matrix> {
        match self.resolved.get(name)? {
            Resolved::Matrix { matrix, .. } => Some(matrix),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// The variables a matrix is in: a Jacobian's inputs, none for any other (R3a).
    #[must_use]
    pub(crate) fn matrix_inputs(&self, name: &str) -> &[String] {
        match self.resolved.get(name) {
            Some(Resolved::Matrix { inputs, .. }) => inputs,
            Some(
                Resolved::Constant(_)
                | Resolved::ComplexConstant { .. }
                | Resolved::Function { .. }
                | Resolved::Vector { .. }
                | Resolved::Shaped(_)
                | Resolved::MatrixFunction { .. }
                | Resolved::OfMatrices { .. }
                | Resolved::Grid(_)
                | Resolved::OnGrid { .. },
            )
            | None => &[],
        }
    }

    /// A function giving a matrix (R3g, `R(theta) = [[…]]`): its parameters and its matrix
    /// of formulas in them.
    pub(crate) fn matrix_function(&self, name: &str) -> Option<(&[String], &Matrix)> {
        match self.resolved.get(name)? {
            Resolved::MatrixFunction { params, matrix } => Some((params, matrix)),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// What the function of matrices `name` gives: a number or a square matrix (`None` for
    /// any other name).
    pub(crate) fn of_matrices_gives(&self, name: &str) -> Option<Gives> {
        match self.resolved.get(name)? {
            Resolved::OfMatrices { gives, .. } => Some(*gives),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// A function of matrices (R3g, `f(A) = det(A)`): its parameters and its body as typed.
    pub(crate) fn of_matrices(&self, name: &str) -> Option<(&[(String, Input)], &str)> {
        match self.resolved.get(name)? {
            Resolved::OfMatrices { params, body, .. } => Some((params, body)),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// A named surface (R3g, `S(u, v) = (…, …, …)`): its two parameters and its three
    /// components, each in them. A vector field has as many components as parameters.
    #[must_use]
    pub fn surface(&self, name: &str) -> Option<(&[String], Vec<&Expr>)> {
        self.vector(name).filter(|(params, parts)| params.len() == 2 && parts.len() == 3)
    }

    /// The point or vector `name`, if it is one.
    #[must_use]
    pub fn shaped(&self, name: &str) -> Option<&Shaped> {
        match self.resolved.get(name)? {
            Resolved::Shaped(shaped) => Some(shaped),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// The type of the defined name `name` (R3a): `f : ℝ² → ℝ`, `P ∈ ℝ²`. `None` if it isn't
    /// defined, or is broken.
    #[must_use]
    pub fn type_of(&self, name: &str) -> Option<Type> {
        self.resolved.get(name).map(Resolved::ty)
    }

    /// The broken names (see `resolve_each`) that `text` uses, in name order: an expression
    /// or an equation (each side of an `=` is read on its own). Parts that don't read are
    /// skipped, so a typo elsewhere doesn't hide a broken name.
    #[must_use]
    pub fn broken_names_in(&self, text: &str) -> Vec<String> {
        let mut names = BTreeSet::new();
        for part in text.split('=') {
            let Ok(part) = rewrite_values(part, &self.vectors, &self.points, &self.functions) else {
                continue;
            };
            let Ok(tokens) = tokenize_with(&part, &self.constants, &self.functions) else { continue };
            for token in tokens {
                if let Tok::Variable(name) | Tok::UserFunction(name) = token.tok
                    && self.broken.contains(&name)
                {
                    names.insert(visible_name(&name).to_string());
                }
            }
        }
        names.into_iter().collect()
    }

    /// Is `name` defined, but broken (see `resolve_each`)?
    #[must_use]
    pub fn is_broken(&self, name: &str) -> bool {
        self.broken.contains(name)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.resolved.is_empty()
    }

    /// Every defined name, each after the names it uses.
    #[must_use]
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// The points `name`, if it is a grid.
    #[must_use]
    pub fn grid(&self, name: &str) -> Option<&PointGrid> {
        match self.resolved.get(name)? {
            Resolved::Grid(grid) => Some(grid),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// The grid `name`'s values are at, and its body in that grid's name: as worked out,
    /// with constants left as names, and as typed. `None` if it isn't such a value.
    pub(crate) fn on_grid(&self, name: &str) -> Option<(&str, &Expr, &Expr, &str)> {
        match self.resolved.get(name)? {
            Resolved::OnGrid { points, body, naming_constants, text } => {
                Some((points, body, naming_constants, text))
            }
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_) => None,
        }
    }

    /// The names of the grids' points that `name` is a value at each of, if it is one.
    #[must_use]
    pub fn values_at(&self, name: &str) -> Option<&str> {
        self.on_grid(name).map(|(points, ..)| points)
    }

    /// A constant as it's written into a formula: its number, or a + b·i.
    #[must_use]
    pub fn constant(&self, name: &str) -> Option<Expr> {
        if let Some([re, im]) = self.complex_value(name) {
            return Some(complex_expr(&re, &im));
        }
        self.value(name).map(Expr::Num)
    }

    /// A complex constant's real and imaginary parts (`None` for a real one).
    #[must_use]
    pub fn complex_value(&self, name: &str) -> Option<[Number; 2]> {
        match self.resolved.get(name)? {
            Resolved::ComplexConstant { re, im } => Some([re.clone(), im.clone()]),
            Resolved::Constant(_)
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// A real constant's value.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<Number> {
        match self.resolved.get(name)? {
            Resolved::Constant(value) => Some(value.clone()),
            Resolved::ComplexConstant { .. }
            | Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    /// A function's parameters and its body, with every definition it uses written out
    /// (so only the parameters, and bound variables, are left in it).
    pub(crate) fn function(&self, name: &str) -> Option<(&[String], &Expr)> {
        match self.resolved.get(name)? {
            Resolved::Function { params, body, .. } => Some((params, body)),
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => None,
        }
    }

    pub(crate) fn constant_names(&self) -> &BTreeSet<String> {
        &self.constants
    }

    pub(crate) fn function_names(&self) -> &BTreeSet<String> {
        &self.functions
    }

    /// `name(args)` written out: the function's body with each argument put in for its
    /// parameter, and its constants as `constants` says. Refused before it's built if it
    /// would be too large.
    pub(crate) fn call(&self, name: &str, args: Vec<Expr>, pos: usize, constants: Constants) -> Result<Expr> {
        let Some(Resolved::Function { params, body, naming_constants }) = self.resolved.get(name) else {
            return Err(MathError::at(
                if self.surface(name).is_some() {
                    format!("{name}(…) is a point on a surface; use {name}(…).x for a coordinate")
                } else if self.vectors.contains_key(name) {
                    format!("{name} is a vector field; use {name}(…).x")
                } else if self.matrix_function(name).is_some() {
                    format!("{name}(…) is a matrix, not a number: use {name}(…)*v, or det({name}(…))")
                } else {
                    format!("Unknown function {name}()")
                },
                pos,
            ));
        };
        let body = match constants {
            Constants::Values => body,
            Constants::Names => naming_constants,
        };
        if args.len() != params.len() {
            let message = format!("{name}() takes {} argument(s), not {}", params.len(), args.len());
            return Err(MathError::at(message, pos));
        }
        let grown: usize = params.iter().zip(&args).map(|(p, a)| occurrences(body, p) * size(a)).sum();
        if size(body).saturating_add(grown) > MAX_SIZE {
            let message = format!("{name}(...) is too large written out (more than {MAX_SIZE} nodes)");
            return Err(MathError::at(message, pos));
        }
        let values: BTreeMap<String, Expr> = params.iter().cloned().zip(args).collect();
        let result = substitute_all(body, &values)?;
        if depth(&result) > MAX_DEPTH {
            let message =
                format!("{name}(...) is nested too deeply written out (more than {MAX_DEPTH} levels)");
            return Err(MathError::at(message, pos));
        }
        Ok(result)
    }
}

/// How many times `name` appears in `expr` (bound or free: an upper bound on what
/// substituting it copies).
pub(crate) fn occurrences(expr: &Expr, name: &str) -> usize {
    match expr {
        Expr::Var(v) => usize::from(v == name),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            crate::lang::expr::children(expr).into_iter().map(|e| occurrences(e, name)).sum()
        }
    }
}
