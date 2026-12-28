//! Styles by type (R3c, docs/design/r3-typed-results.md; values.md, decision 12): which
//! styles draw a value of a type, which one a plain `plot` means, and the one message when
//! a style doesn't fit (decision 9).
//!
//! ```text
//! type                          drawn as   styles (default first)
//! ℝ → ℝ                         graph      plot, tangent at a
//! ℝ² → ℝ                        surface    plot, plot colormap, contour, tangent at (a, b),
//!                                          gradient, hessdet, critical points, extrema on g = c
//! ℝ → ℝ², ℝ³                    curve      plot
//! ℝ² → ℝ³                       parametric plot, plot colormap (R3f: a surface over its uv
//!                               surface    square)
//! ℝ², ℝ³                        point      dot (plot), arrow [from Q]
//! ℝⁿ → ℝⁿ, ℝ × ℝⁿ → ℝⁿ (n ≤ 3)  field      arrows (plot), from (a, b), slopes, particles,
//!                                          equilibria
//! ℝ^(2×2), ℝ^(3×3)              matrix     plot, morph s, eigen
//! ℝ                             number     none: shown on its line
//! ```
//!
//! A field is a named field (`F(x, y) = (…)`, `g = grad(f)`) or a system (`x' = y, y' = -x`;
//! `y' = -y` keeps time apart, ℝ × ℝ → ℝ). Whether a method draws every value a style fits
//! is the drawing's own message (a 4×4 matrix, a named field's `from` until R3e).

use mathcore::{Definitions, NumberSet, Shape, Space, Type, formula_type};

use crate::reading::Style;

/// How a value of a type is drawn: what its styles are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawn {
    Graph,
    Surface,
    Curve,
    /// A parametric surface ℝ² → ℝ³ (R3f).
    ParametricSurface,
    Point,
    Field,
    Matrix,
    /// A number: shown on its line, never drawn.
    Number,
    /// Anything else (ℝ³ → ℝ, ℂ → ℂ, a Jacobian): no drawing yet.
    Undrawn,
}

/// How `ty` is drawn.
pub(crate) fn drawn(ty: &Type) -> Drawn {
    let output = ty.output();
    if output.set == NumberSet::Complexes || ty.input().iter().any(|i| i.set == NumberSet::Complexes) {
        return Drawn::Undrawn;
    }
    let small = |n: usize| (2..=3).contains(&n);
    match (ty.input(), output.shape) {
        ([], Shape::Scalar) => Drawn::Number,
        ([], Shape::Vector(n)) if small(n) => Drawn::Point,
        ([], Shape::Matrix { rows, columns }) if rows == columns && small(rows) => Drawn::Matrix,
        ([input], Shape::Scalar) => match input.shape {
            Shape::Scalar => Drawn::Graph,
            Shape::Vector(2) => Drawn::Surface,
            Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix => Drawn::Undrawn,
        },
        ([input], Shape::Vector(n)) if small(n) => match input.shape {
            Shape::Scalar => Drawn::Curve,
            Shape::Vector(m) if m == n => Drawn::Field,
            Shape::Vector(2) if n == 3 => Drawn::ParametricSurface,
            Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix => Drawn::Undrawn,
        },
        // time kept apart: a system with time on the right, or one equation
        ([time, state], _)
            if time.shape == Shape::Scalar
                && *state == output
                && state.shape.count().is_some_and(|n| n <= 3) =>
        {
            Drawn::Field
        }
        (_, Shape::Scalar | Shape::Vector(_) | Shape::Matrix { .. } | Shape::SquareMatrix) => Drawn::Undrawn,
    }
}

