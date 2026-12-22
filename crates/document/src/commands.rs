//! Typed commands: text → `Command` → action. This file only translates; the work happens
//! in actions.rs.
//!
//! ```text
//! line ──parse──▶ Command ──run──▶ action(&doc, …) → Outcome
//!                 Command ──Display──▶ line          (what saved files are made of)
//! ```
//!
//! The printer sits beside the parser, so `parse(&cmd.to_string()) == Ok(cmd)` for every
//! command (a property test checks it), and `script::to_script` writes settings with it.
//!
//! `undo` and `redo` aren't here: they change the history, not the document, so
//! `Session::run_command` handles them. `new`, `open` and `save` read and write files, so
//! the app runs them; this file only recognizes them (`file_command`).

use std::fmt;

use mathcore::{Axis, Definition, is_definition, is_ode, split_restrictions};

use crate::actions::{self, Outcome};
use crate::document::Document;
use crate::format::shortest;
use crate::function_shortcut::function_row;
use crate::line_words::{level_words, written_levels};
use crate::plot::{Color, Plot, color_from_hex, color_to_hex};
use crate::presets::Preset;
use crate::view::ViewMode;

pub const HELP: &str = "Commands:
  plot <equation>          plot a curve or surface: plot z = sin(x)*cos(y)
  plot <value>             any value in its default style: plot g (arrows), plot P + v (a dot)
  <equation>               anything that isn't a command is plotted: y = x^2
  (cos(t), sin(t), t/4)    a parametric curve (2 or 3 parts), t from 0 to 2*pi;
    ... for t from 0 to 4*pi   or over another range
  (u, v, u*v)              a parametric surface in u and v, each from 0 to 2*pi;
    ... for u from 0 to 1, v from 0 to pi   or over others
  a = 2, f(x) = x^2 + a    define a constant or a function; use them in plots: y = f(x) - a
  slider a 0 5 [step 0.1]  set the range of a constant's slider (Definitions tab)
  plot <eq> color #ff8800  ... in a color of your choice (contour too)
  plot <surface> colormap  ... coloured by height: blue at the box's bottom, yellow at its top
  plot <eq> {0 <= x <= 2}  ... only over a region; several {...} mean and: {x^2 + y^2 <= 1}{y >= 0}
  contour <equation>       level curves f(x, y) = c: contour z = x^2 + y^2
  contour <eq> every 5     one level curve every 5 (every auto: let it choose)
  contour <eq> bold 0      the level 0 drawn bold (any level; with every too)
  gradient <equation>      arrows of ∇f: gradient z = x^2 + y^2 (add normed: all one length)
  tangent <surface> at (a, b)
    ... its tangent plane there: tangent z = x^2 + y^2 at (1, 2)
  hessdet <surface>        the second derivative test: D = f_xx*f_yy - f_xy^2
    ... as level curves (D < 0: saddles; D > 0: max or min); hessdet <surface> bold 0
  remove <equation>        remove a plot or definition (or: remove contour <eq>, remove lorenz)
  hide <plot>, unhide <plot>
    ... stop drawing a plot (it stays in the list), or draw it again
  clear                    remove everything
  show <expression>        work out calculus: show diff(x^2*y, x)
  solve(x^2 = 2, x)        exact roots: x = -sqrt(2) or x = sqrt(2) (factored first)
    ... or undone step by step when x occurs once: solve(e^(2x+1) = 5, x);
    ... sin, cos, tan give families: solve(sin(x) = 1/2, x), n a whole number
    ... other letters are parameters: solve(a*x = b, x) is x = b/a {a ≠ 0}
    ... linear systems: solve(x + y = 3, x - y = 1, x, y); free unknowns are parameters
    ... else numeric roots, approximate: solve(cos(x) = x, x) searches the view's x range,
        solve(cos(x) = x, x, -5, 5) the range you name
  lorenz                   the Lorenz attractor (or: preset lorenz, add lorenz): writes
    ... its constants with sliders, its system and particles, and fits the 3D box
  view 3d | xy | xz | yz   switch views
  range <axis> <min> <max> set an axis range: what a 2D view shows, or the 3D box
                           (plots are cut off at its walls; range auto to undo)
  range equal | stretch    2D views: one unit the same length on both axes (the default; the
                           range widens to fill the window), or stretched to fit exact ranges
  types on | off           show each row's type under it (the default), or hide them
  scale <axis> <s>         draw the 3D box range/s long along an axis
                           (range y -20 20 and scale y 2: still a cube; range auto undoes it)
  undo, redo               undo or redo the last change
  save [file], open <file> save to a .calc file (of these commands), or open one
  new                      start over with an empty scene
  help                     this message

