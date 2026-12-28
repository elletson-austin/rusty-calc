//! Reading `jacobian(…)` (D2, docs/design/derivatives.md): the matrix of partials.
//!
//! ```text
//! jacobian(F)                      F a defined vector field or function: its parameters are
//!                                  the variables; also an operation giving a field, as in
//!                                  jacobian(grad(f)), the Hessian
//! jacobian(F, x, y)                F's own variables written as x, y (as many)
//! jacobian(f1, f2, x, y)           formulas (or fields, or functions) first, then the
//!                                  variables: the longest run of distinct names at the end
//! ```
//!
//! A variable is never guessed: a formula using a letter that isn't among the variables is
//! an error, and a slider (a defined constant) is a parameter, never a variable.

use std::collections::{BTreeMap, BTreeSet};

use super::WorkOut;
use crate::cas::calculus::substitute_all;
use crate::lang::components::marked_name;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_SIZE, free_vars, size};
use crate::lang::syntax::Syntax;
use crate::lang::tokenizer::UNIT_VECTORS;
use crate::matrix::value::Matrix;
use crate::types::rules::{Argument, TypeRule, result_type};
use crate::vectors::operations::FieldOp;
use crate::vectors::operations::Operand;
use crate::work_out::shape_out::{Value, name_of};

const USAGE: &str = "jacobian() is written jacobian(F) for a vector field or function F, \
                     jacobian(F, x, y), or jacobian(f1, f2, x, y) for formulas and their variables";

impl WorkOut<'_> {
    /// `jacobian(…)` as a matrix value.
    #[inline(never)]
    pub(crate) fn jacobian_call(&mut self, args: &[Syntax], pos: usize) -> Result<Value> {
        let named = self.trailing_variables(args);
        let (leading, variables) = args.split_at(args.len() - named);
        let variables: Vec<String> = variables.iter().filter_map(syntax_name).collect();
        let at = |e: MathError| MathError::at(e.message, pos);
        let (parts, vars) = if variables.is_empty() {
            self.field_variables(leading, pos)?
        } else {
            (self.parts_in(leading, &variables).map_err(at)?, variables)
        };
        let matrix = Matrix::jacobian(&parts, &vars).map_err(at)?;
        for var in vars {
            if !self.inputs.contains(&var) {
                self.inputs.push(var);
            }
        }
        let nodes: usize = matrix.rows().iter().flatten().map(size).sum();
        self.inlined = self.inlined.saturating_add(nodes);
        if self.inlined > MAX_SIZE {
            let message =
                format!("Too much to write out: the operations add up to more than {MAX_SIZE} nodes");
            return Err(MathError::at(message, pos));
        }
        Ok(Value::Matrix(matrix))
    }

    /// How many arguments at the end are variables: the longest run of distinct names that
    /// aren't defined as anything, leaving at least one argument before it.
    fn trailing_variables(&self, args: &[Syntax]) -> usize {
        let mut seen: Vec<String> = Vec::new();
        for arg in args.iter().skip(1).rev() {
            let Some(name) = syntax_name(arg).filter(|n| self.is_free_name(n)) else { break };
            if seen.contains(&name) {
                break;
            }
            seen.push(name);
        }
        seen.len()
    }

    /// Whether `name` is a letter nothing defines (so it can be a variable).
    fn is_free_name(&self, name: &str) -> bool {
        marked_name(name).is_none()
            && !UNIT_VECTORS.contains(&name)
            && !self.defs.constant_names().contains(name)
            && self.defs.shaped(name).is_none()
            && self.defs.matrix(name).is_none()
    }

    /// `jacobian(F)`: one argument that is a field, a function or an operation giving a
    /// field, whose own variables are the variables.
    fn field_variables(&mut self, leading: &[Syntax], pos: usize) -> Result<(Vec<Expr>, Vec<String>)> {
        let [arg] = leading else { return Err(MathError::at(USAGE, pos)) };
        if !self.is_operand(arg) {
            return Err(MathError::at(
                "jacobian(f) takes a function's or field's name: for a formula, name its variables, \
                 jacobian(x^2*y, x, y)",
                pos,
            ));
        }
        let operand = self.operand(arg)?;
        let typed = Argument::new(name_of(arg).as_deref(), operand.ty(None));
        result_type(TypeRule::Jacobian, &[typed]).map_err(|m| MathError::at(m.to_string(), pos))?;
        match operand {
            Operand::Vector { vars, parts } => Ok((parts, vars)),
            Operand::Scalar { vars, expr } => Ok((vec![expr], vars)),
        }
    }

    /// Whether `syntax` is a marked name or an operation giving a field: what `operand` reads
    /// as a whole, not as a formula.
    fn is_operand(&self, syntax: &Syntax) -> bool {
        if let Syntax::Name { name, .. } = syntax {
            return marked_name(name).is_some();
        }
        matches!(syntax, Syntax::Call { name, .. } if FieldOp::from_name(name).is_some())
    }

    /// The outputs of `jacobian(leading…, variables)`: every formula, and every component of
    /// every field, in the variables given.
    fn parts_in(&mut self, leading: &[Syntax], variables: &[String]) -> Result<Vec<Expr>> {
        let mut parts = Vec::with_capacity(leading.len());
        for arg in leading {
            if self.is_operand(arg) {
                let (own, found) = match self.operand(arg)? {
                    Operand::Vector { vars, parts } => (vars, parts),
                    Operand::Scalar { vars, expr } => (vars, vec![expr]),
                };
                if own.len() != variables.len() {
                    return Err(MathError::new(format!(
                        "this is a function of {} variable(s) ({}), and jacobian is taken in {}",
                        own.len(),
                        own.join(", "),
                        variables.join(", ")
                    )));
                }
                let to: BTreeMap<String, Expr> =
                    own.iter().cloned().zip(variables.iter().map(|v| Expr::var(v))).collect();
                for part in found {
                    parts.push(if own == variables { part } else { substitute_all(&part, &to)? });
                }
            } else {
                let expr = self.expr(arg)?;
                let stray: Vec<String> = free_vars(&expr)
                    .into_iter()
                    .filter(|v| !variables.contains(v) && !self.defs.may_use(v, &BTreeSet::new()))
                    .collect();
                if !stray.is_empty() {
                    return Err(MathError::new(format!(
                        "jacobian is taken in {}, and {expr} also uses {}: name it among the variables, \
                         or define it as a constant",
                        variables.join(", "),
                        stray.join(", ")
                    )));
                }
                parts.push(expr);
            }
        }
        Ok(parts)
    }
}

/// The name `syntax` is, if it is a bare name.
fn syntax_name(syntax: &Syntax) -> Option<String> {
    if let Syntax::Name { name, .. } = syntax { Some(name.clone()) } else { None }
}
