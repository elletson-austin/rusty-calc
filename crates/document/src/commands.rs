//! Typed commands: text → `Command` → action. These files only translate; the work happens
//! in actions.rs and the answers' modules. This file is the table: the `Command` enum and
//! where each command is read, printed and run; each family's module is in `commands/` (O9d).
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

mod calls;
mod levels;
mod plot;
mod preset;
mod remove;
mod slider;
mod view;

use mathcore::{Axis, Definition, is_definition, is_map, is_ode, split_restrictions};

pub use remove::Removal;

use crate::actions::{self, Outcome};
use crate::document::Document;
use crate::plot::Color;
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
  slider c -2 2 -1 1       a complex constant's Re and Im ranges (c = -0.8 + 0.156i)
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
        solve(cos(x) = x, x, -5, 5) the range you name; exact roots are cut to it too
  lorenz                   the Lorenz attractor (or: preset lorenz, add lorenz): writes
    ... its constants with sliders, its system and particles, and fits the 3D box
  mandelbrot               the Mandelbrot set, as the lines that draw it, in the xy view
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
  implicitdiff(F, x, y)    dy/dx on the curve F(x, y) = 0: -F_x/F_y, where F_y isn't 0
  critical(f)              the critical points of f(x, y) or f(x, y, z) in the view: the point, f, and
    ... max, min, saddle or test fails; approximate where not exact: critical(x^3 - 3x + y^2),
    ... critical(x^2 + y^2 + z^2 - 2x*y*z)
    ... in x, y, z also as a line of its own: the list beside it, the points as dots in the box
  x -> cos(x)              a map, in the editor; under it: from 1 steps 30 (dots at (k, x_k));
                           ... skip 10 leaves the first 10 steps out
    ... x -> r*x*(1 - x) {0 <= x <= 1}: braces say how long it goes on
  r = grid(2.5, 4, 800)    then x -> r*x*(1 - x) and, under it, from 0.5 steps 1000 skip 500:
                           the bifurcation diagram, dots (r, x_k) for every r
  c = grid(-2 - 2i, 2 + 2i, 400)   then w = c^2 + 1 and, under it, plot colormap: each point
                           coloured by w's angle (hue) and size (black at 0, white far out);
                           in view 3d, the surface |w| over the plane, coloured by w's angle
  equilibria(F)            a system's equilibria (F = 0) and their types by J's eigenvalues: saddle,
    ... node, spiral (stable or not; in x, y, z focus-node, saddle-focus); exact in the plane where
    ... it can be: equilibria(x' = y, y' = x - x^3 - 0.2y); in x, y, z found numerically;
    ... an indented equilibria under the system draws them
  extrema(f, g = c)        f's maxima and minima on the curve g = c in the view (Lagrange: (x, y), f, λ);
    ... approximate: extrema(x + y, x^2 + y^2 = 1); an indented extrema on x^2 + y^2 = 1 draws them
    ... in x, y, z too: extrema(x + y + z, x^2 + y^2 + z^2 = 1); also as a line
  taylor(f, x, a, n)       f's Taylor polynomial around x = a to order n (at most 20), in powers of (x - a)
  expand(f)                f multiplied out: expand((x + 1)^2) is x^2 + 2*x + 1
  factor(f)                f factored over the fractions: factor(x^2 - 1) is (x - 1)*(x + 1)
  apart(f), apart(f, x)    partial fractions: apart(1/(x^2 - 1)) is 1/(2*(x - 1)) - 1/(2*(x + 1))
  diff(f, x)               partial derivative ∂f/∂x  (diff(f) if f has one variable)
  integrate(f, x)          an antiderivative ∫ f dx (integrate(f) if f has one variable)
  integrate(f, t, a, b)    ∫ from a to b of f dt, exact when it can be; else ≈ and the digits
                           that are known; a or b may be inf or -inf: integrate(e^(-t), t, 0, inf)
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
    /// A complex constant's two sliders: `slider <name> <re min> <re max> <im min> <im max>
    /// [step <re size> [<im size>]]`.
    ComplexSlider {
        name: String,
        re: [f64; 2],
        im: [f64; 2],
        step: Option<[f64; 2]>,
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
        Command::Plot { equation, colormap, color } => plot::run(doc, &equation, colormap, color),
        Command::Gradient { equation, normed, color } => {
            actions::add_gradient(doc, &equation, normed, color).discard_value()
        }
        Command::Contour { equation, interval, bold, color } => {
            levels::run_contour(doc, &equation, interval, bold, color)
        }
        Command::Tangent { text, color } => actions::add_tangent(doc, &text, color).discard_value(),
        Command::Hessdet { equation, interval, bold, color } => {
            actions::add_hessdet(doc, &equation, interval, bold, color).discard_value()
        }
        Command::Define(definition) => actions::define_parsed(doc, definition).discard_value(),
        Command::Slider { name, lo, hi, step } => actions::set_slider(doc, &name, lo, hi, step),
        Command::ComplexSlider { name, re, im, step } => {
            actions::set_complex_slider(doc, &name, re, im, step)
        }
        Command::Remove(removal) => remove::run(doc, removal),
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
            _ => message_err("a restriction goes at the end of a plot: plot y = x^2 {0 <= x <= 2}"),
        };
    }
    // before definitions: a call may hold an `=`
    if let Some(command) = calls::parse(line) {
        return Ok(command);
    }
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    match name.to_lowercase().as_str() {
        "" => message_err("Type a command or an equation (try: help)"),
        "help" => Ok(Command::Help),
        "plot" if rest.is_empty() => message_err("Usage: plot <equation>"),
        "plot" => plot::parse(rest),
        "contour" => levels::parse_contour(rest),
        "gradient" => plot::parse_gradient(rest),
        "hessdet" => levels::parse_hessdet(rest),
        "tangent" => plot::parse_tangent(rest),
        "slider" => slider::parse(rest),
        "remove" => remove::parse(rest),
        "hide" => remove::parse_hide(rest, true),
        "unhide" => remove::parse_hide(rest, false),
        "clear" => Ok(Command::Clear),
        "show" if rest.is_empty() => message_err("Usage: show <expression>"),
        "show" => Ok(Command::Show(rest.to_string())),
        "steps" if rest.is_empty() => message_err("Usage: steps integrate(f, x)"),
        "steps" => Ok(Command::Steps(rest.to_string())),
        "add" => preset::parse_add(rest),
        "set" if rest.to_lowercase().starts_with("lorenz") => preset::old_setting(),
        "lorenz" if rest.is_empty() => Ok(Command::Add(Preset::Lorenz)),
        "mandelbrot" if rest.is_empty() => Ok(Command::Add(Preset::Mandelbrot)),
        "preset" => preset::parse(rest),
        "view" => view::parse(rest),
        "range" => view::parse_range(rest),
        "scale" => view::parse_scale(rest),
        "types" => view::parse_types(rest),
        // reached from a file, or from a session without an app around it
        name @ ("undo" | "redo" | "new" | "open" | "save") => {
            message_err(format!("'{name}' only works in the command bar."))
        }
        _ if is_map(line) => {
            message_err("a map goes in the editor, with a line under it that runs it: from 1 steps 30")
        }
        _ if is_ode(line) => message_err(
            "a differential equation goes in the editor, with lines under it that draw it: from (1, 0), arrows, slopes, particles",
        ),
        _ if is_definition(line) => {
            actions::checked_definition(line).map(Command::Define).map_err(ParseError::Message)
        }
        _ => plot::parse(line), // not a command or a definition: an equation
    }
}

