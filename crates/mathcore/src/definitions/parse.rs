//! Definitions: named constants (`a = 2`, `k = 2*pi`) and functions (`f(x) = x^2 + a`).
//!
//! Definitions are inlined while parsing, so nothing after the parser (the compiler,
//! `diff`, contours) ever sees one: a constant becomes its value, and a call `f(2y)`
//! becomes f's body with `2y` put in for its parameter. `diff(f(x, y), x)` works because
//! `f` is already written out.
//!
//! One reading keeps constants' names: `parse_naming_constants`, for the GPU's text, which
//! reads constants as inputs so a slider's drag doesn't change it (G4,
//! docs/design/gpu-compute.md). So each function's body is kept twice, with its constants'
//! values and with their names.
//!
//! ```text
//! [Definition] (what was typed) ──Definitions::new──▶ Definitions (resolved, in order)
//! text + Definitions ──parse_with──▶ Expr (only axes, parameters, bound variables)
//! text + Definitions ──parse_naming_constants──▶ Expr (also the constants' names)
//! ```
//!
//! Rules:
//! - Names are ASCII letters, case-sensitive. A defined name can't be x, y, z, t, or a
//!   built-in name (`sin`, `pi`, `diff`, ...). Multi-letter names are read as one word by
//!   longest match: with `rho` defined, `rhox` is `rho*x`.
//! - A constant can't use variables; a function's body uses only its parameters and
//!   other definitions. A parameter can't be a defined name (no shadowing).
//! - The order definitions were typed in doesn't matter; a cycle is an error naming it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::plot::axis::Axis;

use crate::definitions::grid;
use crate::definitions::set::{Constants, Definitions, Resolved};
use crate::lang::components::{
    component_name, operation_operand, rewrite_values, split_tuple, vector_operation, visible_name,
};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, free_vars};
use crate::lang::greek::{greek_name, spell_greek};
use crate::lang::number::Number;
use crate::numeric::bounded::Known;
use crate::work_out::grid_out::{grid_value, values_on_grid};

use crate::lang::tokenizer::{Tok, UNIT_VECTORS, function_names, tokenize_with};
use crate::work_out::call_out::of_matrices_parameters;
use crate::work_out::shape_out::{Value, constant, constant_matrix, parse_value, parse_value_and_inputs};
use crate::work_out::{parse, parse_body, parse_keeping, vector_operation_parts};

mod hold;

/// A definition worked out, and the errors of the constants it defines.
pub(crate) struct Resolution {
    pub(crate) value: Resolved,
    pub(crate) known: Vec<(String, Known)>,
}

impl From<Resolved> for Resolution {
    fn from(value: Resolved) -> Resolution {
        Resolution { value, known: Vec::new() }
    }
}

/// The most definitions at once. Every name is tried at every letter while tokenizing,
/// so this keeps tokenizing fast.
pub const MAX_DEFINITIONS: usize = 200;

/// Names that are variables, never definitions: the axes and the parameter `t`.
pub const VARIABLE_NAMES: [&str; 4] = ["x", "y", "z", "t"];

/// A definition as typed: `name = body` or `name(params) = body`. The body is kept as
/// text and parsed against the other definitions when they're resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    name: String,
    params: Vec<String>,
    body: String,
}

impl Definition {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Empty for a constant.
    #[must_use]
    pub fn params(&self) -> &[String] {
        &self.params
    }

    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    #[must_use]
    pub fn is_function(&self) -> bool {
        !self.params.is_empty()
    }

