//! The editor's lines, and what they mean (Revision R, E1; docs/design/editor.md, "E1 design").
//!
//! ```text
//! [Line] (what the user wrote, plus each line's style)
//!    ──read──▶ Reading { resolved definitions, one LineReading per line }
//! ```
//!
//! `read` is pure and reads every line at once: definitions resolve across all of them,
//! in any order, and an indented line draws the formula of the row above it. A line that
//! doesn't work out becomes an `Item::Error` with its message and never stops the others.
//!
//! ```text
//! a = 2                    Definition
//! z = x^2 + a*y^2          Function: a formula, drawing nothing itself
//!     plot                 Plot (the surface of line 2)
//!     contour 5            Plot (its contours, every 5)
//! plot y = sin(x)          Plot: a row that draws itself (the shorthand)
//! lorenz                   Error: a preset, typed in the command bar (5e5)
//! # notes                  Comment
//! ```

use mathcore::{
    Definition, Definitions, MathError, Problem, Refusal, Type, is_definition, is_map, is_ode, is_parametric,
    meaning, parse_equation_with, parse_hessdet_with, parse_restrictions, parse_solution_with,
    parse_tangent_with, plane_field, split_restrictions, split_tangent_text, system_of,
};

mod answered;
mod blocks;
mod coloring;
mod maps;
mod nested;
mod style;
mod text_of;
mod unanswered;
pub(crate) use blocks::{block_of, nested_under, row_of, rows};
pub use nested::{MAX_INDENT, NESTED_USAGE};
use nested::{nested_problem, nested_shape, parents};
pub(crate) use style::Style;
pub(crate) use text_of::text_of;

use unanswered::unanswered;

use crate::actions::checked_definition;
use crate::commands::{self, Command};
use crate::document::SliderRange;
use crate::line_words::{arrow_words, contour_levels, field_words};
use crate::particle_options::ParticleOptions;
use crate::plot::{Color, NoDots, Plot, PlotKind};

/// The most lines a document holds (the same limit as a file's).
pub const MAX_LINES: usize = crate::script::MAX_LINES;

/// One line of the editor: what the user wrote, and its style. The document keeps each
/// line's id beside it (`Entry`), as bookkeeping.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// 0 for a row, 1 for a line that draws the row above it.
    pub indent: u8,
    /// Exactly as typed, without the indentation.
    pub text: String,
    /// The gutter dot's color, and its plot's.
    pub color: Color,
    /// A hidden plot isn't drawn, read out or dragged; it's still read like any line.
    pub hidden: bool,
    /// A numeric constant's slider range, if one was set (`slider a 0 5`).
    pub slider: Option<SliderRange>,
}

impl Line {
    pub fn new(indent: u8, text: impl Into<String>, color: Color) -> Line {
        Line { indent, text: text.into(), color, hidden: false, slider: None }
    }
}

/// What one line is.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Blank,
    /// `# …`
    Comment,
    /// `a = 2`, `f(x, y) = …`
    Definition(Definition),
    /// A formula on a row of its own (`z = x^2`, `(cos(t), sin(t))`): it draws nothing
    /// itself; the lines indented under it draw it. Holds the formula as typed.
    Function(String),
    /// A row that is one `solve(…)` call, as typed, and its answer: it draws nothing; the
    /// display column shows the answer.
    Solve {
        call: String,
        answer: Box<mathcore::Verdict<mathcore::Solved>>,
    },
    /// A line that draws: a shorthand row (`plot z = x^2`, `contour z = … every 5`) or an
    /// indented line (`plot`, `contour 5`, `tangent at (1, 2)`).
    /// Boxed: a plot holds several expressions, far bigger than the other items.
    Plot(Box<Plot>),
    /// A formula or definition with an `integrate` that has no answer: the display column
    /// says so (none, proven, or can't tell and why). No ⚠: it is an answer.
    Unanswered(Refusal),
    /// What's wrong with the line, for the ⚠ in the gutter. It draws nothing.
    Error(String),
}

/// What one line means, and a warning to show beside it (the line still works).
#[derive(Debug, Clone, PartialEq)]
pub struct LineReading {
    pub item: Item,
    pub warning: Option<String>,
    /// Where a parse error is, as a character position in the line's own text (not in the
    /// formula it was parsed from), for underlining. `None`: no error, or one with no
    /// position, or one blamed on another line's definition.
    pub error_at: Option<usize>,
    /// The value's type, for a definition or a formula row that has one (R3a: `f : ℝ² → ℝ`,
    /// `P ∈ ℝ²`). `None` for a line that draws (decision 8 of R3: drawing lines show none),
    /// a line with an error, and a formula that is only an answer.
    pub ty: Option<Type>,
}

