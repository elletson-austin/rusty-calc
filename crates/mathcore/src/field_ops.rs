//! Field operations (Step 9b, docs/design/field-operations.md): `div`, `curl`, `grad`,
//! `norm`, `dot` and `cross` on vector fields, written out as ordinary `Expr`s, one per
//! component, like `hessdet`: each partial is `diff`'s, each component simplified.
//!
//! ```text
//! div(F)      ∂P/∂x + ∂Q/∂y (+ ∂R/∂z)                    a scalar
//! curl(F)     (R_y − Q_z, P_z − R_x, Q_x − P_y)           a vector in ℝ³; Q_x − P_y, a scalar, in ℝ²
//! grad(f)     (f_x, f_y[, f_z])                           a vector
//! norm(F)     √(P² + Q² + R²)                             a scalar
//! dot(F, G)   P·P′ + Q·Q′ + R·R′                          a scalar
//! cross(F, G) the vector product, ℝ³ only                 a vector
//! ```
//! Reading the words (which arguments are vector fields) is `work_out.rs`; this file is the
//! mathematics, and a message for each wrong shape. Pure: it knows no definitions.

use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::cas::simplify::simplify_keeping_holes;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Func, MAX_DEPTH, MAX_SIZE, depth, size};

/// The operations, in the order `HELP` lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldOp {
    Div,
    Curl,
    Grad,
    Norm,
    Dot,
    Cross,
}

impl FieldOp {
    pub(crate) const ALL: [FieldOp; 6] =
        [FieldOp::Div, FieldOp::Curl, FieldOp::Grad, FieldOp::Norm, FieldOp::Dot, FieldOp::Cross];

    #[must_use]
    pub(crate) fn name(self) -> &'static str {
        match self {
            FieldOp::Div => "div",
            FieldOp::Curl => "curl",
            FieldOp::Grad => "grad",
            FieldOp::Norm => "norm",
            FieldOp::Dot => "dot",
            FieldOp::Cross => "cross",
        }
    }

    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<FieldOp> {
        FieldOp::ALL.into_iter().find(|op| op.name() == name)
    }

    /// How many arguments it takes.
    #[must_use]
    pub(crate) fn arity(self) -> usize {
        match self {
            FieldOp::Div | FieldOp::Curl | FieldOp::Grad | FieldOp::Norm => 1,
            FieldOp::Dot | FieldOp::Cross => 2,
        }
    }
}

/// What an operation takes and gives.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Operand {
    /// A vector field: the variables it is a field of, and a component for each.
    Vector { vars: Vec<String>, parts: Vec<Expr> },
    /// A scalar, with the variables it is a function of, in order (a function's
    /// parameters; a formula's variables).
    Scalar { vars: Vec<String>, expr: Expr },
}

impl Operand {
    fn kind(&self) -> String {
        match self {
            Operand::Vector { parts, .. } => format!("a vector field with {} components", parts.len()),
            Operand::Scalar { .. } => "a scalar".to_string(),
        }
    }
}

/// `op` applied to `args`. `axes`, when the result is a definition's body, are the
/// definition's parameters: `grad`'s variables.
pub(crate) fn apply(op: FieldOp, args: Vec<Operand>, axes: Option<&[String]>) -> Result<Operand> {
    let name = op.name();
    if args.len() != op.arity() {
        return Err(MathError::new(format!("{name}() takes {} argument(s), not {}", op.arity(), args.len())));
    }
    let mut args = args.into_iter();
    let (Some(first), second) = (args.next(), args.next()) else {
        return Err(MathError::new(format!("{name}() takes {} argument(s)", op.arity())));
    };
    match (op, second) {
        (FieldOp::Div, _) => {
            let (vars, parts) = vector(name, first)?;
            let mut terms = Vec::with_capacity(parts.len());
            for (part, var) in parts.iter().zip(&vars) {
                terms.push(diff(part, var)?);
            }
            scalar(vars, sum_of(terms))
        }
        (FieldOp::Curl, _) => {
            let (vars, parts) = vector(name, first)?;
            curl(vars, &parts)
        }
        (FieldOp::Grad, _) => gradient(first, axes),
        (FieldOp::Norm, _) => {
            let (vars, parts) = vector(name, first)?;
            let squares = parts.into_iter().map(|p| Expr::bin(BinOp::Pow, p, Expr::int(2))).collect();
            scalar(vars, Expr::call(Func::Sqrt, sum_of(squares)))
        }
        (FieldOp::Dot | FieldOp::Cross, Some(second)) => two_fields(op, first, second),
        (FieldOp::Dot | FieldOp::Cross, None) => {
            Err(MathError::new(format!("{name}() takes {} arguments", op.arity())))
        }
    }
}

/// `dot` and `cross`.
fn two_fields(op: FieldOp, a: Operand, b: Operand) -> Result<Operand> {
    let name = op.name();
    let ((vars, p), (other_vars, q)) = (vector(name, a)?, vector(name, b)?);
    if p.len() != q.len() {
        return Err(MathError::new(format!(
            "{name}() needs two fields of the same dimension: the first has {} components, the second {}",
            p.len(),
            q.len()
        )));
    }
    let q = renamed(&q, &other_vars, &vars)?;
    if op == FieldOp::Cross {
        return cross(vars, &p, &q);
    }
    let products = p.into_iter().zip(q).map(|(a, b)| Expr::bin(BinOp::Mul, a, b)).collect();
    scalar(vars, sum_of(products))
}

