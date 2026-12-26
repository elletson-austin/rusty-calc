//! A map row and the line under it (docs/design/maps.md): `x -> cos(x)`, then
//! `from 1 steps 30`. The row draws nothing itself, like a system of ODEs.

use mathcore::{Definitions, MathError, Space, Type, formula_type, is_map, parse_map_with, parse_run_with};

use super::Style;
use crate::plot::{Color, Plot};

/// The line under a map row draws its run; every other style says what does.
pub(super) fn draw(
    formula: &str,
    style: &Style,
    defs: &Definitions,
    color: Color,
) -> Result<Plot, MathError> {
    let map = parse_map_with(formula, defs)?;
    let Style::Solution { from } = style else {
        return Err(MathError::new(format!(
            "{} doesn't draw a map: under it, from x0 steps n",
            style.short_form_word()
        )));
    };
    Plot::orbit(parse_run_with(&map, from, defs)?, color)
}

/// A `from` line under a system: `steps` is a map's word.
pub(super) fn not_a_system(from: &str) -> Result<(), MathError> {
    if from.split_whitespace().any(|w| w.eq_ignore_ascii_case("steps")) {
        return Err(MathError::new(
            "steps n belongs under a map (x -> f(x)); a system's solution has step h and for t from a to b",
        ));
    }
    Ok(())
}

/// What a line that draws a run has to say beside it: that it takes no step at all.
pub(super) fn warning(plot: &Plot) -> Option<String> {
    let run = plot.orbit_of()?;
    (!run.map().holds(run.start()))
        .then(|| "the map's condition doesn't hold at the start, so it takes no step".to_string())
}

/// A bare row's type: ℝ → ℝ for a map, else the formula's.
pub(super) fn row_type(formula: &str, defs: &Definitions) -> Option<Type> {
    if is_map(formula) {
        return Some(Type::map(Space::REAL, Space::REAL));
    }
    formula_type(formula, defs).ok()
}
