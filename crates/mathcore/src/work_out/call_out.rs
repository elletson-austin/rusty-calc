//! Calls of the shaped functions (R3g, docs/design/r3-typed-results.md): a function giving
//! a matrix, a named surface, and a function of matrices.
//!
//! ```text
//! R(theta) = [[cos(theta), -sin(theta)], …]   R(pi/4)       a matrix (its entries at pi/4)
//! S(u, v) = (cos(u), sin(u), v)               S(1, 2)       a point on the surface
//! f(A) = det(A)                               f([[1, 2], [3, 4]])   a number
//! ```
//!
//! A function of matrices takes each matrix's size from its call: the body is worked out
//! with each matrix parameter defined, for this call only, as a matrix of hidden names, one
//! per entry (`entry_name`), so the body is a formula in numbers (`Expr` never holds a
//! matrix); then the call's entries are put in for those names, all at once.

use std::collections::{BTreeMap, BTreeSet};

use super::shape_out::{MATRIX_FUNCTIONS, Value, parse_value};
use super::{WorkOut, parse_keeping, read_text};
use crate::cas::calculus::substitute_all;
use crate::definitions::set::{Definitions, Gives, Input, MatrixParameters, Resolved, occurrences};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_DEPTH, MAX_SIZE, depth, free_vars, size};
use crate::lang::syntax::{MAX_MATRIX, Syntax, SyntaxCondition};
use crate::matrix::value::Matrix;
use crate::vectors::shaped::{Shaped, Tag};

/// The letters that name an entry's row and column in its hidden name: one per index up to
/// `MAX_MATRIX`.
const INDEX_LETTERS: [char; MAX_MATRIX] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];

/// The modifier letter between a matrix parameter's name and its entry's row and column.
const ENTRY_MARK: char = 'ᵐ';

/// The hidden name of entry (`row`, `column`) (from 0) of the matrix parameter `param`:
/// `Aᵐab` for A's first row, second column. Letters only, so it is a variable's name.
fn entry_name(param: &str, row: usize, column: usize) -> String {
    format!("{param}{ENTRY_MARK}{}{}", INDEX_LETTERS[row], INDEX_LETTERS[column])
}

/// The n × n matrix of `param`'s hidden entry names.
fn named_entries(param: &str, n: usize) -> Result<Matrix> {
    let rows = (0..n).map(|row| (0..n).map(|column| Expr::var(&entry_name(param, row, column))).collect());
    Matrix::new(rows.collect())
}

/// `defs` with each matrix parameter in `sizes` defined as the matrix of its hidden entry
/// names, of its size: what a body of a function of matrices is worked out against.
fn with_matrix_parameters(defs: &Definitions, sizes: &BTreeMap<String, usize>) -> Result<Definitions> {
    let mut local = defs.clone();
    for (param, &n) in sizes {
        local.add(param, Resolved::Matrix { matrix: named_entries(param, n)?, inputs: Vec::new() });
    }
    Ok(local)
}

/// The parameters of `name(params) = body` that the body uses as matrices: an entry of it
/// (`A[1, 2]`) or a matrix word of it (`det(A)`), each with the largest row or column of
/// it the body takes (so its trial size fits). Empty for an ordinary function.
pub(crate) fn matrix_parameters(
    body: &str,
    params: &[String],
    defs: &Definitions,
) -> Result<BTreeMap<String, usize>> {
    let names: BTreeSet<String> = params.iter().cloned().collect();
    let syntax = read_text(body, defs, &names)?;
    let mut found = BTreeMap::new();
    matrix_uses(&syntax, &names, &mut found);
    Ok(found)
}

