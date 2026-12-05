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
    Definition, Definitions, MathError, Problem, is_definition, is_ode, is_parametric, meaning,
    parse_equation_with, parse_hessdet_with, parse_ode_with, parse_restrictions, parse_solution_with,
    parse_tangent_with, plane_field, split_restrictions, split_tangent_text, vector_field,
};

use crate::actions::checked_definition;
use crate::commands::{self, Command};
use crate::document::Slider;
use crate::format::shortest;
use crate::line_words::{arrow_words, contour_interval, field_words};
use crate::particle_options::ParticleOptions;
use crate::plot::{Color, Plot, PlotKind};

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
    pub slider: Option<Slider>,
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
        answer: Box<mathcore::Answer>,
    },
    /// A line that draws: a shorthand row (`plot z = x^2`, `contour z = … every 5`) or an
    /// indented line (`plot`, `contour 5`, `tangent at (1, 2)`).
    /// Boxed: a plot holds several expressions, far bigger than the other items.
    Plot(Box<Plot>),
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

/// How a line draws a formula: the part of a plot line that isn't the formula.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Style {
    /// Its graph; a surface coloured by height when `colormap`.
    Plot {
        colormap: bool,
    },
    Contour {
        interval: Option<f64>,
    },
    /// The point, as typed after `at`: `(1, 2)` or `1`.
    Tangent {
        at: String,
    },
    Gradient {
        normed: bool,
    },
    /// The Hessian determinant's level curves.
    Hessdet {
        interval: Option<f64>,
    },
    /// Dots at the surface's critical points, each labelled max, min or saddle.
    Critical,
    /// An ODE's solution: the `from` line's text after `from` (`(1, 0) for t from 0 to 5`).
    Solution {
        from: String,
    },
    /// An ODE's field as arrows (Step 5c).
    Arrows {
        normed: bool,
        /// In the phase plane (5d).
        phase: bool,
        /// Arrows along each side of a vector field's grid (Step 9a): `density 5`.
        density: Option<u32>,
    },
    /// An ODE's field as slopes (Step 5c).
    Slopes {
        phase: bool,
    },
    /// An ODE's particles, moving (Step 5e3).
    Particles(ParticleOptions),
    /// A point or vector as a labelled dot (Step 9c); a named point's is draggable (R2).
    Dot,
    /// A point or vector as an arrow, from the origin or from `from`'s point (Step 9c).
    Arrow {
        from: Option<String>,
    },
    /// A matrix's grid at (1 − t)I + tA, `t` the name of a constant (Step 9e).
    Morph {
        t: String,
    },
    /// A matrix's real eigenvector lines (Step 9f).
    Eigen,
}

impl Style {
    /// The line's first word: `contour`, `arrow`, `morph`.
    pub(crate) fn short_form_word(&self) -> String {
        self.short_form().split_whitespace().next().unwrap_or_default().to_string()
    }

