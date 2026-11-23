//! What a plot's text means, so two texts can be compared: `y=x^2`, `y = x^2` and `x^2` are
//! the same plot, written differently.
//!
//! Two texts mean the same when they simplify to the same canonical form with the same
//! guards (ROADMAP Track C, C1e): spacing, parentheses, implicit multiplication, how a
//! number is written, the order of terms and factors, like terms (`x + x` is `2x`) and an
//! inferred `y =` don't matter. What cancelled does: `x/x` is `1 {x ≠ 0}`, a different plot
//! from `1`, since it has a hole at 0. Forms the canonical form doesn't reach stay apart:
//! `(x + 1)^2` and `x^2 + 2x + 1` are equal but different plots, as it never expands.
//!
//! Texts are read without the definitions, so a defined name stays a name: `y = a*x` and
//! `y = 2x` are different plots even while `a = 2`, since they stop being equal when `a`
//! changes. A text that needs the definitions to read at all (a defined function with
//! several arguments, `f(x, 2)`) is compared as its text without spaces.

use crate::compile::compile;
use crate::equation::{Axis, infer_output};
use crate::expr::{Expr, free_vars};
use crate::number::Number;
use crate::parametric::{DEFAULT_T_RANGE, is_parametric, range_texts, split_tuple};
use crate::parser::parse;
use crate::simplify::{Simplified, simplify};

#[derive(Debug, Clone, PartialEq)]
pub enum Meaning {
    /// `out = expr` simplified, with the output worked out from the text as written when it
    /// isn't written (`x^2` is `y = x^2`; `x*y - y*x` is still a `z =`).
    Equation { output: Axis, expr: Simplified },
    /// The components simplified, and t's range. An end with no names in it is worked out
    /// to a number, so `2*pi` and `2pi` are the same, and leaving the range out means 0 to
    /// 2π; an end with names is simplified.
    Parametric { components: Vec<Simplified>, range: (Simplified, Simplified) },
    /// A text that doesn't read without the definitions: its characters, minus spaces.
    Text(String),
}

/// What `text` means as a plot.
pub fn meaning(text: &str) -> Meaning {
    let text = text.trim();
    let read = if is_parametric(text) { parametric_meaning(text) } else { equation_meaning(text) };
    read.unwrap_or_else(|| Meaning::Text(text.chars().filter(|c| !c.is_whitespace()).collect()))
}

fn equation_meaning(text: &str) -> Option<Meaning> {
    let (lhs, rhs) = match text.split_once('=') {
        Some((lhs, rhs)) => (Some(lhs.trim()).filter(|s| !s.is_empty()), rhs),
        None => (None, text),
    };
    if rhs.contains('=') {
        return None;
    }
    let expr = parse(rhs).ok()?;
    let output = match lhs {
        Some(name) => Axis::from_name(name)?,
        None => {
            let inputs: Vec<Axis> = free_vars(&expr).iter().filter_map(|v| Axis::from_name(v)).collect();
            infer_output(&inputs)
        }
    };
    Some(Meaning::Equation { output, expr: simplify(&expr) })
}

fn parametric_meaning(text: &str) -> Option<Meaning> {
    let (parts, rest) = split_tuple(text)?;
    let components =
        parts.iter().map(|part| Some(simplify(&parse(part).ok()?))).collect::<Option<Vec<_>>>()?;
    let range = match range_texts(rest).ok()? {
        None => (approximate(DEFAULT_T_RANGE.0), approximate(DEFAULT_T_RANGE.1)),
        Some((lo, hi)) => (bound(&lo)?, bound(&hi)?),
    };
    Some(Meaning::Parametric { components, range })
}

/// One end of t's range: a number if it has no names in it, otherwise the expression.
fn bound(text: &str) -> Option<Simplified> {
    let expr = parse(text).ok()?;
    if !free_vars(&expr).is_empty() {
        return Some(simplify(&expr));
    }
    // approximate, so ends written differently (2pi, 6.283185307179586) compare equal
    Some(approximate(compile(&expr, &[]).ok()?.eval(&[])))
}

fn approximate(x: f64) -> Simplified {
    Simplified { expr: Expr::Num(Number::Approx(x)), guards: Vec::new() }
}
