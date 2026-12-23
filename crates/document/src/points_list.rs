//! A list of points as data: what a `critical(f)` or `extrema(f, g = c)` line in x, y and z
//! answers, the same for the command bar (the cells joined as text) and the display column
//! (each cell set as math).

use std::fmt;

use mathcore::Expr;

/// One piece of a row.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// Words and numbers, upright.
    Words(String),
    /// A variable's or a function's name.
    Name(String),
    /// `=`, or `≈` for a number found by a search.
    Relation(char),
    Formula(Expr),
    /// `(a, b, c)`.
    Tuple(Vec<Cell>),
    /// The whole numbers a family ranges over: `{m, k in Z}`.
    Family(Vec<String>),
}

/// A header saying how the points were found, then a row for each.
#[derive(Debug, Clone, PartialEq)]
pub struct PointList {
    pub header: String,
    pub rows: Vec<Vec<Cell>>,
    /// Whether a numeric search found them, in a range (else exactly, over everything).
    pub searched: bool,
}

impl PointList {
    /// Each row as the command bar prints it.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.rows.iter().map(|row| row.iter().map(ToString::to_string).collect()).collect()
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Words(text) | Cell::Name(text) => f.write_str(text),
            Cell::Relation(sign) => write!(f, " {sign} "),
            Cell::Formula(expr) => expr.fmt(f),
            Cell::Tuple(parts) => {
                f.write_str("(")?;
                for (i, part) in parts.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    part.fmt(f)?;
                }
                f.write_str(")")
            }
            Cell::Family(indices) => write!(f, " {{{} in Z}}", indices.join(", ")),
        }
    }
}

/// The cell `(x, y, z)`.
pub(crate) fn xyz() -> Cell {
    Cell::Tuple(["x", "y", "z"].into_iter().map(|n| Cell::Name(n.to_string())).collect())
}

/// Words.
pub(crate) fn words(text: impl Into<String>) -> Cell {
    Cell::Words(text.into())
}
