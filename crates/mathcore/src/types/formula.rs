//! The type of a formula written on a row of its own (R3a): what the editor's bare rows
//! are, as `types.rs` writes it. A definition's type is `Definitions::type_of`.
//!
//! ```text
//! y = sin(x), x = y^2, y = 3 ℝ → ℝ          a graph (an equation in at most one axis)
//! sin(a), f(3), 3            ℝ              a constant row: its value (still drawn as y = c)
//! z = x^2 + y^2, x*y         ℝ² → ℝ         an equation in two axes
//! (cos(t), sin(t))           ℝ → ℝ²         a curve in t
//! (u, v, u*v)                ℝ² → ℝ³        a surface in u and v (R3f)
//! (1, 2), P + v              ℝ²             a point or vector
//! A*B, jacobian(F)           ℝ^(2×2), ℝ² → ℝ^(2×2)
//! grad(f), curl(F)           ℝ² → ℝ², ℝ³ → ℝ³
//! x' = y, y' = -x            ℝ² → ℝ²        a system: its state to its rates
//! y' = t*y, y' = -y            ℝ × ℝ → ℝ      time apart: on the right, or one equation (R3c)
//! ```
//!
//! Read the same way `document`'s bare rows are, so the type is of what the row draws. A
//! formula that is only an answer (`diff(sin(t)*t, t)`: no plot uses t) has no type yet:
//! an error, as reading it as a plot gives.

use std::collections::BTreeSet;

use crate::definitions::set::Definitions;
use crate::lang::error::Result;
use crate::lang::expr::free_vars;
use crate::ode::{is_ode, parse_ode_with};
use crate::plot::equation::parse_equation_with;
use crate::plot::parametric::{Tuple, is_parametric, parse_tuple_with};
use crate::types::value::{Space, Type, set_of};
use crate::work_out::shape_out::{Value, constant, parse_value_and_inputs};
use crate::work_out::vector_operation_shape;

/// The type of the formula `text`, read against `defs`, or why it doesn't read.
pub fn formula_type(text: &str, defs: &Definitions) -> Result<Type> {
    if is_ode(text) {
        let system = parse_ode_with(text, defs)?;
        let state = Space::reals(system.dimension());
        let time = system.independent();
        // one equation keeps time apart always: its solutions and slopes are drawn over
        // (time, state), and ℝ → ℝ is a graph's type (R3c)
        let timed =
            system.dimension() == 1 || system.rates().iter().any(|rate| free_vars(rate).contains(time));
        let output = state.over(set_of(system.rates()));
        return Ok(if timed {
            Type::from_product(vec![Space::REAL, state], output)
        } else {
            Type::map(state, output)
        });
    }
    if let Some(shape) = vector_operation_shape(text, defs) {
        let (inputs, outputs) = shape?;
        return Ok(Type::map(Space::reals(inputs), Space::reals(outputs)));
    }
    if is_parametric(text) {
        return Ok(match parse_tuple_with(text, defs)? {
            Tuple::Curve(curve) => {
                let output = Space::reals(curve.components.len()).over(set_of(&curve.components));
                if curve.fixed_point().is_some() {
                    Type::value(output)
                } else {
                    Type::map(Space::REAL, output)
                }
            }
            // R3f: a surface in u and v
            Tuple::Surface(surface) => {
                Type::map(Space::reals(2), Space::reals(3).over(set_of(&surface.components)))
            }
        });
    }
    // R3g: a named surface's name, with its range (`S for u from 0 to pi`)
    if let Some(surface) = crate::plot::parametric::parse_named_surface(text, defs) {
        return Ok(Type::map(Space::reals(2), Space::reals(3).over(set_of(&surface?.components))));
    }
    if text.contains('=') {
        return equation_type(text, defs);
    }
    match parse_value_and_inputs(text, defs, &BTreeSet::new())? {
        (Value::Shaped(shaped), _) => Ok(constant(shaped, defs)?.ty()),
        (Value::Matrix(matrix), inputs) => Ok(matrix.ty(inputs.len())),
        (Value::Scalar(_), _) => {
            // a constant row (`sin(theta)`, `f(3)`) is its value: ℝ (the user, 2026-12-12).
            // It still draws as the graph y = c (`document`'s styles read a number so).
            let equation = parse_equation_with(text, defs)?;
            if equation.inputs.is_empty() {
                Ok(Type::value(Space::REAL.over(set_of([&equation.expr]))))
            } else {
                equation_type(text, defs)
            }
        }
    }
}

/// An equation's type: a graph over its inputs, one axis at least (`y = 3` is a line, the
/// graph of a constant; plots draw an equation in no axis as a curve).
fn equation_type(text: &str, defs: &Definitions) -> Result<Type> {
    let equation = parse_equation_with(text, defs)?;
    let inputs = equation.inputs.len().max(1);
    Ok(Type::map(Space::reals(inputs), Space::REAL.over(set_of([&equation.expr]))))
}
