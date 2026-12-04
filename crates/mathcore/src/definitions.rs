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

use crate::cas::calculus::substitute_all;
use crate::cas::simplify::simplify;
use crate::equation::Axis;
use crate::lang::components::{component_name, rewrite_fields, split_tuple, vector_operation, visible_name};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Constant, Expr, MAX_DEPTH, MAX_SIZE, depth, free_vars, size};
use crate::lang::number::Number;
use crate::lang::tokenizer::{Tok, UNIT_VECTORS, function_names, tokenize_with};
use crate::numeric::compile::compile;
use crate::work_out::{Constants, parse_in, parse_keeping, vector_operation_parts};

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
        let Ok(body) = rewrite_fields(&self.body, &vectors, &functions) else { return BTreeSet::new() };
        let Ok(tokens) = tokenize_with(&body, &variables, &functions) else { return BTreeSet::new() };
        tokens
            .into_iter()
            .filter_map(|token| match token.tok {
                Tok::Variable(name) if !self.params.contains(&name) && variables.contains(&name) => {
                    Some(name)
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
            lhs.starts_with(|c: char| c.is_ascii_alphabetic()) && Axis::from_name(lhs).is_none()
        }
        None => false,
    }
}

/// Reads `name = body` or `name(p, q) = body`. Only the shape and the names are checked
/// here; the body is checked when the definitions are resolved.
pub fn parse_definition(text: &str) -> Result<Definition> {
    let text = text.trim();
    let (lhs, body) = text.split_once('=').ok_or_else(|| MathError::new("A definition needs '='"))?;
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

/// A definition worked out: a constant's value, or a function's body with every
/// definition it uses already inlined.
#[derive(Debug, Clone, PartialEq)]
enum Resolved {
    Constant(Number),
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

/// A set of definitions, resolved and ready to inline. Empty by default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Definitions {
    resolved: BTreeMap<String, Resolved>,
    /// Constant names, resolved or broken (so a broken one still reads as a name).
    constants: BTreeSet<String>,
    /// Function names, resolved or broken.
    functions: BTreeSet<String>,
    /// Names whose definition has a problem (only from `resolve_each`): reading one is an
    /// error saying so, rather than "unknown variable".
    broken: BTreeSet<String>,
    /// Every resolved name, each after the names it uses.
    order: Vec<String>,
    /// Vector fields, resolved or broken, and how many components each is written with.
    vectors: BTreeMap<String, usize>,
}

impl Definitions {
    /// Resolves `defs`, in any order. Fails on duplicates, a parameter that's also a
    /// defined name, a cycle ("Circular definition: a → b → a"), or a body that doesn't
    /// work out (named: "In b: ...").
    pub fn new(defs: &[Definition]) -> Result<Definitions> {
        if defs.len() > MAX_DEFINITIONS {
            return Err(MathError::new(format!("At most {MAX_DEFINITIONS} definitions")));
        }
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
            let value = resolved.resolve(def).map_err(|e| MathError::new(format!("In {name}: {e}")))?;
            resolved.add(name, value);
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
        let considered = &defs[..defs.len().min(MAX_DEFINITIONS)];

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
            match resolved.resolve(&considered[i]) {
                Ok(value) => {
                    resolved.add(name, value);
                    resolved.order.push(name.clone());
                }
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

    /// Records `value` as `name`'s: in the set of its kind of name, and for a vector field
    /// also its components, each a function.
    fn add(&mut self, name: &str, value: Resolved) {
        match &value {
            Resolved::Constant(_) => {
                self.constants.insert(name.to_string());
            }
            Resolved::Function { .. } => {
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
            Resolved::Constant(_) | Resolved::Function { .. } => None,
        }
    }

    /// A function's parameters and body, with constants as `constants` says.
    pub(crate) fn function_as(&self, name: &str, constants: Constants) -> Option<(&[String], &Expr)> {
        match self.resolved.get(name)? {
            Resolved::Function { params, body, naming_constants } => {
                Some((params, if constants == Constants::Values { body } else { naming_constants }))
            }
            Resolved::Constant(_) | Resolved::Vector { .. } => None,
        }
    }

    /// The vector fields (resolved or broken) and how many components each is written with.
    #[must_use]
    pub fn vectors(&self) -> &BTreeMap<String, usize> {
        &self.vectors
    }

    /// The broken names (see `resolve_each`) that `text` uses, in name order: an expression
    /// or an equation (each side of an `=` is read on its own). Parts that don't read are
    /// skipped, so a typo elsewhere doesn't hide a broken name.
    #[must_use]
    pub fn broken_names_in(&self, text: &str) -> Vec<String> {
        let mut names = BTreeSet::new();
        for part in text.split('=') {
            let Ok(part) = rewrite_fields(part, &self.vectors, &self.functions) else { continue };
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

    /// `def` worked out against the definitions resolved so far.
    fn resolve(&self, def: &Definition) -> Result<Resolved> {
        let params: BTreeSet<String> = def.params.iter().cloned().collect();
        if let Some(texts) = def.vector_parts() {
            return self.resolve_vector(def, &texts, &params);
        }
        if def.vector_length().is_some() {
            // the whole body is an operation giving a vector field (Step 9b)
            return Ok(Resolved::Vector {
                params: def.params.clone(),
                parts: vector_operation_parts(&def.name, &def.body, &def.params, self)?,
            });
        }
        let body = parse_in(&def.body, self, &params)?;
        let stray: Vec<String> = free_vars(&body).into_iter().filter(|v| !params.contains(v)).collect();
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
            // approximate value (`a = sqrt(2)`, `a = 2*pi`)
            let value = match simplify(&body).expr {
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
                | Expr::Guarded(..) => Number::Approx(compile(&body, &[])?.eval(&[])),
            };
            if !value.to_f64().is_finite() {
                let shown = value.to_f64();
                return Err(MathError::new(format!("{} isn't a number (it works out to {shown})", def.body)));
            }
            return Ok(Resolved::Constant(value));
        }
        let naming_constants = parse_keeping(&def.body, self, &params, Constants::Names)?;
        Ok(Resolved::Function { params: def.params.clone(), body, naming_constants })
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
        if !(2..=3).contains(&k) || texts.len() != k {
            return Err(MathError::new(format!(
                "{name} has {k} parameter(s) and {} component(s): only vector fields with as many of each, \
                 2 or 3 (F(x, y) = (…, …), F(x, y, z) = (…, …, …)), are built so far",
                texts.len()
            )));
        }
        let mut parts = Vec::with_capacity(k);
        for (text, axis) in texts.iter().zip(["x", "y", "z"]) {
            let in_component = |e: MathError| MathError::new(format!("In {name}'s {axis} component: {e}"));
            let body = parse_in(text, self, params).map_err(in_component)?;
            let stray: Vec<String> = free_vars(&body).into_iter().filter(|v| !params.contains(v)).collect();
            if !stray.is_empty() {
                return Err(in_component(MathError::new(format!(
                    "unknown variable(s) {}: a function uses only its parameters",
                    stray.join(", ")
                ))));
            }
            let naming = parse_keeping(text, self, params, Constants::Names).map_err(in_component)?;
            parts.push((body, naming));
        }
        Ok(Resolved::Vector { params: def.params.clone(), parts })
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

    /// A constant's value.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<Number> {
        match self.resolved.get(name)? {
            Resolved::Constant(value) => Some(value.clone()),
            Resolved::Function { .. } | Resolved::Vector { .. } => None,
        }
    }

    /// A function's parameters and its body, with every definition it uses written out
    /// (so only the parameters, and bound variables, are left in it).
    pub(crate) fn function(&self, name: &str) -> Option<(&[String], &Expr)> {
        match self.resolved.get(name)? {
            Resolved::Function { params, body, .. } => Some((params, body)),
            Resolved::Constant(_) | Resolved::Vector { .. } => None,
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
                if self.vectors.contains_key(name) {
                    format!("{name} is a vector field; use {name}(…).x")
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
fn occurrences(expr: &Expr, name: &str) -> usize {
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
