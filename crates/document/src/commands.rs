//! Typed commands → actions. This file only translates text; the work happens in actions.rs.
//!
//! `undo` and `redo` aren't here: they change the history, not the document, so
//! `Session::run_command` handles them. `new`, `open` and `save` read and write files, so
//! the app runs them; this file only recognizes them (`file_command`).

use mathcore::Axis;

use crate::actions::{self, Outcome, RANGES_ONLY_IN_2D};
use crate::document::Document;
use crate::plot::{Color, PlotKind, Simulation, color_from_hex};
use crate::view::ViewMode;

pub const HELP: &str = "Commands:
  plot <equation>          plot a curve or surface: plot z = sin(x)*cos(y)
  <equation>               anything that isn't a command is plotted: y = x^2
  a = 2, f(x) = x^2 + a    define a constant or a function; use them in plots: y = f(x) - a
  plot <eq> color #ff8800  ... in a color of your choice (contour too)
  contour <equation>       level curves f(x, y) = c: contour z = x^2 + y^2
  contour <eq> every 5     one level curve every 5 (every auto: let it choose)
  remove <equation>        remove a plot or definition (or: remove contour <eq>, remove lorenz)
  clear                    remove everything
  show <expression>        work out calculus: show diff(x^2*y, x)
  add lorenz               start the Lorenz attractor
  set lorenz rho 20        change its parameters (sigma rho beta dt steps num_points seed)
  view 3d | xy | xz | yz   switch views
  range <axis> <min> <max> fix an axis range in 2D (range auto to undo)
  undo, redo               undo or redo the last change
  save [file], open <file> save to a .calc file (of these commands), or open one
  new                      start over with an empty scene
  help                     this message

Math: + - * / ^, implicit multiplication (2x, xy), |x|, pi, e,
  sin cos tan asin acos atan sinh cosh tanh sec csc cot exp ln log sqrt cbrt abs
  floor ceil sign min max
  diff(f, x)               partial derivative ∂f/∂x  (diff(f) if f has one variable)
  integrate(f, t, a, b)    ∫ from a to b of f dt  (b can be x: an antiderivative)";

