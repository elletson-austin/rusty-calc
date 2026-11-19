//! Typed commands → actions. This file only translates text; the work happens in actions.rs.
//!
//! `undo` and `redo` aren't here: they change the history, not the document, so
//! `Session::run_command` handles them.

use mathcore::Axis;

use crate::actions::{self, Outcome, RANGES_ONLY_IN_2D};
use crate::document::Document;
use crate::plot::{PlotKind, Simulation};
use crate::view::ViewMode;

pub const HELP: &str = "Commands:
  plot <equation>          plot a curve or surface: plot z = sin(x)*cos(y)
  <equation>               anything that isn't a command is plotted: y = x^2
  contour <equation>       level curves f(x, y) = c: contour z = x^2 + y^2
  contour <eq> every 5     one level curve every 5 (every auto: let it choose)
  remove <equation>        remove a plot (or: remove contour <eq>, remove lorenz)
  clear                    remove everything
  show <expression>        work out calculus: show diff(x^2*y, x)
  add lorenz               start the Lorenz attractor
  view 3d | xy | xz | yz   switch views
  range <axis> <min> <max> fix an axis range in 2D (range auto to undo)
  undo, redo               undo or redo the last change
  help                     this message

Math: + - * / ^, implicit multiplication (2x, xy), |x|, pi, e,
  sin cos tan asin acos atan sinh cosh tanh sec csc cot exp ln log sqrt cbrt abs
  floor ceil sign min max
  diff(f, x)               partial derivative ∂f/∂x  (diff(f) if f has one variable)
  integrate(f, t, a, b)    ∫ from a to b of f dt  (b can be x: an antiderivative)";

/// Run one typed line against `doc`. Anything that isn't a command is plotted.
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
        "plot" => actions::add_plot(doc, rest).discard_value(),
        "contour" => contour(doc, rest),
        "remove" => remove(doc, rest),
        "clear" => actions::clear(doc),
        "show" if rest.is_empty() => error(doc, "Usage: show <expression>"),
        "show" => actions::show(doc, rest).discard_value(),
        "add" => add(doc, rest),
        "view" => view(doc, rest),
        "range" => range(doc, rest),
        _ => actions::add_plot(doc, line).discard_value(), // not a command: treat it as an equation
    }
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

/// `contour <equation> [every <interval|auto>]`
fn contour(doc: &Document, rest: &str) -> Outcome {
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
    actions::add_contour(doc, equation, interval).discard_value()
}

/// `remove [curve|surface|contour] <equation>` or `remove lorenz`
fn remove(doc: &Document, rest: &str) -> Outcome {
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