Math: + - * / ^, implicit multiplication (2x, xy), |x|, pi, e, i (i^2 = -1; not plotted yet),
  sin cos tan sec csc cot, asin acos atan asec acsc acot (acot(0) = pi/2),
  sinh cosh tanh sech csch coth, asinh acosh atanh asech acsch acoth,
  exp ln log sqrt cbrt abs
  floor ceil sign min max gamma lgamma digamma, x! (= gamma(x + 1), for any x)
  polygamma(n, x)          n-th derivative of digamma (polygamma(1, x) is trigamma)
  erf erfc, beta(a, b)     error function, 1 - erf; gamma(a)*gamma(b)/gamma(a + b)
  besselJ(n, x)            Bessel function J_n, for whole n (drum modes: zeros of J_n)
  tangent(f, a[, b])       f's tangent line at x = a, or plane at (a, b), as an expression
  hessdet(f, x, y)         f_xx*f_yy - f_xy^2 in x and y, as an expression
  critical(f)              the critical points of a surface f(x, y) in the view: (x, y), f, and
    ... max, min, saddle or test fails (D = 0); approximate: critical(x^3 - 3x + y^2)
  equilibria(F)            a system's equilibria (F = 0) and their types by J's eigenvalues: saddle,
    ... node, spiral (stable or not); exact where it can be: equilibria(x' = y, y' = x - x^3 - 0.2y);
    ... an indented equilibria under the system draws them
  extrema(f, g = c)        f's maxima and minima on the curve g = c in the view (Lagrange: (x, y), f, λ);
    ... approximate: extrema(x + y, x^2 + y^2 = 1); an indented extrema on x^2 + y^2 = 1 draws them
  taylor(f, x, a, n)       f's Taylor polynomial around x = a to order n (at most 20), in powers of (x - a)
  expand(f)                f multiplied out: expand((x + 1)^2) is x^2 + 2*x + 1
  factor(f)                f factored over the fractions: factor(x^2 - 1) is (x - 1)*(x + 1)
  apart(f), apart(f, x)    partial fractions: apart(1/(x^2 - 1)) is 1/(2*(x - 1)) - 1/(2*(x + 1))
  diff(f, x)               partial derivative ∂f/∂x  (diff(f) if f has one variable)
  integrate(f, x)          an antiderivative ∫ f dx (integrate(f) if f has one variable)
  integrate(f, t, a, b)    ∫ from a to b of f dt, exact when it can be
  steps integrate(f, x)    how the antiderivative was found, a step per line, then the answer
  rootsum(p, z, f)         the sum of f over the roots z of the polynomial p
  F(x, y, z) = (x, y, z)   a vector field (also F(x, y)); show F(1, 2, 3), F(1, 2, 3).x; arrows under it
  P = (2, 1), v = vector(2, 1)  a point and a vector (also 2*ihat + jhat); P + v, 3*v, vector(P), P.x,
                           dot(u, v), cross(u, v), norm(v); dot or arrow [from Q] under one draws it
  A = [[1, 2], [3, 4]]     a matrix (or [1, 2; 3, 4]); A*B, A*v, A + B, 2*A, A^3, A^-1, A[1, 2], det(A),
                           inverse(A), transpose(A), rref(A), rank(A); letters give answers with a condition;
                           eigen(A): its eigenvalues and eigenvectors (show eigen(A));
                           under a 2×2 one: plot (the moved grid), morph s (the grid at (1 − s)I + sA,
                           s a constant with a slider), eigen (its eigenvector lines)
  div(F), curl(F)          divergence, curl of a vector field F (curl in the plane: Q_x - P_y)
  grad(f), nabla f         the gradient of a function f, a vector field: g(x, y) = grad(f)
  jacobian(F)              the matrix of partials of a field or function: jacobian(x^2*y, x + y, x, y)
  norm(F), |F|             the size of F; dot(F, G), cross(F, G) (cross: 3 dimensions)
  vec(p)                   p, drawn with an arrow (the display only); ihat, jhat, khat: the unit vectors, shown î ĵ k̂
  sum(f, n, a, b)          f added for n from floor(a) to floor(b): sum(1/n^2, n, 1, x) is a staircase
  product(f, n, a, b)      the same, multiplied (at most 100000 terms; none is 0, or 1 for a product)
  {x < 0: -x, x}           piecewise: the first value whose condition holds, a last one for the rest
  f {n in Z}               n a whole number: show cos(pi*n) {n in Z} is (-1)^n {n in Z}";

