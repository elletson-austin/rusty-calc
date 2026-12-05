//! A set of resolved definitions, and what reading text asks of it (O7b): `Definitions`, its
//! queries (is this name a constant, a function, a vector field; its value or body; a call
//! written out), and `Constants`, whether a constant becomes its value or its name.
//!
//! Split out of `definitions.rs` so that `work_out.rs`, which inlines definitions while
//! parsing, sits above this file and below `definitions.rs`, which parses each definition's
//! body with `work_out` to build the set (`Definitions::new`, `resolve_each`: there).

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::calculus::substitute_all;
use crate::lang::components::{component_name, rewrite_fields, visible_name};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_DEPTH, MAX_SIZE, depth, size};
use crate::lang::number::Number;
use crate::lang::tokenizer::{Tok, tokenize_with};

/// What a defined constant becomes when it's worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Constants {
    /// Its value: what every plot, `diff` and the CAS get.
    Values,
    /// Its name, a variable: for the GPU's text, which reads constants as inputs, so a new
    /// value doesn't change the text (G4, docs/design/gpu-compute.md). In functions' bodies
    /// too (`Definitions::call`).
    Names,
}

/// A definition worked out: a constant's value, or a function's body with every
/// definition it uses already inlined.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Resolved {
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

/// A set of definitions, resolved and ready to inline. Empty by default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Definitions {
    pub(crate) resolved: BTreeMap<String, Resolved>,
    /// Constant names, resolved or broken (so a broken one still reads as a name).
    pub(crate) constants: BTreeSet<String>,
    /// Function names, resolved or broken.
    pub(crate) functions: BTreeSet<String>,
    /// Names whose definition has a problem (only from `resolve_each`): reading one is an
    /// error saying so, rather than "unknown variable".
    pub(crate) broken: BTreeSet<String>,
    /// Every resolved name, each after the names it uses.
    pub(crate) order: Vec<String>,
    /// Vector fields, resolved or broken, and how many components each is written with.
    pub(crate) vectors: BTreeMap<String, usize>,
}

impl Definitions {
    /// Records `value` as `name`'s: in the set of its kind of name, and for a vector field
    /// also its components, each a function.
    pub(crate) fn add(&mut self, name: &str, value: Resolved) {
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