impl Drawn {
    /// Its styles as they're written, the default first.
    fn styles(self) -> &'static [&'static str] {
        match self {
            Drawn::Graph => &["plot", "tangent at a"],
            Drawn::Surface => &[
                "plot",
                "plot colormap",
                "contour",
                "tangent at (a, b)",
                "gradient",
                "hessdet",
                "critical points",
                "extrema on g = c",
            ],
            Drawn::Curve => &["plot"],
            Drawn::ParametricSurface => &["plot", "plot colormap"],
            Drawn::Point => &["dot", "arrow [from Q]"],
            Drawn::Field => &["arrows", "from (a, b)", "slopes", "particles", "equilibria"],
            Drawn::Matrix => &["plot", "morph s", "eigen"],
            Drawn::Number | Drawn::Undrawn => &[],
        }
    }
}

/// What `style` draws: the kinds it fits, and how the message says them.
fn draws(style: &Style) -> (&'static [Drawn], &'static str) {
    match style {
        Style::Plot { colormap: false } => (
            &[
                Drawn::Graph,
                Drawn::Surface,
                Drawn::Curve,
                Drawn::ParametricSurface,
                Drawn::Point,
                Drawn::Field,
                Drawn::Matrix,
            ],
            "anything with a drawing",
        ),
        Style::Plot { colormap: true } => {
            (&[Drawn::Surface, Drawn::ParametricSurface], "a function ℝ² → ℝ or a surface ℝ² → ℝ³")
        }
        Style::Contour { .. }
        | Style::Gradient { .. }
        | Style::Hessdet { .. }
        | Style::Critical
        | Style::Extrema { .. } => (&[Drawn::Surface], "a function ℝ² → ℝ"),
        Style::Tangent { .. } => (&[Drawn::Graph, Drawn::Surface], "a function ℝ → ℝ or ℝ² → ℝ"),
        Style::Solution { .. }
        | Style::Arrows { .. }
        | Style::Slopes { .. }
        | Style::Particles(_)
        | Style::Equilibria
        | Style::Eigenvectors
        | Style::Separatrices => (&[Drawn::Field], "a field ℝⁿ → ℝⁿ or a system"),
        Style::Dot | Style::Arrow { .. } => (&[Drawn::Point], "a point or a vector, ℝ² or ℝ³"),
        Style::Morph { .. } | Style::Eigen => (&[Drawn::Matrix], "a square matrix, ℝ^(2×2) or ℝ^(3×3)"),
        // no value's style: a solve row's (`reading::read_indented`)
        Style::Dots => (&[], "the roots of a solve row"),
    }
}

/// `style` for a value of type `ty`, a plain `plot` as the type's default (a field's
/// arrows); or decision 9's message: "contour draws a function ℝ² → ℝ; g is ℝ² → ℝ²
/// (line 2). It draws as: arrows, from (a, b), slopes, particles". `who` names the value
/// (`g`, `line 2`, `'z = x*y'`), `line` is where it's defined when that isn't this line.
pub(crate) fn check(style: &Style, ty: &Type, who: &str, line: Option<usize>) -> Result<Style, String> {
    let kind = drawn(ty);
    let (fits, what) = draws(style);
    if !fits.contains(&kind) {
        let at = line.map_or(String::new(), |n| format!(" (line {n})"));
        let rest = match kind {
            Drawn::Number => "A number is shown on its line".to_string(),
            Drawn::Undrawn => "It has no drawing yet".to_string(),
            Drawn::Graph
            | Drawn::Surface
            | Drawn::Curve
            | Drawn::ParametricSurface
            | Drawn::Point
            | Drawn::Field
            | Drawn::Matrix => {
                format!("It draws as: {}", kind.styles().join(", "))
            }
        };
        return Err(format!("{} draws {what}; {who} is {ty}{at}. {rest}", word(style)));
    }
    if let (Style::Plot { colormap: false }, Drawn::Field) = (style, kind) {
        return Ok(Style::Arrows { normed: false, phase: false, density: None });
    }
    Ok(style.clone())
}

