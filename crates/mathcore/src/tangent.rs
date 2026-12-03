//! Tangent lines and planes: f linearized at a point.
//!
//! ```text
//! linearize(f, [x, y], [a, b])  →  f(a, b) + f_x(a, b)·(x − a) + f_y(a, b)·(y − b)
//! tangent(f, a)                    the function: a line in x, written out while parsing
//! tangent(f, a, b)                 … a plane in x and y
//! tangent z = f(x, y) at (a, b)    the plot (parse_tangent_with): the surface, the point,
//!                                  and the plane as an equation
//! ```
//!
//! The coefficients are worked out as numbers, so the result reads like a textbook's
//! (`5 + 2*(x - 1) + 4*(y - 2)`) and costs three terms to evaluate. The point has to be
//! numbers (or defined constants), so the result doesn't depend on where it's evaluated.

use crate::definitions::Definitions;
use crate::equation::{Equation, parse_equation_with};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, format_number, free_vars};
use crate::lang::number::Number;
use crate::numeric::compile::compile;
use crate::parametric::split_tuple;
use crate::work_out::parse_with;

/// `f` linearized at `point` in `vars`: f(p) + Σ ∂f/∂vᵢ(p)·(vᵢ − pᵢ), the tangent line (one
/// variable) or plane (two). Terms with a slope of 0 drop out, a negative slope subtracts,
/// and a negative point adds: `1 - 2*(x + 1)`.
///
/// Fails where f has no tangent: undefined (or infinite) at the point, or a slope that
/// isn't a finite number (`sqrt(x^2 + y^2)` at the origin).
pub fn linearize(f: &Expr, vars: &[&str], point: &[f64]) -> Result<Expr> {
    let (value, slopes) = value_and_slopes(f, vars, point)?;
    Ok(linear_expr(value, vars, point, &slopes))
}

/// f(p) and each ∂f/∂vᵢ(p), as numbers, by dual numbers (D1, docs/design/derivatives.md):
/// one pass per variable, no derivative formula built. An error where f has no tangent.
fn value_and_slopes(f: &Expr, vars: &[&str], point: &[f64]) -> Result<(f64, Vec<f64>)> {
    assert_eq!(vars.len(), point.len(), "one coordinate per variable");
    let at = describe_point(vars, point);
    let compiled = compile(f, vars)?;
    let value = compiled.eval(point);
    if !value.is_finite() {
        return Err(MathError::new(format!("{f} isn't defined at {at}")));
    }
    let slopes = compiled.gradient_at(point);
    if slopes.iter().any(|slope| !slope.is_finite()) {
        return Err(MathError::new(format!("{f} isn't differentiable at {at}")));
    }
    Ok((value, slopes))
}

/// value + Σ slopeᵢ·(varᵢ − pointᵢ), written the way `linearize` describes. Its numbers are
/// f64s (worked out numerically, or a dragged point), written as the decimals they print as
/// (`Number::from_f64`), so the tangent reads as it always has.
fn linear_expr(value: f64, vars: &[&str], point: &[f64], slopes: &[f64]) -> Expr {
    let number = |x: f64| Expr::Num(Number::from_f64(x));
    // None while there's no term yet (a value of 0 isn't written)
    let mut result = (value != 0.0).then(|| number(value));
    for ((var, &p), &slope) in vars.iter().zip(point).zip(slopes) {
        if slope == 0.0 {
            continue;
        }
        // (v − p), or v itself when p = 0, or (v + |p|) when p < 0
        let shift = if p == 0.0 {
            Expr::var(var)
        } else if p < 0.0 {
            Expr::bin(BinOp::Add, Expr::var(var), number(-p))
        } else {
            Expr::bin(BinOp::Sub, Expr::var(var), number(p))
        };
        let (op, slope) = if slope < 0.0 { (BinOp::Sub, -slope) } else { (BinOp::Add, slope) };
        // a slope of 1 is just the shift: `(x - 4)`, not `1*(x - 4)`
        let term = if slope == 1.0 { shift } else { Expr::bin(BinOp::Mul, number(slope), shift) };
        result = Some(match (result, op) {
            // no constant term: just the term, or its negative
            (None, BinOp::Add) => term,
            (None, _) => Expr::negate(term),
            (Some(r), op) => Expr::bin(op, r, term),
        });
    }
    result.unwrap_or(Expr::int(0))
}

/// `x = -1`, or `(0, 0)`.
fn describe_point(vars: &[&str], point: &[f64]) -> String {
    match (vars, point) {
        ([var], [p]) => format!("{var} = {}", format_number(*p)),
        _ => {
            let coordinates: Vec<String> = point.iter().map(|p| format_number(*p)).collect();
            format!("({})", coordinates.join(", "))
        }
    }
}

/// `tangent(f, a)` or `tangent(f, a, b)`, read: the line in x, or the plane in x and y.
/// `point` holds the arguments after f, already read; they must work out to numbers.
pub(crate) fn tangent_call(f: &Expr, point: &[Expr]) -> Result<Expr> {
    let (vars, shape): (&[&str], &str) = match point.len() {
        1 => (&["x"], "tangent(f, a) is a line in x"),
        2 => (&["x", "y"], "tangent(f, a, b) is a plane in x and y"),
        _ => return Err(MathError::new("tangent() is written tangent(f, a) or tangent(f, a, b)")),
    };
    if let Some(other) = free_vars(f).into_iter().find(|v| !vars.contains(&v.as_str())) {
        return Err(MathError::new(format!("{shape}: f can't use {other}")));
    }
    let numbers = point.iter().map(number).collect::<Result<Vec<f64>>>()?;
    linearize(f, vars, &numbers)
}

