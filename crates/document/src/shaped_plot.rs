//! A point or vector drawn (Step 9c, docs/design/vectors-matrices.md): a `dot` or an `arrow
//! [from Q]` line under its definition. Moved out of plot.rs, as vector_arrows.rs was.
//!
//! ```text
//! P = (2, 1)             a point:  `dot` (a labelled dot, draggable: R2), `arrow` (from the origin to P)
//! v = vector(2, 1)       a vector: `arrow` (from the origin), `dot` (at its tip)
//!     arrow from Q       a point P: the arrow from Q to P; a vector v: from Q to Q + v
//! ```
//! A plain `plot` under either is the default: a dot for a point, an arrow for a vector.

use mathcore::{Definitions, MathError, Result, Shaped, Tag, parse_shaped};

use crate::plot::{Color, Plot, PlotKind};
use crate::reading::Style;

impl Plot {
    /// The point or vector `name`, drawn as a dot (a point's is draggable) or, for
    /// `PlotKind::Arrow`, an arrow from the origin or from `from`'s point.
    pub fn shaped(
        name: &str,
        kind: PlotKind,
        from: Option<&str>,
        defs: &Definitions,
        color: Color,
    ) -> Result<Plot> {
        if kind == PlotKind::Point && from.is_some() {
            return Err(MathError::new("only an arrow has a from"));
        }
        let draw = ShapedDraw::read(name, from, defs)?.drawn_as(kind)?;
        Ok(Plot::of_shaped(draw, kind, color))
    }
}

/// A named point, vector or matrix's drawing: `dot`, `arrow [from Q]`, or the default for a
/// plain `plot` (a dot for a point, an arrow for a vector, the moved grid for a matrix, Step
/// 9e), and `morph s` and `eigen` for a matrix.
pub(crate) fn draw_shaped(name: &str, style: &Style, defs: &Definitions, color: Color) -> Result<Plot> {
    if defs.matrix(name).is_some() {
        return match style {
            Style::Plot { colormap: false } => Plot::matrix(name, PlotKind::Grid, None, defs, color),
            Style::Morph { t } => Plot::matrix(name, PlotKind::Morph, Some(t), defs, color),
            Style::Eigen => Plot::matrix(name, PlotKind::Eigen, None, defs, color),
            Style::Plot { colormap: true }
            | Style::Contour { .. }
            | Style::Tangent { .. }
            | Style::Gradient { .. }
            | Style::Hessdet { .. }
            | Style::Critical
            | Style::Extrema { .. }
            | Style::Solution { .. }
            | Style::Arrows { .. }
            | Style::Slopes { .. }
            | Style::Particles(_)
            | Style::Equilibria
            | Style::Eigenvectors
            | Style::Separatrices
            | Style::Dots
            | Style::Dot
            | Style::Arrow { .. } => {
                Err(MathError::new(format!("{name} is a matrix: draw it with plot, morph s or eigen")))
            }
        };
    }
    // named, or written out (`P + v`, R3c)
    let Some(value) = defs.shaped(name).cloned().or_else(|| parse_shaped(name, defs).ok().flatten()) else {
        return Err(if matches!(style, Style::Morph { .. } | Style::Eigen) {
            MathError::new(format!("{} draws a matrix; {name} isn't one", style.short_form_word()))
        } else {
            MathError::new(format!("{name} isn't a point or a vector"))
        });
    };
    match style {
        Style::Dot => Plot::shaped(name, PlotKind::Point, None, defs, color),
        Style::Arrow { from } => Plot::shaped(name, PlotKind::Arrow, from.as_deref(), defs, color),
        Style::Plot { colormap: false } => match value.tag() {
            Tag::Point => Plot::shaped(name, PlotKind::Point, None, defs, color),
            Tag::Vector => Plot::shaped(name, PlotKind::Arrow, None, defs, color),
        },
        Style::Plot { colormap: true }
        | Style::Contour { .. }
        | Style::Tangent { .. }
        | Style::Gradient { .. }
        | Style::Hessdet { .. }
        | Style::Critical
        | Style::Extrema { .. }
        | Style::Solution { .. }
        | Style::Arrows { .. }
        | Style::Slopes { .. }
        | Style::Particles(_)
        | Style::Equilibria
        | Style::Eigenvectors
        | Style::Separatrices
        | Style::Dots => Err(MathError::new(format!(
            "{name} is a {}: draw it with dot or arrow [from Q]",
            value.tag().word()
        ))),
        Style::Morph { .. } | Style::Eigen => Err(MathError::new(format!(
            "{} draws a matrix; {name} is a {}",
            style.short_form_word(),
            value.tag().word()
        ))),
    }
}