/// A parse error's position in the line's `text`. `formula` is the part that was parsed
/// (found in `text`); an equation's sides are parsed apart, so its position counts from
/// after the first `=`. `None` when the message blames a definition, not this text.
fn position_of(error: &MathError, text: &str, formula: &str, defs: &Definitions) -> Option<usize> {
    let pos = error.pos?;
    if !defs.broken_names_in(formula).is_empty() {
        return None;
    }
    let start = text.rfind(formula)?;
    let start = text[..start].chars().count();
    let inside = formula.chars().position(|c| c == '=').map_or(0, |at| at + 1);
    Some(start + inside + pos)
}

/// What all the lines mean: one `LineReading` per line, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reading {
    resolved: Definitions,
    lines: Vec<LineReading>,
}

impl Reading {
    /// Every definition that works out, resolved: what formulas are read against.
    #[must_use]
    pub fn resolved(&self) -> &Definitions {
        &self.resolved
    }

    /// One per line, in the same order as the lines.
    #[must_use]
    pub fn lines(&self) -> &[LineReading] {
        &self.lines
    }
}

/// The plot of `formula` drawn in `style`: exactly the plot typing the long form makes
/// (`contour <formula> every 5`, `tangent <formula> at (1, 2)`).
pub(crate) fn draw(
    formula: &str,
    style: &Style,
    defs: &Definitions,
    color: Color,
) -> Result<Plot, MathError> {
    if is_map(formula) {
        return maps::draw(formula, style, defs, color);
    }
    if let Some(found) = mathcore::coloring_of(formula, defs) {
        return coloring::draw(found?, formula, style, color);
    }
    // the style against the value's type, a plain `plot` as its default (R3c)
    let ty = crate::styles::type_of(formula, defs);
    let style = &match &ty {
        Some(ty) => {
            let who = if defs.type_of(formula.trim()).is_some() {
                formula.trim().to_string()
            } else {
                format!("'{}'", formula.trim())
            };
            crate::styles::check(style, ty, &who, None).map_err(MathError::new)?
        }
        None => style.clone(),
    };
    // a point typed as coordinates, `(1, 2)`, plotted as a curve list is (draggable by its text)
    let literal = is_parametric(formula) && matches!(style, Style::Plot { .. });
    let point =
        !literal && ty.as_ref().is_some_and(|ty| crate::styles::drawn(ty) == crate::styles::Drawn::Point);
    // a point, vector or matrix, named or written (`P + v`), whatever line it is under
    // (Steps 9c, 9e)
    if point
        || defs.shaped(formula).is_some()
        || defs.matrix(formula).is_some()
        || matches!(style, Style::Dot | Style::Arrow { .. } | Style::Morph { .. } | Style::Eigen)
    {
        return crate::shaped_plot::draw_shaped(formula, style, defs, color);
    }
    let field_style = matches!(
        style,
        Style::Solution { .. }
            | Style::Arrows { .. }
            | Style::Slopes { .. }
            | Style::Particles(_)
            | Style::Equilibria
            | Style::Eigenvectors
            | Style::Separatrices
    );
    let named_field = defs.vectors().contains_key(formula.trim());
    if field_style && !named_field && !is_ode(formula) {
        return Err(MathError::new(format!(
            "{} draws a system or a named field: name it, g = {}, and draw g",
            style.short_form_word(),
            formula.trim()
        )));
    }
    // a named field draws as the system it is (R3e, decision 7): `system_of`
    match style {
        Style::Plot { colormap: false } => Plot::from_text(formula, defs, color),
        Style::Plot { colormap: true } => {
            let plot = Plot::from_text(formula, defs, color)?;
            match plot.kind() {
                PlotKind::Surface { .. } => plot.with_kind(PlotKind::Surface { colormap: true }),
                other => Err(MathError::new(format!(
                    "colormap colours a surface by height; '{}' is a {}",
                    plot.text(),
                    other.name()
                ))),
            }
        }
        Style::Contour { interval, bold } => {
            let kind = PlotKind::Contour { interval: *interval, bold: *bold };
            Plot::new(parse_equation_with(formula, defs)?, color, kind)
        }
        Style::Tangent { at } => {
            Plot::tangent(parse_tangent_with(&format!("{formula} at {at}"), defs)?, color)
        }
        Style::Gradient { normed } => Plot::gradient(parse_equation_with(formula, defs)?, *normed, color),
        Style::Hessdet { interval, bold } => {
            Plot::hessdet(parse_hessdet_with(formula, defs)?, color, *interval, *bold)
        }
        Style::Critical => Plot::new(parse_equation_with(formula, defs)?, color, PlotKind::Critical),
        Style::Extrema { on } => Plot::extrema(&parse_equation_with(formula, defs)?, on, defs, color),
        Style::Solution { from } => {
            maps::not_a_system(from)?;
            let system = system_of(formula, defs)?;
            Plot::solution(parse_solution_with(&system, from, defs)?, color)
        }
        // a vector field's name draws that field (Step 9a), and so does a system in x, y, z
        // (R3c); anything else is a system in the plane
        Style::Arrows { normed, phase: false, density }
            if let Some(field) = crate::vector_arrows::arrows_field(formula, defs) =>
        {
            Plot::vector_arrows(field?, *normed, *density, color)
        }
        Style::Arrows { density: Some(_), .. } => {
            Err(MathError::new("density is for a vector field's arrows, F(x, y) = (…, …)"))
        }
        Style::Arrows { normed, phase, density: None } => Plot::field(
            plane_field(&system_of(formula, defs)?, *phase)?,
            color,
            PlotKind::Arrows { normed: *normed },
        ),
        Style::Slopes { phase } => {
            Plot::field(plane_field(&system_of(formula, defs)?, *phase)?, color, PlotKind::Slopes)
        }
        Style::Particles(options) => Plot::particles(&system_of(formula, defs)?, *options, color),
        Style::Equilibria => Plot::equilibria(&system_of(formula, defs)?, color),
        Style::Eigenvectors => {
            Plot::equilibria(&system_of(formula, defs)?, color)?.with_kind(PlotKind::Eigenvectors)
        }
        Style::Separatrices => {
            Plot::equilibria(&system_of(formula, defs)?, color)?.with_kind(PlotKind::Separatrices)
        }
        // under a solve row only (`read_indented`)
        Style::Dots => Err(MathError::new(DOTS_USAGE)),
        // a named point, vector or matrix (Steps 9c, 9e), taken care of at the top
        Style::Dot | Style::Arrow { .. } | Style::Morph { .. } | Style::Eigen => {
            crate::shaped_plot::draw_shaped(formula, style, defs, color)
        }
    }
}