    /// The value of a constant whose body is a plain number (`a = 2.5`): one that can have a
    /// slider. `None` for a function, or a body like `2*pi`.
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        let value: f64 = self.body.trim().parse().ok()?;
        (self.params.is_empty() && value.is_finite()).then_some(value)
    }

    /// The parts of a constant whose body is a complex number written out (`c = -0.8 +
    /// 0.156i`, `c = 2i`, `c = 1 + 0i`): one that has a Re and an Im slider. `None` for a
    /// plain real number, a function, or a body like `e^(i*pi)`.
    #[must_use]
    pub fn complex_number(&self) -> Option<[Number; 2]> {
        let written = |c: char| c.is_ascii_digit() || " .+-*ie".contains(c);
        if !self.params.is_empty() || !self.body.chars().all(written) {
            return None;
        }
        let i = Expr::Const(Constant::I);
        let imaginary = |e: &Expr| {
            if let Expr::Bin(BinOp::Mul, a, b) = e
                && let Expr::Num(n) = &**a
                && **b == i
            {
                return Some(n.clone());
            }
            if let Expr::Neg(a) = e
                && **a == i
            {
                return Some(Number::int(-1));
            }
            (*e == i).then(|| Number::int(1))
        };
        let body = parse(&self.body).ok()?;
        let parts = if let Expr::Bin(op @ (BinOp::Add | BinOp::Sub), a, b) = &body {
            let (Expr::Num(re), im) = (&**a, imaginary(b)?) else { return None };
            [re.clone(), if *op == BinOp::Sub { -im } else { im }]
        } else {
            [Number::int(0), imaginary(&body)?]
        };
        parts.iter().all(|n| n.to_f64().is_finite()).then_some(parts)
    }

    /// The component texts of a vector field's body: a function whose body is one tuple,
    /// `F(x, y, z) = (x, y, z)` (Step 9a, docs/design/vectors.md). Whether it's a valid field
    /// is for resolving to say.
    #[must_use]
    pub fn vector_parts(&self) -> Option<Vec<&str>> {
        if self.params.is_empty() {
            return None;
        }
        let (parts, rest) = split_tuple(&self.body)?;
        (rest.is_empty() && parts.len() > 1).then_some(parts)
    }

    /// How many components this definition's vector field has: a tuple's, or those of a body
    /// that is one operation giving a vector (Step 9b): `curl(F)` and `cross(F, G)` in
    /// three parameters, `grad(f)` and `nabla f` in two or three.
    #[must_use]
    pub fn vector_length(&self) -> Option<usize> {
        if let Some(parts) = self.vector_parts() {
            return Some(parts.len());
        }
        let k = self.params.len();
        match vector_operation(&self.body)? {
            "grad" => (2..=3).contains(&k).then_some(k),
            _curl_or_cross => (k == 3).then_some(3),
        }
    }

    /// The names in `defined` this definition's body refers to.
    #[must_use]
    pub fn references(&self, defined: &[Definition]) -> BTreeSet<String> {
        let (variables, functions) = name_sets(defined, &self.params);
        let vectors = vector_lengths(defined);
        // before resolving, which constants are points isn't known: any may be, so `a.x` is
        // read as a coordinate of `a` (a use of `a`, and an error if `a` is a number)
        let points: BTreeMap<String, usize> =
            defined.iter().filter(|d| !d.is_function()).map(|d| (d.name.clone(), 3)).collect();
        // a grid's corners and count, without the word `grid`, which isn't math
        let body = grid::arguments(&self.body).unwrap_or(&self.body);
        let Ok(body) = rewrite_values(body, &vectors, &points, &functions) else {
            return BTreeSet::new();
        };
        let Ok(tokens) = tokenize_with(&body, &variables, &functions) else { return BTreeSet::new() };
        tokens
            .into_iter()
            .filter_map(|token| match token.tok {
                Tok::Variable(name) => {
                    let name = visible_name(&name).to_string();
                    (!self.params.contains(&name) && variables.contains(&name)).then_some(name)
                }
                Tok::UserFunction(name) => Some(visible_name(&name).to_string()),
                _ => None,
            })
            .collect()
    }
}

/// Each vector field among `defined`, and how many components it has.
fn vector_lengths(defined: &[Definition]) -> BTreeMap<String, usize> {
    defined.iter().filter_map(|d| Some((d.name.clone(), d.vector_length()?))).collect()
}

/// `a = 2` or `f(x, y) = x*y`: the text that reads back to the same definition.
impl fmt::Display for Definition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.params.is_empty() {
            write!(f, "{} = {}", self.name, self.body)
        } else {
            write!(f, "{}({}) = {}", self.name, self.params.join(", "), self.body)
        }
    }
}