/// One typed line, read. Text that's math (an equation, an expression) stays text: the
/// actions read it against the document's definitions.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    /// `plot <equation> [colormap] [color #rrggbb]`, or an equation on its own. `colormap`
    /// colours a surface by height.
    Plot {
        equation: String,
        colormap: bool,
        color: Option<Color>,
    },
    /// `contour <equation> [every <interval>] [bold <level>] [color #rrggbb]`; `interval:
    /// None` is `auto`, `bold` the level drawn bold (R3d).
    Contour {
        equation: String,
        interval: Option<f64>,
        bold: Option<f64>,
        color: Option<Color>,
    },
    /// `tangent <surface> at (a, b) [color #rrggbb]`; `text` is everything before the color.
    Tangent {
        text: String,
        color: Option<Color>,
    },
    /// `gradient <equation> [normed] [color #rrggbb]`: arrows of ∇f, all one length if `normed`.
    Gradient {
        equation: String,
        normed: bool,
        color: Option<Color>,
    },
    /// `hessdet <surface> [every <interval>] [bold <level>] [color #rrggbb]`: the second
    /// derivative test's D = f_xx·f_yy − f_xy² as level curves, `bold` the level drawn bold
    /// (R3d); `interval: None` is `auto`.
    Hessdet {
        equation: String,
        interval: Option<f64>,
        bold: Option<f64>,
        color: Option<Color>,
    },
    /// A drawing command with a restriction at its end, Desmos-style:
    /// `plot y = x^2 {0 <= x <= 2}`, `contour z = x*y every 5 {y >= 0}`. `region` is the
    /// `{…}` groups as typed.
    Restricted {
        command: Box<Command>,
        region: String,
    },
    /// `a = 2` or `f(x) = x^2`.
    Define(Definition),
    /// `slider <name> <min> <max> [step <size>]`
    Slider {
        name: String,
        lo: f64,
        hi: f64,
        step: Option<f64>,
    },
    Remove(Removal),
    /// `hide [kind] <plot>` (`hidden: true`) or `unhide [kind] <plot>`.
    Hide {
        hidden: bool,
        kind: Option<&'static str>,
        text: String,
    },
    Clear,
    /// `show <expression>`
    Show(String),
    /// `solve(<equation>, <unknown>)`, the whole call as typed (C4): prints the roots.
    Solve(String),
    /// `critical(f)`, the whole call as typed: f's critical points in the view, one per line
    /// (docs/design/critical-points.md).
    Critical(String),
    /// `equilibria(F)`, the whole call as typed: a system's equilibria with their types, one
    /// per line (docs/design/equilibria.md).
    Equilibria(String),
    /// `extrema(f, g = c)`, the whole call as typed: f's extrema on the curve g = c, one per
    /// line (docs/design/constrained-extrema.md).
    Extrema(String),
    /// `steps integrate(f, x)`: how the antiderivative was found, a step per line (C3
    /// decision 4); the text is the call, `integrate(f, x)`.
    Steps(String),
    /// `lorenz`, `preset lorenz` or `add lorenz`: write a preset's lines (5e5)
    Add(Preset),
    View(ViewMode),
    Range {
        axis: Axis,
        lo: f64,
        hi: f64,
    },
    /// `range auto`
    AutoRange,
    /// `range equal` (true, the default) or `range stretch` (false): whether a 2D view draws
    /// one unit the same length on both axes, or stretches fixed ranges to fit the window
    EqualScales(bool),
    /// `types on` (true, the default) or `types off`: whether each typed row shows its type
    /// under it (R3h, decision 8)
    Types(bool),
    /// `scale <axis> <s>`: the 3D box drawn `range / s` long along the axis (drawing only)
    Scale {
        axis: Axis,
        scale: f64,
    },
}

