//! What was written (`Syntax`) → what it means (`Expr`): the second half of parsing (O2a,
//! docs/design/organization.md).
//!
//! ```text
//! text ──read──▶ Syntax ──work_out (Definitions)──▶ Expr
//! ```
//!
//! Working out looks names up in the definitions (a constant becomes its value), writes
//! out calls to defined functions, and works out the operations that give a new expression
//! at once: `expand`, `factor`, `apart`, `approx`, `tangent`, `hessdet`. It goes bottom up,
//! in the order the text was read, so it does what the parser did when it worked these out
//! while reading. `diff` and `integrate` stay in the tree (`Expr::Diff`, `Expr::Integrate`).

use std::collections::{BTreeMap, BTreeSet};

use crate::definitions::set::{Constants, Definitions, Gives};
use crate::derivatives::linearization::tangent_call;
use crate::lang::analysis::sum_call;
use crate::lang::components::{MARK, marked_name, rewrite_values};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{
    BinOp, Condition, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, SumKind, Var, depth, free_vars, lift_guards,
    size,
};
use crate::lang::number::Number;
use crate::lang::parser::{TOO_DEEP, read};
use crate::lang::syntax::{Syntax, SyntaxCondition};
use crate::lang::tokenizer::UNIT_VECTORS;
use crate::numeric::compile::compile;
use crate::vectors::operations::{FieldOp, Operand, apply};

pub(crate) mod call_out;
mod jacobian_out;
pub(crate) mod shape_out;

use shape_out::{Value, is_matrix_word};

/// Parses `text` with only the built-in names.
pub fn parse(text: &str) -> Result<Expr> {
    parse_in(text, &Definitions::default(), &BTreeSet::new())
}

/// Parses `text`, inlining `defs`: a constant becomes its value, a call to a defined function
/// becomes its body with the arguments put in.
pub fn parse_with(text: &str, defs: &Definitions) -> Result<Expr> {
    parse_in(text, defs, &BTreeSet::new())
}

/// Like `parse_with`, with `params` also read as (possibly multi-letter) variable names.
pub(crate) fn parse_in(text: &str, defs: &Definitions, params: &BTreeSet<String>) -> Result<Expr> {
    parse_keeping(text, defs, params, Constants::Values)
}

/// Like `parse_with`, with each defined constant left as its name (see `Constants::Names`).
pub fn parse_naming_constants(text: &str, defs: &Definitions) -> Result<Expr> {
    parse_keeping(text, defs, &BTreeSet::new(), Constants::Names)
}

/// `parse_in`, with constants as `constants` says.
pub(crate) fn parse_keeping(
    text: &str,
    defs: &Definitions,
    params: &BTreeSet<String>,
    constants: Constants,
) -> Result<Expr> {
    let syntax = read_text(text, defs, params)?;
    let expr = WorkOut { defs, constants, inlined: 0, inputs: Vec::new(), axes: None }.expr(&syntax)?;
    checked(&expr)?;
    // conditions written (or worked out) anywhere go to the top, where they print once
    Ok(lift_guards(&expr))
}

/// `text` read, after `F(…).x` (a vector field's component: a call to a function, Step 9a)
/// and the operands of field operations (Step 9b) are rewritten.
pub(crate) fn read_text(text: &str, defs: &Definitions, params: &BTreeSet<String>) -> Result<Syntax> {
    let mut variables = defs.constant_names().clone();
    variables.extend(params.iter().cloned());
    let text = rewrite_values(text, defs.vectors(), defs.points(), defs.function_names())?;
    if text.contains(MARK) {
        // an operand is a name (`Fᵛ`), not a call
        variables.extend(defs.function_names().iter().map(|name| format!("{name}{MARK}")));
    }
    read(&text, &variables, defs.function_names())
}