/// The curl: a vector in ℝ³, the scalar Q_x − P_y in ℝ² (decision 2).
fn curl(vars: Vec<String>, parts: &[Expr]) -> Result<Operand> {
    let vars_ref = &vars;
    let d = move |i: usize, j: usize| diff(&parts[i], &vars_ref[j]);
    let n = parts.len();
    match n {
        3 => {
            let components = vec![
                subtract(d(2, 1)?, d(1, 2)?),
                subtract(d(0, 2)?, d(2, 0)?),
                subtract(d(1, 0)?, d(0, 1)?),
            ];
            vector_of(vars, components)
        }
        2 => {
            let q_x_minus_p_y = subtract(d(1, 0)?, d(0, 1)?);
            scalar(vars, q_x_minus_p_y)
        }
        n => Err(MathError::new(format!(
            "curl() needs a vector field of 2 or 3 components, not {n}: curl(F) with F(x, y) or F(x, y, z)"
        ))),
    }
}

fn cross(vars: Vec<String>, p: &[Expr], q: &[Expr]) -> Result<Operand> {
    if p.len() != 3 {
        return Err(MathError::new(format!(
            "cross() is for fields in 3 dimensions; these have {} components",
            p.len()
        )));
    }
    let times = |i: usize, j: usize| Expr::bin(BinOp::Mul, p[i].clone(), q[j].clone());
    let components = vec![
        subtract(times(1, 2), times(2, 1)),
        subtract(times(2, 0), times(0, 2)),
        subtract(times(0, 1), times(1, 0)),
    ];
    vector_of(vars, components)
}

/// The gradient of a scalar: in `axes` when they're given (a definition's parameters,
/// which must include f's variables), else in f's own variables.
fn gradient(arg: Operand, axes: Option<&[String]>) -> Result<Operand> {
    let Operand::Scalar { vars: own, expr } = arg else {
        return Err(MathError::new("grad() needs a scalar function or formula, not a vector field"));
    };
    let vars: Vec<String> = match axes {
        Some(axes) => axes.to_vec(),
        None => own.clone(),
    };
    // the function's variables, not its constants' names (which `Constants::Names` leaves in)
    let stray: Vec<String> = own.iter().filter(|v| !vars.contains(v)).cloned().collect();
    if !stray.is_empty() {
        return Err(MathError::new(format!(
            "grad() is taken in {}, and the function also uses {}: its variables must be among them",
            vars.join(", "),
            stray.join(", ")
        )));
    }
    if !(2..=3).contains(&vars.len()) {
        return Err(MathError::new(format!(
            "grad() makes a vector field in 2 or 3 variables (x, y or x, y, z); here it would be in {}",
            if vars.is_empty() { "none".to_string() } else { vars.join(", ") }
        )));
    }
    let mut parts = Vec::with_capacity(vars.len());
    for var in &vars {
        parts.push(diff(&expr, var)?);
    }
    vector_of(vars, parts)
}

/// `operand` as a vector field, or a message saying `op` needs one.
fn vector(op: &str, operand: Operand) -> Result<(Vec<String>, Vec<Expr>)> {
    match operand {
        Operand::Vector { vars, parts } => Ok((vars, parts)),
        scalar @ Operand::Scalar { .. } => Err(MathError::new(format!(
            "{op}() needs a vector field, like {op}(F) with F(x, y, z) = (…, …, …); this is {}",
            scalar.kind()
        ))),
    }
}

/// `parts` with `from` written as `to`, both lists of variables of the same length.
fn renamed(parts: &[Expr], from: &[String], to: &[String]) -> Result<Vec<Expr>> {
    if from == to {
        return Ok(parts.to_vec());
    }
    let values: BTreeMap<String, Expr> =
        from.iter().cloned().zip(to.iter().map(|t| Expr::Var(t.clone()))).collect();
    parts.iter().map(|p| substitute_all(p, &values)).collect()
}

/// `parts` as the components of a field in `vars`, worked out and checked for size.
fn vector_of(vars: Vec<String>, parts: Vec<Expr>) -> Result<Operand> {
    let parts = parts.into_iter().map(settled).collect::<Result<Vec<_>>>()?;
    Ok(Operand::Vector { vars, parts })
}

fn scalar(vars: Vec<String>, expr: Expr) -> Result<Operand> {
    Ok(Operand::Scalar { vars, expr: settled(expr)? })
}

/// `expr` simplified, after checking that it isn't too big for that.
pub(crate) fn settled(expr: Expr) -> Result<Expr> {
    if depth(&expr) > MAX_DEPTH || size(&expr) > MAX_SIZE {
        return Err(MathError::new(format!(
            "The result got too big to work with (more than {MAX_SIZE} nodes or {MAX_DEPTH} levels)"
        )));
    }
    Ok(simplify_keeping_holes(expr))
}

fn subtract(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

/// `terms` added, left to right.
pub(crate) fn sum_of(terms: Vec<Expr>) -> Expr {
    let mut terms = terms.into_iter();
    let first = terms.next().unwrap_or_else(|| Expr::int(0));
    terms.fold(first, |sum, term| Expr::bin(BinOp::Add, sum, term))
}