/// What `remove` removes.
#[derive(Debug, Clone, PartialEq)]
pub enum Removal {
    /// `remove <text>`: the definition with that name, or else the plot with that text.
    Named(String),
    /// `remove curve|surface|contour|parametric <text>`
    Plot { kind: &'static str, equation: String },
    /// `remove lorenz`
    Preset(Preset),
}

/// Why a line isn't a command.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    /// The message to show.
    Message(String),
}

/// Run one typed line against `doc`. A line like `a = 2` or `f(x) = …` defines; anything
/// else that isn't a command is plotted.
#[must_use]
pub fn run(doc: &Document, line: &str) -> Outcome {
    if line.trim().is_empty() {
        return Outcome { doc: doc.clone(), messages: vec![], value: () };
    }
    match parse(line) {
        Ok(command) => run_command(doc, command),
        Err(ParseError::Message(message)) => error(doc, &message),
    }
}

/// Run a command already read.
#[must_use]
pub fn run_command(doc: &Document, command: Command) -> Outcome {
    match command {
        Command::Help => info(doc, HELP),
        Command::Restricted { command, region } => {
            actions::add_restricted(doc, &command, &region).discard_value()
        }
        Command::Plot { equation, colormap, color } => match function_row(doc, &equation) {
            Err(why) => error(doc, &why),
            Ok(row) if colormap => actions::add_colormap(doc, &row, color).discard_value(),
            Ok(row) => actions::add_plot(doc, &row, color).discard_value(),
        },
        Command::Gradient { equation, normed, color } => {
            actions::add_gradient(doc, &equation, normed, color).discard_value()
        }
        Command::Contour { equation, interval, bold, color } => match function_row(doc, &equation) {
            Err(why) => error(doc, &why),
            Ok(row) => actions::add_contour(doc, &row, interval, bold, color).discard_value(),
        },
        Command::Tangent { text, color } => actions::add_tangent(doc, &text, color).discard_value(),
        Command::Hessdet { equation, interval, bold, color } => {
            actions::add_hessdet(doc, &equation, interval, bold, color).discard_value()
        }
        Command::Define(definition) => actions::define_parsed(doc, definition).discard_value(),
        Command::Slider { name, lo, hi, step } => actions::set_slider(doc, &name, lo, hi, step),
        Command::Remove(Removal::Named(text)) => match doc.definition_named(&text) {
            Some((id, _)) => actions::remove_definition(doc, id),
            None => actions::remove_plot_by_text(doc, &text, None),
        },
        Command::Remove(Removal::Plot { kind, equation }) => {
            actions::remove_plot_by_text(doc, &equation, Some(kind))
        }
        Command::Remove(Removal::Preset(preset)) => actions::remove_preset(doc, preset),
        Command::Hide { hidden, kind, text } => actions::set_hidden_by_text(doc, &text, kind, hidden),
        Command::Clear => actions::clear(doc),
        Command::Show(text) => crate::vector_rows::show(doc, &text).discard_value(),
        Command::Solve(text) => actions::solve(doc, &text).discard_value(),
        Command::Steps(text) => crate::steps::steps(doc, &text).discard_value(),
        Command::Critical(text) => crate::critical_points::critical(doc, &text).discard_value(),
        Command::Equilibria(text) => crate::equilibria_rows::equilibria(doc, &text).discard_value(),
        Command::Extrema(text) => crate::constrained_extrema::extrema(doc, &text).discard_value(),
        Command::Add(preset) => actions::add_preset(doc, preset),
        Command::View(mode) => actions::set_view(doc, mode),
        Command::Range { axis, lo, hi } => actions::set_range(doc, axis, lo, hi),
        Command::AutoRange => actions::auto_range(doc),
        Command::EqualScales(equal) => actions::set_equal_scales(doc, equal),
        Command::Types(shown) => actions::set_types(doc, shown),
        Command::Scale { axis, scale } => actions::set_scale(doc, axis, scale),
    }
}