/// The reader counts as it builds, so this is a final check on a tree of bounded size.
fn checked(expr: &Expr) -> Result<()> {
    if depth(expr) > MAX_DEPTH {
        return Err(MathError::new(format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)")));
    }
    Ok(())
}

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
        let mut work =
            WorkOut { defs, constants, inlined: 0, inputs: Vec::new(), axes: Some(params.to_vec()) };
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

pub(crate) struct WorkOut<'a> {
    pub(crate) defs: &'a Definitions,
    constants: Constants,
    /// A definition's parameters, in order, when its whole body is being worked out as a
    /// vector field: the variables `grad` takes partials in (Step 9b).
    axes: Option<Vec<String>>,
    /// Nodes added by writing out calls to defined functions, so far. Bounded by `MAX_SIZE`:
    /// each call is checked on its own, and this stops many calls adding up.
    inlined: usize,
    /// The variables of every `jacobian` taken so far, in order of first use: what a matrix
    /// of formulas is a function of (R3a: `J = jacobian(F)` is ℝ² → ℝ^(2×2) even when F is
    /// linear and J's entries are numbers; decision 10 of values.md, a result inherits its
    /// inputs).
    pub(crate) inputs: Vec<String>,
}

impl<'a> WorkOut<'a> {
    /// A worker that puts each constant's value in (what every plot and the CAS read).
    pub(crate) fn values(defs: &'a Definitions) -> WorkOut<'a> {
        WorkOut { defs, constants: Constants::Values, inlined: 0, inputs: Vec::new(), axes: None }
    }
}

impl WorkOut<'_> {
    /// Every level of nesting passes through here and `all`: their frames hold only what
    /// the recursion needs (in a debug build a frame holds every temporary of its
    /// function), and the work is in out-of-line functions that return before it recurses.
    pub(crate) fn expr(&mut self, syntax: &Syntax) -> Result<Expr> {
        match syntax {
            Syntax::Num(n) => Ok(Expr::Num(n.clone())),
            Syntax::Const(c) => Ok(Expr::Const(*c)),
            Syntax::Name { name, pos } => self.name(name, *pos),
            Syntax::Neg(operand) => self.expr(operand).map(negated),
            Syntax::Bin(op, left, right) => {
                let left = self.expr(left)?;
                self.expr(right).map(|right| fraction(*op, left, right))
            }
            Syntax::Call { name, .. } if is_matrix_word(name) => self.matrix_scalar(syntax),
            Syntax::Call { name, .. } if name == "eigen" => Err(not_a_number(
                "eigen(A) is a list of eigenvalues and eigenvectors: use `show eigen(A)`, or write it on a row of its own",
            )),
            Syntax::Call { name, args, pos } => match FieldOp::from_name(name) {
                Some(op) => self.field_scalar(op, args, *pos),
                None => self.all(args).and_then(|args| build_call(name, args, *pos)),
            },
            Syntax::Entry { .. } => self.matrix_scalar(syntax),
            Syntax::Matrix(_) => Err(not_a_number("[[…]] is a matrix")),
            Syntax::UserCall { name, args, pos } => self.write_out(name, args, *pos),
            Syntax::Factorial(operand) => self.expr(operand).map(|e| Expr::call(Func::Factorial, e)),
            Syntax::Abs(operand) => self.expr(operand).map(|e| Expr::call(Func::Abs, e)),
            Syntax::Guarded(value, conditions) => self.guarded(value, conditions),
            Syntax::Piecewise { pieces, otherwise } => self.piecewise(pieces, otherwise.as_deref()),
            Syntax::Tuple(_) => Err(not_a_number("(a, b) is a point")),
        }
    }

    /// `det(A)`, `rank(A)` or `A[1, 2]` in a formula: a number.
    #[inline(never)]
    fn matrix_scalar(&mut self, syntax: &Syntax) -> Result<Expr> {
        match self.value(syntax)? {
            Value::Scalar(expr) => Ok(expr),
            Value::Matrix(_) => Err(not_a_number("this gives a matrix")),
            Value::Shaped(_) => Err(not_a_number("this gives a point or vector")),
        }
    }

