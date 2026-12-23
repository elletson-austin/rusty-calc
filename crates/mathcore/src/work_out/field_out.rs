//! Field operations in text (Step 9b): the operands of `div`, `curl`, …, what a definition
//! or a whole line that is one gives, and the parameters a scalar one is written in. The
//! mathematics is `vectors/operations.rs`.

use std::collections::{BTreeMap, BTreeSet};

use super::{WorkOut, checked, read_text, shape_out};
use crate::definitions::set::{Constants, Definitions};
use crate::lang::components::marked_name;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_SIZE, free_vars, lift_guards, size};
use crate::lang::syntax::Syntax;
use crate::vectors::operations::{FieldOp, Operand, apply};

/// `text`, a field operation (`curl(F)`, `grad(f)`) as a whole, as the number of components
/// of the vector field it gives (Step 9b): what a bare row of one is, which names it and
/// draws nothing. `None` when `text` isn't one; `Some(Err)` when it is but doesn't work out.
pub(crate) fn vector_operation_value(text: &str, defs: &Definitions) -> Option<Result<usize>> {
    Some(vector_operation_shape(text, defs)?.map(|(_, outputs)| outputs))
}

/// `vector_operation_value`, with how many variables the field is in: (inputs, outputs).
pub(crate) fn vector_operation_shape(text: &str, defs: &Definitions) -> Option<Result<(usize, usize)>> {
    Some(field_operation(text, defs)?.map(|(vars, parts)| (vars.len(), parts.len())))
}

/// A formula that is one operation giving a vector field (`curl(F)`, `grad(f)`), worked
/// out: its variables and its components (`show curl(F)`, R3c). `None` when it isn't one.
#[must_use]
pub fn field_operation(text: &str, defs: &Definitions) -> Option<Result<(Vec<String>, Vec<Expr>)>> {
    crate::lang::components::vector_operation(text)?;
    let worked = read_text(text, defs, &BTreeSet::new()).and_then(|syntax| {
        let mut work = WorkOut::values(defs);
        work.operand(&syntax)
    });
    Some(worked.and_then(|operand| match operand {
        Operand::Vector { vars, parts } => Ok((vars, parts)),
        Operand::Scalar { .. } => Err(MathError::new(format!("{text} is a scalar, not a vector field"))),
    }))
}

/// A definition's body that is one operation giving a vector field (`curl(F)`, `grad(f)`),
/// as the components in the definition's `params` (Step 9b): each component with its
/// constants' values, and with their names (`Constants::Names`).
pub(crate) fn vector_operation_parts(
    name: &str,
    body: &str,
    params: &[String],
    defs: &Definitions,
) -> Result<Vec<(Expr, Expr)>> {
    let names: BTreeSet<String> = params.iter().cloned().collect();
    let syntax = read_text(body, defs, &names)?;
    let mut both = Vec::with_capacity(2);
    for constants in [Constants::Values, Constants::Names] {
        let mut work = WorkOut {
            defs,
            constants,
            inlined: 0,
            inputs: Vec::new(),
            axes: Some(params.to_vec()),
            params: Vec::new(),
        };
        let parts = match work.operand(&syntax)? {
            Operand::Vector { vars, parts } if vars.len() == params.len() => {
                // the field's variables, written as the definition's parameters
                let values: BTreeMap<String, Expr> =
                    vars.into_iter().zip(params.iter().map(|p| Expr::var(p))).collect();
                let mut renamed = Vec::with_capacity(parts.len());
                for part in &parts {
                    renamed.push(crate::cas::calculus::substitute_all(part, &values)?);
                }
                renamed
            }
            Operand::Vector { parts, .. } => {
                let (n, k) = (parts.len(), params.len());
                return Err(MathError::new(format!(
                    "{name} has {k} parameters, but {body} has {n} components"
                )));
            }
            Operand::Scalar { .. } => {
                return Err(MathError::new(format!(
                    "{name} has {} parameters, but {body} is a scalar, not a vector field \
                     (the curl of a field in the plane is a scalar: use two parameters)",
                    params.len()
                )));
            }
        };
        both.push(parts);
    }
    let (Some(naming), Some(values)) = (both.pop(), both.pop()) else { return Ok(Vec::new()) };
    let mut parts = Vec::with_capacity(values.len());
    for (value, naming) in values.iter().zip(&naming) {
        for e in [value, naming] {
            checked(e)?;
            let stray: Vec<String> = free_vars(e)
                .into_iter()
                .filter(|v| !params.contains(v) && !defs.constant_names().contains(v))
                .collect();
            if !stray.is_empty() {
                return Err(MathError::new(format!(
                    "unknown variable(s) {}: a function uses only its parameters",
                    stray.join(", ")
                )));
            }
        }
        parts.push((lift_guards(value), lift_guards(naming)));
    }
    Ok(parts)
}