/// Read one line. Command names are any case; equations and names keep theirs.
pub fn parse(line: &str) -> Result<Command, ParseError> {
    let line = line.trim();
    // a restriction (Desmos-style `{…}` at the end) on a drawing command
    if let (rest, Some(region)) = split_restrictions(line) {
        let command = parse(rest)?;
        return match command {
            Command::Plot { .. }
            | Command::Contour { .. }
            | Command::Gradient { .. }
            | Command::Hessdet { .. }
            | Command::Tangent { .. } => {
                Ok(Command::Restricted { command: Box::new(command), region: region.to_string() })
            }
            _ => Err(ParseError::Message(
                "a restriction goes at the end of a plot: plot y = x^2 {0 <= x <= 2}".to_string(),
            )),
        };
    }
    // `solve(x^2 = 2, x)` has an `=`, but it's no definition (C4)
    if line.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("solve(")) {
        return Ok(Command::Solve(format!("solve{}", &line[5..])));
    }
    // `critical(x^2 + y^2)`: the surface may have an `=` too (`critical(z = f(x, y))`)
    if line.get(..9).is_some_and(|start| start.eq_ignore_ascii_case("critical(")) {
        return Ok(Command::Critical(format!("critical{}", &line[8..])));
    }
    // `equilibria(x' = y, y' = -x)`: a system has its `=`s
    if line.get(..11).is_some_and(|start| start.eq_ignore_ascii_case("equilibria(")) {
        return Ok(Command::Equilibria(format!("equilibria{}", &line[10..])));
    }
    // `extrema(x + y, x^2 + y^2 = 1)`: the constraint has an `=` too
    if line.get(..8).is_some_and(|start| start.eq_ignore_ascii_case("extrema(")) {
        return Ok(Command::Extrema(format!("extrema{}", &line[7..])));
    }
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    let usage = |text: &str| Err(ParseError::Message(text.to_string()));
    match name.to_lowercase().as_str() {
        "" => usage("Type a command or an equation (try: help)"),
        "help" => Ok(Command::Help),
        "plot" if rest.is_empty() => usage("Usage: plot <equation>"),
        "plot" => parse_plot(rest),
        "contour" => parse_contour(rest),
        "gradient" => parse_gradient(rest),
        "hessdet" => parse_hessdet(rest),
        "tangent" if rest.is_empty() => usage("Usage: tangent <surface> at (a, b)"),
        "tangent" => {
            let (text, color) = split_color(rest)?;
            Ok(Command::Tangent { text: text.trim().to_string(), color })
        }
        "slider" => parse_slider(rest),
        "remove" => parse_remove(rest),
        "hide" => parse_hide(rest, true),
        "unhide" => parse_hide(rest, false),
        "clear" => Ok(Command::Clear),
        "show" if rest.is_empty() => usage("Usage: show <expression>"),
        "show" => Ok(Command::Show(rest.to_string())),
        "steps" if rest.is_empty() => usage("Usage: steps integrate(f, x)"),
        "steps" => Ok(Command::Steps(rest.to_string())),
        "add" => parse_add(rest),
        // the Lorenz demo's settings were `set lorenz rho 20`; it's a preset now (5e5)
        "set" if rest.to_lowercase().starts_with("lorenz") => usage(
            "the Lorenz attractor's settings are its lines now: its constants sigma, rho and b (with sliders), and its particles line",
        ),
        "lorenz" if rest.is_empty() => Ok(Command::Add(Preset::Lorenz)),
        "preset" => match Preset::from_name(rest) {
            Some(preset) => Ok(Command::Add(preset)),
            None => usage("Usage: preset lorenz"),
        },
        "view" => parse_view(rest),
        "range" => parse_range(rest),
        "scale" => parse_scale(rest),
        "types" => parse_types(rest),
        // reached from a file, or from a session without an app around it
        name @ ("undo" | "redo" | "new" | "open" | "save") => {
            usage(&format!("'{name}' only works in the command bar."))
        }
        _ if is_ode(line) => usage(
            "a differential equation goes in the editor, with lines under it that draw it: from (1, 0), arrows, slopes, particles",
        ),
        _ if is_definition(line) => {
            actions::checked_definition(line).map(Command::Define).map_err(ParseError::Message)
        }
        _ => parse_plot(line), // not a command or a definition: an equation
    }
}