/// What a line looks like before anything is resolved.
pub(crate) enum Shape {
    Blank,
    Comment,
    Definition(Definition),
    /// A shorthand row: its formula and how it draws it.
    Row {
        formula: String,
        style: Style,
    },
    /// A bare formula on a row.
    Function(String),
    /// A row that is one `solve(…)` call.
    Solve(String),
    /// A row that is one `critical(…)` or `extrema(…)` call, as typed.
    Space(String),
    /// An indented drawing line: how it draws, and a formula if it writes its own.
    Indented {
        style: Style,
        own: Option<String>,
    },
    Error(String),
}

/// Command words that act on the document or the view: typed in the command bar, never
/// written as a line.
const BAR_COMMANDS: [&str; 17] = [
    "help", "slider", "remove", "hide", "unhide", "clear", "show", "add", "set", "view", "range", "scale",
    "undo", "redo", "new", "open", "save",
];

/// The words an indented drawing line reads that aren't commands' words (`RESERVED_NAMES`):
/// the editor colors them as keywords on an indented line (`critical points`, `extrema on`,
/// `particles speed seed 3`, `from 0.5 steps 1000 skip 500`). Not reserved: `dot(F, G)` is a function and `on`, `seed` may be
/// names elsewhere. A test checks every word of `INDENTED_USAGE` and `PARTICLES_USAGE` is
/// here or reserved. `rk` is the letters of `rk2` and `rk4` (the colorer reads a run of
/// letters apart from the digits after it).
pub const LINE_WORDS: [&str; 12] =
    ["points", "on", "phase", "density", "dot", "speed", "trails", "method", "seed", "euler", "rk", "skip"];

