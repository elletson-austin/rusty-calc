//! Working out text that is a point or a vector (Step 9c, docs/design/vectors-matrices.md):
//! `Syntax` → `Value`, a scalar `Expr` or a `Shaped`. The scalar side stays `WorkOut::expr`;
//! this is only used where a point or vector may stand: a definition's body, `show`, and the
//! arguments of `dot`, `cross` and `norm`.
//!
//! ```text
//! (2, 1)             Tuple            a point
//! vector(2, 1)       Call "vector"    a vector;  vector(P): P's coordinates as a vector
//! P, ihat            Name             a defined point or vector, a built-in unit vector
//! a + b, k*a, -a     Bin, Neg         entry by entry, the tag kept (shaped.rs)
//! dot(u, v)          Call             a scalar (field_ops.rs, with no variables)
//! cross(u, v)        Call             a vector
//! ```

use std::collections::BTreeSet;

use super::{WorkOut, fraction, negated as negated_scalar, read_text};
use crate::defined::Definitions;
use crate::field_ops::{FieldOp, Operand};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, MAX_DEPTH, depth, lift_guards};
use crate::lang::syntax::Syntax;
use crate::shaped::{Shaped, Tag, negated, scaled, scaled_by, sum, unit_vector};

/// What text works out to: a number (a formula) or a point or vector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Scalar(Expr),
    Shaped(Shaped),
}

/// Whether `syntax` is a point or vector expression, so it goes through `WorkOut::value`:
/// a tuple, a built-in or defined vector or point, `vector(…)`, and sums, products and
/// negations of those. A field operation's call isn't (it's worked out as `operation` does,
/// and its arguments are asked here).
#[must_use]
pub(crate) fn needs_shape(syntax: &Syntax, defs: &Definitions) -> bool {
    match syntax {
        Syntax::Tuple(_) => true,
        Syntax::Name { name, .. } => unit_vector(name).is_some() || defs.shaped(name).is_some(),
        Syntax::Neg(operand) => needs_shape(operand, defs),
        Syntax::Bin(_, left, right) => needs_shape(left, defs) || needs_shape(right, defs),
        Syntax::Call { name, .. } => name == "vector",
        Syntax::Num(_)
        | Syntax::Const(_)
        | Syntax::UserCall { .. }
        | Syntax::Factorial(_)
        | Syntax::Abs(_)
        | Syntax::Guarded(..)
        | Syntax::Piecewise { .. } => false,
    }
}

/// Whether `syntax` may be a point or vector: `needs_shape`, or a field operation's call
/// (`cross(u, v)` of constant vectors is one).
fn may_be_shaped(syntax: &Syntax, defs: &Definitions) -> bool {
    needs_shape(syntax, defs)
        || matches!(syntax, Syntax::Call { name, .. } if FieldOp::from_name(name).is_some())
}

/// `text` worked out as a value, against `defs`, with `params` read as variables too. A
/// formula is read as it always is.
pub(crate) fn parse_value(text: &str, defs: &Definitions, params: &BTreeSet<String>) -> Result<Value> {
    let syntax = read_text(text, defs, params)?;
    let mut work = WorkOut::values(defs);
    let value =
        if may_be_shaped(&syntax, defs) { work.value(&syntax)? } else { Value::Scalar(work.expr(&syntax)?) };
    match value {
        Value::Scalar(expr) => {
            if depth(&expr) > MAX_DEPTH {
                return Err(MathError::new(format!("nested too deeply (more than {MAX_DEPTH} levels)")));
            }
            Ok(Value::Scalar(lift_guards(&expr)))
        }
        shaped @ Value::Shaped(_) => Ok(shaped),
    }
}

/// `text` as a point or vector, if it is one: `Ok(None)` for a formula, and an error if the
/// text doesn't work out. Made of constants only: a variable in it is an error.
pub fn parse_shaped(text: &str, defs: &Definitions) -> Result<Option<Shaped>> {
    match parse_value(text, defs, &BTreeSet::new())? {
        Value::Scalar(_) => Ok(None),
        Value::Shaped(shaped) => constant(shaped).map(Some),
    }
}

