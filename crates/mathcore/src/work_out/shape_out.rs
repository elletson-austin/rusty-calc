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
use crate::definitions::set::{Definitions, Gives};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, MAX_DEPTH, depth, lift_guards};
use crate::lang::syntax::Syntax;
use crate::matrix::value::{Labels, Matrix};
use crate::types::rules::{Argument, TypeRule, result_type};
use crate::types::value::{Space, Type};
use crate::vectors::operations::{FieldOp, Operand};
use crate::vectors::shaped::{Shaped, Tag, negated, scaled, scaled_by, sum, unit_vector};

/// The words that take a matrix (Step 9d): `det` and `rank` give a number, the others a matrix.
pub(crate) const MATRIX_FUNCTIONS: [&str; 5] = ["det", "inverse", "transpose", "rref", "rank"];

/// Whether `name` is a word that gives a matrix or a number from one: `MATRIX_FUNCTIONS`, and
/// `jacobian` (D2).
pub(crate) fn is_matrix_word(name: &str) -> bool {
    MATRIX_FUNCTIONS.contains(&name) || name == "jacobian"
}

/// What text works out to: a number (a formula), a point or vector, or a matrix.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Scalar(Expr),
    Shaped(Shaped),
    Matrix(Matrix),
}

/// Whether `syntax` is a point or vector expression, so it goes through `WorkOut::value`:
/// a tuple, a built-in or defined vector or point, `vector(…)`, and sums, products and
/// negations of those. A field operation's call isn't (it's worked out as `operation` does,
/// and its arguments are asked here).
#[must_use]
pub(crate) fn needs_shape(syntax: &Syntax, defs: &Definitions) -> bool {
    match syntax {
        Syntax::Tuple(_) | Syntax::Matrix(_) | Syntax::Entry { .. } => true,
        Syntax::Name { name, .. } => {
            unit_vector(name).is_some() || defs.shaped(name).is_some() || defs.matrix(name).is_some()
        }
        Syntax::Neg(operand) => needs_shape(operand, defs),
        Syntax::Bin(_, left, right) => needs_shape(left, defs) || needs_shape(right, defs),
        Syntax::Call { name, args, .. } => {
            name == "vector" || is_matrix_word(name) || (name == "diff" && is_matrix_diff(args, defs))
        }
        // R3g: a function giving a matrix, a named surface
        Syntax::UserCall { name, args, .. } => {
            defs.matrix_function(name).is_some()
                || defs.vector(name).is_some()
                || defs.of_matrices_gives(name) == Some(Gives::SquareMatrix)
                // an ordinary function at a matrix: the shape from the call site (R3g)
                || (defs.function_body(name).is_some() && args.iter().any(|a| needs_shape(a, defs)))
        }
        Syntax::Num(_)
        | Syntax::Const(_)
        | Syntax::Factorial(_)
        | Syntax::Abs(_)
        | Syntax::Guarded(..)
        | Syntax::Piecewise { .. } => false,
    }
}

/// Whether `diff(…)`'s arguments open with the (marked) name of a function giving a matrix
/// (R(θ) : ℝ → ℝ^(2×2), the open item in derivatives.md): checked before the arguments are
/// read as numbers, so `diff(R, t)` doesn't fail by trying to read `R` as a formula.
/// `lang/components.rs`'s `rewrite_operands` marks `diff`'s first argument the same way
/// `div(F)`'s is (`OPERATIONS`), so the reader accepts the bare name; `matrix_name_of` undoes
/// the mark.
fn is_matrix_diff(args: &[Syntax], defs: &Definitions) -> bool {
    matches!(args.first(), Some(Syntax::Name { name, .. }) if matrix_name_of(name, defs).is_some())
}

/// `name`, unmarked, if it names a function giving a matrix: `None` for any other name
/// (including one that isn't marked at all, which a plain `diff(f(x), x)` never is).
fn matrix_name_of<'a>(name: &'a str, defs: &Definitions) -> Option<&'a str> {
    let name = crate::lang::components::marked_name(name)?;
    defs.matrix_function(name).is_some().then_some(name)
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
    parse_value_and_inputs(text, defs, params).map(|(value, _)| value)
}