/// What an indented line can say: every form, so its words are the line language's (`LINE_WORDS`).
pub const INDENTED_USAGE: &str = "an indented line draws its formula: plot [colormap], contour [every n], tangent at (a, b), gradient [normed], hessdet [every n], critical points, extrema on g = c, from (a, b), arrows [normed] [density n] [phase], slopes [phase], particles [n] [speed] [trails], dot, arrow [from Q], morph s, eigen, equilibria, dots";

/// What a `lorenz` line in the editor says: the preset is a command (Step 5e5).
pub const PRESET_HINT: &str = "lorenz is a preset: type lorenz in the command bar, and it writes its lines here (constants, the system, its particles)";

/// And a `mandelbrot` line.
pub const MANDELBROT_HINT: &str = "mandelbrot is a preset: type mandelbrot in the command bar, and it writes its lines here (the points, the map, its run)";

/// A `dots` line anywhere but under a solve row.
const DOTS_USAGE: &str = "dots draws the roots of a solve row";

/// Reads every line (see the module comment). Always one `LineReading` per line.
#[must_use]
pub fn read(lines: &[Line]) -> Reading {
    let rows = rows(lines);
    let parents = parents(lines);
    let shapes: Vec<Shape> =
        lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                if i < MAX_LINES {
                    shape_of(line)
                } else {
                    Shape::Error(format!("at most {MAX_LINES} lines"))
                }
            })
            .collect();

    // definitions first: every other line is read against them
    let definition_lines: Vec<usize> = shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Shape::Definition(_)))
        .map(|(i, _)| i)
        .collect();
    let definitions: Vec<Definition> = definition_lines
        .iter()
        .map(|&i| match &shapes[i] {
            Shape::Definition(d) => d.clone(),
            _ => unreachable!("only definition lines were picked"),
        })
        .collect();
    let (resolved, problems) = Definitions::resolve_each(&definitions);
    let line_of = |name: &str| -> usize {
        let index = definitions.iter().position(|d| d.name() == name).expect("a broken name is defined");
        definition_lines[index] + 1
    };
    // an error, saying which definition is to blame when it's a broken one
    let explain = |e: MathError, text: &str| -> String {
        match resolved.broken_names_in(text).first() {
            Some(name) => format!("uses {name}, which has an error on line {}", line_of(name)),
            None => e.to_string(),
        }
    };

    let mut readings: Vec<LineReading> = Vec::with_capacity(lines.len());
    for (i, (line, shape)) in lines.iter().zip(&shapes).enumerate() {
        let mut error_at = None;
        let (item, warning) = match shape {
            Shape::Blank => (Item::Blank, None),
            Shape::Comment => (Item::Comment, None),
            Shape::Error(message) => (Item::Error(message.clone()), None),
            Shape::Definition(definition) => {
                let index = definition_lines.iter().position(|&d| d == i).expect("a definition line");
                let item = match &problems[index] {
                    None => Item::Definition(definition.clone()),
                    Some(problem) => Item::Error(describe(problem, &definitions, &definition_lines)),
                };
                (item, None)
            }
            Shape::Function(formula) => {
                let item = match crate::bare_rows::check(formula, &resolved, line.color) {
                    Ok(()) => Item::Function(formula.clone()),
                    Err(e) => {
                        error_at = position_of(&e, &line.text, formula, &resolved);
                        Item::Error(explain(e, formula))
                    }
                };
                (item, None)
            }
            Shape::Solve(call) => (crate::solve_rows::item(call, &resolved, &explain), None),
            Shape::Space(call) => (crate::space_search::item(call, &resolved, line.color, &explain), None),
            Shape::Row { formula, style } => {
                let item = match draw(formula, style, &resolved, line.color) {
                    Ok(plot) => Item::Plot(Box::new(plot)),
                    Err(e) => {
                        error_at = position_of(&e, &line.text, formula, &resolved);
                        Item::Error(explain(e, formula))
                    }
                };
                (item, None)
            }
            Shape::Indented { style, .. }
                if line.indent == 2
                    && let Some(message) = nested_problem(style, parents[i], &shapes, &readings) =>
            {
                (Item::Error(message), None)
            }
            Shape::Indented { style, own } => read_indented(
                rows[i],
                style,
                own.as_deref(),
                &shapes,
                &readings,
                &resolved,
                line.color,
                &explain,
            ),
        };
        // a drawing line's restriction (`{…}` at its end), read against the definitions
        let (item, warning) = match (item, region_of(line)) {
            (Item::Plot(plot), Some(region)) => {
                match parse_restrictions(region, &resolved).and_then(|r| plot.with_restriction(r)) {
                    Ok(plot) => (Item::Plot(Box::new(plot)), warning),
                    Err(e) => {
                        error_at = position_of(&e, &line.text, region, &resolved);
                        (Item::Error(explain(e, region)), None)
                    }
                }
            }
            (item, _) => (item, warning),
        };
        let item = unanswered(shape, item, &resolved);
        if matches!(item, Item::Unanswered(_)) {
            error_at = None;
        }
        let ty = match &item {
            Item::Definition(definition) => resolved.type_of(definition.name()),
            Item::Function(formula) => maps::row_type(formula, &resolved),
            Item::Blank
            | Item::Comment
            | Item::Solve { .. }
            | Item::Plot(_)
            | Item::Unanswered(_)
            | Item::Error(_) => None,
        };
        readings.push(LineReading { item, warning, error_at, ty });
    }
    Reading { resolved, lines: readings }
}