/// Is this line a definition rather than a plot? It is when it has an `=` whose left side
/// starts with a letter and isn't an axis: `a = 2` and `f(x) = x^2` are definitions;
/// `y = x^2`, `x^2` and `2 = x` aren't.
#[must_use]
pub fn is_definition(text: &str) -> bool {
    match text.split_once('=') {
        Some((lhs, _)) => {
            let lhs = lhs.trim();
            lhs.starts_with(|c: char| c.is_ascii_alphabetic() || greek_name(c).is_some())
                && Axis::from_name(lhs).is_none()
        }
        None => false,
    }
}

/// Reads `name = body` or `name(p, q) = body`. Only the shape and the names are checked
/// here; the body is checked when the definitions are resolved.
pub fn parse_definition(text: &str) -> Result<Definition> {
    let text = text.trim();
    let (lhs, body) = text.split_once('=').ok_or_else(|| MathError::new("A definition needs '='"))?;
    // a Greek letter typed as a character is its spelled name (`θ = 2` defines `theta`)
    let spelled = spell_greek(lhs);
    let lhs = spelled.as_str();
    if body.contains('=') {
        return Err(MathError::new("A definition can have only one '='"));
    }
    let body = body.trim();
    let (name, params) = match lhs.trim().split_once('(') {
        None => (lhs.trim(), Vec::new()),
        Some((name, rest)) => {
            let inside = rest
                .trim_end()
                .strip_suffix(')')
                .ok_or_else(|| MathError::new("A function's parameters are written f(x, y)"))?;
            let params: Vec<String> = inside.split(',').map(|p| p.trim().to_string()).collect();
            (name.trim(), params)
        }
    };
    check_name(name)?;
    if VARIABLE_NAMES.contains(&name) {
        return Err(MathError::new(format!("'{name}' is a variable, so it can't be defined")));
    }
    for (i, param) in params.iter().enumerate() {
        if param.is_empty() {
            return Err(MathError::new(format!("{name}() is missing a parameter name")));
        }
        check_name(param)?;
        if params[..i].contains(param) {
            return Err(MathError::new(format!("{name}() has the parameter {param} twice")));
        }
    }
    if body.is_empty() {
        return Err(MathError::new(format!("Nothing after '=' to define {name} as")));
    }
    Ok(Definition { name: name.to_string(), params, body: body.to_string() })
}

/// Letters only, and not a built-in name.
fn check_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(MathError::new("A definition needs a name before '='"));
    }
    if !name.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(MathError::new(format!("Names are letters only, not '{name}'")));
    }
    let builtin =
        function_names().chain(Constant::ALL.map(Constant::name)).chain(UNIT_VECTORS).any(|n| n == name);
    if builtin {
        return Err(MathError::new(format!("'{name}' is a built-in name")));
    }
    Ok(())
}

/// What's wrong with one definition, from `Definitions::resolve_each`.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// The name was already defined, by the definition at index `first`.
    Duplicate { name: String, first: usize },
    /// This parameter is also a defined name (no shadowing).
    ParameterIsDefined(String),
    /// Part of a cycle, written from this definition round to it again: `a → b → a`.
    Circular(Vec<String>),
    /// Uses the definitions at these indices, which have problems of their own.
    UsesBroken(Vec<usize>),
    /// The body doesn't work out.
    Invalid(MathError),
    /// Past `MAX_DEFINITIONS`.
    TooMany,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Duplicate { name, .. } => write!(f, "{name} is already defined"),
            Problem::ParameterIsDefined(param) => {
                write!(f, "{param} can't be both a definition and a parameter")
            }
            Problem::Circular(path) => write!(f, "Circular definition: {}", path.join(" → ")),
            Problem::UsesBroken(_) => write!(f, "uses a definition that has an error"),
            Problem::Invalid(e) => write!(f, "{e}"),
            Problem::TooMany => write!(f, "At most {MAX_DEFINITIONS} definitions"),
        }
    }
}