/// `shaped` if it uses no variables: a point or vector is constant (a slider is a constant).
pub(crate) fn constant(shaped: Shaped) -> Result<Shaped> {
    let mut stray = BTreeSet::new();
    for part in shaped.parts() {
        stray.extend(crate::lang::expr::free_vars(part));
    }
    if stray.is_empty() {
        return Ok(shaped);
    }
    Err(MathError::new(format!(
        "a {} is constant, so it can't use {}: write its coordinates as numbers or defined constants",
        shaped.tag().word(),
        stray.into_iter().collect::<Vec<_>>().join(", ")
    )))
}

impl WorkOut<'_> {
    /// `syntax` as a number or a point or vector. The recursion of shaped arithmetic passes
    /// through here: its frame holds only the dispatch, and each case is out of line.
    #[inline(never)]
    pub(crate) fn value(&mut self, syntax: &Syntax) -> Result<Value> {
        match syntax {
            Syntax::Tuple(items) => self.point(items),
            Syntax::Name { name, pos } => match self.shaped_name(name, *pos)? {
                Some(shaped) => Ok(Value::Shaped(shaped)),
                None => self.expr(syntax).map(Value::Scalar),
            },
            Syntax::Neg(operand) => self.negation(operand),
            Syntax::Bin(op, left, right) => self.arithmetic(*op, left, right),
            Syntax::Call { name, args, pos } => self.call_value(syntax, name, args, *pos),
            Syntax::Num(_)
            | Syntax::Const(_)
            | Syntax::UserCall { .. }
            | Syntax::Factorial(_)
            | Syntax::Abs(_)
            | Syntax::Guarded(..)
            | Syntax::Piecewise { .. } => self.expr(syntax).map(Value::Scalar),
        }
    }

    /// `(a, b)` or `(a, b, c)`: a point.
    #[inline(never)]
    fn point(&mut self, items: &[Syntax]) -> Result<Value> {
        let parts = self.all(items)?;
        Shaped::new(Tag::Point, parts).map(Value::Shaped)
    }

    /// A built-in unit vector or a defined point or vector, by name; `None` for a number's
    /// name.
    #[inline(never)]
    pub(crate) fn shaped_name(&self, name: &str, pos: usize) -> Result<Option<Shaped>> {
        if let Some(unit) = unit_vector(name) {
            return Ok(Some(unit));
        }
        if self.defs.shaped(name).is_some() && self.defs.is_broken(name) {
            return Err(MathError::at(format!("uses {name}, which has an error"), pos));
        }
        Ok(self.defs.shaped(name).cloned())
    }

    #[inline(never)]
    fn negation(&mut self, operand: &Syntax) -> Result<Value> {
        match self.value(operand)? {
            Value::Shaped(shaped) => negated(&shaped).map(Value::Shaped),
            Value::Scalar(expr) => Ok(Value::Scalar(negated_scalar(expr))),
        }
    }

    /// `left op right`, each a number or a point or vector: decision 4's table.
    #[inline(never)]
    fn arithmetic(&mut self, op: BinOp, left: &Syntax, right: &Syntax) -> Result<Value> {
        let left = self.value(left)?;
        let right = self.value(right)?;
        combine(op, left, right)
    }

    /// A call: `vector(…)`, a field operation on constants, or an ordinary function.
    #[inline(never)]
    fn call_value(&mut self, syntax: &Syntax, name: &str, args: &[Syntax], pos: usize) -> Result<Value> {
        if name == "vector" {
            return self.vector_call(args, pos);
        }
        match FieldOp::from_name(name) {
            Some(op) => {
                let operand = self.operation(op, args, pos)?;
                match operand {
                    Operand::Scalar { expr, .. } => Ok(Value::Scalar(expr)),
                    Operand::Vector { vars, parts } if vars.is_empty() => {
                        Shaped::new(Tag::Vector, parts).map(Value::Shaped)
                    }
                    Operand::Vector { .. } => Err(MathError::at(
                        format!(
                            "{name}() gives a vector field, not a point or vector: name it, G(x, y, z) = {name}(…)"
                        ),
                        pos,
                    )),
                }
            }
            None => self.expr(syntax).map(Value::Scalar),
        }
    }

    /// `vector(2, 1)` (coordinates) or `vector(P)` (a point's coordinates as a vector).
    #[inline(never)]
    fn vector_call(&mut self, args: &[Syntax], pos: usize) -> Result<Value> {
        let usage = || {
            MathError::at(
                "vector() is written vector(2, 1) or vector(2, 1, 0), or vector(P) for a point P",
                pos,
            )
        };
        match args {
            [] => Err(usage()),
            [one] => match self.value(one)? {
                Value::Shaped(shaped) => Ok(Value::Shaped(shaped.with_tag(Tag::Vector))),
                Value::Scalar(_) => Err(usage()),
            },
            many => {
                let parts = self.all(many)?;
                Shaped::new(Tag::Vector, parts).map(Value::Shaped)
            }
        }
    }

    /// The operands of `op` as constant vectors, a plane one padded with 0 to meet a space
    /// one (decision 6), and to 3 for `cross`.
    pub(crate) fn pad_constants(op: FieldOp, operands: &mut [Operand]) {
        if !matches!(op, FieldOp::Dot | FieldOp::Cross) {
            return;
        }
        let constant = |o: &Operand| matches!(o, Operand::Vector { vars, .. } if vars.is_empty());
        if !operands.iter().all(constant) {
            return;
        }
        let longest = operands
            .iter()
            .map(|o| match o {
                Operand::Vector { parts, .. } => parts.len(),
                Operand::Scalar { .. } => 0,
            })
            .max()
            .unwrap_or(0);
        let to = if op == FieldOp::Cross { longest.max(3) } else { longest };
        for operand in operands {
            if let Operand::Vector { parts, .. } = operand {
                parts.resize(to, Expr::int(0));
            }
        }
    }

    /// A point or vector as the operand of a field operation: a vector field with no
    /// variables.
    pub(crate) fn shaped_operand(&mut self, syntax: &Syntax) -> Result<Operand> {
        match self.value(syntax)? {
            Value::Shaped(shaped) => Ok(Operand::Vector { vars: Vec::new(), parts: shaped.parts().to_vec() }),
            Value::Scalar(expr) => Ok(Operand::Scalar { vars: Vec::new(), expr }),
        }
    }
}