/// An indented line `i`: it draws the formula of the row above it (`row`), or its own
/// formula with a warning.
#[allow(clippy::too_many_arguments)] // all plain inputs of one step of `read`
fn read_indented(
    row: Option<usize>,
    style: &Style,
    own: Option<&str>,
    shapes: &[Shape],
    readings: &[LineReading],
    defs: &Definitions,
    color: Color,
    explain: &dyn Fn(MathError, &str) -> String,
) -> (Item, Option<String>) {
    let error = |message: String| (Item::Error(message), None);
    let Some(row) = row else {
        return error("an indented line belongs under a formula".to_string());
    };
    let n = row + 1;
    if matches!(readings[row].item, Item::Unanswered(_)) {
        return error(format!("line {n} has no value to draw: see its answer"));
    }
    if matches!(readings[row].item, Item::Error(_)) {
        return error(format!("line {n} has an error"));
    }
    if matches!(style, Style::Dots) {
        let (Shape::Solve(call), Item::Solve { answer, .. }) = (&shapes[row], &readings[row].item) else {
            return error(DOTS_USAGE.to_string());
        };
        return match Plot::roots(call, answer, defs, color) {
            Ok(plot) => (Item::Plot(Box::new(plot)), None),
            Err(NoDots::System) => error(format!("dots draws one equation's roots; line {n} is a system")),
            Err(NoDots::Unknown(unknown)) => {
                error(format!("dots draws roots in x; line {n} solves for {unknown}"))
            }
            Err(NoDots::Error(e)) => error(explain(e, call)),
        };
    }
    let (row_formula, row_style) = match &shapes[row] {
        Shape::Function(formula) => (formula.as_str(), None),
        Shape::Row { formula, style } => (formula.as_str(), Some(style)),
        // a vector field is drawn by name (Step 9a)
        Shape::Definition(d) if defs.vectors().contains_key(d.name()) => (d.name(), None),
        // and a value at every point of a grid (maps.md)
        Shape::Definition(d) if defs.values_at(d.name()).is_some() => (d.name(), None),
        // so is a point or a vector (Step 9c), and a matrix (Step 9e)
        Shape::Definition(d) if defs.shaped(d.name()).is_some() || defs.matrix(d.name()).is_some() => {
            (d.name(), None)
        }
        // a value of a type nothing draws (R3g: R : ℝ → ℝ^(2×2), f : ℝ^(n×n) → ℝ) says so
        Shape::Definition(d)
            if let Some(ty) = defs.type_of(d.name())
                && crate::styles::drawn(&ty) == crate::styles::Drawn::Undrawn =>
        {
            return error(format!(
                "{} is {ty} (line {n}): nothing draws it; use it in a formula, {}(…)",
                d.name(),
                d.name()
            ));
        }
        Shape::Definition(_) => {
            return error(format!("an indented line belongs under a formula (line {n} is a definition)"));
        }
        Shape::Solve(_) => return error(format!("line {n} is a solve: it has an answer, nothing to draw")),
        Shape::Space(_) => return error(format!("line {n} lists its points and draws them itself")),
        Shape::Blank | Shape::Comment | Shape::Indented { .. } | Shape::Error(_) => {
            unreachable!("the row is none of these, or has an error")
        }
    };

    let (formula, warning) = match own {
        None => {
            let warning = (row_style == Some(style)).then(|| format!("line {n} already draws this"));
            (row_formula, warning)
        }
        Some(own) if meaning(own) == meaning(row_formula) => {
            (row_formula, Some(format!("repeats line {n}'s formula; `{}` says the same", style.short_form())))
        }
        Some(own) => (
            own,
            Some(format!("plots its own formula, not line {n}'s, so it won't follow edits to line {n}")),
        ),
    };
    // the style against the type of what it draws (R3c): the one check, naming the value
    let (ty, who, line) = match (own, &shapes[row]) {
        (Some(own), _) => (crate::styles::type_of(own, defs), format!("'{own}'"), None),
        (None, Shape::Definition(d)) => (defs.type_of(d.name()), d.name().to_string(), Some(n)),
        (None, _) => (crate::styles::type_of(row_formula, defs), format!("line {n}"), None),
    };
    // values over a grid have their own check (`coloring::draw`): their type is one value's
    let colored = defs.values_at(formula.trim()).is_some();
    if !colored
        && let Some(ty) = ty
        && let Err(message) = crate::styles::check(style, &ty, &who, line)
    {
        return error(message);
    }
    match draw(formula, style, defs, color) {
        Ok(plot) => {
            let warning = warning.or_else(|| maps::warning(&plot)).or_else(|| coloring::warning(&plot));
            (Item::Plot(Box::new(plot)), warning)
        }
        Err(e) => error(explain(e, formula)),
    }
}

