//! Tangent plots: `tangent z = f(x, y) at (a, b)`, the surface, the point and the plane as an
//! equation (parse_tangent_with). The linearization itself, `linearize` and the written-out
//! `tangent(f, a)`, is in `linearization.rs` (O7b).

use crate::defined::Definitions;
use crate::equation::{Equation, parse_equation_with};
use crate::lang::components::split_tuple;
use crate::lang::error::{MathError, Result};
use crate::linearization::{linear_expr, number, value_and_slopes};
use crate::work_out::parse_with;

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
