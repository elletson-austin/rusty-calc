//! What a bare row (a formula on a line of its own) is, checked without keeping anything:
//! a system of ODEs, a map, a field operation, a value (a point, vector or matrix), an answer, or
//! a formula the lines under it can draw. Read apart from `reading.rs`, which holds what
//! each kind of line means.

use mathcore::{
    Definitions, MathError, is_map, is_ode, is_parametric, parse_map_with, parse_ode_with,
    vector_operation_value,
};

use crate::plot::{Color, Plot};
use crate::vector_rows::names_a_value;

/// Whether the bare row `formula` works: `Err` is its message, for the ⚠ in the gutter.
pub(crate) fn check(formula: &str, resolved: &Definitions, color: Color) -> Result<(), MathError> {
    if is_map(formula) {
        return parse_map_with(formula, resolved).map(|_| ());
    }
    if is_ode(formula) {
        return parse_ode_with(formula, resolved).map(|_| ());
    }
    if let Some(vector) = vector_operation_value(formula, resolved) {
        // `curl(F)` on its own names a field and draws nothing (Step 9b)
        return vector.map(|_| ());
    }
    if !is_parametric(formula) && names_a_value(formula, resolved) {
        // `P + v` or `A*B` on its own names a point, vector or matrix: draws nothing
        return Ok(());
    }
    // checked by drawing it; an operation that works out is an answer even if it can't be
    // drawn (`diff(sin(t)*t, t)`: plots use x, y, z), and a `plot` under it says why
    Plot::from_text(formula, resolved, color)
        .map(|_| ())
        .or_else(|e| if crate::display::is_an_answer(formula, resolved) { Ok(()) } else { Err(e) })
}