/// A definition's problem, with line numbers where it points at another line.
fn describe(problem: &Problem, definitions: &[Definition], lines: &[usize]) -> String {
    match problem {
        Problem::Duplicate { name, first } => {
            format!("{name} is already defined on line {}", lines[*first] + 1)
        }
        Problem::UsesBroken(indices) => {
            let first = indices[0];
            format!("uses {}, which has an error on line {}", definitions[first].name(), lines[first] + 1)
        }
        Problem::ParameterIsDefined(_) | Problem::Circular(_) | Problem::Invalid(_) | Problem::TooMany => {
            problem.to_string()
        }
    }
}

/// What a line looks like from its text and indent alone.
pub(crate) fn shape_of(line: &Line) -> Shape {
    let text = line.text.trim();
    if text.is_empty() {
        return Shape::Blank;
    }
    if text.starts_with('#') {
        return Shape::Comment;
    }
    if line.indent > MAX_INDENT {
        return Shape::Error("a line can be indented at most twice".to_string());
    }
    // a restriction (`{…}` at the end) is read apart (`region_of`), and only a drawing line
    // takes one; on a formula or a definition, the braces are its own conditions, part of
    // the formula (`f(x) = x^2/x {x ≠ 0}`: C2c′, one language for both)
    let (bare, region) = split_restrictions(text);
    let shape = shape_of_text(bare, line.indent);
    match (&shape, region) {
        (_, None) | (Shape::Row { .. } | Shape::Indented { .. } | Shape::Error(_), Some(_)) => shape,
        (Shape::Function(_) | Shape::Definition(_) | Shape::Solve(_) | Shape::Space(_), Some(_)) => {
            shape_of_text(text, line.indent)
        }
        (Shape::Blank | Shape::Comment, Some(region)) => {
            Shape::Error(format!("a restriction goes at the end of a drawing line: plot {region}"))
        }
    }
}

/// The restriction at the end of a line (`{0 <= x <= 1}{y > 0}`), if it has one; comments
/// and blank lines have none.
pub(crate) fn region_of(line: &Line) -> Option<&str> {
    let text = line.text.trim();
    if text.starts_with('#') {
        return None;
    }
    split_restrictions(text).1
}