/// `left op right` as numbers and points and vectors (decision 4).
#[inline(never)]
fn combine(op: BinOp, left: Value, right: Value) -> Result<Value> {
    let word = |s: &Shaped| s.tag().word();
    match (left, right) {
        (Value::Scalar(a), Value::Scalar(b)) => Ok(Value::Scalar(fraction(op, a, b))),
        (Value::Shaped(a), Value::Shaped(b)) => match op {
            BinOp::Add | BinOp::Sub => sum(&a, &b, op).map(Value::Shaped),
            BinOp::Mul => Err(MathError::new(format!(
                "a {} times a {} isn't defined: use dot(a, b) or cross(a, b)",
                word(&a),
                word(&b)
            ))),
            BinOp::Div | BinOp::Pow => {
                Err(MathError::new(format!("a {} can't be divided by or raised to a {}", word(&a), word(&b))))
            }
        },
        (Value::Shaped(a), Value::Scalar(k)) => match op {
            BinOp::Mul | BinOp::Div => scaled(&a, &k, op).map(Value::Shaped),
            BinOp::Add | BinOp::Sub => {
                Err(MathError::new(format!("a number can't be added to or taken from a {}", word(&a))))
            }
            BinOp::Pow => Err(MathError::new(format!("a {} can't be raised to a power", word(&a)))),
        },
        (Value::Scalar(k), Value::Shaped(b)) => match op {
            BinOp::Mul => scaled_by(&k, &b).map(Value::Shaped),
            BinOp::Add | BinOp::Sub => {
                Err(MathError::new(format!("a number can't be added to or taken from a {}", word(&b))))
            }
            BinOp::Div | BinOp::Pow => {
                Err(MathError::new(format!("a number can't be divided by or raised to a {}", word(&b))))
            }
        },
    }
}
