//! The map row, `name -> formula {conditions}` (docs/design/maps.md): a real function ℝ → ℝ
//! and how long applying it again and again goes on.
//!
//! ```text
//! x -> cos(x)
//! x -> r*x*(1 - x) {0 <= x <= 1}
//! ```
//!
//! The name belongs to the row, whatever else it means outside; other names are definitions,
//! inlined as everywhere. The braces are a formula's conditions, so `<` is strict.

use crate::definitions::parse::parse_definition;
use crate::definitions::set::{Constants, Definitions};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::lang::greek::spell_greek;
use crate::numeric::compile::{Compiled, compile};
use crate::plot::restrict::split_restrictions;
use crate::work_out::parse_body;

const USAGE: &str = "a map is written x -> f(x), with conditions in braces after it if it can stop";

/// A map row, ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    text: String,
    var: String,
    body: Expr,
    rule: Compiled,
    /// A number (0) where the braces hold, undefined elsewhere. `None` without braces.
    condition: Option<Compiled>,
}

impl Map {
    /// The row as typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The variable before `->`.
    #[must_use]
    pub fn var(&self) -> &str {
        &self.var
    }

    /// The rule, with definitions inlined.
    #[must_use]
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// Whether the braces hold at `x`.
    #[must_use]
    pub fn holds(&self, x: f64) -> bool {
        self.condition.as_ref().is_none_or(|c| !c.eval(&[x]).is_nan())
    }

    /// f(x); `None` where it isn't a finite number (a division by 0, a number too big).
    #[must_use]
    pub fn next(&self, x: f64) -> Option<f64> {
        Some(self.rule.eval(&[x])).filter(|y| y.is_finite())
    }

    /// How many nodes one step visits, the braces included.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.rule.cost() + self.condition.as_ref().map_or(0.0, Compiled::cost)
    }
}

/// Whether `text` is written as a map. `->` means nothing else.
#[must_use]
pub fn is_map(text: &str) -> bool {
    text.contains("->")
}

/// Reads `name -> formula {conditions}`, inlining `defs`. Errors have no position.
pub fn parse_map_with(text: &str, defs: &Definitions) -> Result<Map> {
    read(text, defs).map_err(|e| MathError::new(e.message))
}

fn read(text: &str, defs: &Definitions) -> Result<Map> {
    let text = text.trim();
    let (name, rest) = text.split_once("->").ok_or_else(|| MathError::new(USAGE))?;
    let var = spell_greek(name.trim());
    if var.is_empty() {
        return Err(MathError::new(USAGE));
    }
    if var.contains(',') {
        return Err(MathError::new("a map has one variable: x -> f(x)"));
    }
    // the rules for a parameter's name: letters, and not a built-in one
    let _ = parse_definition(&format!("maps({var}) = 0"))?;
    let (rule, braces) = split_restrictions(rest.trim());
    if rule.trim().is_empty() {
        return Err(MathError::new(USAGE));
    }
    let params = [var.clone()];
    let body = parse_body(rule, defs, &params, Constants::Values)?;
    let inputs = [var.as_str()];
    let compiled = compile(&body, &inputs)?;
    let condition = braces
        .map(|braces| {
            compile(&parse_body(&format!("0 {braces}"), defs, &params, Constants::Values)?, &inputs)
        })
        .transpose()?;
    Ok(Map { text: text.to_string(), var, body, rule: compiled, condition })
}