/// `parse_value`, and the variables of every `jacobian` it took, in order of first use (what
/// a matrix of formulas is a function of: R3a).
pub(crate) fn parse_value_and_inputs(
    text: &str,
    defs: &Definitions,
    params: &BTreeSet<String>,
) -> Result<(Value, Vec<String>)> {
    let syntax = read_text(text, defs, params)?;
    let mut work = WorkOut::values(defs);
    let value =
        if may_be_shaped(&syntax, defs) { work.value(&syntax)? } else { Value::Scalar(work.expr(&syntax)?) };
    let value = match value {
        Value::Scalar(expr) => {
            if depth(&expr) > MAX_DEPTH {
                return Err(MathError::new(format!("nested too deeply (more than {MAX_DEPTH} levels)")));
            }
            Value::Scalar(lift_guards(&expr))
        }
        value @ (Value::Shaped(_) | Value::Matrix(_)) => value,
    };
    Ok((value, work.inputs))
}

/// `text` as a point or vector, if it is one: `Ok(None)` for a formula (or a matrix), and an
/// error if the text doesn't work out. Made of constants only: a variable in it is an error.
pub fn parse_shaped(text: &str, defs: &Definitions) -> Result<Option<Shaped>> {
    match parse_value(text, defs, &BTreeSet::new())? {
        Value::Scalar(_) | Value::Matrix(_) => Ok(None),
        Value::Shaped(shaped) => constant(shaped, defs).map(Some),
    }
}

/// `text` as a matrix, if it is one: `Ok(None)` for a formula, a point or a vector, and an
/// error if the text doesn't work out. Letters in it are allowed (`inverse([[a, b], [c, d]])`
/// is a matrix under a condition): a definition checks for constants itself.
pub fn parse_matrix(text: &str, defs: &Definitions) -> Result<Option<Matrix>> {
    match parse_value(text, defs, &BTreeSet::new())? {
        Value::Scalar(_) | Value::Shaped(_) => Ok(None),
        Value::Matrix(matrix) => Ok(Some(matrix)),
    }
}

/// `matrix` if its entries use no variables: like a point, a defined matrix is constant (a
/// slider is a constant).
pub(crate) fn constant_matrix(matrix: Matrix, defs: &Definitions) -> Result<Matrix> {
    let mut stray = BTreeSet::new();
    for entry in matrix.rows().iter().flatten() {
        stray.extend(crate::lang::expr::free_vars(entry));
    }
    stray.retain(|name| !defs.may_use(name, &BTreeSet::new()));
    if stray.is_empty() {
        return Ok(matrix);
    }
    Err(MathError::new(format!(
        "a matrix is constant, so it can't use {}: write its entries as numbers or defined constants",
        stray.into_iter().collect::<Vec<_>>().join(", ")
    )))
}

