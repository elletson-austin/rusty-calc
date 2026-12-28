//! A value over a grid and the line under it (docs/design/maps.md): `w = c^2 + 1`, then
//! `plot colormap`.

use mathcore::{Coloring, MathError};

use super::Style;
use crate::plot::{Color, Plot};

/// `plot colormap` colors the values; every other style says so.
pub(super) fn draw(coloring: Coloring, name: &str, style: &Style, color: Color) -> Result<Plot, MathError> {
    if !matches!(style, Style::Plot { colormap: true }) {
        return Err(MathError::new(format!(
            "{} is a value at each of {}'s points: it draws as plot colormap, not {}",
            name.trim(),
            coloring.points(),
            style.short_form_word()
        )));
    }
    Plot::coloring(coloring, color)
}

/// Why the flat picture isn't drawn (the line still reads, and the cursor still works).
pub(super) fn warning(plot: &Plot) -> Option<String> {
    let coloring = plot.coloring_of()?;
    if let Err(why) = coloring.shader() {
        return Some(format!("no picture: {why}"));
    }
    (!coloring.grid().resolvable()).then(|| {
        "no picture: the points are closer together than the GPU's numbers can tell apart".to_string()
    })
}