    /// A field operation in a scalar formula: its result must be a number-valued function.
    #[inline(never)]
    fn field_scalar(&mut self, op: FieldOp, args: &[Syntax], pos: usize) -> Result<Expr> {
        match self.operation(op, args, pos)? {
            Operand::Scalar { expr, .. } => Ok(expr),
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
    fn operand(&mut self, syntax: &Syntax) -> Result<Operand> {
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

    /// A piecewise function's pieces and its otherwise, each worked out.
    #[inline(never)]
    fn piecewise(
        &mut self,
        pieces: &[(SyntaxCondition, Syntax)],
        otherwise: Option<&Syntax>,
    ) -> Result<Expr> {
        let mut worked = Vec::with_capacity(pieces.len());
        for (condition, value) in pieces {
            let condition = self.condition(condition)?;
            worked.push((condition, self.expr(value)?));
        }
        let otherwise = otherwise.map(|value| self.expr(value)).transpose()?.map(Box::new);
        Ok(Expr::Piecewise { pieces: worked, otherwise })
    }

    /// Each of `syntax` worked out. A loop, not `collect`: in a debug build collecting into
    /// a `Result` adds several frames to every level of nesting.
    pub(crate) fn all(&mut self, syntax: &[Syntax]) -> Result<Vec<Expr>> {
        let mut all = Vec::with_capacity(syntax.len());
        for s in syntax {
            all.push(self.expr(s)?);
        }
        Ok(all)
    }

    /// A name: a defined constant's value, or a variable.
    #[inline(never)]
    fn name(&self, name: &str, pos: usize) -> Result<Expr> {
        if UNIT_VECTORS.contains(&name) {
            return Err(MathError::at(
                format!("{name} is a unit vector, not a number: use dot, cross or norm, or scale it"),
                pos,
            ));
        }
        if self.defs.is_broken(name) {
            return Err(MathError::at(format!("uses {name}, which has an error"), pos));
        }
        if let Some(shaped) = self.defs.shaped(name) {
            return Err(MathError::at(
                format!(
                    "{name} is a {}, not a number: use {name}.x for a coordinate, or dot, cross or norm",
                    shaped.tag().word()
                ),
                pos,
            ));
        }
        if let Some(matrix) = self.defs.matrix(name) {
            return Err(MathError::at(
                format!(
                    "{name} is a {} matrix, not a number: use {name}[1, 2] for an entry, or det({name})",
                    matrix.shape()
                ),
                pos,
            ));
        }
        Ok(match (self.defs.value(name), self.constants) {
            (Some(value), Constants::Values) => Expr::Num(value),
            (Some(_), Constants::Names) | (None, _) => {
                Expr::Var(Var::new(name).map_err(|e| MathError::at(e.message, pos))?)
            }
        })
    }

    /// A call to a defined function, written out.
    #[inline(never)]
    fn write_out(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Expr> {
        if self.defs.is_broken(name) {
            let name = crate::lang::components::visible_name(name);
            return Err(MathError::at(format!("uses {name}, which has an error"), pos));
        }
        match self.defs.of_matrices_gives(name) {
            Some(Gives::Number) => return self.of_matrices_call(name, args, pos), // R3g: f(A) = det(A)
            Some(Gives::SquareMatrix) => {
                let message =
                    format!("{name}(…) is a matrix, not a number: use {name}(…)*v, or det({name}(…))");
                return Err(MathError::at(message, pos));
            }
            None => {}
        }
        // an ordinary function at a matrix (R3g: the shape from the call site)
        if self.defs.function_body(name).is_some()
            && args.iter().any(|a| shape_out::needs_shape(a, self.defs))
            && let Some(value) = self.call_site_matrix_call(name, args, pos)?
        {
            return match value {
                Value::Scalar(expr) => Ok(expr),
                Value::Matrix(_) | Value::Shaped(_) => Err(MathError::at(
                    format!(
                        "{name}(…) of a matrix is a matrix here, not a number: use det({name}(…)), or {name}(…) on a row of its own"
                    ),
                    pos,
                )),
            };
        }
        let args = self.call_arguments(name, args, pos)?;
        let result = self.defs.call(name, args, pos, self.constants)?;
        self.inlined = self.inlined.saturating_add(size(&result));
        if self.inlined > MAX_SIZE {
            let message = format!("Too much to write out: the calls add up to more than {MAX_SIZE} nodes");
            return Err(MathError::at(message, pos));
        }
        Ok(result)
    }

    /// `value` and the conditions in braces after it.
    #[inline(never)]
    fn guarded(&mut self, value: &Syntax, conditions: &[SyntaxCondition]) -> Result<Expr> {
        let value = self.expr(value)?;
        let conditions = conditions.iter().map(|c| self.condition(c)).collect::<Result<Vec<_>>>()?;
        Ok(Expr::guarded(value, conditions))
    }

    fn condition(&mut self, condition: &SyntaxCondition) -> Result<Condition> {
        Ok(match condition {
            SyntaxCondition::NotEqual(first, other) => {
                let first = self.expr(first)?;
                let other = self.expr(other)?;
                let zero = matches!(&other, Expr::Num(n) if n.is_int(0));
                Condition::NonZero(if zero { first } else { Expr::bin(BinOp::Sub, first, other) })
            }
            SyntaxCondition::Defined(e) => Condition::Defined(self.expr(e)?),
            SyntaxCondition::Integer(e) => Condition::Integer(self.expr(e)?),
            SyntaxCondition::Compare { sides, ops } => {
                Condition::Compare { sides: self.all(sides)?, ops: ops.clone() }
            }
        })
    }
}

/// What a point or vector in a formula says: it isn't a number.
fn not_a_number(what: &str) -> MathError {
    MathError::new(format!("{what}, not a number: use dot, cross or norm, or .x for a coordinate"))
}

fn not_a_number_at(what: &str, pos: usize) -> MathError {
    MathError::at(format!("{what}, not a number: use dot, cross or norm, or .x for a coordinate"), pos)
}

/// `-operand`, except that a negated number is a number: "-3" is the number −3.
#[inline(never)]
pub(crate) fn negated(operand: Expr) -> Expr {
    match operand {
        Expr::Num(value) => Expr::Num(-value),
        other => Expr::negate(other),
    }
}

/// `left op right`, except that an exact integer over an exact integer (not 0) is one
/// number: `1/3` reads as the fraction 1/3, as in Mathematica and SymPy, just as `-3` reads
/// as the number −3. So the fraction prints as `1/3` and reads back as itself.
pub(crate) fn fraction(op: BinOp, left: Expr, right: Expr) -> Expr {
    if op == BinOp::Div
        && let (Expr::Num(a), Expr::Num(b)) = (&left, &right)
        && a.exact_integer().is_some()
        && b.exact_integer().is_some_and(|b| !b.is_zero())
        && let Some(quotient) = Number::fold(BinOp::Div, a, b)
    {
        return Expr::Num(quotient);
    }
    Expr::bin(op, left, right)
}

/// `expr` with `approximate` applied to each of its children.
fn with_approximate_children(expr: &Expr) -> Expr {
    expr.with_children(crate::lang::expr::children(expr).into_iter().map(approximate).collect())
}

/// `approx(e)`: every number and constant in `e` approximate, and each piece with no
/// variables worked out to one approximate number (`approx(1/3)` is 0.333…, `approx(x/3)`
/// is x/approx(3)). Works bottom up, so each node is worked out once. An exact number past
/// f64's range (2^2000) stays exact: no approximate number holds it.
fn approximate(expr: &Expr) -> Expr {
    let approx = |e: &Expr| Box::new(approximate(e));
    let node = match expr {
        Expr::Num(n) => return Expr::Num(n.approximate().unwrap_or_else(|| n.clone())),
        // i has no approximate real value: it stays i (`approx(2i)` is approx(2)·i)
        Expr::Const(c) => {
            return c.real_value().map_or_else(|_| expr.clone(), |v| Expr::Num(Number::Approx(v)));
        }
        Expr::Var(_) => return expr.clone(),
        Expr::Neg(_) | Expr::Bin(..) | Expr::Call(..) | Expr::Call2(..) => with_approximate_children(expr),
        // the polynomial stays exact: its roots are found from exact coefficients
        Expr::RootSum { poly, var, body } => {
            return Expr::RootSum { poly: poly.clone(), var: var.clone(), body: approx(body) };
        }
        Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            return with_approximate_children(expr);
        }
    };
    let all_numbers = match &node {
        Expr::Neg(a) | Expr::Call(_, a) => matches!(**a, Expr::Num(_)),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => matches!((&**a, &**b), (Expr::Num(_), Expr::Num(_))),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    };
    if all_numbers
        && let Ok(f) = compile(&node, &[])
        && let value = f.eval(&[])
        && value.is_finite()
    {
        return Expr::Num(Number::Approx(value));
    }
    node
}

/// `integrate(…)` (C3, docs/design/cas/c3-integration.md), worked out now like `factor`:
/// `integrate(f, x)` and `integrate(f)` (f's one variable, as `diff(f)`) are the
/// antiderivative; `integrate(f, t, a, b)` is exact where that's sure to be right, else the
/// numeric integral it always was.
fn integrate_call(args: Vec<Expr>, pos: usize) -> Result<Expr> {
    let usage = "integrate() is written integrate(f, x) for an antiderivative, or integrate(f, t, a, b): ∫ from a to b of f dt";
    let antiderivative = |f: &Expr, x: &str| {
        crate::cas::integrate::antiderivative(f, x)
            .map(|found| found.result)
            .map_err(|e| MathError::at(e.message, pos))
    };
    match &args[..] {
        [f, lo_hi @ ..] if lo_hi.len() == 3 => {
            let [Expr::Var(t), lo, hi] = lo_hi else { return Err(MathError::at(usage, pos)) };
            // the exact value where one is found (O9f A); else the integral the user wrote, kept
            // as written and computed numerically when compiled
            Ok(crate::cas::integrate::definite(f, t.as_str(), lo, hi).into_found().unwrap_or_else(|| {
                Expr::Integrate {
                    f: Box::new(f.clone()),
                    var: t.clone(),
                    lo: Box::new(lo.clone()),
                    hi: Box::new(hi.clone()),
                }
            }))
        }
        [f, Expr::Var(x)] => antiderivative(f, x.as_str()),
        [f] => {
            let vars = crate::lang::expr::free_vars(f);
            match vars.first() {
                Some(only) if vars.len() == 1 => antiderivative(f, only),
                _ => Err(MathError::at(
                    format!(
                        "integrate(f) needs one variable, and {f} has {}: write integrate(f, x)",
                        if vars.is_empty() {
                            "none".to_string()
                        } else {
                            vars.into_iter().collect::<Vec<_>>().join(", ")
                        }
                    ),
                    pos,
                )),
            }
        }
        _ => Err(MathError::at(usage, pos)),
    }
}

/// `name(args)` → the right kind of node, checking the number and kind of arguments, and
/// working out the operations that give a new expression.
#[inline(never)] // out of `expr`'s frame, which every level of nesting takes
fn build_call(name: &str, args: Vec<Expr>, pos: usize) -> Result<Expr> {
    let wrong_count = |count: usize| MathError::at(format!("{name}() can't take {count} argument(s)"), pos);

    if name == "vector" {
        return Err(not_a_number_at("vector(…) is a vector", pos));
    }

    if name == "vec" {
        // display only: vec(p) means p (display.md, decision 6); the display draws the arrow
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => Ok(e),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "approx" {
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => Ok(approximate(&e)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "expand" {
        // worked out now, like approx(): what follows sees only the expanded form
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => crate::cas::canon::expand(&e).map_err(|e| MathError::at(e.message, pos)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "apart" {
        // worked out now, like factor(); the variable as diff takes it
        let usage = MathError::at("apart() is written apart(f) or apart(f, x)", pos);
        let result = match <[Expr; 1]>::try_from(args) {
            Ok([f]) => crate::cas::apart::apart(&f, None),
            Err(args) => match <[Expr; 2]>::try_from(args) {
                Ok([f, Expr::Var(var)]) => crate::cas::apart::apart(&f, Some(var.as_str())),
                _ => return Err(usage),
            },
        };
        return result.map_err(|e| MathError::at(e.message, pos));
    }

    if name == "factor" {
        // worked out now, like expand()
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => crate::cas::factor::factor(&e).map_err(|e| MathError::at(e.message, pos)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "diff" {
        let usage = MathError::at("diff() is written diff(f) or diff(f, x)", pos);
        return match <[Expr; 1]>::try_from(args) {
            Ok([f]) => Ok(Expr::Diff(Box::new(f), None)),
            Err(args) => match <[Expr; 2]>::try_from(args) {
                Ok([f, Expr::Var(var)]) => Ok(Expr::Diff(Box::new(f), Some(var))),
                _ => Err(usage),
            },
        };
    }
    if name == "tangent" {
        // written out now, like a defined function: the compiler and diff never see it
        let (f, point) = args.split_first().expect("the reader reads at least one argument");
        return tangent_call(f, point).map_err(|e| MathError::at(e.message, pos));
    }
    if name == "hessdet" {
        // written out now, like tangent(): the variables are always written in the call
        return match <[Expr; 3]>::try_from(args) {
            Ok([f, Expr::Var(a), Expr::Var(b)]) => {
                let way = crate::derivatives::paths::path(
                    crate::derivatives::paths::Operation::HessianDeterminant,
                    crate::derivatives::paths::Where::Formula,
                    crate::derivatives::paths::Workload::of(std::slice::from_ref(&f), 2),
                );
                crate::derivatives::paths::hessian_det_formula(&f, a.as_str(), b.as_str(), way)
                    .map_err(|e| MathError::at(e.message, pos))
            }
            _ => {
                Err(MathError::at("hessdet() is written hessdet(f, x, y): f_xx·f_yy − f_xy² in x and y", pos))
            }
        };
    }
    if name == "taylor" {
        // written out now, like hessdet(): the compiler and diff never see it
        return crate::derivatives::taylor::taylor_call(&args).map_err(|e| MathError::at(e.message, pos));
    }
    if name == "integrate" {
        return integrate_call(args, pos);
    }
    if let Some(kind) = SumKind::from_name(name) {
        // stays in the tree, like integrate(f, t, a, b): its terms are added when evaluated
        return sum_call(kind, args, pos);
    }
    if name == "rootsum" {
        // stays in the tree, like integrate(f, t, a, b): its roots are found when compiled
        return match <[Expr; 3]>::try_from(args) {
            Ok([poly, Expr::Var(var), body]) => {
                Ok(Expr::RootSum { poly: Box::new(poly), var, body: Box::new(body) })
            }
            _ => Err(MathError::at(
                "rootsum() is written rootsum(p, z, f): the sum of f over the roots z of the polynomial p",
                pos,
            )),
        };
    }
    if let Some(func) = Func2::from_name(name) {
        return match <[Expr; 2]>::try_from(args) {
            Ok([a, b]) => Ok(Expr::call2(func, a, b)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }
    if let Some(func) = Func::from_name(name) {
        return match <[Expr; 1]>::try_from(args) {
            Ok([arg]) => Ok(Expr::call(func, arg)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }
    Err(MathError::at(format!("Unknown function {name}()"), pos))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn names(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reading_leaves_operations_as_they_were_written() {
        let read = read("expand((x + 1)^2)", &BTreeSet::new(), &BTreeSet::new()).unwrap();
        let Syntax::Call { name, args, pos } = read else { panic!("expected a call, got {read:?}") };
        assert_eq!((name.as_str(), args.len(), pos), ("expand", 1, 0));
    }

    #[test]
    fn reading_leaves_names_to_be_looked_up() {
        // `ab` is one name when it's defined, and nothing is put in for it yet
        let read = read("ab + f(2)", &names(&["ab"]), &names(&["f"])).unwrap();
        let Syntax::Bin(BinOp::Add, left, right) = read else { panic!("expected a sum, got {read:?}") };
        assert_eq!(*left, Syntax::Name { name: "ab".into(), pos: 0 });
        assert!(matches!(*right, Syntax::UserCall { ref name, .. } if name == "f"));
    }

    #[test]
    fn working_out_folds_numbers_as_the_parser_did() {
        // -3 and 1/3 are numbers, also when a constant's value makes them so
        let defs = Definitions::default();
        let expr = |text: &str| {
            WorkOut { defs: &defs, constants: Constants::Values, inlined: 0, inputs: Vec::new(), axes: None }
                .expr(&read(text, &BTreeSet::new(), &BTreeSet::new()).unwrap())
                .unwrap()
        };
        assert_eq!(expr("-3"), Expr::int(-3));
        assert!(matches!(expr("1/3"), Expr::Num(_)));
        assert!(matches!(expr("-approx(2)"), Expr::Num(Number::Approx(v)) if v == -2.0));
    }
}