/// What a line looks like from its text (without its restriction) and indent.
fn shape_of_text(text: &str, indent: u8) -> Shape {
    if text.is_empty() {
        return Shape::Blank;
    }
    let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let (word, rest) = (word.to_lowercase(), rest.trim());
    if indent == 1 {
        return indented_shape(&word, rest);
    }
    if indent == 2 {
        return nested_shape(&word, rest);
    }
    match word.as_str() {
        // `solve(x^2 = 2, x)` has an `=`, but it's no definition: a row of its own
        _ if crate::solve_rows::is_solve_call(text) => Shape::Solve(text.to_string()),
        // `extrema(f, g = c)` has an `=` too
        _ if crate::space_search::is_space_call(text) => Shape::Space(text.to_string()),
        "plot" | "contour" | "tangent" | "gradient" | "hessdet" => row_shape(text),
        // a preset writes several lines: run it from the command bar (5e5, decision 9)
        "lorenz" | "preset" => Shape::Error(PRESET_HINT.to_string()),
        "mandelbrot" => Shape::Error(MANDELBROT_HINT.to_string()),
        "add" if rest.eq_ignore_ascii_case("lorenz") => Shape::Error(PRESET_HINT.to_string()),
        "add" if rest.eq_ignore_ascii_case("mandelbrot") => Shape::Error(MANDELBROT_HINT.to_string()),
        // a grid is named: `c = grid(…)`
        w if w.starts_with("grid(") && !is_definition(text) && !is_map(text) => {
            Shape::Error("name the points: c = grid(a, b, n)".to_string())
        }
        w if BAR_COMMANDS.contains(&w) => {
            Shape::Error(format!("'{w}' is a command: type it in the command bar"))
        }
        // `x' = y, …` has an `=` and a name on its left, but it's a system (Step 5)
        // and `x -> …` may hold one in `<=`
        _ if is_ode(text) || is_map(text) => Shape::Function(text.to_string()),
        _ if is_definition(text) => match checked_definition(text) {
            Ok(definition) => Shape::Definition(definition),
            Err(message) => Shape::Error(message),
        },
        _ => Shape::Function(text.to_string()),
    }
}

/// A shorthand row (`plot …`, `contour … every 5`, `tangent … at …`, `gradient … normed`),
/// read by the command bar's parser, so it reads exactly as typing it does.
fn row_shape(text: &str) -> Shape {
    match commands::parse(text) {
        Ok(Command::Plot { equation, colormap, .. }) => {
            Shape::Row { formula: equation, style: Style::Plot { colormap } }
        }
        Ok(Command::Contour { equation, interval, bold, .. }) => {
            Shape::Row { formula: equation, style: Style::Contour { interval, bold } }
        }
        Ok(Command::Gradient { equation, normed, .. }) => {
            Shape::Row { formula: equation, style: Style::Gradient { normed } }
        }
        Ok(Command::Hessdet { equation, interval, bold, .. }) => {
            Shape::Row { formula: equation, style: Style::Hessdet { interval, bold } }
        }
        Ok(Command::Tangent { text, .. }) => match tangent_parts(&text) {
            Some((formula, at)) => Shape::Row { formula, style: Style::Tangent { at } },
            None => Shape::Error("Usage: tangent <surface> at (a, b)".to_string()),
        },
        Ok(_) => unreachable!("plot, contour, tangent, gradient and hessdet lines read as those commands"),
        Err(commands::ParseError::Message(message)) => Shape::Error(message),
    }
}

/// `z = x^2 at (1, 2)` → (`z = x^2`, `(1, 2)`).
fn tangent_parts(text: &str) -> Option<(String, String)> {
    split_tangent_text(text)?;
    let (formula, at) = text.trim().rsplit_once(" at ")?;
    Some((formula.trim().to_string(), at.trim().to_string()))
}

