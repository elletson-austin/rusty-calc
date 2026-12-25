//! A matrix drawn (Steps 9e and 9f, docs/design/vectors-matrices.md, decision 5): the lines
//! under its definition.
//!
//! ```text
//! A = [[2, 1], [1, 3]]
//!     plot             the grid moved by A over the grey one; where î and ĵ land (A's columns)
//!     morph s          the grid at (1 − s)I + sA, s a constant (a slider from 0 to 1)
//!     eigen            the real eigenvector lines through the origin, each with its λ
//! ```
//!
//! Only a 2×2 matrix draws (in the 2D view). A 3×3 one is drawn in 3D, which is for later: its
//! line says so as a note and draws nothing; so does an `eigen` line whose eigenvalues are
//! complex (there is no line to draw) or whose eigenspace is the whole plane (every direction
//! is an eigenvector). The data here is numbers; `render` turns them into meshes.

use mathcore::{Coverage, Definitions, EigenLine, MathError, Matrix, Refusal, Result, Verdict, eigen};

use crate::plot::{Color, Plot, PlotKind};

/// What a matrix's drawing line shows.
#[derive(Debug, Clone, PartialEq)]
pub enum MatrixView {
    /// The grid moved by the matrix, and where î and ĵ land.
    Grid,
    /// The grid at (1 − s)I + sA, with s the constant `slider`'s value now.
    Morph { slider: String, t: f64 },
    /// The real eigenvector lines (2×2 only; empty when there are none to draw).
    Eigen { lines: Vec<EigenLine> },
}

/// A matrix and how it is drawn, read when the line was.
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixDraw {
    /// The definition's name: its label.
    pub name: String,
    /// The entries as numbers, n × n.
    pub entries: Vec<Vec<f64>>,
    pub view: MatrixView,
    /// What to say about how it was drawn, or why nothing is: shown under the line.
    pub note: Option<String>,
}

impl MatrixDraw {
    /// The 2×2 matrix to move the grid by, `None` for a bigger one (not drawn yet) or an
    /// `eigen` line. A morph's is the one at its s: (1 − s)I + sA.
    #[must_use]
    pub fn moved_by(&self) -> Option<[[f64; 2]; 2]> {
        let [[a, b], [c, d]] = <[[f64; 2]; 2]>::try_from(
            self.entries
                .iter()
                .map(|r| <[f64; 2]>::try_from(r.as_slice()).ok())
                .collect::<Option<Vec<_>>>()?,
        )
        .ok()?;
        match &self.view {
            MatrixView::Grid => Some([[a, b], [c, d]]),
            MatrixView::Morph { t, .. } => {
                let s = 1.0 - t;
                Some([[s + t * a, t * b], [t * c, s + t * d]])
            }
            MatrixView::Eigen { .. } => None,
        }
    }

    /// Whether this is drawn in the plane: a 2×2 matrix.
    #[must_use]
    pub fn is_plane(&self) -> bool {
        self.entries.len() == 2
    }

    /// Reads the matrix `name` and the line that draws it: `kind` is `Grid`, `Morph` (its
    /// `slider` the name of a constant) or `Eigen`.
    pub fn read(name: &str, kind: PlotKind, slider: Option<&str>, defs: &Definitions) -> Result<MatrixDraw> {
        let Some(matrix) = defs.matrix(name) else {
            return Err(MathError::new(format!(
                "{name} isn't a matrix: define it first, like {name} = [[1, 0], [0, 1]]"
            )));
        };
        if !matrix.is_square() || matrix.row_count() > 3 || matrix.row_count() < 2 {
            return Err(MathError::new(format!(
                "{name} is {}: a matrix is drawn as a transformation, 2×2 in the plane (3×3 in space, later)",
                matrix.shape()
            )));
        }
        let entries = matrix.numbers().map_err(|e| MathError::new(format!("{name}: {e}")))?;
        let n = entries.len();
        let (view, note) = match (kind, slider) {
            (PlotKind::Grid, _) => (MatrixView::Grid, None),
            (PlotKind::Morph, Some(slider)) => {
                (MatrixView::Morph { slider: slider.to_string(), t: constant(slider, defs)? }, None)
            }
            (PlotKind::Morph, None) => return Err(MathError::new("morph needs its constant: morph s")),
            (PlotKind::Eigen, _) if n == 2 => eigen_view(matrix, name)?,
            (PlotKind::Eigen, _) => (MatrixView::Eigen { lines: Vec::new() }, None),
            (_, _) => {
                return Err(MathError::new(format!(
                    "{name} is a matrix: draw it with plot, morph s or eigen"
                )));
            }
        };
        let note = note.or_else(|| {
            (n == 3).then(|| {
                format!("{name} is 3×3: matrices of space are drawn in the 3D view, which isn't built yet")
            })
        });
        Ok(MatrixDraw { name: name.to_string(), entries, view, note })
    }
}

/// The value of the constant `name`, which `morph` follows (finite: `Definitions` refuses a
/// constant that isn't).
fn constant(name: &str, defs: &Definitions) -> Result<f64> {
    match defs.value(name) {
        Some(value) => Ok(value.to_f64()),
        None => Err(MathError::new(format!(
            "{name} isn't a constant with a number in it: add a line {name} = 0.5, which gets a slider (morph {name} follows it)"
        ))),
    }
}

/// No eigenvector lines, and why as the line's note.
fn nothing(why: Refusal) -> (MatrixView, Option<String>) {
    (MatrixView::Eigen { lines: Vec::new() }, Some(why.to_string()))
}

/// The eigenvector lines of a 2×2 matrix, and a note where there is nothing to draw.
fn eigen_view(matrix: &Matrix, name: &str) -> Result<(MatrixView, Option<String>)> {
    let (found, coverage) = match eigen(matrix, name)? {
        Verdict::Found(found) => (found.value, found.coverage),
        // no answer is said on the line, as a row says it: nothing to draw, and no error
        Verdict::None(proof) => return Ok(nothing(Refusal::None(proof.to_string()))),
        Verdict::CantTell(why) => return Ok(nothing(Refusal::CantTell(why))),
    };
    let lines = found.lines()?;
    let mut notes = Vec::new();
    if let Coverage::Some(why) = coverage {
        notes.push(format!("{name}: {}", why.detail));
    }
    if !found.non_real.is_empty() {
        let values: Vec<String> = found.non_real.iter().map(ToString::to_string).collect();
        notes.push(format!(
            "{name} has complex eigenvalues (λ = {}): no real eigenvector line to draw",
            values.join(" or ")
        ));
    }
    for line in lines.iter().filter(|l| l.directions.len() >= 2) {
        notes.push(format!(
            "every direction is an eigenvector of {name} (λ = {}): it only scales the plane",
            tidy(line.value)
        ));
    }
    let lines: Vec<EigenLine> = lines.into_iter().filter(|l| l.directions.len() == 1).collect();
    Ok((MatrixView::Eigen { lines }, (!notes.is_empty()).then(|| notes.join("; "))))
}

/// A number as short text: `3`, `-0.5`, `1.618034`.
pub(crate) fn tidy(value: f64) -> String {
    crate::format::format_g(value, 6)
}

impl Plot {
    /// The matrix `name` drawn by the line `kind` (`Grid`, `Morph` with its constant `slider`,
    /// or `Eigen`).
    pub fn matrix(
        name: &str,
        kind: PlotKind,
        slider: Option<&str>,
        defs: &Definitions,
        color: Color,
    ) -> Result<Plot> {
        Ok(Plot::of_matrix(MatrixDraw::read(name, kind, slider, defs)?, kind, color))
    }
}