/// The line that reads back as this command.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let color =
            |color: &Option<Color>| color.map(|c| format!(" color {}", color_to_hex(c))).unwrap_or_default();
        match self {
            Command::Help => f.write_str("help"),
            Command::Restricted { command, region } => write!(f, "{command} {region}"),
            Command::Plot { equation, colormap, color: c } => {
                write!(f, "plot {equation}{}{}", if *colormap { " colormap" } else { "" }, color(c))
            }
            Command::Gradient { equation, normed, color: c } => {
                write!(f, "gradient {equation}{}{}", if *normed { " normed" } else { "" }, color(c))
            }
            Command::Contour { equation, interval, bold, color: c } => {
                write!(f, "contour {equation}{}{}", written_levels(*interval, *bold), color(c))
            }
            Command::Tangent { text, color: c } => write!(f, "tangent {text}{}", color(c)),
            Command::Hessdet { equation, interval, bold, color: c } => {
                write!(f, "hessdet {equation}{}{}", written_levels(*interval, *bold), color(c))
            }
            Command::Define(definition) => write!(f, "{definition}"),
            Command::Slider { name, lo, hi, step } => {
                write!(f, "slider {name} {} {}", shortest(*lo), shortest(*hi))?;
                match step {
                    Some(step) => write!(f, " step {}", shortest(*step)),
                    None => Ok(()),
                }
            }
            Command::Remove(Removal::Named(text)) => write!(f, "remove {text}"),
            Command::Remove(Removal::Plot { kind, equation }) => write!(f, "remove {kind} {equation}"),
            Command::Remove(Removal::Preset(preset)) => write!(f, "remove {}", preset.name()),
            Command::Hide { hidden, kind, text } => {
                let verb = if *hidden { "hide" } else { "unhide" };
                match kind {
                    Some(kind) => write!(f, "{verb} {kind} {text}"),
                    None => write!(f, "{verb} {text}"),
                }
            }
            Command::Clear => f.write_str("clear"),
            Command::Show(text) => write!(f, "show {text}"),
            Command::Solve(text) => f.write_str(text),
            Command::Steps(text) => write!(f, "steps {text}"),
            Command::Critical(text) => f.write_str(text),
            Command::Equilibria(text) => f.write_str(text),
            Command::Extrema(text) => f.write_str(text),
            Command::Add(preset) => f.write_str(preset.name()),
            Command::View(mode) => write!(f, "view {}", mode.name()),
            Command::Range { axis, lo, hi } => write!(f, "range {axis} {} {}", shortest(*lo), shortest(*hi)),
            Command::AutoRange => f.write_str("range auto"),
            Command::EqualScales(true) => f.write_str("range equal"),
            Command::EqualScales(false) => f.write_str("range stretch"),
            Command::Types(true) => f.write_str("types on"),
            Command::Types(false) => f.write_str("types off"),
            Command::Scale { axis, scale } => write!(f, "scale {axis} {}", shortest(*scale)),
        }
    }
}

/// A command that reads or writes files. The app runs these; scripts can't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileCommand {
    /// `new`: start over with an empty document.
    New,
    /// `open <path>`
    Open(String),
    /// `save` (to the current file) or `save <path>`
    Save(Option<String>),
}

/// `Some` if `line` is `new`, `open …` or `save …`: the command, or its usage message.
/// Paths keep their case, and quotes around them are dropped (`open "my file.calc"`).
#[must_use]
pub fn file_command(line: &str) -> Option<Result<FileCommand, &'static str>> {
    let line = line.trim();
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    let path = rest.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(rest).to_string();
    Some(match (name.to_lowercase().as_str(), rest.is_empty()) {
        ("new", true) => Ok(FileCommand::New),
        ("new", false) => Err("Usage: new"),
        ("open", true) => Err("Usage: open <path>"),
        ("open", false) => Ok(FileCommand::Open(path)),
        ("save", true) => Ok(FileCommand::Save(None)),
        ("save", false) => Ok(FileCommand::Save(Some(path))),
        _ => return None,
    })
}

fn info(doc: &Document, text: &str) -> Outcome {
    message(doc, actions::Level::Info, text)
}

fn error(doc: &Document, text: &str) -> Outcome {
    message(doc, actions::Level::Error, text)
}