/// What a point or vector's drawing line shows: its value, read when the line was.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapedDraw {
    /// The definition's name, or the value as written: its label, and the line dragging
    /// rewrites when it's `named`.
    pub name: String,
    pub value: Shaped,
    /// An arrow's `from`: its text as typed, and its value (a point).
    pub from: Option<(String, Shaped)>,
    /// Whether it is a defined point's (draggable), not a value written out (`P + v`).
    pub named: bool,
}

impl ShapedDraw {
    /// A drawing of the point or vector `name`, with an arrow's `from` text if it has one.
    pub fn read(name: &str, from: Option<&str>, defs: &Definitions) -> Result<ShapedDraw> {
        // a named one, or one written out (`P + v`, `(1, 2)`: R3c), which can't be dragged
        let (value, named) = match defs.shaped(name) {
            Some(value) => (value.clone(), true),
            None => match parse_shaped(name, defs) {
                Ok(Some(value)) => (value, false),
                Ok(None) | Err(_) => {
                    return Err(MathError::new(format!(
                        "{name} isn't a point or a vector: define it first, like {name} = (2, 1) or {name} = vector(2, 1)"
                    )));
                }
            },
        };
        if value.position().is_none() {
            return Err(MathError::new(format!(
                "{name} isn't a point you can draw: its coordinates are not numbers"
            )));
        }
        let from = match from {
            None => None,
            Some(text) => {
                let text = text.trim();
                let origin = match parse_shaped(text, defs)? {
                    Some(origin) if origin.position().is_some() => origin,
                    Some(_) | None => {
                        return Err(MathError::new(format!(
                            "arrow from needs a point, like arrow from (1, 1) or arrow from Q; '{text}' isn't one"
                        )));
                    }
                };
                Some((text.to_string(), origin))
            }
        };
        Ok(ShapedDraw { name: name.to_string(), value, from, named })
    }

    /// This drawing as a plot of `kind` would have it: a dot has no `from`; only a dot and an
    /// arrow draw a point or vector.
    pub fn drawn_as(&self, kind: PlotKind) -> Result<ShapedDraw> {
        match kind {
            PlotKind::Point => Ok(ShapedDraw { from: None, ..self.clone() }),
            PlotKind::Arrow => Ok(self.clone()),
            PlotKind::Curve
            | PlotKind::Surface { .. }
            | PlotKind::Contour { .. }
            | PlotKind::Parametric
            | PlotKind::Critical
            | PlotKind::Extrema
            | PlotKind::Solution
            | PlotKind::Orbit
            | PlotKind::Domain
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes
            | PlotKind::Particles
            | PlotKind::Grid
            | PlotKind::Morph
            | PlotKind::Eigen
            | PlotKind::Equilibria
            | PlotKind::Eigenvectors
            | PlotKind::Separatrices
            | PlotKind::Roots => Err(MathError::new(format!(
                "{} is a {}; it can be drawn as a dot or an arrow",
                self.name,
                self.tag().word()
            ))),
        }
    }

    /// ` from Q`, what an arrow's legend label says after its name; empty without a `from`.
    #[must_use]
    pub fn origin_words(&self) -> String {
        self.from.as_ref().map_or_else(String::new, |(text, _)| format!(" from {text}"))
    }

    /// Where an arrow starts: the origin, or its `from` point (3 coordinates, z = 0 in the
    /// plane).
    #[must_use]
    pub fn tail(&self) -> [f64; 3] {
        self.from.as_ref().and_then(|(_, origin)| origin.position()).unwrap_or([0.0; 3])
    }

    /// Where an arrow ends: a point's position (so `arrow from Q` under P is the arrow from
    /// Q to P), or a vector added to its tail.
    #[must_use]
    pub fn tip(&self) -> [f64; 3] {
        let at = self.value.position().unwrap_or([0.0; 3]);
        match self.value.tag() {
            Tag::Point => at,
            Tag::Vector => {
                let tail = self.tail();
                [0, 1, 2].map(|i| tail[i] + at[i])
            }
        }
    }

    /// Where a dot is: the point, or a vector's tip from the origin.
    #[must_use]
    pub fn dot_at(&self) -> [f64; 3] {
        self.value.position().unwrap_or([0.0; 3])
    }

    /// The tag: whether this is a point (a dot by default, draggable) or a vector.
    #[must_use]
    pub fn tag(&self) -> Tag {
        self.value.tag()
    }
}