    /// The indented line that draws a row's formula this way: `contour every 5`.
    fn short_form(&self) -> String {
        match self {
            Style::Plot { colormap: false } => "plot".to_string(),
            Style::Plot { colormap: true } => "plot colormap".to_string(),
            Style::Contour { interval: None } => "contour".to_string(),
            Style::Contour { interval: Some(i) } => format!("contour every {}", shortest(*i)),
            Style::Tangent { at } => format!("tangent at {at}"),
            Style::Gradient { normed: false } => "gradient".to_string(),
            Style::Gradient { normed: true } => "gradient normed".to_string(),
            Style::Hessdet { interval: None } => "hessdet".to_string(),
            Style::Hessdet { interval: Some(i) } => format!("hessdet every {}", shortest(*i)),
            Style::Critical => "critical points".to_string(),
            Style::Solution { from } => format!("from {from}"),
            Style::Arrows { normed, phase, density } => {
                format!(
                    "arrows{}{}{}",
                    if *normed { " normed" } else { "" },
                    density.map_or(String::new(), |n| format!(" density {n}")),
                    if *phase { " phase" } else { "" }
                )
            }
            Style::Slopes { phase } => format!("slopes{}", if *phase { " phase" } else { "" }),
            Style::Particles(options) => format!("particles{}", options.words()),
            Style::Dot => "dot".to_string(),
            Style::Arrow { from: None } => "arrow".to_string(),
            Style::Arrow { from: Some(from) } => format!("arrow from {from}"),
            Style::Morph { t } => format!("morph {t}"),
            Style::Eigen => "eigen".to_string(),
        }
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
    // a named point, vector or matrix is drawn by name, whatever line it is under (Steps 9c, 9e)
    if defs.shaped(formula).is_some()
        || defs.matrix(formula).is_some()
        || matches!(style, Style::Dot | Style::Arrow { .. } | Style::Morph { .. } | Style::Eigen)
    {
        return crate::shaped_plot::draw_shaped(formula, style, defs, color);
    }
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
        Style::Contour { interval } => {
            Plot::new(parse_equation_with(formula, defs)?, color, PlotKind::Contour { interval: *interval })
        }
        Style::Tangent { at } => {
            Plot::tangent(parse_tangent_with(&format!("{formula} at {at}"), defs)?, color)
        }
        Style::Gradient { normed } => {
            Plot::new(parse_equation_with(formula, defs)?, color, PlotKind::Gradient { normed: *normed })
        }
        Style::Hessdet { interval } => Plot::hessdet(parse_hessdet_with(formula, defs)?, color, *interval),
        Style::Critical => Plot::new(parse_equation_with(formula, defs)?, color, PlotKind::Critical),
        Style::Solution { from } => {
            let system = parse_ode_with(formula, defs)?;
            Plot::solution(parse_solution_with(&system, from, defs)?, color)
        }
        // a vector field's name draws that field (Step 9a); anything else is a system
        Style::Arrows { normed, phase: false, density } if defs.vectors().contains_key(formula) => {
            Plot::vector_arrows(vector_field(formula, defs)?, *normed, *density, color)
        }
        Style::Arrows { density: Some(_), .. } => {
            Err(MathError::new("density is for a vector field's arrows, F(x, y) = (…, …)"))
        }
        Style::Arrows { normed, phase, density: None } => Plot::field(
            plane_field(&parse_ode_with(formula, defs)?, *phase)?,
            color,
            PlotKind::Arrows { normed: *normed },
        ),
        Style::Slopes { phase } => {
            Plot::field(plane_field(&parse_ode_with(formula, defs)?, *phase)?, color, PlotKind::Slopes)
        }
        Style::Particles(options) => Plot::particles(&parse_ode_with(formula, defs)?, *options, color),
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

const INDENTED_USAGE: &str = "an indented line draws its formula: plot, contour [every n], tangent at (a, b), gradient [normed], hessdet [every n], critical points, from (a, b), arrows [normed] [phase], slopes [phase], particles [n] [speed] [trails], dot, arrow [from Q], morph s, eigen";

/// What a `lorenz` line in the editor says: the preset is a command (Step 5e5).
pub const PRESET_HINT: &str = "lorenz is a preset: type lorenz in the command bar, and it writes its lines here (constants, the system, its particles)";

/// Reads every line (see the module comment). Always one `LineReading` per line.
#[must_use]
pub fn read(lines: &[Line]) -> Reading {
    let rows = rows(lines);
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
        readings.push(LineReading { item, warning, error_at });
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
    if matches!(readings[row].item, Item::Error(_)) {
        return error(format!("line {n} has an error"));
    }
    let (row_formula, row_style) = match &shapes[row] {
        Shape::Function(formula) => (formula.as_str(), None),
        Shape::Row { formula, style } => (formula.as_str(), Some(style)),
        // a vector field is drawn by name (Step 9a)
        Shape::Definition(d) if defs.vectors().contains_key(d.name()) => (d.name(), None),
        // so is a point or a vector (Step 9c), and a matrix (Step 9e)
        Shape::Definition(d) if defs.shaped(d.name()).is_some() || defs.matrix(d.name()).is_some() => {
            (d.name(), None)
        }
        Shape::Definition(_) => {
            return error(format!("an indented line belongs under a formula (line {n} is a definition)"));
        }
        Shape::Solve(_) => return error(format!("line {n} is a solve: it has an answer, nothing to draw")),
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
    if is_parametric(formula) && !matches!(style, Style::Plot { .. }) {
        return error(format!("line {n} is a curve or a point: it can only be plotted (plot)"));
    }
    let ode_style = matches!(
        style,
        Style::Solution { .. } | Style::Arrows { .. } | Style::Slopes { .. } | Style::Particles(_)
    );
    if own.is_none() && (defs.shaped(row_formula).is_some() || defs.matrix(row_formula).is_some()) {
        return match draw(formula, style, defs, color) {
            Ok(plot) => (Item::Plot(Box::new(plot)), warning),
            Err(e) => error(explain(e, formula)),
        };
    }
    if matches!(style, Style::Dot | Style::Arrow { .. } | Style::Morph { .. } | Style::Eigen) {
        let what = if matches!(style, Style::Morph { .. } | Style::Eigen) {
            "a matrix"
        } else {
            "a point or a vector"
        };
        return error(format!("{} draws {what}; line {n} isn't one", style.short_form_word()));
    }
    if own.is_none() && defs.vectors().contains_key(row_formula) {
        if !matches!(style, Style::Arrows { .. }) {
            let name = row_formula;
            return error(format!(
                "line {n} is a vector field: draw {name} with arrows [normed] [density n]"
            ));
        }
        return match draw(formula, style, defs, color) {
            Ok(plot) => (Item::Plot(Box::new(plot)), warning),
            Err(e) => error(explain(e, formula)),
        };
    }
    match (is_ode(formula), ode_style) {
        (true, false) => {
            return error(format!(
                "line {n} is a differential equation: draw it with from (a, b), arrows, slopes or particles"
            ));
        }
        (false, true) => {
            let word = style.short_form();
            let word = word.split_whitespace().next().unwrap_or_default();
            return error(format!("{word} draws a differential equation; line {n} isn't one"));
        }
        (true, true) | (false, false) => {}
    }
    match draw(formula, style, defs, color) {
        Ok(plot) => (Item::Plot(Box::new(plot)), warning),
        Err(e) => error(explain(e, formula)),
    }
}

/// For each line, the row it would belong to if indented: the nearest line above it that
/// isn't indented, blank or a comment (so blank lines and comments don't end a block).
/// `None` if there's none. The one rule for "which row", shared by reading and removing;
/// one pass, so a long block costs no more than its length.
pub(crate) fn rows(lines: &[Line]) -> Vec<Option<usize>> {
    let mut last_row = None;
    let mut rows = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        rows.push(last_row);
        let text = line.text.trim();
        if line.indent == 0 && !text.is_empty() && !text.starts_with('#') {
            last_row = Some(i);
        }
    }
    rows
}

/// The row an indented line `i` belongs to (see `rows`).
pub(crate) fn row_of(lines: &[Line], i: usize) -> Option<usize> {
    rows(lines)[i]
}

/// The lines that belong to row `i`: the indented lines after it whose row it is.
pub(crate) fn block_of(lines: &[Line], i: usize) -> Vec<usize> {
    let rows = rows(lines);
    (i + 1..lines.len()).filter(|&j| lines[j].indent > 0 && rows[j] == Some(i)).collect()
}

/// The text of a drawing line or formula row, written back from its shape: what actions
/// use to change one part of a line (a contour's interval, a tangent's point, the formula)
/// and keep the rest as the reader reads it. `None` for any other kind of line.
pub(crate) fn text_of(shape: &Shape) -> Option<String> {
    let row = |formula: &str, style: &Style| match style {
        Style::Plot { colormap } => {
            Command::Plot { equation: formula.to_string(), colormap: *colormap, color: None }.to_string()
        }
        Style::Contour { interval } => {
            let command =
                Command::Contour { equation: formula.to_string(), interval: *interval, color: None };
            command.to_string()
        }
        Style::Tangent { at } => format!("tangent {formula} at {at}"),
        Style::Gradient { normed } => format!("gradient {formula}{}", if *normed { " normed" } else { "" }),
        Style::Hessdet { interval } => {
            Command::Hessdet { equation: formula.to_string(), interval: *interval, color: None }.to_string()
        }
        // never a row of its own: these lines are only ever indented under their system
        Style::Critical
        | Style::Solution { .. }
        | Style::Arrows { .. }
        | Style::Slopes { .. }
        | Style::Particles(_)
        | Style::Dot
        | Style::Arrow { .. }
        | Style::Morph { .. }
        | Style::Eigen => style.short_form(),
    };
    match shape {
        Shape::Function(formula) => Some(formula.clone()),
        Shape::Row { formula, style } => Some(row(formula, style)),
        Shape::Indented { style, own: None } => Some(style.short_form()),
        Shape::Indented { style, own: Some(formula) } => Some(row(formula, style)),
        Shape::Blank | Shape::Comment | Shape::Definition(_) | Shape::Solve(_) | Shape::Error(_) => None,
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
    if line.indent >= 2 {
        return Shape::Error("a line can be indented only once, under a formula".to_string());
    }
    // a restriction (`{…}` at the end) is read apart (`region_of`), and only a drawing line
    // takes one; on a formula or a definition, the braces are its own conditions, part of
    // the formula (`f(x) = x^2/x {x ≠ 0}`: C2c′, one language for both)
    let (bare, region) = split_restrictions(text);
    let shape = shape_of_text(bare, line.indent);
    match (&shape, region) {
        (_, None) | (Shape::Row { .. } | Shape::Indented { .. } | Shape::Error(_), Some(_)) => shape,
        (Shape::Function(_) | Shape::Definition(_) | Shape::Solve(_), Some(_)) => {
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
    match word.as_str() {
        // `solve(x^2 = 2, x)` has an `=`, but it's no definition: a row of its own
        _ if crate::solve_rows::is_solve_call(text) => Shape::Solve(text.to_string()),
        "plot" | "contour" | "tangent" | "gradient" | "hessdet" => row_shape(text),
        // a preset writes several lines: run it from the command bar (5e5, decision 9)
        "lorenz" | "preset" => Shape::Error(PRESET_HINT.to_string()),
        "add" if rest.eq_ignore_ascii_case("lorenz") => Shape::Error(PRESET_HINT.to_string()),
        w if BAR_COMMANDS.contains(&w) => {
            Shape::Error(format!("'{w}' is a command: type it in the command bar"))
        }
        // `x' = y, …` has an `=` and a name on its left, but it's a system (Step 5)
        _ if is_ode(text) => Shape::Function(text.to_string()),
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
        Ok(Command::Contour { equation, interval, .. }) => {
            Shape::Row { formula: equation, style: Style::Contour { interval } }
        }
        Ok(Command::Gradient { equation, normed, .. }) => {
            Shape::Row { formula: equation, style: Style::Gradient { normed } }
        }
        Ok(Command::Hessdet { equation, interval, .. }) => {
            Shape::Row { formula: equation, style: Style::Hessdet { interval } }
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
        "contour" => match contour_interval(rest) {
            Some(interval) => Shape::Indented { style: Style::Contour { interval }, own: None },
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
        "hessdet" => match contour_interval(rest) {
            Some(interval) => Shape::Indented { style: Style::Hessdet { interval }, own: None },
            None => with_own(format!("hessdet {rest}")),
        },
        "critical" if rest.eq_ignore_ascii_case("points") => Shape::Indented { style: Style::Critical, own: None },
        "critical" => Shape::Error("Usage: critical points, under a surface z = f(x, y)".to_string()),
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
        "particles" => match ParticleOptions::read(rest) {
            Ok(options) => Shape::Indented { style: Style::Particles(options), own: None },
            Err(message) => Shape::Error(message),
        },
        _ => usage(),
    }
}