/// An indented line: `plot`, `contour [every] n`, `tangent at (a, b)`, `gradient [normed]`,
/// or one of those with a formula of its own (`contour z = x*y every 5`).
fn indented_shape(word: &str, rest: &str) -> Shape {
    let usage = || Shape::Error(INDENTED_USAGE.to_string());
    // with a formula of its own: read like the shorthand row it would be
    let with_own = |text: String| match row_shape(&text) {
        Shape::Row { formula, style } => Shape::Indented { style, own: Some(formula) },
        other => other,
    };
    match word {
        "plot" if rest.is_empty() => Shape::Indented { style: Style::Plot { colormap: false }, own: None },
        "plot" if rest.eq_ignore_ascii_case("colormap") => {
            Shape::Indented { style: Style::Plot { colormap: true }, own: None }
        }
        "plot" => with_own(format!("plot {rest}")),
        "contour" => match contour_levels(rest) {
            Some((interval, bold)) => Shape::Indented { style: Style::Contour { interval, bold }, own: None },
            None => with_own(format!("contour {rest}")),
        },
        "tangent" => match rest.strip_prefix("at") {
            Some(at) if at.starts_with([' ', '(']) && !at.trim().is_empty() => {
                Shape::Indented { style: Style::Tangent { at: at.trim().to_string() }, own: None }
            }
            _ if rest.is_empty() => Shape::Error("Usage: tangent at (a, b)".to_string()),
            _ => with_own(format!("tangent {rest}")),
        },
        "gradient" if rest.is_empty() => {
            Shape::Indented { style: Style::Gradient { normed: false }, own: None }
        }
        "gradient" if rest.eq_ignore_ascii_case("normed") => {
            Shape::Indented { style: Style::Gradient { normed: true }, own: None }
        }
        "gradient" => with_own(format!("gradient {rest}")),
        "hessdet" => match contour_levels(rest) {
            Some((interval, bold)) => Shape::Indented { style: Style::Hessdet { interval, bold }, own: None },
            None => with_own(format!("hessdet {rest}")),
        },
        "critical" if rest.eq_ignore_ascii_case("points") => Shape::Indented { style: Style::Critical, own: None },
        "critical" => Shape::Error("Usage: critical points, under a surface z = f(x, y)".to_string()),
        "extrema" => match rest.strip_prefix("on") {
            Some(on) if on.starts_with(' ') && on.contains('=') => {
                Shape::Indented { style: Style::Extrema { on: on.trim().to_string() }, own: None }
            }
            Some(_) | None => Shape::Error(
                "Usage: extrema on g(x, y) = c, under a surface z = f(x, y); extrema(f, g = c) in the command bar lists them"
                    .to_string(),
            ),
        },
        "from" if rest.is_empty() => {
            Shape::Error("Usage: from (a, b), where the solution starts".to_string())
        }
        "from" => Shape::Indented { style: Style::Solution { from: rest.to_string() }, own: None },
        "arrows" => match arrow_words(rest) {
            Some((normed, phase, density)) => {
                Shape::Indented { style: Style::Arrows { normed, phase, density }, own: None }
            }
            None => Shape::Error(
                "Usage: arrows [normed] [phase] under a differential equation, arrows [normed] [density n] under a vector field"
                    .to_string(),
            ),
        },
        "slopes" => match field_words(rest, &["phase"]) {
            Some(words) => {
                Shape::Indented { style: Style::Slopes { phase: words.contains(&"phase") }, own: None }
            }
            None => Shape::Error("Usage: slopes [phase], under a differential equation".to_string()),
        },
        "dot" if rest.is_empty() => Shape::Indented { style: Style::Dot, own: None },
        "dot" => Shape::Error("Usage: dot, under a point or vector".to_string()),
        "dots" if rest.is_empty() => Shape::Indented { style: Style::Dots, own: None },
        "dots" => Shape::Error(DOTS_USAGE.to_string()),
        "arrow" if rest.is_empty() => Shape::Indented { style: Style::Arrow { from: None }, own: None },
        "arrow" => match rest.strip_prefix("from") {
            Some(from) if from.starts_with([' ', '(']) && !from.trim().is_empty() => Shape::Indented {
                style: Style::Arrow { from: Some(from.trim().to_string()) },
                own: None,
            },
            Some(_) | None => Shape::Error("Usage: arrow [from Q], under a point or vector; Q a point or (a, b)".to_string()),
        },
        "morph" if !rest.is_empty() && rest.chars().all(|c| c.is_alphanumeric() || c == '_') => {
            Shape::Indented { style: Style::Morph { t: rest.to_string() }, own: None }
        }
        "morph" => Shape::Error("Usage: morph s, under a 2×2 matrix; s a constant (a slider from 0 to 1)".to_string()),
        "eigen" if rest.is_empty() => Shape::Indented { style: Style::Eigen, own: None },
        "eigen" => Shape::Error("Usage: eigen, under a 2×2 matrix".to_string()),
        "equilibria" if rest.is_empty() => Shape::Indented { style: Style::Equilibria, own: None },
        "equilibria" => Shape::Error(
            "Usage: equilibria, under a system of two or three variables (x' = y, y' = -x) or a named field".to_string(),
        ),
        "particles" => match ParticleOptions::read(rest) {
            Ok(options) => Shape::Indented { style: Style::Particles(options), own: None },
            Err(message) => Shape::Error(message),
        },
        "eigenvectors" | "separatrices" => Shape::Error(format!("{word} goes under an equilibria line, indented once more")),
        _ => usage(),
    }
}