/// Run one typed line against `doc`. A line like `a = 2` or `f(x) = …` defines; anything
/// else that isn't a command is plotted.
pub fn run(doc: &Document, line: &str) -> Outcome {
    let line = line.trim();
    if line.is_empty() {
        return Outcome { doc: doc.clone(), messages: vec![], value: () };
    }
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    match name.to_lowercase().as_str() {
        "help" => info(doc, HELP),
        "plot" if rest.is_empty() => error(doc, "Usage: plot <equation>"),
        "plot" => plot(doc, rest),
        "contour" => contour(doc, rest),
        "remove" => remove(doc, rest),
        "clear" => actions::clear(doc),
        "show" if rest.is_empty() => error(doc, "Usage: show <expression>"),
        "show" => actions::show(doc, rest).discard_value(),
        "add" => add(doc, rest),
        "set" => set(doc, rest),
        "view" => view(doc, rest),
        "range" => range(doc, rest),
        // reached from a file, or from a session without an app around it
        name @ ("undo" | "redo" | "new" | "open" | "save") => {
            error(doc, &format!("'{name}' only works in the command bar."))
        }
        _ if mathcore::is_definition(line) => actions::define(doc, line).discard_value(),
        _ => plot(doc, line), // not a command or a definition: treat it as an equation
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

/// `[plot] <equation> [color #rrggbb]`
fn plot(doc: &Document, rest: &str) -> Outcome {
    match split_color(rest) {
        Ok((equation, color)) => actions::add_plot(doc, equation, color).discard_value(),
        Err(message) => error(doc, &message),
    }
}

/// Split a trailing `color #rrggbb` off a command: (the rest, the color if there was one).
fn split_color(rest: &str) -> Result<(&str, Option<Color>), String> {
    let Some((before, hex)) = rest.rsplit_once(" color ") else {
        return Ok((rest, None));
    };
    match color_from_hex(hex.trim()) {
        Some(color) => Ok((before, Some(color))),
        None => Err(format!("'{}' isn't a color. Use #rrggbb, like color #5c9efa.", hex.trim())),
    }
}

/// `contour <equation> [every <interval|auto>] [color #rrggbb]`
fn contour(doc: &Document, rest: &str) -> Outcome {
    let (rest, color) = match split_color(rest) {
        Ok(split) => split,
        Err(message) => return error(doc, &message),
    };
    let (equation, interval_text) = rest.rsplit_once(" every ").unwrap_or((rest, "auto"));
    if equation.trim().is_empty() {
        return error(doc, "Usage: contour <equation> [every <number>]");
    }
    let interval_text = interval_text.trim();
    let interval = if interval_text.eq_ignore_ascii_case("auto") {
        None
    } else {
        match interval_text.parse::<f64>() {
            Ok(value) => Some(value),
            Err(_) => {
                let usage = format!("'{interval_text}' isn't a number. Usage: contour <equation> every 5");
                return error(doc, &usage);
            }
        }
    };
    actions::add_contour(doc, equation, interval, color).discard_value()
}

/// `set lorenz <param> <value> [<param> <value> …]`
fn set(doc: &Document, rest: &str) -> Outcome {
    let usage = || error(doc, "Usage: set lorenz <param> <value> [<param> <value> …]");
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    let Some((name, pairs)) = words.split_first() else {
        return usage();
    };
    let Some(sim) = Simulation::from_name(name) else {
        return usage();
    };
    if pairs.is_empty() || !pairs.len().is_multiple_of(2) {
        return usage();
    }
    let mut params = Vec::new();
    for pair in pairs.chunks(2) {
        match pair[1].parse::<f64>() {
            Ok(value) => params.push((pair[0], value)),
            Err(_) => return error(doc, &format!("'{}' isn't a number.", pair[1])),
        }
    }
    actions::update_simulation(doc, sim, &params)
}

/// `remove [curve|surface|contour] <equation>` or `remove lorenz`
fn remove(doc: &Document, rest: &str) -> Outcome {
    if let Some((id, _)) = doc.definition_named(rest) {
        return actions::remove_definition(doc, id);
    }
    if let Some(sim) = Simulation::from_name(&rest.to_lowercase()) {
        return actions::remove_simulation(doc, sim);
    }
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let first = first.to_lowercase();
    if let Some(kind) = PlotKind::NAMES.iter().find(|k| **k == first)
        && !after.trim().is_empty()
    {
        actions::remove_plot_by_text(doc, after, Some(kind))
    } else if !rest.is_empty() {
        actions::remove_plot_by_text(doc, rest, None)
    } else {
        error(doc, "Usage: remove [curve|surface|contour] <equation>   or   remove lorenz")
    }
}

/// `add lorenz`
fn add(doc: &Document, rest: &str) -> Outcome {
    match Simulation::from_name(&rest.to_lowercase()) {
        Some(sim) => actions::add_simulation(doc, sim),
        None => {
            let names: Vec<&str> = Simulation::ALL.iter().map(|s| s.name()).collect();
            error(doc, &format!("Usage: add {}   (to plot, use: plot <equation>)", names.join(" | ")))
        }
    }
}

/// `view 3d | xy | xz | yz` (`view 2d xy` works too; `view 2d` alone means xy)
fn view(doc: &Document, rest: &str) -> Outcome {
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
            Some(mode) => actions::set_view(doc, mode),
            None => error(doc, &format!("Unknown view '{word}'. Use 3d, xy, xz, or yz.")),
        },
        _ => error(doc, "Usage: view 3d | xy | xz | yz"),
    }
}

/// `range <axis> <min> <max>` or `range auto`
fn range(doc: &Document, rest: &str) -> Outcome {
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    if words == ["auto"] {
        return actions::auto_range(doc);
    }
    let [axis, lo, hi] = words[..] else {
        return error(doc, "Usage: range <x|y|z> <min> <max>   or   range auto");
    };
    let (Ok(lo), Ok(hi)) = (lo.parse::<f64>(), hi.parse::<f64>()) else {
        return error(doc, "Usage: range <x|y|z> <min> <max>   or   range auto");
    };
    match Axis::from_name(axis) {
        Some(axis) => actions::set_range(doc, axis, lo, hi),
        // same order of checks as set_range: "2D only" comes before "which axis"
        None if !doc.view().is_2d() => error(doc, RANGES_ONLY_IN_2D),
        None => error(doc, &format!("Unknown axis '{axis}'. Use x, y, or z.")),
    }
}
