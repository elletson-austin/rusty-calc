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

use crate::cas::calculus::substitute_all;
use crate::derivatives::paths::{
    Operation, Where, Workload, curl_formula, divergence_formula, gradient_formula, path,
};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Func};
use crate::settled::{settled, sum_of};
use crate::types::rules::{Argument, TypeRule, result_type};
use crate::types::value::{Space, Type};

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
    /// Its type (R3a): ℝⁿ → ℝᵐ in its n variables, a value with none. `variables` counts
    /// them instead, for a scalar taken in a definition's parameters (`grad`'s `axes`).
    pub(crate) fn ty(&self, variables: Option<usize>) -> Type {
        let (vars, output) = match self {
            Operand::Vector { vars, parts } => (vars.len(), Space::reals(parts.len())),
            Operand::Scalar { vars, .. } => (variables.unwrap_or(vars.len()), Space::REAL),
        };
        if vars == 0 { Type::value(output) } else { Type::map(Space::reals(vars), output) }
    }
}

impl FieldOp {
    /// Its rule in the one table (R3b).
    fn rule(self) -> TypeRule {
        match self {
            FieldOp::Div => TypeRule::Div,
            FieldOp::Curl => TypeRule::Curl,
            FieldOp::Grad => TypeRule::Grad,
            FieldOp::Norm => TypeRule::Norm,
            FieldOp::Dot => TypeRule::Dot,
            FieldOp::Cross => TypeRule::Cross,
        }
    }
}

/// Whether `args` (named by `names`, where they're names) fit `op`, by the table's rule:
/// the one shape message (R3b). `axes`, a definition's parameters, are `grad`'s variables.
fn check(op: FieldOp, args: &[Operand], names: &[Option<String>], axes: Option<&[String]>) -> Result<()> {
    let variables = if op == FieldOp::Grad { axes.map(<[String]>::len) } else { None };
    let typed: Vec<Argument> = args
        .iter()
        .enumerate()
        .map(|(i, arg)| Argument::new(names.get(i).and_then(Option::as_deref), arg.ty(variables)))
        .collect();
    result_type(op.rule(), &typed)?;
    Ok(())
}

/// `op` applied to `args`. `axes`, when the result is a definition's body, are the
/// definition's parameters: `grad`'s variables.
pub(crate) fn apply(
    op: FieldOp,
    args: Vec<Operand>,
    names: &[Option<String>],
    axes: Option<&[String]>,
) -> Result<Operand> {
    let name = op.name();
    if args.len() != op.arity() {
        return Err(MathError::new(format!("{name}() takes {} argument(s), not {}", op.arity(), args.len())));
    }
    check(op, &args, names, axes)?;
    let mut args = args.into_iter();
    let (Some(first), second) = (args.next(), args.next()) else {
        return Err(MathError::new(format!("{name}() takes {} argument(s)", op.arity())));
    };
    match (op, second) {
        (FieldOp::Div, _) => {
            let (vars, parts) = vector(first);
            let way = path(Operation::Divergence, Where::Formula, Workload::of(&parts, vars.len()));
            let expr = divergence_formula(&parts, &vars, way)?;
            Ok(Operand::Scalar { vars, expr })
        }
        (FieldOp::Curl, _) => {
            let (vars, parts) = vector(first);
            curl(vars, &parts)
        }
        (FieldOp::Grad, _) => gradient(first, axes),
        (FieldOp::Norm, _) => {
            let (vars, parts) = vector(first);
            let squares = parts.into_iter().map(|p| Expr::bin(BinOp::Pow, p, Expr::int(2))).collect();
            scalar(vars, Expr::call(Func::Sqrt, sum_of(squares)))
        }
        (FieldOp::Dot | FieldOp::Cross, Some(second)) => two_fields(op, first, second),
        (FieldOp::Dot | FieldOp::Cross, None) => {
            Err(MathError::new(format!("{name}() takes {} arguments", op.arity())))
        }
    }
}

/// `dot` and `cross` (the table checked their shapes): in the variables of the one that
/// has any (a constant vector goes with a field as a constant field).
fn two_fields(op: FieldOp, a: Operand, b: Operand) -> Result<Operand> {
    let ((vars, p), (other_vars, q)) = (vector(a), vector(b));
    let (vars, q) =
        if vars.is_empty() { (other_vars, q) } else { (vars.clone(), renamed(&q, &other_vars, &vars)?) };
    if op == FieldOp::Cross {
        return cross(vars, &p, &q);
    }
    let products = p.into_iter().zip(q).map(|(a, b)| Expr::bin(BinOp::Mul, a, b)).collect();
    scalar(vars, sum_of(products))
}

/// The curl: a vector in ℝ³, the scalar Q_x − P_y in ℝ² (decision 2).
fn curl(vars: Vec<String>, parts: &[Expr]) -> Result<Operand> {
    let way = path(Operation::Curl, Where::Formula, Workload::of(parts, vars.len()));
    let mut components = curl_formula(parts, &vars, way)?;
    // the plane's curl is the one scalar Q_x − P_y, space's three components a field
    if components.len() == 1 {
        let expr = components.remove(0);
        return Ok(Operand::Scalar { vars, expr });
    }
    Ok(Operand::Vector { vars, parts: components })
}

/// p × q, both in ℝ³ (the table checked).
fn cross(vars: Vec<String>, p: &[Expr], q: &[Expr]) -> Result<Operand> {
    let times = |i: usize, j: usize| Expr::bin(BinOp::Mul, p[i].clone(), q[j].clone());
    let components = vec![
        subtract(times(1, 2), times(2, 1)),
        subtract(times(2, 0), times(0, 2)),
        subtract(times(0, 1), times(1, 0)),
    ];
    vector_of(vars, components)
}

/// The gradient of a scalar (the table checked it is one): in `axes` when they're given (a
/// definition's parameters, which must include f's variables), else in f's own variables.
/// Only in 2 or 3 variables: a limit of the method, not a rule.
fn gradient(arg: Operand, axes: Option<&[String]>) -> Result<Operand> {
    let Operand::Scalar { vars: own, expr } = arg else {
        unreachable!("the table checked grad's operand: a function ℝⁿ → ℝ")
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
            "grad() makes a vector field in 2 or 3 variables (x, y or x, y, z), not {}",
            vars.join(", ")
        )));
    }
    let way =
        path(Operation::Gradient, Where::Formula, Workload::of(std::slice::from_ref(&expr), vars.len()));
    let parts = gradient_formula(&expr, &vars, way)?;
    Ok(Operand::Vector { vars, parts })
}

/// `operand` as a vector field: the table checked it is one.
fn vector(operand: Operand) -> (Vec<String>, Vec<Expr>) {
    match operand {
        Operand::Vector { vars, parts } => (vars, parts),
        Operand::Scalar { .. } => unreachable!("the table checked this operand: a vector or a field"),
    }
}

/// `parts` with `from` written as `to`, both lists of variables of the same length.
fn renamed(parts: &[Expr], from: &[String], to: &[String]) -> Result<Vec<Expr>> {
    if from == to {
        return Ok(parts.to_vec());
    }
    let values: BTreeMap<String, Expr> = from.iter().cloned().zip(to.iter().map(|t| Expr::var(t))).collect();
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

fn subtract(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}
