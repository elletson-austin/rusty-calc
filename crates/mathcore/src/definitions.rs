//! Definitions: named constants (`a = 2`, `k = 2*pi`) and functions (`f(x) = x^2 + a`).
//!
//! Definitions are inlined while parsing, so nothing after the parser (the compiler,
//! `diff`, contours) ever sees one: a constant becomes its value, and a call `f(2y)`
//! becomes f's body with `2y` put in for its parameter. `diff(f(x, y), x)` works because
//! `f` is already written out.
//!
//! ```text
//! [Definition] (what was typed) ──Definitions::new──▶ Definitions (resolved, in order)
//! text + Definitions ──parse_with──▶ Expr (only axes, parameters, bound variables)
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

use crate::calculus::substitute_all;
use crate::compile::compile;
use crate::equation::Axis;
use crate::error::{MathError, Result};
use crate::expr::{Expr, MAX_DEPTH, MAX_SIZE, depth, free_vars, size};
use crate::parser::parse_in;
use crate::tokenizer::{CONSTANTS, Tok, function_names, tokenize_with};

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
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Empty for a constant.
    pub fn params(&self) -> &[String] {
        &self.params
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn is_function(&self) -> bool {
        !self.params.is_empty()
    }

    /// The value of a constant whose body is a plain number (`a = 2.5`): one that can have a
    /// slider. `None` for a function, or a body like `2*pi`.
    pub fn number(&self) -> Option<f64> {
        let value: f64 = self.body.trim().parse().ok()?;
        (self.params.is_empty() && value.is_finite()).then_some(value)
    }

    /// The names in `defined` this definition's body refers to.
    pub fn references(&self, defined: &[Definition]) -> BTreeSet<String> {
        let (variables, functions) = name_sets(defined, &self.params);
        let Ok(tokens) = tokenize_with(&self.body, &variables, &functions) else { return BTreeSet::new() };
        tokens
            .into_iter()
            .filter_map(|token| match token.tok {
                Tok::Variable(name) if !self.params.contains(&name) && variables.contains(&name) => {
                    Some(name)
                }
                Tok::UserFunction(name) => Some(name),
                _ => None,
            })
            .collect()
    }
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
    let builtin = function_names().chain(CONSTANTS.map(|(n, _)| n)).any(|n| n == name);
    if builtin {
        return Err(MathError::new(format!("'{name}' is a built-in name")));
    }
    Ok(())
}

/// A definition worked out: a constant's value, or a function's body with every
/// definition it uses already inlined.
#[derive(Debug, Clone, PartialEq)]
enum Resolved {
    Constant(f64),
    Function { params: Vec<String>, body: Expr },
}

/// A set of definitions, resolved and ready to inline. Empty by default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Definitions {
    resolved: BTreeMap<String, Resolved>,
    constants: BTreeSet<String>,
    functions: BTreeSet<String>,
    /// Every name, each after the names it uses.
    order: Vec<String>,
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
            match value {
                Resolved::Constant(_) => resolved.constants.insert(name.clone()),
                Resolved::Function { .. } => resolved.functions.insert(name.clone()),
            };
            resolved.resolved.insert(name.clone(), value);
        }
        resolved.order = order;
        Ok(resolved)
    }

    /// `def` worked out against the definitions resolved so far.
    fn resolve(&self, def: &Definition) -> Result<Resolved> {
        let params: BTreeSet<String> = def.params.iter().cloned().collect();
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
            let value = compile(&body, &[])?.eval(&[]);
            if !value.is_finite() {
                return Err(MathError::new(format!("{} isn't a number (it works out to {value})", def.body)));
            }
            return Ok(Resolved::Constant(value));
        }
        Ok(Resolved::Function { params: def.params.clone(), body })
    }

    pub fn is_empty(&self) -> bool {
        self.resolved.is_empty()
    }

    /// Every defined name, each after the names it uses.
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// A constant's value.
    pub fn value(&self, name: &str) -> Option<f64> {
        match self.resolved.get(name)? {
            Resolved::Constant(value) => Some(*value),
            Resolved::Function { .. } => None,
        }
    }

    /// A function's parameters and its body, with every definition it uses written out
    /// (so only the parameters, and bound variables, are left in it).
    pub(crate) fn function(&self, name: &str) -> Option<(&[String], &Expr)> {
        match self.resolved.get(name)? {
            Resolved::Function { params, body } => Some((params, body)),
            Resolved::Constant(_) => None,
        }
    }

    pub(crate) fn constant_names(&self) -> &BTreeSet<String> {
        &self.constants
    }

    pub(crate) fn function_names(&self) -> &BTreeSet<String> {
        &self.functions
    }

    /// `name(args)` written out: the function's body with each argument put in for its
    /// parameter. Refused before it's built if it would be too large.
    pub(crate) fn call(&self, name: &str, args: Vec<Expr>, pos: usize) -> Result<Expr> {
        let Some(Resolved::Function { params, body }) = self.resolved.get(name) else {
            return Err(MathError::at(format!("Unknown function {name}()"), pos));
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
        Expr::Num(_) => 0,
        Expr::Var(v) => usize::from(v == name),
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => occurrences(f, name),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => occurrences(a, name) + occurrences(b, name),
        Expr::Integrate { f, lo, hi, .. } => {
            occurrences(f, name) + occurrences(lo, name) + occurrences(hi, name)
        }
    }
}

/// The names a body reads as variables (constants and `params`) and as functions.
fn name_sets(defined: &[Definition], params: &[String]) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut variables: BTreeSet<String> = params.iter().cloned().collect();
    let mut functions = BTreeSet::new();
    for def in defined {
        if def.is_function() {
            functions.insert(def.name.clone());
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