/// Adds to `found` each of `params` that `syntax` uses as a matrix, with the largest index
/// taken of it (`matrix_parameters`). Recursion over the tree as read: its depth is bounded
/// by the reader.
fn matrix_uses(syntax: &Syntax, params: &BTreeSet<String>, found: &mut BTreeMap<String, usize>) {
    let param = |s: &Syntax| match s {
        Syntax::Name { name, .. } if params.contains(name) => Some(name.clone()),
        Syntax::Name { .. }
        | Syntax::Num(_)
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
    };
    // what this node marks, then its children
    match syntax {
        Syntax::Call { name, args, .. } if MATRIX_FUNCTIONS.contains(&name.as_str()) => {
            if let [one] = args.as_slice()
                && let Some(p) = param(one)
            {
                found.entry(p).or_insert(2);
            }
        }
        Syntax::Entry { matrix, row, column, .. } => {
            if let Some(p) = param(matrix) {
                let largest = found.entry(p).or_insert(2);
                *largest = (*largest).max(*row).max(*column);
            }
        }
        Syntax::Num(_)
        | Syntax::Const(_)
        | Syntax::Name { .. }
        | Syntax::Neg(_)
        | Syntax::Bin(..)
        | Syntax::Call { .. }
        | Syntax::UserCall { .. }
        | Syntax::Factorial(_)
        | Syntax::Abs(_)
        | Syntax::Tuple(_)
        | Syntax::Matrix(_)
        | Syntax::Guarded(..)
        | Syntax::Piecewise { .. } => {}
    }
    let mut children: Vec<&Syntax> = Vec::new();
    let mut conditions: Vec<&SyntaxCondition> = Vec::new();
    match syntax {
        Syntax::Num(_) | Syntax::Const(_) | Syntax::Name { .. } => {}
        Syntax::Neg(a) | Syntax::Factorial(a) | Syntax::Abs(a) => children.push(a),
        Syntax::Bin(_, a, b) => children.extend([a.as_ref(), b.as_ref()]),
        Syntax::Call { args, .. } | Syntax::UserCall { args, .. } | Syntax::Tuple(args) => {
            children.extend(args)
        }
        Syntax::Matrix(rows) => children.extend(rows.iter().flatten()),
        Syntax::Entry { matrix, .. } => children.push(matrix),
        Syntax::Guarded(value, written) => {
            children.push(value);
            conditions.extend(written);
        }
        Syntax::Piecewise { pieces, otherwise } => {
            for (condition, value) in pieces {
                conditions.push(condition);
                children.push(value);
            }
            children.extend(otherwise.as_deref());
        }
    }
    for child in children {
        matrix_uses(child, params, found);
    }
    for condition in conditions {
        condition_uses(condition, params, found);
    }
}

/// `matrix_uses` inside a condition.
fn condition_uses(
    condition: &SyntaxCondition,
    params: &BTreeSet<String>,
    found: &mut BTreeMap<String, usize>,
) {
    match condition {
        SyntaxCondition::NotEqual(a, b) => {
            matrix_uses(a, params, found);
            matrix_uses(b, params, found);
        }
        SyntaxCondition::Defined(a) | SyntaxCondition::Integer(a) | SyntaxCondition::NotInteger(a) => {
            matrix_uses(a, params, found)
        }
        SyntaxCondition::Compare { sides, .. } => sides.iter().for_each(|s| matrix_uses(s, params, found)),
    }
}

