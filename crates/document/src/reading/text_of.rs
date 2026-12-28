//! A line's text written back from its shape.

use super::{Shape, Style};
use crate::commands::Command;

/// The text of a drawing line or formula row, written back from its shape: what actions
/// use to change one part of a line (a contour's interval, a tangent's point, the formula)
/// and keep the rest as the reader reads it. `None` for any other kind of line.
pub(crate) fn text_of(shape: &Shape) -> Option<String> {
    let row = |formula: &str, style: &Style| match style {
        Style::Plot { colormap } => {
            Command::Plot { equation: formula.to_string(), colormap: *colormap, color: None }.to_string()
        }
        Style::Contour { interval, bold } => {
            let command = Command::Contour {
                equation: formula.to_string(),
                interval: *interval,
                bold: *bold,
                color: None,
            };
            command.to_string()
        }
        Style::Tangent { at } => format!("tangent {formula} at {at}"),
        Style::Gradient { normed } => format!("gradient {formula}{}", if *normed { " normed" } else { "" }),
        Style::Hessdet { interval, bold } => {
            let (equation, interval, bold) = (formula.to_string(), *interval, *bold);
            Command::Hessdet { equation, interval, bold, color: None }.to_string()
        }
        // never a row of its own: these lines are only ever indented under their system
        Style::Critical
        | Style::Extrema { .. }
        | Style::Solution { .. }
        | Style::Arrows { .. }
        | Style::Slopes { .. }
        | Style::Particles(_)
        | Style::Dot
        | Style::Arrow { .. }
        | Style::Morph { .. }
        | Style::Eigen
        | Style::Equilibria
        | Style::Eigenvectors
        | Style::Separatrices
        | Style::Dots => style.short_form(),
    };
    match shape {
        Shape::Function(formula) => Some(formula.clone()),
        Shape::Row { formula, style } => Some(row(formula, style)),
        Shape::Indented { style, own: None } => Some(style.short_form()),
        Shape::Indented { style, own: Some(formula) } => Some(row(formula, style)),
        Shape::Blank
        | Shape::Comment
        | Shape::Definition(_)
        | Shape::Solve(_)
        | Shape::Space(_)
        | Shape::Error(_) => None,
    }
}