impl Definitions {
    /// Resolves `defs`, in any order. Fails on duplicates, a parameter that's also a
    /// defined name, a cycle ("Circular definition: a → b → a"), or a body that doesn't
    /// work out (named: "In b: ...").
    pub fn new(defs: &[Definition]) -> Result<Definitions> {
        if defs.len() > MAX_DEFINITIONS {
            return Err(MathError::new(format!("At most {MAX_DEFINITIONS} definitions")));
        }
        // values.md, decision 10, as in `resolve_each`
        let inherited = inheriting_parameters(defs);
        let defs = &inherited[..];
        let mut by_name: BTreeMap<&str, &Definition> = BTreeMap::new();
        for def in defs {
            if by_name.insert(&def.name, def).is_some() {
                return Err(MathError::new(format!("{} is defined twice", def.name)));
            }
        }
        for def in defs {
            if let Some(param) = def.params.iter().find(|p| by_name.contains_key(p.as_str())) {
                return Err(MathError::new(format!(
                    "{param} can't be both a definition and a parameter of {}",
                    def.name
                )));
            }
        }

        let uses: BTreeMap<&str, BTreeSet<String>> =
            by_name.iter().map(|(name, def)| (*name, def.references(defs))).collect();
        let order = dependency_order(&uses)?;

        let mut resolved = Definitions::default();
        for name in &order {
            let def = by_name[name.as_str()];
            resolved.define(name, def).map_err(|e| MathError::new(format!("In {name}: {e}")))?;
        }
        resolved.order = order;
        Ok(resolved)
    }

    /// Resolves every definition that works out, in any order, and says what's wrong with
    /// each one that doesn't (one entry per definition, by index): a bad body, a name
    /// already defined earlier in the list, a parameter that's a defined name, a cycle
    /// (every definition in it), past `MAX_DEFINITIONS`, or using one of those. Unlike `new`,
    /// a problem never stops the rest: what an editor full of lines needs.
    ///
    /// A broken name is still read as a name: `2k` with a broken `k` is the error "uses k,
    /// which has an error", not an unknown variable (see `broken_names_in`).
    #[must_use]
    pub fn resolve_each(defs: &[Definition]) -> (Definitions, Vec<Option<Problem>>) {
        let mut problems: Vec<Option<Problem>> = vec![None; defs.len()];
        for problem in problems.iter_mut().skip(MAX_DEFINITIONS) {
            *problem = Some(Problem::TooMany);
        }
        let inherited = inheriting_parameters(&defs[..defs.len().min(MAX_DEFINITIONS)]);
        let considered = &inherited[..];

        // the first definition of each name is the one that counts
        let mut first: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, def) in considered.iter().enumerate() {
            match first.get(def.name.as_str()) {
                Some(&earlier) => {
                    problems[i] = Some(Problem::Duplicate { name: def.name.clone(), first: earlier });
                }
                None => {
                    first.insert(&def.name, i);
                }
            }
        }
        let kept: Vec<Definition> = first.values().map(|&i| considered[i].clone()).collect();
        for &i in first.values() {
            if let Some(param) = considered[i].params.iter().find(|p| first.contains_key(p.as_str())) {
                problems[i] = Some(Problem::ParameterIsDefined(param.clone()));
            }
        }

        // what each one uses, by index
        let uses: BTreeMap<usize, BTreeSet<usize>> = first
            .values()
            .map(|&i| {
                let names = considered[i].references(&kept);
                (i, names.iter().filter_map(|n| first.get(n.as_str()).copied()).collect())
            })
            .collect();

        // cycles, through definitions that have no problem so far (found first, then marked,
        // so marking one doesn't hide the cycle from the others in it)
        let cycles: Vec<(usize, Vec<String>)> = first
            .values()
            .filter(|&&i| problems[i].is_none())
            .filter_map(|&i| {
                let path = cycle_through(i, &uses, &problems)?;
                Some((i, path.iter().map(|&j| considered[j].name.clone()).collect()))
            })
            .collect();
        for (i, path) in cycles {
            problems[i] = Some(Problem::Circular(path));
        }