/// `name(params) = body` as a function of matrices, when the body uses some parameters as
/// matrices (`matrix_parameters`): each parameter's kind. Checked once here by working the
/// body out at a trial size (2, or the largest entry it takes), which must give a number,
/// or a square matrix the size of its matrices (all one size), in the parameters alone.
/// `None` for an ordinary function.
pub(crate) fn of_matrices_parameters(
    name: &str,
    body: &str,
    params: &[String],
    defs: &Definitions,
) -> Result<Option<(MatrixParameters, Gives)>> {
    // only a body with an entry or a matrix word can use a parameter as a matrix: the
    // others aren't read twice
    if !body.contains('[') && !MATRIX_FUNCTIONS.iter().any(|word| body.contains(word)) {
        return Ok(None);
    }
    let sizes = matrix_parameters(body, params, defs)?;
    if sizes.is_empty() {
        return Ok(None);
    }
    // the reader takes entries up to MAX_MATRIX only, so every size here names its entries
    let local = with_matrix_parameters(defs, &sizes)?;
    let numbers: BTreeSet<String> = params.iter().filter(|p| !sizes.contains_key(*p)).cloned().collect();
    let one_size = sizes.values().next().copied().filter(|n| sizes.values().all(|m| m == n));
    let refused = || {
        MathError::new(format!(
            "{name}(…) of a matrix gives a number or a square matrix its size so far (det(A), transpose(A)*A), not a point or another matrix"
        ))
    };
    let (worked, gives): (Vec<Expr>, Gives) = match parse_value(body, &local, &numbers)? {
        Value::Scalar(expr) => (vec![expr], Gives::Number),
        Value::Matrix(matrix)
            if one_size.is_some_and(|n| matrix.row_count() == n && matrix.column_count() == n) =>
        {
            (matrix.rows().iter().flatten().cloned().collect(), Gives::SquareMatrix)
        }
        Value::Shaped(_) | Value::Matrix(_) => return Err(refused()),
    };
    let hidden: BTreeSet<String> = sizes
        .iter()
        .flat_map(|(param, &n)| (0..n).flat_map(move |r| (0..n).map(move |c| entry_name(param, r, c))))
        .collect();
    let stray: BTreeSet<String> = worked
        .iter()
        .flat_map(free_vars)
        .filter(|v| !defs.may_use(v, &numbers) && !hidden.contains(v))
        .collect();
    if !stray.is_empty() {
        return Err(MathError::new(format!(
            "unknown variable(s) {}: a function uses only its parameters",
            stray.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
    let kinds = params
        .iter()
        .map(|p| (p.clone(), if sizes.contains_key(p) { Input::SquareMatrix } else { Input::Number }))
        .collect();
    Ok(Some((kinds, gives)))
}

impl WorkOut<'_> {
    /// `f(…)` of a function of matrices (R3g): each matrix argument's size given to its
    /// parameter, the body worked out for those sizes, then the arguments put in for the
    /// parameters and the entries' hidden names, all at once (so a variable in an argument
    /// is never taken for a parameter).
    #[inline(never)]
    pub(crate) fn of_matrices_call(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Expr> {
        let (body, local, numbers, values) = self.of_matrices_setup(name, args, pos)?;
        let worked = parse_keeping(&body, &local, &numbers, self.constants)
            .map_err(|e| MathError::at(format!("In {name}(…): {}", e.message), pos))?;
        self.put_in(name, &worked, &values, pos)
    }

    /// `g(…)` of a function of matrices giving a square matrix (`g(A) = transpose(A)*A`):
    /// as `of_matrices_call`, each entry of the matrix the body works out to.
    #[inline(never)]
    pub(crate) fn of_matrices_matrix_call(
        &mut self,
        name: &str,
        args: &[Syntax],
        pos: usize,
    ) -> Result<Value> {
        let (body, local, numbers, values) = self.of_matrices_setup(name, args, pos)?;
        let in_body = |e: MathError| MathError::at(format!("In {name}(…): {}", e.message), pos);
        let syntax = read_text(&body, &local, &numbers).map_err(in_body)?;
        let mut work = WorkOut {
            defs: &local,
            constants: self.constants,
            inlined: 0,
            inputs: Vec::new(),
            axes: None,
            params: Vec::new(),
        };
        let Value::Matrix(matrix) = work.value(&syntax).map_err(in_body)? else {
            return Err(MathError::at(
                format!("In {name}(…): it gives a square matrix, and this isn't one"),
                pos,
            ));
        };
        let mut rows = Vec::with_capacity(matrix.row_count());
        for row in matrix.rows() {
            let mut worked = Vec::with_capacity(row.len());
            for entry in row {
                worked.push(self.put_in(name, entry, &values, pos)?);
            }
            rows.push(worked);
        }
        Matrix::new(rows).map(Value::Matrix)
    }

    /// `g(…)` of an ordinary function (`g(A) = A*A`) with a square matrix among its
    /// arguments (R3g: a matrix's shape comes from the call site): its body worked out again
    /// with each such parameter that matrix, at its size, so `g([[1, 2], [3, 4]])` is
    /// `[[7, 10], [15, 22]]`; a body that doesn't work for a matrix says why (`In g(…): …`).
    /// `None` with no matrix argument (or a point or vector among them): the usual call.
    #[inline(never)]
    pub(crate) fn call_site_matrix_call(
        &mut self,
        name: &str,
        args: &[Syntax],
        pos: usize,
    ) -> Result<Option<Value>> {
        let (params, body) = self.defs.function_body(name).expect("the caller checked it has a body");
        let (params, body) = (params.to_vec(), body.to_string());
        if args.len() != params.len() {
            return Ok(None);
        }
        let mut arguments = Vec::with_capacity(args.len());
        for arg in args {
            arguments.push(self.value(arg)?);
        }
        let usual = arguments.iter().any(|v| matches!(v, Value::Shaped(_)))
            || !arguments.iter().any(|v| matches!(v, Value::Matrix(_)));
        if usual {
            return Ok(None);
        }
        let mut values: BTreeMap<String, Expr> = BTreeMap::new();
        let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
        for (argument, param) in arguments.into_iter().zip(&params) {
            match argument {
                Value::Scalar(expr) => {
                    values.insert(param.clone(), expr);
                }
                Value::Matrix(matrix) if matrix.row_count() == matrix.column_count() => {
                    for (r, row) in matrix.rows().iter().enumerate() {
                        for (c, entry) in row.iter().enumerate() {
                            values.insert(entry_name(param, r, c), entry.clone());
                        }
                    }
                    sizes.insert(param.clone(), matrix.row_count());
                }
                Value::Matrix(matrix) => {
                    let ty = matrix.ty(0);
                    let message = format!(
                        "{name}(…) takes a number or a square matrix for {param}; the argument is {ty}"
                    );
                    return Err(MathError::at(message, pos));
                }
                Value::Shaped(_) => unreachable!("a point or vector argument took the usual call above"),
            }
        }
        let local = with_matrix_parameters(self.defs, &sizes)?;
        let numbers: BTreeSet<String> = params.iter().filter(|p| !sizes.contains_key(*p)).cloned().collect();
        let in_body = |e: MathError| MathError::at(format!("In {name}(…): {}", e.message), pos);
        let read = read_text(&body, &local, &numbers).map_err(in_body)?;
        let mut work = WorkOut {
            defs: &local,
            constants: self.constants,
            inlined: 0,
            inputs: Vec::new(),
            axes: None,
            params: Vec::new(),
        };
        let value = match work.value(&read).map_err(in_body)? {
            Value::Scalar(expr) => self.put_in(name, &expr, &values, pos).map(Value::Scalar),
            Value::Matrix(matrix) => {
                let mut rows = Vec::with_capacity(matrix.row_count());
                for row in matrix.rows() {
                    let mut worked = Vec::with_capacity(row.len());
                    for entry in row {
                        worked.push(self.put_in(name, entry, &values, pos)?);
                    }
                    rows.push(worked);
                }
                Matrix::new(rows).map(Value::Matrix)
            }
            Value::Shaped(shaped) => {
                let mut parts = Vec::with_capacity(shaped.parts().len());
                for part in shaped.parts() {
                    parts.push(self.put_in(name, part, &values, pos)?);
                }
                Shaped::new(shaped.tag(), parts).map(Value::Shaped)
            }
        };
        value.map(Some)
    }

    /// What a call of a function of matrices needs: its body, the definitions with its
    /// matrices' entries named at the call's sizes, its number parameters, and the values
    /// to put in (the numbers', and each entry's for its hidden name).
    #[allow(clippy::type_complexity)] // four plain values, used once each by the two calls
    fn of_matrices_setup(
        &mut self,
        name: &str,
        args: &[Syntax],
        pos: usize,
    ) -> Result<(String, Definitions, BTreeSet<String>, BTreeMap<String, Expr>)> {
        let (params, body) =
            self.defs.of_matrices(name).expect("the caller checked it is a function of matrices");
        let (params, body) = (params.to_vec(), body.to_string());
        if args.len() != params.len() {
            let message = format!("{name}() takes {} argument(s), not {}", params.len(), args.len());
            return Err(MathError::at(message, pos));
        }
        let mut values: BTreeMap<String, Expr> = BTreeMap::new();
        let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
        for (arg, (param, input)) in args.iter().zip(&params) {
            match input {
                Input::Number => {
                    values.insert(param.clone(), self.expr(arg)?);
                }
                Input::SquareMatrix => {
                    let matrix = match self.value(arg)? {
                        Value::Matrix(matrix) if matrix.row_count() == matrix.column_count() => matrix,
                        other => {
                            let ty = match &other {
                                Value::Scalar(_) => "ℝ".to_string(),
                                Value::Shaped(shaped) => shaped.ty().to_string(),
                                Value::Matrix(matrix) => matrix.ty(0).to_string(),
                            };
                            let message = format!(
                                "{name}(…) needs a square matrix ℝ^(n×n) for {param}; the argument is {ty}"
                            );
                            return Err(MathError::at(message, pos));
                        }
                    };
                    let n = matrix.row_count();
                    for (r, row) in matrix.rows().iter().enumerate() {
                        for (c, entry) in row.iter().enumerate() {
                            values.insert(entry_name(param, r, c), entry.clone());
                        }
                    }
                    sizes.insert(param.clone(), n);
                }
            }
        }
        let local = with_matrix_parameters(self.defs, &sizes)?;
        let numbers: BTreeSet<String> =
            params.iter().filter(|(_, input)| *input == Input::Number).map(|(p, _)| p.clone()).collect();
        Ok((body, local, numbers, values))
    }

    /// `R(…)` of a function giving a matrix (R3g): its matrix with the arguments put in.
    #[inline(never)]
    pub(crate) fn matrix_function_call(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Value> {
        let values = self.call_arguments(name, args, pos)?;
        let (params, matrix) =
            self.defs.matrix_function(name).expect("the caller checked it is a function giving a matrix");
        let values = arguments_for(name, params, values, pos)?;
        let mut rows = Vec::with_capacity(matrix.row_count());
        for row in matrix.rows() {
            let mut worked = Vec::with_capacity(row.len());
            for entry in row {
                worked.push(self.put_in(name, entry, &values, pos)?);
            }
            rows.push(worked);
        }
        Matrix::new(rows).map(Value::Matrix)
    }

    /// `S(…)` of a named surface (R3g): the point on it at the arguments; `F(…)` of a vector
    /// field, its value there, a vector (as many components as parameters).
    #[inline(never)]
    pub(crate) fn vector_function_call(&mut self, name: &str, args: &[Syntax], pos: usize) -> Result<Value> {
        let values = self.call_arguments(name, args, pos)?;
        let (params, parts) = self.defs.vector(name).expect("the caller checked it gives a vector");
        let tag = if params.len() == parts.len() { Tag::Vector } else { Tag::Point };
        let parts: Vec<Expr> = parts.into_iter().cloned().collect();
        let values = arguments_for(name, params, values, pos)?;
        let mut point = Vec::with_capacity(parts.len());
        for part in &parts {
            point.push(self.put_in(name, part, &values, pos)?);
        }
        Shaped::new(tag, point).map(Value::Shaped)
    }

    /// `body` with `values` put in, refused before it's built if it would be too large, and
    /// counted towards the calls' total (`inlined`), as `Definitions::call` does.
    fn put_in(
        &mut self,
        name: &str,
        body: &Expr,
        values: &BTreeMap<String, Expr>,
        pos: usize,
    ) -> Result<Expr> {
        let grown: usize =
            values.iter().map(|(p, value)| occurrences(body, p).saturating_mul(size(value))).sum();
        if size(body).saturating_add(grown) > MAX_SIZE {
            let message = format!("{name}(...) is too large written out (more than {MAX_SIZE} nodes)");
            return Err(MathError::at(message, pos));
        }
        let result = substitute_all(body, values)?;
        if depth(&result) > MAX_DEPTH {
            let message =
                format!("{name}(...) is nested too deeply written out (more than {MAX_DEPTH} levels)");
            return Err(MathError::at(message, pos));
        }
        self.inlined = self.inlined.saturating_add(size(&result));
        if self.inlined > MAX_SIZE {
            let message = format!("Too much to write out: the calls add up to more than {MAX_SIZE} nodes");
            return Err(MathError::at(message, pos));
        }
        Ok(result)
    }
}

/// The call's `values` by `params`, or the count's message, as `Definitions::call` says it.
fn arguments_for(
    name: &str,
    params: &[String],
    values: Vec<Expr>,
    pos: usize,
) -> Result<BTreeMap<String, Expr>> {
    if values.len() != params.len() {
        let message = format!("{name}() takes {} argument(s), not {}", params.len(), values.len());
        return Err(MathError::at(message, pos));
    }
    Ok(params.iter().cloned().zip(values).collect())
}