/// The line that reads back as this command.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Command::Help => f.write_str("help"),
            Command::Restricted { command, region } => write!(f, "{command} {region}"),
            Command::Plot { equation, colormap, color } => plot::write(f, equation, *colormap, *color),
            Command::Gradient { equation, normed, color } => {
                plot::write_gradient(f, equation, *normed, *color)
            }
            Command::Contour { equation, interval, bold, color } => {
                levels::write(f, "contour", equation, *interval, *bold, *color)
            }
            Command::Tangent { text, color } => plot::write_tangent(f, text, *color),
            Command::Hessdet { equation, interval, bold, color } => {
                levels::write(f, "hessdet", equation, *interval, *bold, *color)
            }
            Command::Define(definition) => write!(f, "{definition}"),
            Command::Slider { name, lo, hi, step } => slider::write(f, name, *lo, *hi, *step),
            Command::ComplexSlider { name, re, im, step } => {
                slider::write_complex(f, name, [*re, *im], *step)
            }
            Command::Remove(removal) => remove::write(f, removal),
            Command::Hide { hidden, kind, text } => remove::write_hide(f, *hidden, *kind, text),
            Command::Clear => f.write_str("clear"),
            Command::Show(text) => write!(f, "show {text}"),
            Command::Solve(text) => f.write_str(text),
            Command::Steps(text) => write!(f, "steps {text}"),
            Command::Critical(text) => f.write_str(text),
            Command::Equilibria(text) => f.write_str(text),
            Command::Extrema(text) => f.write_str(text),
            Command::Add(preset) => f.write_str(preset.name()),
            Command::View(mode) => view::write(f, *mode),
            Command::Range { axis, lo, hi } => view::write_range(f, *axis, *lo, *hi),
            Command::AutoRange => f.write_str("range auto"),
            Command::EqualScales(true) => f.write_str("range equal"),
            Command::EqualScales(false) => f.write_str("range stretch"),
            Command::Types(true) => f.write_str("types on"),
            Command::Types(false) => f.write_str("types off"),
            Command::Scale { axis, scale } => view::write_scale(f, *axis, *scale),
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