fn message(doc: &Document, level: actions::Level, text: &str) -> Outcome {
    Outcome {
        doc: doc.clone(),
        messages: vec![actions::Message { level, text: text.to_string() }],
        value: (),
    }
}

fn message_err<T>(text: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError::Message(text.into()))
}

/// `<equation> [colormap] [color #rrggbb]`
fn parse_plot(rest: &str) -> Result<Command, ParseError> {
    let (equation, color) = split_color(rest)?;
    let equation = equation.trim();
    let (equation, colormap) = match equation.rsplit_once(char::is_whitespace) {
        Some((before, word)) if word.eq_ignore_ascii_case("colormap") => (before.trim(), true),
        _ => (equation, false),
    };
    Ok(Command::Plot { equation: equation.to_string(), colormap, color })
}

/// Split a trailing `color #rrggbb` off a command: (the rest, the color if there was one).
fn split_color(rest: &str) -> Result<(&str, Option<Color>), ParseError> {
    let Some((before, hex)) = rest.rsplit_once(" color ") else {
        return Ok((rest, None));
    };
    match color_from_hex(hex.trim()) {
        Some(color) => Ok((before, Some(color))),
        None => message_err(format!("'{}' isn't a color. Use #rrggbb, like color #5c9efa.", hex.trim())),
    }
}

/// `contour <equation> [every <interval|auto>] [bold <level>] [color #rrggbb]`
fn parse_contour(rest: &str) -> Result<Command, ParseError> {
    let (equation, interval, bold, color) = parse_levels("contour", rest)?;
    Ok(Command::Contour { equation, interval, bold, color })
}

/// `hessdet <surface> [every <interval|auto>] [bold <level>] [color #rrggbb]`
fn parse_hessdet(rest: &str) -> Result<Command, ParseError> {
    let (equation, interval, bold, color) = parse_levels("hessdet", rest)?;
    Ok(Command::Hessdet { equation, interval, bold, color })
}

/// What `contour` and `hessdet` share, `<equation> [every <interval|auto>] [bold <level>]
/// [color #rrggbb]`: the equation, the interval (`None`: auto), the bold level and the color.
type Levels = (String, Option<f64>, Option<f64>, Option<Color>);

fn parse_levels(word: &str, rest: &str) -> Result<Levels, ParseError> {
    let (rest, color) = split_color(rest)?;
    let (equation, interval, bold) = match level_words(rest) {
        Ok(read) => read,
        Err((why, written)) => return message_err(format!("{why}. Usage: {word} <equation> {written}")),
    };
    if equation.is_empty() {
        return message_err(format!("Usage: {word} <equation> [every <number>] [bold <level>]"));
    }
    Ok((equation, interval, bold, color))
}

/// `slider <name> <min> <max> [step <size>]`
fn parse_slider(rest: &str) -> Result<Command, ParseError> {
    let usage = || message_err("Usage: slider <name> <min> <max> [step <size>]");
    let words: Vec<&str> = rest.split_whitespace().collect();
    let (name, numbers, step) = match words[..] {
        [name, lo, hi] => (name, [lo, hi], None),
        [name, lo, hi, step_word, step] if step_word.eq_ignore_ascii_case("step") => {
            (name, [lo, hi], Some(step))
        }
        _ => return usage(),
    };
    let number = |text: &str| {
        text.parse::<f64>().map_err(|_| ParseError::Message(format!("'{text}' isn't a number.")))
    };
    let step = step.map(number).transpose()?;
    Ok(Command::Slider { name: name.to_string(), lo: number(numbers[0])?, hi: number(numbers[1])?, step })
}

/// `remove [curve|surface|contour] <equation>`, `remove <name>` or `remove lorenz`
fn parse_remove(rest: &str) -> Result<Command, ParseError> {
    if let Some(preset) = Preset::from_name(rest) {
        return Ok(Command::Remove(Removal::Preset(preset)));
    }
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let first = first.to_lowercase();
    if let Some(kind) = Plot::NAMES.iter().find(|k| **k == first)
        && !after.trim().is_empty()
    {
        Ok(Command::Remove(Removal::Plot { kind, equation: after.trim().to_string() }))
    } else if !rest.is_empty() {
        Ok(Command::Remove(Removal::Named(rest.to_string())))
    } else {
        message_err("Usage: remove [curve|surface|contour] <equation>   or   remove lorenz")
    }
}