/// A point's coordinate: an expression with no variables, worked out.
fn number(expr: &Expr) -> Result<f64> {
    if !free_vars(expr).is_empty() {
        return Err(MathError::new(format!("tangent: the point has to be numbers, not {expr}")));
    }
    let value = compile(expr, &[])?.eval(&[]);
    if !value.is_finite() {
        return Err(MathError::new(format!("tangent: the point has to be finite, not {expr}")));
    }
    Ok(value)
}

const USAGE: &str = "A tangent is written: tangent z = x^2 + y^2 at (1, 2), or tangent y = x^2 at 1";

/// A tangent to a graph at a point, for the `tangent <graph> at <point>` plot: the tangent
/// line to a curve (`y = x^2 at 1`) or the tangent plane to a surface (`z = x^2 + y^2 at
/// (1, 2)`). Everything indexed by input has one entry per input of the graph: 1 or 2.
#[derive(Debug, Clone, PartialEq)]
pub struct Tangent {
    /// What the user typed after `tangent`: `z = x^2 + y^2 at (1, 2)`.
    pub text: String,
    /// The graph: a curve (one input) or a surface (two), `z = x^2 + y^2`.
    pub surface: Equation,
    /// Where it touches, in the graph's input axes (x and y for z = f(x, y)).
    pub point: Vec<f64>,
    /// The graph's value there: the point of contact is (point, height).
    pub height: f64,
    /// The graph's slopes there, along each input axis.
    pub slopes: Vec<f64>,
    /// The tangent line or plane, as an equation in the same axes:
    /// `z = 5 + 2*(x - 1) + 4*(y - 2)`, `y = 1 + 2*(x - 1)`.
    pub plane: Equation,
}

impl Tangent {
    /// The tangent at `inputs` (one per input of the graph), as a point in 3D.
    #[must_use]
    pub fn at(&self, inputs: &[f64]) -> [f64; 3] {
        let mut p = [0.0; 3];
        let mut value = self.height;
        for (((axis, &input), &slope), &touch) in
            self.surface.inputs.iter().zip(inputs).zip(&self.slopes).zip(&self.point)
        {
            p[axis.index()] = input;
            value += slope * (input - touch);
        }
        p[self.surface.output.index()] = value;
        p
    }

    /// The point of contact in 3D: (x, y, z).
    #[must_use]
    pub fn contact(&self) -> [f64; 3] {
        self.at(&self.point)
    }
}

/// `<graph> at (a, b)` or `<graph> at a` → the graph's text and the point's coordinates'
/// texts, as typed (`"a"`, `"2*b"`, `"1.5"`). `None` if it isn't written that way; how many
/// coordinates there should be is `parse_tangent_with`'s to check.
pub fn split_tangent_text(text: &str) -> Option<(&str, Vec<&str>)> {
    let (surface, point) = text.trim().rsplit_once(" at ")?;
    let point = point.trim();
    let parts = if point.starts_with('(') {
        let Some((parts, "")) = split_tuple(point) else { return None };
        parts.into_iter().map(str::trim).collect()
    } else {
        vec![point]
    };
    (!parts.iter().any(|p| p.is_empty())).then(|| (surface.trim(), parts))
}

/// Reads `<graph> at <point>`, against `defs` (the point may use defined constants): a
/// curve's tangent line at `a` (or `(a)`), or a surface's tangent plane at `(a, b)`.
pub fn parse_tangent_with(text: &str, defs: &Definitions) -> Result<Tangent> {
    let text = text.trim();
    let Some((surface_text, coords)) = split_tangent_text(text) else {
        return Err(MathError::new(USAGE));
    };
    let surface = parse_equation_with(surface_text, defs)?;
    let inputs = &surface.inputs;
    if inputs.is_empty() {
        return Err(MathError::new(format!(
            "'{}' has no input variable, so it has no tangent to draw at a point",
            surface.text
        )));
    }
    if coords.len() != inputs.len() {
        let names: Vec<&str> = inputs.iter().map(|a| a.name()).collect();
        let (count, written) = match names[..] {
            [one] => ("1 number".to_string(), format!("{one} = a")),
            _ => (format!("{} numbers", names.len()), format!("({})", names.join(", "))),
        };
        return Err(MathError::new(format!("The point is {count}, {written}; this has {}", coords.len())));
    }
    let point = coords.iter().map(|c| number(&parse_with(c, defs)?)).collect::<Result<Vec<f64>>>()?;
    let names: Vec<&str> = inputs.iter().map(|a| a.name()).collect();
    let (height, slopes) = value_and_slopes(&surface.expr, &names, &point)?;
    let plane_expr = linear_expr(height, &names, &point, &slopes);
    let plane = parse_equation_with(&format!("{} = {plane_expr}", surface.output), &Definitions::default())?;
    Ok(Tangent { text: text.to_string(), surface, point, height, slopes, plane })
}