/// `shaped` if it uses no variables: a point or vector is constant (a slider is a constant).
pub(crate) fn constant(shaped: Shaped, defs: &Definitions) -> Result<Shaped> {
    let mut stray = BTreeSet::new();
    for part in shaped.parts() {
        stray.extend(crate::lang::expr::free_vars(part));
    }
    stray.retain(|name| !defs.may_use(name, &BTreeSet::new()));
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
            Syntax::Matrix(rows) => self.matrix_literal(rows),
            Syntax::Entry { matrix, row, column, pos } => self.entry_value(matrix, *row, *column, *pos),
            Syntax::Name { name, pos } => match self.shaped_name(name, *pos)? {
                Some(shaped) => Ok(Value::Shaped(shaped)),
                None => match self.matrix_name(name, *pos)? {
                    Some(matrix) => Ok(Value::Matrix(matrix)),
                    None => self.expr(syntax).map(Value::Scalar),
                },
            },
            Syntax::Neg(operand) => self.negation(operand),
            Syntax::Bin(op, left, right) => self.arithmetic(*op, left, right),
            Syntax::Call { name, args, pos } => self.call_value(syntax, name, args, *pos),
            // R3g: a function giving a matrix, a named surface
            Syntax::UserCall { name, args, pos } if self.defs.matrix_function(name).is_some() => {
                self.matrix_function_call(name, args, *pos)
            }
            Syntax::UserCall { name, args, pos }
                if self.defs.of_matrices_gives(name) == Some(Gives::SquareMatrix) =>
            {
                self.of_matrices_matrix_call(name, args, *pos)
            }
            Syntax::UserCall { name, args, pos } if self.defs.vector(name).is_some() => {
                self.vector_function_call(name, args, *pos)
            }
            Syntax::UserCall { name, args, pos }
                if self.defs.function_body(name).is_some()
                    && args.iter().any(|a| needs_shape(a, self.defs)) =>
            {
                match self.call_site_matrix_call(name, args, *pos)? {
                    Some(value) => Ok(value),
                    None => self.expr(syntax).map(Value::Scalar),
                }
            }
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

    /// A defined matrix, by name; `None` for any other name.
    #[inline(never)]
    pub(crate) fn matrix_name(&mut self, name: &str, pos: usize) -> Result<Option<Matrix>> {
        if self.defs.matrix(name).is_some() && self.defs.is_broken(name) {
            return Err(MathError::at(format!("uses {name}, which has an error"), pos));
        }
        // a Jacobian's variables are this value's inputs too (`T = transpose(J)`, R3b)
        for var in self.defs.matrix_inputs(name) {
            if !self.inputs.contains(var) {
                self.inputs.push(var.clone());
            }
        }
        Ok(self.defs.matrix(name).cloned())
    }

    /// `[[1, 2], [3, 4]]`: a matrix, each entry a number.
    #[inline(never)]
    fn matrix_literal(&mut self, rows: &[Vec<Syntax>]) -> Result<Value> {
        let mut worked = Vec::with_capacity(rows.len());
        for row in rows {
            worked.push(self.all(row).map_err(|e| {
                MathError::new(format!("a matrix's entries are numbers or formulas: {}", e.message))
            })?);
        }
        Matrix::new(worked).map(Value::Matrix)
    }

    /// `A[1, 2]`: an entry of a matrix, a number.
    #[inline(never)]
    fn entry_value(&mut self, matrix: &Syntax, row: usize, column: usize, pos: usize) -> Result<Value> {
        match self.value(matrix)? {
            Value::Matrix(found) => found
                .entry(&label(matrix, "the matrix"), row, column)
                .map(Value::Scalar)
                .map_err(|e| MathError::at(e.message, pos)),
            Value::Shaped(_) | Value::Scalar(_) => Err(MathError::at(
                format!(
                    "{} isn't a matrix, so it has no entries [row, column]: use .x for a coordinate",
                    label(matrix, "this")
                ),
                pos,
            )),
        }
    }

    #[inline(never)]
    fn negation(&mut self, operand: &Syntax) -> Result<Value> {
        match self.value(operand)? {
            Value::Shaped(shaped) => negated(&shaped).map(Value::Shaped),
            Value::Matrix(matrix) => matrix.negated().map(Value::Matrix),
            Value::Scalar(expr) => Ok(Value::Scalar(negated_scalar(expr))),
        }
    }

    /// `left op right`, each a number or a point or vector or matrix: decision 4's table.
    #[inline(never)]
    fn arithmetic(&mut self, op: BinOp, left: &Syntax, right: &Syntax) -> Result<Value> {
        let a = self.value(left)?;
        let b = self.value(right)?;
        fits(op, &a, &b, left, right)?;
        if matches!(a, Value::Matrix(_)) || matches!(b, Value::Matrix(_)) {
            let (l, r) = (name_of(left), name_of(right));
            return combine_matrix(op, a, b, Labels { left: l.as_deref(), right: r.as_deref() });
        }
        combine(op, a, b)
    }

    /// The arguments of a call of the function `name`, at a point of its input by the
    /// table's rule (`f(1, 2)`, or `f(P)` for a point P, spread into its coordinates). A
    /// name that isn't a function (a vector field) is left to `Definitions::call` to say so.
    #[inline(never)]
    pub(crate) fn call_arguments(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Vec<Expr>> {
        let (values, point) = match args {
            [one] if needs_shape(one, self.defs) => {
                let value = self.value(one)?;
                let point = argument(&value, one);
                let values = match value {
                    Value::Shaped(shaped) => shaped.parts().to_vec(),
                    Value::Scalar(expr) => vec![expr],
                    // a function of matrices is called by `of_matrices_call` (R3g); any other
                    // takes no matrix: the table says so below
                    Value::Matrix(_) => Vec::new(),
                };
                (values, point)
            }
            [..] => {
                let values = self.all(args)?;
                let point = Argument::new(None, Type::value(Space::reals(values.len())));
                let point = if values.len() > 1 { point.as_a("point") } else { point };
                (values, point)
            }
        };
        let shown = crate::lang::components::visible_name(name);
        // a component `G(…).x` is called as `Gˣ(…)`: the message is about G
        let typed = if shown == name { self.defs.type_of(name) } else { self.defs.type_of(shown) };
        // a function, and (R3g) one giving a matrix, a named surface or a field
        let checked = self.defs.function_as(name, self.constants).is_some()
            || self.defs.matrix_function(name).is_some()
            || self.defs.vector(name).is_some();
        if let (Some(function), true) = (typed, checked) {
            result_type(TypeRule::Evaluate, &[Argument::new(Some(shown), function), point])
                .map_err(|m| MathError::at(m.to_string(), pos))?;
        }
        Ok(values)
    }
    /// `det(A)`, `inverse(A)`, `transpose(A)`, `rref(A)`, `rank(A)`.
    #[inline(never)]
    fn matrix_function(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Value> {
        let [arg] = args else {
            return Err(MathError::at(
                format!("{name}() takes one matrix, like {name}([[1, 2], [3, 4]])"),
                pos,
            ));
        };
        let value = self.value(arg)?;
        result_type(matrix_rule(name), &[argument(&value, arg)])
            .map_err(|m| MathError::at(m.to_string(), pos))?;
        let Value::Matrix(matrix) = value else {
            unreachable!("the table checked {name}'s operand: a matrix")
        };
        let shown = label(arg, "the matrix");
        // only the words of MATRIX_FUNCTIONS are sent here: `rref` is the last of them
        let worked = if name == "det" {
            matrix.determinant(&shown).map(Value::Scalar)
        } else if name == "rank" {
            matrix.rank().map(Value::Scalar)
        } else if name == "inverse" {
            matrix.inverse(&shown).map(Value::Matrix)
        } else if name == "transpose" {
            matrix.transposed().map(Value::Matrix)
        } else {
            matrix.rref().map(Value::Matrix)
        };
        worked.map_err(|e| MathError::at(e.message, pos))
    }

    /// `diff(R, t)`: the entrywise derivative of a function giving a matrix, as a value
    /// (the open item in derivatives.md: d/dθ of R(θ) : ℝ → ℝ^(2×2)). `t` must be one of
    /// `R`'s own parameters, written out, never guessed: a partial derivative can still
    /// depend on the others, so the result is typed by all of `R`'s parameters, not just `t`.
    #[inline(never)]
    fn matrix_diff_call(&mut self, args: &[Syntax], pos: usize) -> Result<Value> {
        let usage = || {
            MathError::at(
                "diff(R, t) of a function giving a matrix needs R and one of its parameters, t",
                pos,
            )
        };
        let [Syntax::Name { name, .. }, Syntax::Name { name: var, .. }] = args else { return Err(usage()) };
        let Some(name) = matrix_name_of(name, self.defs) else { return Err(usage()) };
        let Some((params, matrix)) = self.defs.matrix_function(name) else {
            unreachable!("matrix_name_of just checked {name} gives a matrix")
        };
        if !params.iter().any(|p| p == var) {
            return Err(MathError::at(
                format!(
                    "diff({name}, {var}) needs {var} to be one of {name}'s parameters ({})",
                    params.join(", ")
                ),
                pos,
            ));
        }
        let derivative = matrix.entrywise_diff(var).map_err(|e| MathError::at(e.message, pos))?;
        for p in params {
            if !self.inputs.contains(p) {
                self.inputs.push(p.clone());
            }
        }
        Ok(Value::Matrix(derivative))
    }

    /// A call: `vector(…)`, a matrix function, a field operation on constants, or an
    /// ordinary function.
    #[inline(never)]
    fn call_value(&mut self, syntax: &Syntax, name: &str, args: &[Syntax], pos: usize) -> Result<Value> {
        if name == "vector" {
            return self.vector_call(args, pos);
        }
        if name == "jacobian" {
            return self.jacobian_call(args, pos);
        }
        if MATRIX_FUNCTIONS.contains(&name) {
            return self.matrix_function(name, args, pos);
        }
        if name == "diff" && is_matrix_diff(args, self.defs) {
            return self.matrix_diff_call(args, pos);
        }
        match FieldOp::from_name(name) {
            Some(op) => {
                let operand = self.operation(op, args, pos)?;
                match operand {
                    Operand::Scalar { expr, .. } => Ok(Value::Scalar(expr)),
                    Operand::Vector { vars, parts } if vars.is_empty() => {
                        Shaped::new(Tag::Vector, parts).map(Value::Shaped)
                    }
                    Operand::Vector { vars, .. } => {
                        let vars = vars.join(", ");
                        Err(MathError::at(
                            format!(
                                "{name}(…) is a field in {vars}: name its variables, g({vars}) = {name}(…)"
                            ),
                            pos,
                        ))
                    }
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
                Value::Scalar(_) | Value::Matrix(_) => Err(usage()),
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
            Value::Matrix(_) => {
                Err(MathError::new("a matrix isn't a vector: use A*v, or A[1, 2] for an entry"))
            }
        }
    }
}

/// What `syntax` is called in a message: its name if it is one, else `fallback`.
fn label(syntax: &Syntax, fallback: &str) -> String {
    name_of(syntax).unwrap_or_else(|| fallback.to_string())
}

/// `syntax`'s name, when it is one: a message names an operand that has a name.
pub(crate) fn name_of(syntax: &Syntax) -> Option<String> {
    match syntax {
        Syntax::Name { name, .. } => Some(crate::lang::components::visible_name(name).to_string()),
        Syntax::Num(_)
        | Syntax::Const(_)
        | Syntax::Neg(_)
        | Syntax::Bin(..)
        | Syntax::Call { .. }
        | Syntax::UserCall { .. }
        | Syntax::Factorial(_)
        | Syntax::Abs(_)
        | Syntax::Tuple(_)
        | Syntax::Matrix(_)
        | Syntax::Entry { .. }
        | Syntax::Guarded(..)
        | Syntax::Piecewise { .. } => None,
    }
}

/// `left op right` when one is a matrix (Step 9d): matrix ± matrix, matrix·matrix, number·
/// matrix, matrix·vector (a vector, a point for a point). Anything else is a message.
#[inline(never)]
fn combine_matrix(op: BinOp, left: Value, right: Value, labels: Labels) -> Result<Value> {
    match (left, right) {
        (Value::Matrix(a), Value::Matrix(b)) => match op {
            BinOp::Add | BinOp::Sub => a.sum(&b, op, labels).map(Value::Matrix),
            BinOp::Mul => a.product(&b, labels).map(Value::Matrix),
            BinOp::Div | BinOp::Pow => Err(MathError::new(format!(
                "{} can't be divided by or raised to a matrix: A*inverse(B) is \"A over B\"",
                labels.left_or("a matrix")
            ))),
        },
        (Value::Matrix(a), Value::Shaped(v)) => match op {
            BinOp::Mul => {
                let parts = a.apply(v.parts(), v.tag().word(), labels)?;
                Shaped::new(v.tag(), parts).map(Value::Shaped)
            }
            BinOp::Add | BinOp::Sub | BinOp::Div | BinOp::Pow => Err(MathError::new(format!(
                "a matrix and a {} go together only as {}*{}",
                v.tag().word(),
                labels.left_or("matrix"),
                labels.right_or(v.tag().word())
            ))),
        },
        (Value::Shaped(v), Value::Matrix(_)) => Err(MathError::new(match op {
            BinOp::Mul => format!(
                "a {} times a matrix isn't defined: a matrix goes first, {}*{}",
                v.tag().word(),
                labels.right_or("matrix"),
                labels.left_or(v.tag().word())
            ),
            BinOp::Add | BinOp::Sub | BinOp::Div | BinOp::Pow => format!(
                "a matrix and a {} go together only as {}*{}",
                v.tag().word(),
                labels.right_or("matrix"),
                labels.left_or(v.tag().word())
            ),
        })),
        (Value::Matrix(a), Value::Scalar(k)) => match op {
            BinOp::Mul | BinOp::Div => a.scaled(&k, op).map(Value::Matrix),
            BinOp::Add | BinOp::Sub => {
                Err(MathError::new("a number can't be added to or taken from a matrix"))
            }
            BinOp::Pow => a.power(&k, labels).map(Value::Matrix),
        },
        (Value::Scalar(k), Value::Matrix(b)) => match op {
            BinOp::Mul => b.scaled_by(&k).map(Value::Matrix),
            BinOp::Add | BinOp::Sub => {
                Err(MathError::new("a number can't be added to or taken from a matrix"))
            }
            BinOp::Div | BinOp::Pow => {
                Err(MathError::new("a number can't be divided by or raised to a matrix: use inverse(A)"))
            }
        },
        (a @ (Value::Scalar(_) | Value::Shaped(_)), b @ (Value::Scalar(_) | Value::Shaped(_))) => {
            combine(op, a, b)
        }
    }
}

/// `left op right` as numbers and points and vectors (decision 4).
#[inline(never)]
fn combine(op: BinOp, left: Value, right: Value) -> Result<Value> {
    let word = |s: &Shaped| s.tag().word();
    match (left, right) {
        (Value::Matrix(_), _) | (_, Value::Matrix(_)) => {
            unreachable!("combine_matrix handles every pair with a matrix in it")
        }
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

/// Whether `a op b` fits, by the one table's rule (R3b): `+` a sum, `-` a difference, `*` and
/// dividing by a number a product. Two numbers always fit; dividing by or raising to a
/// shaped value isn't a rule on shapes (`combine` says what to write instead). Out of the
/// recursive frame of `value`.
#[inline(never)]
fn fits(op: BinOp, a: &Value, b: &Value, left: &Syntax, right: &Syntax) -> Result<()> {
    if let (Value::Scalar(_), Value::Scalar(_)) = (a, b) {
        return Ok(());
    }
    let rule = match (op, b) {
        (BinOp::Add, _) => TypeRule::Sum,
        (BinOp::Sub, _) => TypeRule::Difference,
        (BinOp::Mul, _) | (BinOp::Div, Value::Scalar(_)) => TypeRule::Product,
        (BinOp::Div, Value::Shaped(_) | Value::Matrix(_)) | (BinOp::Pow, _) => return Ok(()),
    };
    // a point in the plane is the one at z = 0 in space (decision 6): sums pad it
    let longest = [a, b]
        .iter()
        .filter_map(|v| match v {
            Value::Shaped(shaped) => Some(shaped.dimension()),
            Value::Scalar(_) | Value::Matrix(_) => None,
        })
        .max();
    let arg = |value: &Value, syntax: &Syntax| {
        let mut arg = argument(value, syntax);
        if let (Value::Shaped(_), Some(n), false) = (value, longest, rule == TypeRule::Product) {
            arg.ty = Type::value(Space::reals(n).over(arg.ty.output().set));
        }
        arg
    };
    let args = [arg(a, left), arg(b, right)];
    result_type(rule, &args)?;
    Ok(())
}

/// `value`, written as `syntax`, as an operand of a rule: its type, its name, and its word
/// ("point" for a point).
fn argument(value: &Value, syntax: &Syntax) -> Argument {
    match value {
        Value::Scalar(_) => Argument::new(name_of(syntax).as_deref(), Type::value(Space::REAL)),
        Value::Shaped(shaped) => {
            Argument::new(name_of(syntax).as_deref(), shaped.ty()).as_a(shaped.tag().word())
        }
        Value::Matrix(matrix) => Argument::new(name_of(syntax).as_deref(), matrix.ty(0)),
    }
}

/// The rule of a matrix function, one of `MATRIX_FUNCTIONS`.
fn matrix_rule(name: &str) -> TypeRule {
    match name {
        "det" => TypeRule::Det,
        "rank" => TypeRule::Rank,
        "inverse" => TypeRule::Inverse,
        "transpose" => TypeRule::Transpose,
        "rref" => TypeRule::Rref,
        other => unreachable!("only MATRIX_FUNCTIONS' words are matrix functions, not {other}"),
    }
}