/// Whether an argument of a field operation is a named field or function (`Fᵛ`), or an
/// operation on one.
fn takes_a_name(arg: &Syntax) -> bool {
    match arg {
        Syntax::Name { name, .. } => marked_name(name).is_some(),
        Syntax::Call { name, args, .. } => {
            FieldOp::from_name(name).is_some() && args.iter().any(takes_a_name)
        }
        Syntax::Num(_)
        | Syntax::Const(_)
        | Syntax::Neg(_)
        | Syntax::Bin(..)
        | Syntax::Entry { .. }
        | Syntax::Matrix(_)
        | Syntax::UserCall { .. }
        | Syntax::Factorial(_)
        | Syntax::Abs(_)
        | Syntax::Guarded(..)
        | Syntax::Piecewise { .. }
        | Syntax::Tuple(_) => false,
    }
}

impl WorkOut<'_> {
    /// A field operation in a scalar formula: its result must be a number-valued function.
    #[inline(never)]
    pub(super) fn field_scalar(&mut self, op: FieldOp, args: &[Syntax], pos: usize) -> Result<Expr> {
        match self.operation(op, args, pos)? {
            Operand::Scalar { expr, vars } => self.in_parameters(op, args, pos, &vars, expr),
            Operand::Vector { .. } => Err(MathError::at(
                format!(
                    "{0}() gives a vector field, not a number: use norm({0}(…)) for its size, or \
                     define G(x, y, z) = {0}(…) and use G(…).x",
                    op.name()
                ),
                pos,
            )),
        }
    }

    /// `expr`, the result of `op` in the variables `vars` of the fields it was taken of,
    /// written in the definition's parameters: its k-th variable is the k-th parameter, as
    /// in `G(a, b, c) = curl(F)`. With another number of parameters the names must be
    /// among them. A formula's variables (`norm(grad(x*y))`) are its own: left as they are.
    #[inline(never)]
    fn in_parameters(
        &self,
        op: FieldOp,
        args: &[Syntax],
        pos: usize,
        vars: &[String],
        expr: Expr,
    ) -> Result<Expr> {
        if self.params.is_empty() || vars == self.params || !args.iter().any(takes_a_name) {
            return Ok(expr);
        }
        if vars.len() == self.params.len() {
            let values: BTreeMap<String, Expr> =
                vars.iter().cloned().zip(self.params.iter().map(|p| Expr::var(p))).collect();
            return crate::cas::calculus::substitute_all(&expr, &values);
        }
        if vars.iter().all(|v| self.params.contains(v)) {
            return Ok(expr);
        }
        Err(MathError::at(
            format!(
                "{}() here is a function of {} ({}), and there are {} parameters",
                op.name(),
                vars.join(", "),
                vars.len(),
                self.params.len()
            ),
            pos,
        ))
    }

    /// `op` applied to its arguments, each a vector field, a function's name or a formula.
    #[inline(never)]
    pub(crate) fn operation(&mut self, op: FieldOp, args: &[Syntax], pos: usize) -> Result<Operand> {
        let mut operands = Vec::with_capacity(args.len());
        for arg in args {
            operands.push(self.operand(arg)?);
        }
        Self::pad_constants(op, &mut operands);
        let names: Vec<Option<String>> = args.iter().map(shape_out::name_of).collect();
        let result =
            apply(op, operands, &names, self.axes.as_deref()).map_err(|e| MathError::at(e.message, pos))?;
        let nodes = match &result {
            Operand::Scalar { expr, .. } => size(expr),
            Operand::Vector { parts, .. } => parts.iter().map(size).sum(),
        };
        self.inlined = self.inlined.saturating_add(nodes);
        if self.inlined > MAX_SIZE {
            let message =
                format!("Too much to write out: the operations add up to more than {MAX_SIZE} nodes");
            return Err(MathError::at(message, pos));
        }
        Ok(result)
    }

    /// An argument of a field operation: a marked name (a vector field or a function), an
    /// operation giving a field, or a formula.
    #[inline(never)]
    pub(super) fn operand(&mut self, syntax: &Syntax) -> Result<Operand> {
        if let Syntax::Name { name, pos } = syntax
            && let Some(base) = marked_name(name)
        {
            return self.named_operand(base, *pos);
        }
        if let Syntax::Call { name, args, pos } = syntax
            && let Some(op) = FieldOp::from_name(name)
        {
            return self.operation(op, args, *pos);
        }
        if shape_out::needs_shape(syntax, self.defs) {
            return self.shaped_operand(syntax);
        }
        let expr = self.expr(syntax)?;
        let vars = free_vars(&expr).into_iter().filter(|v| !self.defs.constant_names().contains(v)).collect();
        Ok(Operand::Scalar { vars, expr })
    }

    /// A vector field or a function, by name.
    #[inline(never)]
    fn named_operand(&self, name: &str, pos: usize) -> Result<Operand> {
        if self.defs.is_broken(name) {
            return Err(MathError::at(format!("uses {name}, which has an error"), pos));
        }
        if let Some((vars, parts)) = self.defs.vector_as(name, self.constants) {
            return Ok(Operand::Vector { vars: vars.to_vec(), parts: parts.into_iter().cloned().collect() });
        }
        match self.defs.function_as(name, self.constants) {
            Some((vars, body)) => Ok(Operand::Scalar { vars: vars.to_vec(), expr: body.clone() }),
            None => Err(MathError::at(format!("{name} isn't a function or a vector field"), pos)),
        }
    }
}
