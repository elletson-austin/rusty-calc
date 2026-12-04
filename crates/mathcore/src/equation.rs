//! Plot equations: `"z = sin(x)*y"` → which axis is the output, which are inputs.
//!
//! Rules:
//! - Plot variables are the axes x, y, z.
//! - `out = expr` names the output axis explicitly.
//! - With no `=`, the output is inferred:
//!   - 0 or 1 input → y (or x if the input is y: `"y^2"` means x = y^2)
//!   - 2 inputs → the remaining axis (`"x*y"` means z = x*y)

use std::fmt;

use crate::definitions::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::{Compiled, compile};
use crate::work_out::parse_with;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Axis> {
        Axis::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Position in an (x, y, z) point.
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Equation {
    /// What the user typed.
    pub text: String,
    /// The axis the value goes on.
    pub output: Axis,
    /// Input axes in x, y, z order: 0 = constant, 1 = curve, 2 = surface.
    pub inputs: Vec<Axis>,
    /// The right-hand side.
    pub expr: Expr,
    compiled: Compiled,
}

impl Equation {
    /// The output value at one point: one argument per input, in `inputs` order.
    #[must_use]
    pub fn eval(&self, args: &[f64]) -> f64 {
        self.compiled.eval(args)
    }

    /// How many nodes one evaluation visits (see `Compiled::cost`).
    #[must_use]
    pub fn cost_per_point(&self) -> f64 {
        self.compiled.cost()
    }

    /// ∇ of the right-hand side at `args` (one value per input): each partial derivative,
    /// in `inputs` order, by dual numbers (D1, docs/design/derivatives.md), one pass per
    /// input. A partial is NaN where there is none (a kink), ±∞ where it's infinite.
    #[must_use]
    pub fn gradient_at(&self, args: &[f64]) -> Vec<f64> {
        self.compiled.gradient_at(args)
    }
}

/// An equation from its parts, with the inputs given rather than read from `expr` (which
/// may use fewer of them, or none: a Hessian determinant can be a constant). `expr` may use
/// only those inputs.
pub(crate) fn equation_over(text: String, output: Axis, inputs: Vec<Axis>, expr: Expr) -> Result<Equation> {
    let names: Vec<&str> = inputs.iter().map(|a| a.name()).collect();
    let compiled = compile(&expr, &names)?;
    Ok(Equation { text, output, inputs, expr, compiled })
}

/// Parses a plot equation with only the built-in names.
pub fn parse_equation(text: &str) -> Result<Equation> {
    parse_equation_with(text, &Definitions::default())
}

/// Parses a plot equation, inlining `defs` (see `parse_with`). `text` stays what was typed;
/// `expr` is written out, with only axes left.
pub fn parse_equation_with(text: &str, defs: &Definitions) -> Result<Equation> {
    let text = text.trim();
    if text.matches('=').count() > 1 {
        return Err(MathError::new("An equation can have at most one '='"));
    }
    let (lhs, rhs) = match text.split_once('=') {
        Some((lhs, rhs)) => (Some(lhs.trim()).filter(|s| !s.is_empty()), rhs),
        None => (None, text),
    };
    let expr = parse_with(rhs, defs)?;

    let vars = free_vars(&expr);
    let bad: Vec<&str> = vars.iter().map(String::as_str).filter(|v| Axis::from_name(v).is_none()).collect();
    if !bad.is_empty() {
        return Err(MathError::new(format!("Unknown variable(s) {}: plots use x, y, z", bad.join(", "))));
    }
    let inputs: Vec<Axis> = vars.iter().filter_map(|v| Axis::from_name(v)).collect();
    if inputs.len() > 2 {
        return Err(MathError::new("A plot can have at most 2 input variables"));
    }

    let output = match lhs {
        Some(name) => Axis::from_name(name)
            .ok_or_else(|| MathError::new(format!("Left side must be x, y, or z, not '{name}'")))?,
        None => infer_output(&inputs),
    };
    if inputs.contains(&output) {
        return Err(MathError::new(format!("'{output}' can't appear on both sides")));
    }

    let names: Vec<&str> = inputs.iter().map(|a| a.name()).collect();
    let compiled = compile(&expr, &names)?;
    Ok(Equation { text: text.to_string(), output, inputs, expr, compiled })
}

/// The graph of the defined function `name`, to plot it by name (`contour f`).
///
/// Its parameters are its inputs, so they must be axis names: `f(x, y)` is z = f(x, y),
/// `f(y, z)` is x = f(y, z), and one parameter follows the typed rule (`f(x)` is y = f(x),
/// `f(y)` is x = f(y)). A parameter the body doesn't use is still an input: `f(x, y) = x`
/// is a surface flat in y. Inputs are in x, y, z order whatever order the parameters are
/// in, as in every `Equation`.
///
/// `text` is `z = f(x, y)`, for labels. It isn't read back: typing it could give a
/// different equation (`z = f(x, y)` with `f(x, y) = x` types as the curve z = x), so a plot
/// of `f` is rebuilt with `graph_of`, never from its text.
pub fn graph_of(name: &str, defs: &Definitions) -> Result<Equation> {
    let Some((params, body)) = defs.function(name) else {
        return Err(MathError::new(if defs.vectors().contains_key(name) {
            format!("{name} is a vector field: draw it with an indented arrows line under it")
        } else if defs.value(name).is_some() {
            format!("{name} is a constant, not a function")
        } else {
            format!("There's no function named {name}")
        }));
    };
    let bad: Vec<&str> = params.iter().map(String::as_str).filter(|p| Axis::from_name(p).is_none()).collect();
    if !bad.is_empty() {
        let verb = if bad.len() == 1 { "isn't" } else { "aren't" };
        return Err(MathError::new(format!(
            "To plot {name}, its parameters must be axes (x, y, z), like {name}(x, y); {} {verb}",
            bad.join(", ")
        )));
    }
    if params.len() > 2 {
        return Err(MathError::new(format!(
            "{name} has {} inputs; a graph can have at most 2",
            params.len()
        )));
    }
    let mut inputs: Vec<Axis> = params.iter().filter_map(|p| Axis::from_name(p)).collect();
    inputs.sort();
    let output = infer_output(&inputs);
    let names: Vec<&str> = inputs.iter().map(|a| a.name()).collect();
    let compiled = compile(body, &names)?;
    let text = format!("{output} = {name}({})", params.join(", "));
    Ok(Equation { text, output, inputs, expr: body.clone(), compiled })
}

pub(crate) fn infer_output(inputs: &[Axis]) -> Axis {
    match inputs {
        [a, b] => Axis::ALL.into_iter().find(|axis| axis != a && axis != b).expect("3 axes, 2 used"),
        [Axis::Y] => Axis::X,
        _ => Axis::Y,
    }
}
