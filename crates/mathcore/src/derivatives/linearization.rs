//! Linearization: f at a point, and `tangent(f, a)` written out while parsing (O7b).
//!
//! ```text
//! linearize(f, [x, y], [a, b])  →  f(a, b) + f_x(a, b)·(x − a) + f_y(a, b)·(y − b)
//! tangent(f, a)                    the function: a line in x, written out while parsing
//! tangent(f, a, b)                 … a plane in x and y
//! ```
//!
//! Split out of `tangent.rs` (the plot: `tangent z = f(x, y) at (a, b)`, which reads its
//! text with equations and definitions) so that `work_out.rs`, which writes `tangent(f, a)`
//! out, needn't import the file that parses with `work_out`.
//!
//! The coefficients are worked out as numbers, so the result reads like a textbook's
//! (`5 + 2*(x - 1) + 4*(y - 2)`) and costs three terms to evaluate. The point has to be
//! numbers (or defined constants), so the result doesn't depend on where it's evaluated.

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, format_number, free_vars};
use crate::lang::number::Number;
use crate::numeric::compile::compile;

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
pub(crate) fn value_and_slopes(f: &Expr, vars: &[&str], point: &[f64]) -> Result<(f64, Vec<f64>)> {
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
pub(crate) fn linear_expr(value: f64, vars: &[&str], point: &[f64], slopes: &[f64]) -> Expr {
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
pub(crate) fn number(expr: &Expr) -> Result<f64> {
    if !free_vars(expr).is_empty() {
        return Err(MathError::new(format!("tangent: the point has to be numbers, not {expr}")));
    }
    let value = compile(expr, &[])?.eval(&[]);
    if !value.is_finite() {
        return Err(MathError::new(format!("tangent: the point has to be finite, not {expr}")));
    }
    Ok(value)
}
