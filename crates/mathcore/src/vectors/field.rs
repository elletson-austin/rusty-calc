//! Vector fields (Step 9a, docs/design/vectors.md): `F(x, y, z) = (x, y, z)`, a shaped value
//! above `Expr` (docs/design/values.md, decisions 1 and 3): its parameters and one scalar
//! `Expr` per component. `Expr` itself doesn't change.
//!
//! ```text
//! F(x, y, z) = (e1, e2, e3)     Definition ──resolve──▶ Resolved::Vector (definitions.rs)
//! F(1, 2, 3).x                  text ──rewrite_components──▶ Fˣ(1, 2, 3): the x component, a function
//! F                             ──vector_field──▶ VectorField: what `arrows` draws
//! ```
//! The text side, `.x` and the hidden component functions, is `lang/components.rs`.
//! text is rewritten before it.

use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::plot::axis::Axis;
use crate::plot::equation::Equation;

/// If `text` is one call of a vector field, `F(1, 2, 3)`, as a whole: its name and how many
/// components it has. What `show` prints as a vector.
#[must_use]
pub fn vector_call(text: &str, defs: &Definitions) -> Option<(String, usize)> {
    let text = text.trim();
    let name: String = text.chars().take_while(|c| c.is_alphabetic()).collect();
    let count = *defs.vectors().get(&name)?;
    let args = text[name.len()..].trim_start();
    if !args.starts_with('(') {
        return None;
    }
    // the first parenthesis closes at the very end
    let mut depth = 0usize;
    for (i, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return (i + 1 == args.len()).then_some((name, count));
                }
            }
            _other => {}
        }
    }
    None
}

/// If `text` is a field operation giving a vector field as a whole (`curl(F)`, `grad(f)`,
/// `nabla f`, `cross(F, G)`; Step 9b), how many components that field has, or why it doesn't
/// work out. `None` for any other text. A bare row of one names a field and draws nothing.
#[must_use]
pub fn vector_operation_value(text: &str, defs: &Definitions) -> Option<Result<usize>> {
    crate::work_out::vector_operation_value(text, defs)
}

/// A vector field ready to draw: ℝ² → ℝ² in x, y, or ℝ³ → ℝ³ in x, y, z, one compiled
/// component each; or ∇f of a graph, in its two inputs (y, z for x = f(y, z)).
#[derive(Debug, Clone, PartialEq)]
pub struct VectorField {
    name: String,
    /// The inputs, and the directions of the components, in order.
    axes: Vec<Axis>,
    values: Values,
}

/// How a field's value at a point is found.
#[derive(Debug, Clone, PartialEq)]
enum Values {
    /// One compiled function per component.
    Components(Vec<Compiled>),
    /// ∇ of one compiled function, by dual numbers at each point (D1): no formula is built,
    /// so it draws where `diff` has no rule (`min`), as the gradient arrows always did.
    GradientOf(Compiled),
}

impl VectorField {
    /// The field's name, as defined.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The axes of its inputs, which are its components' directions: x, y (, z) for a
    /// named field.
    #[must_use]
    pub fn axes(&self) -> &[Axis] {
        &self.axes
    }

    /// How many inputs and components: 2 or 3.
    #[must_use]
    pub fn dimension(&self) -> usize {
        self.axes.len()
    }

    /// F at `point` (one number per axis, in `axes()` order): its components in that
    /// order, then 0 for a plane field's third. A component is NaN where it's undefined
    /// (for a gradient: where f has no partial, a kink).
    #[must_use]
    pub fn at(&self, point: &[f64]) -> [f64; 3] {
        let mut value = [0.0; 3];
        match &self.values {
            Values::Components(compiled) => {
                for (slot, component) in value.iter_mut().zip(compiled) {
                    *slot = component.eval(point);
                }
            }
            Values::GradientOf(f) => {
                for (slot, partial) in value.iter_mut().zip(f.gradient_at(point)) {
                    *slot = partial;
                }
            }
        }
        value
    }

    /// How many nodes one evaluation of F visits: a gradient's one dual-number pass per
    /// input, each worth `DUAL_COST` evaluations of f.
    #[must_use]
    pub fn cost(&self) -> f64 {
        match &self.values {
            Values::Components(compiled) => compiled.iter().map(Compiled::cost).sum(),
            Values::GradientOf(f) => f.cost() * DUAL_COST * self.axes.len() as f64,
        }
    }
}

/// The vector field `name`, to draw its arrows. To be drawn, its parameters must be the axes
/// in order: `F(x, y)` or `F(x, y, z)`.
pub fn vector_field(name: &str, defs: &Definitions) -> Result<VectorField> {
    let Some((params, parts)) = defs.vector(name) else {
        return Err(MathError::new(format!("{name} isn't a vector field")));
    };
    let axes = ["x", "y", "z"];
    if params.iter().map(String::as_str).ne(axes[..params.len()].iter().copied()) {
        return Err(MathError::new(format!(
            "To draw {name} with arrows, its parameters must be x, y (or x, y, z), in that order, \
             like {name}(x, y, z); they are {}",
            params.join(", ")
        )));
    }
    from_components(name, parts.into_iter().cloned().collect())
}

/// A field from its components, in x, y (two) or x, y, z (three): `name` is what it was
/// written as (a field's name, or a system's text).
pub(crate) fn from_components(name: &str, components: Vec<Expr>) -> Result<VectorField> {
    let axes = [Axis::X, Axis::Y, Axis::Z];
    let axes = axes[..components.len().min(axes.len())].to_vec();
    let names: Vec<&str> = axes.iter().map(|a| a.name()).collect();
    let compiled = components.iter().map(|c| compile(c, &names)).collect::<Result<Vec<_>>>()?;
    Ok(VectorField { name: name.to_string(), axes, values: Values::Components(compiled) })
}

/// ∇f of a graph `eq` (z = f(x, y), or over any two axes: x = f(y, z)) as a field (R3d2: a
/// `gradient` line is the arrows of ∇f), in the equation's inputs: its partials at each
/// point by dual numbers, as `Equation::gradient_at` (D1). Named `∇f`.
///
/// # Errors
/// Not two inputs.
pub fn gradient_field(eq: &Equation) -> Result<VectorField> {
    if eq.inputs.len() != 2 {
        return Err(MathError::new(format!(
            "A gradient needs 2 input variable(s); '{}' has {}",
            eq.text,
            eq.inputs.len()
        )));
    }
    let names: Vec<&str> = eq.inputs.iter().map(|a| a.name()).collect();
    let f = compile(&eq.expr, &names)?;
    Ok(VectorField { name: "∇f".to_string(), axes: eq.inputs.clone(), values: Values::GradientOf(f) })
}