/// `add lorenz`
fn parse_add(rest: &str) -> Result<Command, ParseError> {
    match Preset::from_name(rest) {
        Some(preset) => Ok(Command::Add(preset)),
        None => {
            let names: Vec<&str> = Preset::ALL.iter().map(|p| p.name()).collect();
            message_err(format!("Usage: add {}   (to plot, use: plot <equation>)", names.join(" | ")))
        }
    }
}

/// `view 3d | xy | xz | yz` (`view 2d xy` works too; `view 2d` alone means xy)
fn parse_view(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    if words.first() == Some(&"2d") {
        words.remove(0);
        if words.is_empty() {
            words.push("xy");
        }
    }
    match words[..] {
        [word] => match ViewMode::from_name(word) {
            Some(mode) => Ok(Command::View(mode)),
            None => message_err(format!("Unknown view '{word}'. Use 3d, xy, xz, or yz.")),
        },
        _ => message_err("Usage: view 3d | xy | xz | yz"),
    }
}

/// `range <axis> <min> <max>` or `range auto`
fn parse_range(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    if words == ["auto"] {
        return Ok(Command::AutoRange);
    }
    if words == ["equal"] || words == ["stretch"] {
        return Ok(Command::EqualScales(words == ["equal"]));
    }
    let usage =
        || message_err("Usage: range <x|y|z> <min> <max>   or   range auto   or   range equal | stretch");
    let [axis, lo, hi] = words[..] else {
        return usage();
    };
    let (Ok(lo), Ok(hi)) = (lo.parse::<f64>(), hi.parse::<f64>()) else {
        return usage();
    };
    match Axis::from_name(axis) {
        Some(axis) => Ok(Command::Range { axis, lo, hi }),
        None => message_err(format!("Unknown axis '{axis}'. Use x, y, or z.")),
    }
}

/// `scale <axis> <s>`
fn parse_scale(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    let usage = || message_err("Usage: scale <x|y|z> <s>   (the 3D box drawn range/s long; 1 undoes it)");
    let [axis, scale] = words[..] else {
        return usage();
    };
    let Ok(scale) = scale.parse::<f64>() else {
        return usage();
    };
    match Axis::from_name(axis) {
        Some(axis) => Ok(Command::Scale { axis, scale }),
        None => message_err(format!("Unknown axis '{axis}'. Use x, y, or z.")),
    }
}

/// `hide [curve|surface|contour|parametric|tangent] <plot>`, or `unhide …`.
fn parse_hide(rest: &str, hidden: bool) -> Result<Command, ParseError> {
    let rest = rest.trim();
    if rest.is_empty() {
        let verb = if hidden { "hide" } else { "unhide" };
        return message_err(format!("Usage: {verb} [curve|surface|contour|parametric|tangent] <plot>"));
    }
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let first = first.to_lowercase();
    match Plot::NAMES.iter().find(|k| **k == first) {
        Some(kind) if !after.trim().is_empty() => {
            Ok(Command::Hide { hidden, kind: Some(kind), text: after.trim().to_string() })
        }
        _ => Ok(Command::Hide { hidden, kind: None, text: rest.to_string() }),
    }
}

/// `gradient <equation> [normed] [color #rrggbb]`
fn parse_gradient(rest: &str) -> Result<Command, ParseError> {
    let (rest, color) = split_color(rest)?;
    let rest = rest.trim();
    let (equation, normed) = match rest.rsplit_once(' ') {
        Some((before, word)) if word.eq_ignore_ascii_case("normed") => (before.trim(), true),
        _ => (rest, false),
    };
    if equation.is_empty() {
        return message_err("Usage: gradient <equation> [normed]");
    }
    Ok(Command::Gradient { equation: equation.to_string(), normed, color })
}

/// `types on | off` (R3h).
fn parse_types(rest: &str) -> Result<Command, ParseError> {
    let word = rest.to_lowercase();
    if word == "on" || word == "off" {
        Ok(Command::Types(word == "on"))
    } else {
        message_err("Usage: types on | off")
    }
}