        // the rest, each after what it uses (there are no cycles left among them)
        let good: BTreeMap<&str, BTreeSet<String>> = first
            .iter()
            .filter(|&(_, &i)| problems[i].is_none())
            .map(|(&name, &i)| (name, considered[i].references(&kept)))
            .collect();
        let order = dependency_order(&good).expect("the cycles were taken out");
        let mut resolved = Definitions::default();
        for name in &order {
            let i = first[name.as_str()];
            let broken: Vec<usize> = uses[&i].iter().copied().filter(|&j| problems[j].is_some()).collect();
            if !broken.is_empty() {
                problems[i] = Some(Problem::UsesBroken(broken));
                continue;
            }
            match resolved.define(name, &considered[i]) {
                Ok(()) => resolved.order.push(name.clone()),
                Err(e) => problems[i] = Some(Problem::Invalid(e)),
            }
        }

        // broken names still read as names
        for (&name, &i) in &first {
            if problems[i].is_some() {
                let names = if considered[i].is_function() {
                    &mut resolved.functions
                } else {
                    &mut resolved.constants
                };
                names.insert(name.to_string());
                resolved.broken.insert(name.to_string());
                // a broken vector field's components read as names too, and are broken
                if let Some(count) = considered[i].vector_length() {
                    resolved.vectors.insert(name.to_string(), count);
                    for index in 0..count.min(3) {
                        resolved.functions.insert(component_name(name, index));
                        resolved.broken.insert(component_name(name, index));
                    }
                }
            }
        }
        (resolved, problems)
    }
    /// `def` worked out against the definitions resolved so far, and the errors of the
    /// constants it defines.
    pub(crate) fn resolve(&self, def: &Definition) -> Result<Resolution> {
        let params: BTreeSet<String> = def.params.iter().cloned().collect();
        if let Some(grid) = grid_value(&def.body, def.is_function(), self)? {
            return Ok(Resolved::Grid(grid).into());
        }
        if let Some(values) = values_on_grid(&def.body, &def.params, self)? {
            return Ok(values.into());
        }
        if let Some(texts) = def.vector_parts() {
            return self.resolve_vector(def, &texts, &params).map(Resolution::from);
        }
        if def.vector_length().is_some() {
            // the whole body is an operation giving a vector field (Step 9b)
            return Ok(Resolved::Vector {
                params: def.params.clone(),
                parts: vector_operation_parts(&def.name, &def.body, &def.params, self)?,
            }
            .into());
        }
        let body = if def.params.is_empty() {
            // a constant: a number, or a point or vector (Step 9c)
            match parse_value_and_inputs(&def.body, self, &params)? {
                (Value::Scalar(body), inputs) if inputs.is_empty() => body,
                // a number of a Jacobian's (`D = det(J)`) is a function of its inputs, as J is
                (Value::Scalar(body), inputs) => {
                    return self.function_of_inputs(def, body, inputs).map(Resolution::from);
                }
                (Value::Shaped(shaped), _) => return self.shaped_value(def, constant(shaped, self)?),
                // any matrix is constant but a Jacobian, a matrix of formulas in the variables
                // it took partials in (D2), which are its inputs (R3a)
                (Value::Matrix(matrix), inputs) if inputs.is_empty() => {
                    return self.matrix_value(def, constant_matrix(matrix, self)?);
                }
                (Value::Matrix(matrix), inputs) => return Ok(Resolved::Matrix { matrix, inputs }.into()),
            }
        } else {
            // R3g: a function of matrices (`f(A) = det(A)`), or one giving a matrix
            if let Some((kinds, gives)) = of_matrices_parameters(&def.name, &def.body, &def.params, self)? {
                return Ok(Resolved::OfMatrices { params: kinds, body: def.body.clone(), gives }.into());
            }
            match parse_body(&def.body, self, &def.params, Constants::Values) {
                Ok(body) => body,
                Err(e) => match parse_value(&def.body, self, &params) {
                    Ok(Value::Matrix(matrix)) => {
                        return matrix_function(def, matrix, self).map(Resolution::from);
                    }
                    Ok(Value::Scalar(_) | Value::Shaped(_)) | Err(_) => return Err(e),
                },
            }
        };
        let stray: Vec<String> = free_vars(&body).into_iter().filter(|v| !self.may_use(v, &params)).collect();
        if !stray.is_empty() {
            let stray = stray.join(", ");
            return Err(MathError::new(if def.params.is_empty() {
                format!("a constant can't use variables ({stray}); a function can: {}(x) = ...", def.name)
            } else {
                format!("unknown variable(s) {stray}: a function uses only its parameters")
            }));
        }
        if def.params.is_empty() {
            // exact when its arithmetic is (`a = 1/3`, `a = 0.1 + 0.2`); otherwise the
            // approximate value (`a = sqrt(2)`, `a = 2*pi`); complex if `i` is left in it
            return self.constant_value_of(def, &body);
        }
        let naming_constants = parse_body(&def.body, self, &def.params, Constants::Names)?;
        Ok(Resolved::Function { params: def.params.clone(), body, naming_constants }.into())
    }

    /// `def`, with no parameters, worked out to `body` in `inputs` (the variables of the
    /// Jacobians it used, R3a): a function of them, in that order, as its rule says
    /// (`det` keeps its operand's input, R3b).
    fn function_of_inputs(&self, def: &Definition, body: Expr, inputs: Vec<String>) -> Result<Resolved> {
        let params: BTreeSet<String> = inputs.iter().cloned().collect();
        let stray: Vec<String> = free_vars(&body).into_iter().filter(|v| !self.may_use(v, &params)).collect();
        if !stray.is_empty() {
            return Err(MathError::new(format!(
                "unknown variable(s) {}: {} is in {} only",
                stray.join(", "),
                def.name,
                inputs.join(", ")
            )));
        }
        let naming_constants = parse_keeping(&def.body, self, &params, Constants::Names)?;
        Ok(Resolved::Function { params: inputs, body, naming_constants })
    }
    /// A vector field (Step 9a): ℝ² → ℝ² or ℝ³ → ℝ³, one scalar formula per component, each
    /// worked out like a function's body.
    fn resolve_vector(
        &self,
        def: &Definition,
        texts: &[&str],
        params: &BTreeSet<String>,
    ) -> Result<Resolved> {
        let (name, k) = (&def.name, def.params.len());
        // a vector field, or (R3g) a surface: two parameters, three components
        let surface = k == 2 && texts.len() == 3;
        if !surface && (!(2..=3).contains(&k) || texts.len() != k) {
            return Err(MathError::new(format!(
                "{name} has {k} parameter(s) and {} component(s): only vector fields with as many of each, \
                 2 or 3 (F(x, y) = (…, …), F(x, y, z) = (…, …, …)), and surfaces in two \
                 (S(u, v) = (…, …, …)) are built so far",
                texts.len()
            )));
        }
        let mut parts = Vec::with_capacity(k);
        for (text, axis) in texts.iter().zip(["x", "y", "z"]) {
            let in_component = |e: MathError| MathError::new(format!("In {name}'s {axis} component: {e}"));
            let body = parse_body(text, self, &def.params, Constants::Values).map_err(in_component)?;
            let stray: Vec<String> =
                free_vars(&body).into_iter().filter(|v| !self.may_use(v, params)).collect();
            if !stray.is_empty() {
                return Err(in_component(MathError::new(format!(
                    "unknown variable(s) {}: a function uses only its parameters",
                    stray.join(", ")
                ))));
            }
            let naming = parse_body(text, self, &def.params, Constants::Names).map_err(in_component)?;
            parts.push((body, naming));
        }
        Ok(Resolved::Vector { params: def.params.clone(), parts })
    }
}