/// The type of what `formula` draws: a defined name's, or the formula's as a row reads it.
/// `None` when it doesn't read (drawing it says why).
pub(crate) fn type_of(formula: &str, defs: &Definitions) -> Option<Type> {
    // a number (a constant's name, a constant row: typed ℝ, its caption) draws as the
    // graph y = c, ℝ → ℝ
    let ty = defs.type_of(formula.trim()).or_else(|| formula_type(formula, defs).ok())?;
    Some(if drawn(&ty) == Drawn::Number { Type::map(Space::REAL, ty.output()) } else { ty })
}

/// How a message names `style`: its first word, `plot colormap` in full (a plain `plot`
/// fits more than a colormap does).
fn word(style: &Style) -> String {
    match style {
        Style::Plot { colormap: true } => "plot colormap".to_string(),
        Style::Plot { colormap: false }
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
        | Style::Dot
        | Style::Arrow { .. }
        | Style::Morph { .. }
        | Style::Eigen
        | Style::Equilibria
        | Style::Eigenvectors
        | Style::Separatrices
        | Style::Dots => style.short_form_word(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mathcore::Space;

    /// The table at the top of this file, case by case, and the sizes just past each edge
    /// (mutation testing, O8j: a guard forced to `true` passed every reading test).
    #[test]
    fn each_type_is_drawn_as_the_table_says() {
        let r = Space::reals;
        let value = |s: Space| drawn(&Type::value(s));
        let map = |i: Space, o: Space| drawn(&Type::map(i, o));
        assert_eq!(value(Space::REAL), Drawn::Number);
        assert_eq!(value(r(2)), Drawn::Point);
        assert_eq!(value(r(3)), Drawn::Point);
        assert_eq!(value(r(4)), Drawn::Undrawn);
        assert_eq!(value(Space::real_matrices(2, 2)), Drawn::Matrix);
        assert_eq!(value(Space::real_matrices(3, 3)), Drawn::Matrix);
        assert_eq!(value(Space::real_matrices(4, 4)), Drawn::Undrawn);
        assert_eq!(value(Space::real_matrices(2, 3)), Drawn::Undrawn);
        assert_eq!(map(Space::REAL, Space::REAL), Drawn::Graph);
        assert_eq!(map(r(2), Space::REAL), Drawn::Surface);
        assert_eq!(map(r(3), Space::REAL), Drawn::Undrawn);
        assert_eq!(map(Space::REAL, r(2)), Drawn::Curve);
        assert_eq!(map(Space::REAL, r(3)), Drawn::Curve);
        assert_eq!(map(Space::REAL, r(4)), Drawn::Undrawn);
        assert_eq!(map(r(2), r(2)), Drawn::Field);
        assert_eq!(map(r(3), r(3)), Drawn::Field);
        assert_eq!(map(r(3), r(2)), Drawn::Undrawn);
        assert_eq!(map(r(2), r(3)), Drawn::ParametricSurface);
        assert_eq!(map(r(4), r(4)), Drawn::Undrawn);
        let complex = Space::REAL.over(NumberSet::Complexes);
        assert_eq!(map(complex, complex), Drawn::Undrawn);
        assert_eq!(map(Space::REAL, complex), Drawn::Undrawn);
        assert_eq!(map(complex, Space::REAL), Drawn::Undrawn);
    }

    #[test]
    fn a_system_keeps_time_apart_up_to_three_states() {
        let r = Space::reals;
        let system =
            |time: Space, state: Space, out: Space| drawn(&Type::from_product(vec![time, state], out));
        assert_eq!(system(Space::REAL, Space::REAL, Space::REAL), Drawn::Field);
        assert_eq!(system(Space::REAL, r(3), r(3)), Drawn::Field);
        assert_eq!(system(Space::REAL, r(4), r(4)), Drawn::Undrawn);
        assert_eq!(system(r(2), r(2), r(2)), Drawn::Undrawn, "time is one number");
        assert_eq!(system(Space::REAL, r(2), r(3)), Drawn::Undrawn, "the state is what comes out");
        assert_eq!(system(Space::REAL, r(3), r(2)), Drawn::Undrawn);
    }
}
