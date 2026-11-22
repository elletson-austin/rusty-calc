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

use crate::calculus::diff;
use crate::compile::compile;
use crate::definitions::Definitions;
use crate::equation::{Equation, parse_equation_with};
use crate::error::{MathError, Result};
use crate::expr::{BinOp, Expr, format_number, free_vars};
use crate::parametric::split_tuple;
use crate::parser::parse_with;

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

/// f(p) and each ∂f/∂vᵢ(p), as numbers; an error where f has no tangent there.
fn value_and_slopes(f: &Expr, vars: &[&str], point: &[f64]) -> Result<(f64, Vec<f64>)> {
    assert_eq!(vars.len(), point.len(), "one coordinate per variable");
    let at = describe_point(vars, point);
    let value = compile(f, vars)?.eval(point);
    if !value.is_finite() {
        return Err(MathError::new(format!("{f} isn't defined at {at}")));
    }
    let mut slopes = Vec::with_capacity(vars.len());
    for var in vars {
        let slope = compile(&diff(f, var)?, vars)?.eval(point);
        if !slope.is_finite() {
            return Err(MathError::new(format!("{f} isn't differentiable at {at}")));
        }
        slopes.push(slope);
    }
    Ok((value, slopes))
}

/// value + Σ slopeᵢ·(varᵢ − pointᵢ), written the way `linearize` describes.
fn linear_expr(value: f64, vars: &[&str], point: &[f64], slopes: &[f64]) -> Expr {
    let mut result = Expr::Num(value);
    for ((var, &p), &slope) in vars.iter().zip(point).zip(slopes) {
        if slope == 0.0 {
            continue;
        }
        // (v − p), or v itself when p = 0, or (v + |p|) when p < 0
        let shift = if p == 0.0 {
            Expr::var(var)
        } else if p < 0.0 {
            Expr::bin(BinOp::Add, Expr::var(var), Expr::Num(-p))
        } else {
            Expr::bin(BinOp::Sub, Expr::var(var), Expr::Num(p))
        };
        let (op, slope) = if slope < 0.0 { (BinOp::Sub, -slope) } else { (BinOp::Add, slope) };
        // a slope of 1 is just the shift: `(x - 4)`, not `1*(x - 4)`
        let term = if slope == 1.0 { shift } else { Expr::bin(BinOp::Mul, Expr::Num(slope), shift) };
        result = match (result, op) {
            // no constant term: just the term, or its negative
            (Expr::Num(0.0), BinOp::Add) => term,
            (Expr::Num(0.0), BinOp::Sub) => Expr::negate(term),
            (r, op) => Expr::bin(op, r, term),
        };
    }
    result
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

const USAGE: &str = "A tangent plane is written: tangent z = x^2 + y^2 at (1, 2)";

/// A tangent plane to a surface, for the `tangent <surface> at (a, b)` plot.
#[derive(Debug, Clone, PartialEq)]
pub struct Tangent {
    /// What the user typed after `tangent`: `z = x^2 + y^2 at (1, 2)`.
    pub text: String,
    /// The surface, `z = x^2 + y^2`.
    pub surface: Equation,
    /// Where it touches, in the surface's input axes (x and y for z = f(x, y)).
    pub point: [f64; 2],
    /// The surface's value there: the point is (point, height) on the surface.
    pub height: f64,
    /// The surface's slopes there, along its two input axes.
    pub slopes: [f64; 2],
    /// The plane, as an equation in the same axes: `z = 5 + 2*(x - 1) + 4*(y - 2)`.
    pub plane: Equation,
}

impl Tangent {
    /// The plane at (u, v), in the surface's input axes, as a point in 3D.
    pub fn plane_at(&self, u: f64, v: f64) -> [f64; 3] {
        let [a, b] = self.surface.inputs[..] else { unreachable!("a Tangent's surface has 2 inputs") };
        let mut p = [0.0; 3];
        p[a.index()] = u;
        p[b.index()] = v;
        p[self.surface.output.index()] =
            self.height + self.slopes[0] * (u - self.point[0]) + self.slopes[1] * (v - self.point[1]);
        p
    }

    /// The point of contact in 3D: (x, y, z).
    pub fn contact(&self) -> [f64; 3] {
        self.plane_at(self.point[0], self.point[1])
    }
}

/// Reads `<surface> at (a, b)`, against `defs` (the point may use defined constants).
pub fn parse_tangent_with(text: &str, defs: &Definitions) -> Result<Tangent> {
    let text = text.trim();
    let Some((surface_text, point_text)) = text.rsplit_once(" at ") else {
        return Err(MathError::new(USAGE));
    };
    let surface = parse_equation_with(surface_text, defs)?;
    let [a, b] = surface.inputs[..] else {
        return Err(MathError::new(format!(
            "A tangent plane needs a surface (2 input variables); '{}' has {}. For a tangent line, plot y = tangent(f, a).",
            surface.text,
            surface.inputs.len()
        )));
    };
    let Some((parts, "")) = split_tuple(point_text) else {
        return Err(MathError::new(USAGE));
    };
    let [pa, pb] = parts[..] else {
        return Err(MathError::new(format!("The point is 2 numbers, ({a}, {b}); this has {}", parts.len())));
    };
    let point = [number(&parse_with(pa, defs)?)?, number(&parse_with(pb, defs)?)?];
    let names = [a.name(), b.name()];
    let (height, slopes) = value_and_slopes(&surface.expr, &names, &point)?;
    let plane_expr = linear_expr(height, &names, &point, &slopes);
    let plane = parse_equation_with(&format!("{} = {plane_expr}", surface.output), &Definitions::default())?;
    let slopes = [slopes[0], slopes[1]];
    Ok(Tangent { text: text.to_string(), surface, point, height, slopes, plane })
}
