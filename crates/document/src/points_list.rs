//! A list of points as data: what a `critical(f)` or `extrema(f, g = c)` line in x, y and z
//! answers, the same for the command bar (the cells joined as text) and the display column
//! (each cell set as math).

use std::fmt;

use mathcore::{Expr, long_decimals};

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
    /// A decimal beside a long exact value, `-1.87939`.
    Decimal(String),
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
        self.rows.iter().map(|row| line(row)).collect()
    }
}

/// A row as text.
pub(crate) fn line(row: &[Cell]) -> String {
    row.iter().map(ToString::to_string).collect()
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Words(text) | Cell::Name(text) | Cell::Decimal(text) => f.write_str(text),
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

/// An exact point, `(x, y) = (…)`, then `≈ (…)` where a coordinate is long, then a family's
/// whole numbers, then each of `outcomes` (what its value and type are there).
pub(crate) fn exact_row(
    names: &[&str],
    at: &[Expr],
    indices: &[String],
    outcomes: Vec<Vec<Cell>>,
) -> Vec<Cell> {
    let names = names.iter().map(|n| Cell::Name((*n).to_string())).collect();
    let coordinates = at.iter().cloned().map(Cell::Formula).collect();
    let mut row = vec![Cell::Tuple(names), Cell::Relation('='), Cell::Tuple(coordinates)];
    if let Some(decimals) = point_decimals(at, indices) {
        row.extend([Cell::Relation('≈'), Cell::Tuple(decimals.into_iter().map(Cell::Decimal).collect())]);
    }
    if !indices.is_empty() {
        row.push(Cell::Family(indices.to_vec()));
    }
    for (i, outcome) in outcomes.into_iter().enumerate() {
        row.push(words(if i == 0 { ", " } else { ", or " }));
        row.extend(outcome);
    }
    row
}

/// `name = value`, and `≈ …` where the value is long.
pub(crate) fn exact_value(name: &str, value: &Expr, indices: &[String]) -> Vec<Cell> {
    let mut cells = vec![Cell::Name(name.to_string()), Cell::Relation('='), Cell::Formula(value.clone())];
    if let Some(decimals) = point_decimals(std::slice::from_ref(value), indices) {
        cells.push(Cell::Relation('≈'));
        cells.extend(decimals.into_iter().map(Cell::Decimal));
    }
    cells
}

/// The decimals of values read together (`long_decimals`); none for a family's, which are
/// many numbers.
pub(crate) fn point_decimals(values: &[Expr], indices: &[String]) -> Option<Vec<String>> {
    if indices.is_empty() { long_decimals(values) } else { None }
}