/// `def`, a function whose body worked out to `matrix` (R3g, `R(theta) = [[…]]`): a function
/// giving a matrix, its entries in its parameters only.
fn matrix_function(
    def: &Definition,
    matrix: crate::matrix::value::Matrix,
    defs: &Definitions,
) -> Result<Resolved> {
    let params: BTreeSet<String> = def.params.iter().cloned().collect();
    let stray: BTreeSet<String> =
        matrix.rows().iter().flatten().flat_map(free_vars).filter(|v| !defs.may_use(v, &params)).collect();
    if !stray.is_empty() {
        let stray: Vec<String> = stray.into_iter().collect();
        return Err(MathError::new(format!(
            "unknown variable(s) {}: a function uses only its parameters",
            stray.join(", ")
        )));
    }
    Ok(Resolved::MatrixFunction { params: def.params.clone(), matrix })
}

/// `defs`, each one with no parameters whose body is a field operation on a name taking
/// that name's parameters, in order (values.md, decision 10: `g = grad(f)` with
/// `f(x, y) = …` is `g(x, y) = grad(f)`). Explicit through f's definition, never guessed. A
/// chain (`h = curl(g)`, `g = grad(f)`) takes one link a round, at most one round a
/// definition; the first definition of a name is the one that counts, as in `resolve_each`.
fn inheriting_parameters(defs: &[Definition]) -> Vec<Definition> {
    let mut defs = defs.to_vec();
    for _round in 0..defs.len() {
        let mut params: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for def in &defs {
            params.entry(def.name.clone()).or_insert_with(|| def.params.clone());
        }
        let mut changed = false;
        for def in &mut defs {
            let from = operation_operand(&def.body).and_then(|name| params.get(name));
            if let (true, Some(from)) = (def.params.is_empty(), from)
                && !from.is_empty()
            {
                def.params.clone_from(from);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    defs
}
/// A way from definition `start` round to itself, through definitions with no problem
/// (`[start, …, start]`), if there is one. Breadth first, so it's a shortest one, and by
/// index, so it's always the same one. At most `MAX_DEFINITIONS` nodes are visited.
fn cycle_through(
    start: usize,
    uses: &BTreeMap<usize, BTreeSet<usize>>,
    problems: &[Option<Problem>],
) -> Option<Vec<usize>> {
    let mut came_from: BTreeMap<usize, usize> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for &next in uses.get(&at).into_iter().flatten() {
            if problems[next].is_some() {
                continue;
            }
            if next == start {
                let mut path = vec![start, at];
                let mut node = at;
                while node != start {
                    node = came_from[&node];
                    path.push(node);
                }
                path.reverse(); // start, …, at, start (path was start, at, …, start)
                return Some(path);
            }
            if let std::collections::btree_map::Entry::Vacant(slot) = came_from.entry(next) {
                slot.insert(at);
                queue.push_back(next);
            }
        }
    }
    None
}

/// The names a body reads as variables (constants and `params`) and as functions.
fn name_sets(defined: &[Definition], params: &[String]) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut variables: BTreeSet<String> = params.iter().cloned().collect();
    let mut functions = BTreeSet::new();
    for def in defined {
        if def.is_function() {
            functions.insert(def.name.clone());
            let components = def.vector_length().map_or(0, |count| count.min(3));
            functions.extend((0..components).map(|index| component_name(&def.name, index)));
        } else {
            variables.insert(def.name.clone());
            // a constant may be a point: its coordinates are read as names (Step 9c)
            variables.extend((0..3).map(|index| component_name(&def.name, index)));
        }
    }
    (variables, functions)
}

/// Every name after the names it uses (depth first, by name, so the order is fixed).
fn dependency_order(uses: &BTreeMap<&str, BTreeSet<String>>) -> Result<Vec<String>> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Visiting,
        Done,
    }
    fn visit<'a>(
        name: &'a str,
        uses: &'a BTreeMap<&str, BTreeSet<String>>,
        state: &mut BTreeMap<&'a str, State>,
        path: &mut Vec<&'a str>,
        order: &mut Vec<String>,
    ) -> Result<()> {
        match state.get(name) {
            Some(State::Done) => return Ok(()),
            Some(State::Visiting) => {
                let start =
                    path.iter().position(|n| *n == name).expect("a name being visited is on the path");
                let cycle: Vec<&str> = path[start..].iter().copied().chain([name]).collect();
                return Err(MathError::new(format!("Circular definition: {}", cycle.join(" → "))));
            }
            None => {}
        }
        state.insert(name, State::Visiting);
        path.push(name);
        for used in uses.get(name).into_iter().flatten() {
            // names that aren't defined are reported when the body is parsed
            if let Some((used, _)) = uses.get_key_value(used.as_str()) {
                visit(used, uses, state, path, order)?;
            }
        }
        path.pop();
        state.insert(name, State::Done);
        order.push(name.to_string());
        Ok(())
    }

    let mut state = BTreeMap::new();
    let mut order = Vec::new();
    for name in uses.keys() {
        visit(name, uses, &mut state, &mut Vec::new(), &mut order)?;
    }
    Ok(order)
}
