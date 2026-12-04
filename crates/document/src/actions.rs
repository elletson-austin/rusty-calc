//! Every action the user can take. GUI buttons and typed commands both end up here.
//!
//! Each action is a pure function `(&Document, args) → Outcome`: the new document, the
//! messages to show, and a value (such as the new plot's id). Nothing is changed in
//! place; `Session` decides what to do with the outcome.

use mathcore::{
    Axis, Constant, Definition, Expr, compile, expand_calculus, free_vars, meaning, mentions,
    parse_definition, parse_equation_with, parse_hessdet_with, parse_tangent_with, parse_with, simplify,
    simplify_keeping_form, solve_in, split_tangent_text,
};

use crate::commands::Command;
use crate::document::{Document, ObjectId, Rejected, Slider};
use crate::format::{format_g, tidy};
use crate::plot::{Color, Plot, PlotKind, rgb};
use crate::presets::{LORENZ_NAMES, LORENZ_SYSTEM, LorenzSettings, Preset};
use crate::reading::{Item, Line, Shape, Style, region_of, shape_of, text_of};
use crate::view::ViewMode;

/// The Python version's palette, rounded to 8 bits per channel so files store it exactly.
pub const PALETTE: [Color; 6] = [
    rgb(0x5c, 0x9e, 0xfa), // blue
    rgb(0xfa, 0x73, 0x61), // red
    rgb(0x66, 0xd9, 0x80), // green
    rgb(0xfa, 0xc7, 0x4d), // yellow
    rgb(0xbf, 0x80, 0xfa), // purple
    rgb(0x4d, 0xd9, 0xd9), // cyan
];

/// The farthest a range may reach from 0. The GPU draws with 32-bit floats, which end at
/// about 3e38; this leaves room for the camera math.
pub const MAX_COORDINATE: f64 = 1e30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub level: Level,
    pub text: String,
}

/// What an action did: the new document, its messages, and a result value.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome<T = ()> {
    pub doc: Document,
    pub messages: Vec<Message>,
    pub value: T,
}

impl<T> Outcome<T> {
    /// The same outcome, without its value.
    pub fn discard_value(self) -> Outcome {
        Outcome { doc: self.doc, messages: self.messages, value: () }
    }
}

/// A change, with an info message.
pub(crate) fn done<T>(doc: Document, value: T, text: impl Into<String>) -> Outcome<T> {
    Outcome { doc, messages: vec![Message { level: Level::Info, text: text.into() }], value }
}

/// No change, with an info message.
fn note<T: Default>(doc: &Document, text: impl Into<String>) -> Outcome<T> {
    done(doc.clone(), T::default(), text)
}

/// No change, with an error message.
pub(crate) fn fail<T: Default>(doc: &Document, text: impl Into<String>) -> Outcome<T> {
    Outcome {
        doc: doc.clone(),
        messages: vec![Message { level: Level::Error, text: text.into() }],
        value: T::default(),
    }
}

/// No change, no message.
fn nothing<T>(doc: &Document, value: T) -> Outcome<T> {
    Outcome { doc: doc.clone(), messages: vec![], value }
}

// ---- plots --------------------------------------------------------------------------

/// Plot an equation the natural way: a curve (0–1 inputs) or a surface (2 inputs), or a
/// parametric curve typed as a list, `(cos(t), sin(t))`.
/// `color: None` takes the next palette color.
#[must_use]
pub fn add_plot(doc: &Document, text: &str, color: Option<Color>) -> Outcome<Option<ObjectId>> {
    let line = format!("plot {}", text.trim());
    add(doc, text, color, line, |color| Plot::from_text(text, doc.resolved(), color))
}

/// Plot a surface coloured by height (`plot <surface> colormap`). Refused for anything but a
/// surface. `color: None` takes the next palette color (its dot's).
#[must_use]
pub fn add_colormap(doc: &Document, text: &str, color: Option<Color>) -> Outcome<Option<ObjectId>> {
    let line = Command::Plot { equation: text.trim().to_string(), colormap: true, color: None }.to_string();
    add(doc, text, color, line, |color| {
        crate::reading::draw(text, &Style::Plot { colormap: true }, doc.resolved(), color)
    })
}

/// Plot the level curves of a 2-input equation, one every `interval` (`None` = automatic).
/// `color: None` takes the next palette color.
///
/// If that equation already has a contour, just change its interval (not its color).
#[must_use]
pub fn add_contour(
    doc: &Document,
    text: &str,
    interval: Option<f64>,
    color: Option<Color>,
) -> Outcome<Option<ObjectId>> {
    let target = meaning(text);
    let existing = doc
        .plots()
        .find(|(_, p)| matches!(p.kind(), PlotKind::Contour { .. }) && meaning(p.text()) == target);
    if let Some((id, _)) = existing {
        return set_contour_interval(doc, id, interval);
    }
    let line = Command::Contour { equation: text.trim().to_string(), interval, color: None }.to_string();
    add(doc, text, color, line, |color| {
        Plot::new(parse_equation_with(text, doc.resolved())?, color, PlotKind::Contour { interval })
    })
}

/// Plot a surface's Hessian determinant D (the second derivative test) as level curves,
/// one every `interval` (`None`: automatic), D = 0 bold. `color: None` takes the next
/// palette color. If that surface already has a hessdet, just change its interval.
#[must_use]
pub fn add_hessdet(
    doc: &Document,
    text: &str,
    interval: Option<f64>,
    color: Option<Color>,
) -> Outcome<Option<ObjectId>> {
    let target = meaning(text);
    let existing = doc
        .plots()
        .find(|(_, p)| matches!(p.kind(), PlotKind::Hessdet { .. }) && meaning(p.text()) == target);
    if let Some((id, _)) = existing {
        return set_contour_interval(doc, id, interval);
    }
    let line = Command::Hessdet { equation: text.trim().to_string(), interval, color: None }.to_string();
    add(doc, text, color, line, |color| {
        Plot::hessdet(parse_hessdet_with(text, doc.resolved())?, color, interval)
    })
}

/// A drawing command with a restriction (`plot y = x^2 {0 <= x <= 2}`): its line is added at
/// the end, as typed (without its colour, which goes in the gutter), and kept only if it
/// reads as a plot. Refused with the line's error otherwise.
#[must_use]
pub fn add_restricted(doc: &Document, command: &Command, region: &str) -> Outcome<Option<ObjectId>> {
    let (bare, color) = match command.clone() {
        Command::Plot { equation, colormap, color } => {
            (Command::Plot { equation, colormap, color: None }, color)
        }
        Command::Contour { equation, interval, color } => {
            (Command::Contour { equation, interval, color: None }, color)
        }
        Command::Gradient { equation, normed, color } => {
            (Command::Gradient { equation, normed, color: None }, color)
        }
        Command::Hessdet { equation, interval, color } => {
            (Command::Hessdet { equation, interval, color: None }, color)
        }
        Command::Tangent { text, color } => (Command::Tangent { text, color: None }, color),
        other => return fail(doc, format!("'{other}' can't be restricted.")),
    };
    let line = format!("{bare} {region}");
    let color = color.unwrap_or_else(|| next_color(doc));
    let (new_doc, id) = doc.push_line(Line::new(0, line.clone(), color));
    match new_doc.reading_of(id).map(|r| &r.item) {
        Some(Item::Plot(plot)) => {
            let message = format!("Plotted {} {region} ({})", plot.text(), plot.kind().name());
            done(new_doc, Some(id), message)
        }
        Some(Item::Error(message)) => fail(doc, format!("Can't plot '{line}': {message}")),
        _ => fail(doc, format!("Can't plot '{line}'.")),
    }
}

/// Plot the tangent plane to a surface at a point: `text` is `z = x^2 + y^2 at (1, 2)`.
/// The point may use defined constants, so a slider moves it. `color: None` takes the next
/// palette color.
#[must_use]
pub fn add_tangent(doc: &Document, text: &str, color: Option<Color>) -> Outcome<Option<ObjectId>> {
    let line = format!("tangent {}", text.trim());
    add(doc, text, color, line, |color| Plot::tangent(parse_tangent_with(text, doc.resolved())?, color))
}

/// The line that holds plot `id`'s formula, and how it reads: the plot's own line for a
/// shorthand row (`plot z = x^2`) or an indented line with a formula of its own; the row
/// above it for an indented `plot`, `contour 5`, `tangent at (1, 2)`, … Editing or dragging
/// the formula changes that line, so every line that draws it follows.
fn formula_line(doc: &Document, id: ObjectId) -> Option<(ObjectId, Shape)> {
    match shape_of(doc.line(id)?) {
        shape @ (Shape::Row { .. } | Shape::Indented { own: Some(_), .. }) => Some((id, shape)),
        Shape::Indented { own: None, .. } => {
            let row = doc.row_of(id)?;
            Some((row, shape_of(doc.line(row)?)))
        }
        _ => None,
    }
}

/// `shape` with its formula replaced by `formula`.
fn with_formula(shape: Shape, formula: &str) -> Shape {
    let formula = formula.trim().to_string();
    match shape {
        Shape::Function(_) => Shape::Function(formula),
        Shape::Row { style, .. } => Shape::Row { formula, style },
        Shape::Indented { style, .. } => Shape::Indented { style, own: Some(formula) },
        other => other,
    }
}

/// Plot `id`'s formula changed to `formula`, written in the line that holds it.
fn set_formula(doc: &Document, id: ObjectId, formula: &str) -> Option<Document> {
    let (owner, shape) = formula_line(doc, id)?;
    rewrite(doc, owner, &with_formula(shape, formula))
}

/// Line `id` written from `shape`, keeping the restriction at its end (`{…}`), which the
/// shape doesn't hold.
fn rewrite(doc: &Document, id: ObjectId, shape: &Shape) -> Option<Document> {
    let mut text = text_of(shape)?;
    if let Some(region) = region_of(doc.line(id)?) {
        text = format!("{text} {region}");
    }
    doc.with_line_text(id, &text)
}

/// Plot line `id` with how it draws changed by `change` (a contour's interval, a gradient's
/// `normed`, a tangent's point), the rest of the line as it was.
fn restyle(doc: &Document, id: ObjectId, change: impl FnOnce(&mut Style)) -> Option<Document> {
    let mut shape = shape_of(doc.line(id)?);
    match &mut shape {
        Shape::Row { style, .. } | Shape::Indented { style, .. } => change(style),
        _ => return None,
    }
    rewrite(doc, id, &shape)
}

/// `changed`, if plot line `id` still draws there; otherwise its error.
fn still_drawn(changed: Document, id: ObjectId) -> Result<Document, String> {
    match changed.reading_of(id).map(|r| &r.item) {
        Some(Item::Plot(_)) => Ok(changed),
        Some(Item::Error(message)) => Err(message.clone()),
        _ => Err("That plot no longer exists.".to_string()),
    }
}

/// Move a tangent plane's point to `point` (in its surface's input axes): what dragging its
/// dot does. Each coordinate written as a number is rewritten; one written as a constant
/// with a value (`a`) slides that constant, so the link stays and its slider follows.
/// A coordinate written any other way (`2*a`) can't be dragged. Refused, with nothing
/// changed, where the surface has no tangent plane.
#[must_use]
pub fn move_tangent_point(doc: &Document, id: ObjectId, point: &[f64]) -> Outcome {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    let (Some(tangent), Some((_, coords))) = (plot.tangent_plane(), split_tangent_text(plot.text())) else {
        return fail(doc, format!("{} isn't a tangent.", plot.label()));
    };
    let axes = &tangent.surface.inputs;
    if point.len() != axes.len() || coords.len() != axes.len() {
        return fail(doc, format!("{} has {} coordinate(s), not {}.", plot.label(), axes.len(), point.len()));
    }
    // a line's point is written `at 1`, a plane's `at (1, 2)`: keep the shape it was typed in
    let in_parentheses = plot.text().trim_end().ends_with(')');
    let apply = |doc: &Document, coords: &[String]| {
        let at = match (coords, in_parentheses) {
            ([one], false) => one.clone(),
            _ => format!("({})", coords.join(", ")),
        };
        restyle(doc, id, |style| {
            if let Style::Tangent { at: point } = style {
                *point = at;
            }
        })
    };
    let moved = move_coordinates(doc, &coords, point, axes, apply, id);
    let shown: Vec<String> = point.iter().map(|c| tidy(*c)).collect();
    finish_move(doc, moved, format!("Moved the point of {} to ({})", plot.label(), shown.join(", ")))
}

/// Move a point (`(1, 2, 3)`, or `(a, b)` in the xy plane) to `position`: what dragging it
/// does. Coordinates are rewritten or slid like `move_tangent_point`'s. A point typed with
/// two coordinates stays in the xy plane: its z is ignored.
#[must_use]
pub fn move_point(doc: &Document, id: ObjectId, position: [f64; 3]) -> Outcome {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    let (Some(_), Some((parts, ""))) = (plot.position(), mathcore::split_tuple(plot.text())) else {
        return fail(doc, format!("{} isn't a point.", plot.label()));
    };
    let parts: Vec<&str> = parts.iter().map(|p| p.trim()).collect();
    let n = parts.len(); // 2 or 3: it parsed as a point
    let axes = &Axis::ALL[..n];
    let apply = |doc: &Document, coords: &[String]| set_formula(doc, id, &format!("({})", coords.join(", ")));
    let moved = move_coordinates(doc, &parts, &position[..n], axes, apply, id);
    let shown: Vec<String> = position[..n].iter().map(|c| tidy(*c)).collect();
    finish_move(doc, moved, format!("Moved {} to ({})", plot.label(), shown.join(", ")))
}

/// Move the coordinates written as `texts` (one per axis in `axes`) to `values`, in plot
/// `id`; `apply` writes the coordinates' new texts into the document. A coordinate written
/// as a number is rewritten; one written as a constant with a value slides it; anything
/// else can't be moved. The document after, or why not.
fn move_coordinates(
    doc: &Document,
    texts: &[&str],
    values: &[f64],
    axes: &[Axis],
    apply: impl Fn(&Document, &[String]) -> Option<Document>,
    id: ObjectId,
) -> Result<Document, String> {
    let mut new_doc = doc.clone();
    let mut new_texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
    for (i, text) in texts.iter().enumerate() {
        let constant = doc.definition_named(text).filter(|(_, d)| d.number().is_some());
        if let Some((definition, _)) = constant {
            let slid = slide(&new_doc, definition, values[i]);
            first_error(&slid).map_or(Ok(()), Err)?;
            new_doc = slid.doc;
        } else if text.parse::<f64>().is_ok() {
            new_texts[i] = tidy(values[i]);
        } else {
            return Err(format!(
                "Can't drag this point: its {} is '{text}'. Write a number or a constant there to drag it.",
                axes[i]
            ));
        }
    }
    let moved = apply(&new_doc, &new_texts).ok_or("That plot no longer exists.")?;
    still_drawn(moved, id)
}

fn first_error<T>(outcome: &Outcome<T>) -> Option<String> {
    outcome.messages.iter().find(|m| m.level == Level::Error).map(|m| m.text.clone())
}

/// The outcome of a move: the moved document and `message`, or the reason, nothing changed.
fn finish_move(doc: &Document, moved: Result<Document, String>, message: String) -> Outcome {
    match moved {
        Ok(new_doc) => done(new_doc, (), message),
        Err(reason) => fail(doc, reason),
    }
}

/// Plot the gradient field of a 2-input equation: arrows of ∇f, scaled to |∇f|, or all one
/// length when `normed`. If that equation already has a gradient field, just set `normed`.
#[must_use]
pub fn add_gradient(
    doc: &Document,
    text: &str,
    normed: bool,
    color: Option<Color>,
) -> Outcome<Option<ObjectId>> {
    let target = meaning(text);
    let existing = doc
        .plots()
        .find(|(_, p)| matches!(p.kind(), PlotKind::Gradient { .. }) && meaning(p.text()) == target);
    if let Some((id, _)) = existing {
        return set_gradient_normed(doc, id, normed);
    }
    let line = format!("gradient {}{}", text.trim(), if normed { " normed" } else { "" });
    add(doc, text, color, line, |color| {
        Plot::new(parse_equation_with(text, doc.resolved())?, color, PlotKind::Gradient { normed })
    })
}

/// Switch a gradient field's arrows between scaled to |∇f| and all one length.
#[must_use]
pub fn set_gradient_normed(doc: &Document, id: ObjectId, normed: bool) -> Outcome<Option<ObjectId>> {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    let PlotKind::Gradient { normed: current } = plot.kind() else {
        return fail(doc, format!("{} is a {}, not a gradient field.", plot.text(), plot.kind().name()));
    };
    if normed == current {
        return nothing(doc, Some(id));
    }
    let changed = restyle(doc, id, |style| {
        if let Style::Gradient { normed: n } = style {
            *n = normed;
        }
    });
    match changed.map(|changed| still_drawn(changed, id)) {
        Some(Ok(new_doc)) => {
            let how = if normed { "all one length" } else { "scaled to |∇f|" };
            done(new_doc, Some(id), format!("Gradient of {}: arrows {how}", plot.text()))
        }
        Some(Err(message)) => fail(doc, message),
        None => fail(doc, "That plot no longer exists."),
    }
}

#[must_use]
pub fn set_contour_interval(
    doc: &Document,
    id: ObjectId,
    interval: Option<f64>,
) -> Outcome<Option<ObjectId>> {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    // a hessdet's level curves have an interval too
    let (current, new_kind, what) = match plot.kind() {
        PlotKind::Contour { interval: current } => (current, PlotKind::Contour { interval }, "Contours"),
        PlotKind::Hessdet { interval: current } => (current, PlotKind::Hessdet { interval }, "Hessdet"),
        other => return fail(doc, format!("{} is a {}, not a contour.", plot.text(), other.name())),
    };
    if interval == current {
        return nothing(doc, Some(id));
    }
    // checked first, so the message is the one the plot itself gives ("must be positive")
    if let Err(e) = plot.with_kind(new_kind) {
        return fail(doc, e.to_string());
    }
    let changed = restyle(doc, id, |style| {
        if let Style::Contour { interval: i } | Style::Hessdet { interval: i } = style {
            *i = interval;
        }
    });
    match changed.map(|changed| still_drawn(changed, id)) {
        Some(Ok(new_doc)) => {
            let every = interval.map_or("auto".to_string(), |i| format_g(i, 6));
            done(new_doc, Some(id), format!("{what} of {}: every {every}", plot.text()))
        }
        Some(Err(message)) => fail(doc, message),
        None => fail(doc, "That plot no longer exists."),
    }
}

/// Add the plot `make` builds (with `text`, as typed, for messages) as the line `line`, at
/// the end. Refused (the command bar's rule) if it doesn't work or is already plotted.
fn add(
    doc: &Document,
    text: &str,
    color: Option<Color>,
    line: String,
    make: impl FnOnce(Color) -> mathcore::Result<Plot>,
) -> Outcome<Option<ObjectId>> {
    let color = color.unwrap_or_else(|| next_color(doc));
    let plot = match make(color) {
        Ok(plot) => plot,
        Err(e) => return fail(doc, format!("Can't plot '{}': {e}", text.trim())),
    };
    let kind = plot.kind().name();
    if let Some(same) = already_plotted(doc, &plot, None) {
        // named as it's listed, which may be written differently
        return note(doc, format!("'{}' is already plotted as a {kind}.", same.text()));
    }
    let message = format!("Plotted {} ({kind})", plot.text());
    let (new_doc, id) = doc.push_line(Line::new(0, line, color));
    match still_drawn(new_doc, id) {
        Ok(new_doc) => done(new_doc, Some(id), message),
        Err(e) => fail(doc, format!("Can't plot '{}': {e}", text.trim())),
    }
}

/// Change a plot's equation (`text`, as the plot list shows it: a tangent's includes its
/// point, `z = x^2 at (1, 2)`). The value is the plot's id, or `None` if the text is invalid.
///
/// The formula is changed where it's written: the plot's own line, or the row above an
/// indented line, so everything that draws that row follows. A curve can become a surface
/// and back (they're both "the graph"); a contour stays a contour.
#[must_use]
pub fn edit_plot(doc: &Document, id: ObjectId, text: &str) -> Outcome<Option<ObjectId>> {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    let refuse = |why: String| fail(doc, format!("Can't plot '{}': {why}", text.trim()));
    let changed = if plot.kind() == PlotKind::Tangent {
        let Some((formula, at)) = split_tangent_text(text) else {
            // the message parsing gives for a tangent written wrong
            let why = parse_tangent_with(text, doc.resolved()).err().map(|e| e.to_string());
            return refuse(why.unwrap_or_default());
        };
        let at = match at[..] {
            [one] if !text.trim_end().ends_with(')') => one.to_string(),
            _ => format!("({})", at.join(", ")),
        };
        set_formula(doc, id, formula).and_then(|d| {
            restyle(&d, id, |style| {
                if let Style::Tangent { at: point } = style {
                    *point = at;
                }
            })
        })
    } else {
        set_formula(doc, id, text)
    };
    let Some(changed) = changed else {
        return fail(doc, "That plot no longer exists.");
    };
    // the line that holds the formula reports its own error first
    let owner_error = formula_line(doc, id).and_then(|(owner, _)| match &changed.reading_of(owner)?.item {
        Item::Error(message) => Some(message.clone()),
        _ => None,
    });
    if let Some(message) = owner_error {
        return refuse(message);
    }
    let new_doc = match still_drawn(changed, id) {
        Ok(new_doc) => new_doc,
        Err(message) => return refuse(message),
    };
    let new_plot = new_doc.plot(id).expect("still drawn");
    if let Some(same) = already_plotted(doc, new_plot, Some(id)) {
        let kind = new_plot.kind().name();
        return fail(doc, format!("'{}' is already plotted as a {kind}.", same.text()));
    }
    let message = format!("Changed {} → {}", plot.text(), new_plot.text());
    done(new_doc, Some(id), message)
}

/// The plot that already shows `plot` (the same kind, and the same meaning however it's
/// written: see `mathcore::meaning`), other than `except`. There's at most one: adding and
/// editing both refuse a second.
fn already_plotted<'a>(doc: &'a Document, plot: &Plot, except: Option<ObjectId>) -> Option<&'a Plot> {
    let target = meaning(plot.text());
    doc.plots()
        .find(|(id, p)| {
            Some(*id) != except && p.kind().name() == plot.kind().name() && meaning(p.text()) == target
        })
        .map(|(_, p)| p)
}

/// Remove plot `id`'s line. A row takes the lines indented under it, and the message says
/// which.
pub fn remove_plot(doc: &Document, id: ObjectId) -> Outcome {
    match (doc.plot(id), doc.remove_line(id)) {
        (Some(plot), Some(new_doc)) => {
            let mut message = format!("Removed {} ({})", plot.text(), plot.kind().name());
            let with: Vec<String> =
                doc.block(id).iter().filter_map(|&b| doc.plot(b)).map(Plot::label).collect();
            if !with.is_empty() {
                message.push_str(&format!(", with {}", with.join(", ")));
            }
            done(new_doc, (), message)
        }
        _ => fail(doc, "That plot no longer exists."),
    }
}

/// Remove the plot that `text` means, however it was written (`remove y = x^2` removes
/// `y=x^2`; see `mathcore::meaning`). `kind` (a `PlotKind` name) picks one when the same
/// equation is plotted more than one way (there's at most one of each kind).
#[must_use]
pub fn remove_plot_by_text(doc: &Document, text: &str, kind: Option<&str>) -> Outcome {
    match plot_by_text(doc, text, kind, "remove") {
        Ok(id) => remove_plot(doc, id),
        Err(message) => fail(doc, message),
    }
}

/// The plot that `text` means (and of `kind`, if given), for a command named `verb`; or why
/// there isn't one: none, or more than one, with the commands that would pick each.
fn plot_by_text(doc: &Document, text: &str, kind: Option<&str>, verb: &str) -> Result<ObjectId, String> {
    let text = text.trim();
    let target = meaning(text);
    let matches: Vec<(ObjectId, &Plot)> = doc
        .plots()
        .filter(|(_, p)| meaning(p.text()) == target && kind.is_none_or(|k| p.kind().name() == k))
        .collect();
    match matches[..] {
        [] => Err(format!("No {} '{text}'", kind.unwrap_or("plot"))),
        [(id, _)] => Ok(id),
        _ => {
            let options: Vec<String> =
                matches.iter().map(|(_, p)| format!("'{verb} {} {text}'", p.kind().name())).collect();
            Err(format!("'{text}' is plotted more than one way. Use {}.", options.join(" or ")))
        }
    }
}

/// Hide a plot (it stays listed, but isn't drawn, read out or dragged) or show it again.
#[must_use]
pub fn set_hidden(doc: &Document, id: ObjectId, hidden: bool) -> Outcome {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    if doc.is_hidden(id) == hidden {
        return nothing(doc, ());
    }
    let message = format!("{} {}", if hidden { "Hid" } else { "Showed" }, plot.label());
    match doc.with_hidden(id, hidden) {
        Some(new_doc) => done(new_doc, (), message),
        None => fail(doc, "That plot no longer exists."),
    }
}

/// `hide <plot>` or `unhide <plot>`, matched like `remove`.
#[must_use]
pub fn set_hidden_by_text(doc: &Document, text: &str, kind: Option<&str>, hidden: bool) -> Outcome {
    match plot_by_text(doc, text, kind, if hidden { "hide" } else { "unhide" }) {
        Ok(id) => set_hidden(doc, id, hidden),
        Err(message) => fail(doc, message),
    }
}

#[must_use]
pub fn clear(doc: &Document) -> Outcome {
    done(doc.cleared(), (), "Scene cleared.")
}

/// Start over: no objects and the default view (`clear` keeps the view).
#[must_use]
pub fn new_document(doc: &Document) -> Outcome {
    done(doc.blank(), (), "New scene.")
}

/// The first palette color no plot uses yet; once all are used, cycle through them.
fn next_color(doc: &Document) -> Color {
    let used: Vec<Color> = doc.plots().map(|(_, p)| p.color()).collect();
    PALETTE.into_iter().find(|c| !used.contains(c)).unwrap_or(PALETTE[used.len() % PALETTE.len()])
}

// ---- lines (the editor) -------------------------------------------------------------
//
// Typing in the editor is never refused (the E1 design): a line that stops working shows
// its error in the gutter instead. These change the document and say nothing in the log.

/// A change with no message.
fn quietly<T>(doc: Document, value: T) -> Outcome<T> {
    Outcome { doc, messages: vec![], value }
}

/// Set line `id`'s text, as typed.
#[must_use]
pub fn set_line_text(doc: &Document, id: ObjectId, text: &str) -> Outcome {
    match doc.with_line_text(id, text) {
        Some(new_doc) => quietly(new_doc, ()),
        None => fail(doc, "That line no longer exists."),
    }
}

/// Insert a line at `index` (past the end: at the end), indented `indent` levels (at most
/// 1), with the next palette color. The value is its id.
#[must_use]
pub fn insert_line(doc: &Document, index: usize, indent: u8, text: &str) -> Outcome<ObjectId> {
    let line = Line::new(indent.min(1), text, next_color(doc));
    let (new_doc, id) = doc.insert_line(index, line);
    quietly(new_doc, id)
}

/// Remove line `id`. A row takes the lines indented under it.
#[must_use]
pub fn remove_line(doc: &Document, id: ObjectId) -> Outcome {
    match doc.remove_line(id) {
        Some(new_doc) => quietly(new_doc, ()),
        None => fail(doc, "That line no longer exists."),
    }
}

/// Indent line `id` (Tab: 1) or outdent it (Shift+Tab: 0). A line is indented at most once.
#[must_use]
pub fn set_indent(doc: &Document, id: ObjectId, indent: u8) -> Outcome {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let line = Line { indent: indent.min(1), ..line.clone() };
    quietly(doc.with_line(id, line).expect("the line exists"), ())
}

/// The byte index of character `column` in `text` (past the end: the end). Cursors count
/// characters; strings are cut at bytes.
fn byte_at(text: &str, column: usize) -> usize {
    text.char_indices().nth(column).map_or(text.len(), |(i, _)| i)
}

/// Enter: line `id` is cut at the cursor (`column`, in characters), and what was after it
/// becomes a new line below, with the same indent. The value is the new line's id.
#[must_use]
pub fn split_line(doc: &Document, id: ObjectId, column: usize) -> Outcome<Option<ObjectId>> {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let at = byte_at(&line.text, column);
    let before = Line { text: line.text[..at].to_string(), ..line.clone() };
    let after = Line::new(line.indent, &line.text[at..], next_color(doc));
    let (new_doc, ids) = doc.splice(id, vec![before, after]).expect("the line exists");
    quietly(new_doc, Some(ids[1]))
}

/// Backspace at the start of line `id`: its text is added to the end of the line above, and
/// it goes (only it: lines indented under it stay, under the line above). The value is the
/// line above and where the two met (the cursor's place), or `None` for the first line.
#[must_use]
pub fn join_with_previous(doc: &Document, id: ObjectId) -> Outcome<Option<(ObjectId, usize)>> {
    let (Some(line), Some(above)) = (doc.line(id), doc.line_above(id)) else {
        return quietly(doc.clone(), None);
    };
    let upper = doc.line(above).expect("the line above exists");
    let column = upper.text.chars().count();
    let joined = Line { text: format!("{}{}", upper.text, line.text), ..upper.clone() };
    let new_doc = doc.with_line(above, joined).and_then(|d| d.delete_line(id)).expect("both lines exist");
    quietly(new_doc, Some((above, column)))
}

/// Paste `text` into line `id` at the cursor (`column`, in characters). Several lines
/// become lines: the first joins the text before the cursor, the last the text after it,
/// and each one after the first is indented by its leading whitespace, as in a file. The
/// value is where the cursor ends up: a line and a column, at the end of what was pasted.
#[must_use]
pub fn paste(doc: &Document, id: ObjectId, column: usize, text: &str) -> Outcome<Option<(ObjectId, usize)>> {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let at = byte_at(&line.text, column);
    let (before, after) = line.text.split_at(at);
    let pieces: Vec<&str> = text.lines().take(crate::reading::MAX_LINES).collect();
    let Some((last, _)) = pieces.split_last().filter(|(_, rest)| !rest.is_empty()) else {
        // one line: just text
        let new = format!("{before}{text}{after}");
        let new_doc = doc.with_line_text(id, &new).expect("the line exists");
        return quietly(new_doc, Some((id, column + text.chars().count())));
    };
    let mut lines = vec![Line { text: format!("{before}{}", pieces[0]), ..line.clone() }];
    for (i, piece) in pieces.iter().enumerate().skip(1) {
        let (indent, rest) = indent_of(piece);
        let text = if i == pieces.len() - 1 { format!("{rest}{after}") } else { rest.to_string() };
        lines.push(Line::new(indent, text, next_color(doc)));
    }
    let column = indent_of(last).1.chars().count();
    let (new_doc, ids) = doc.splice(id, lines).expect("the line exists");
    quietly(new_doc, Some((*ids.last().expect("several lines"), column)))
}

/// A line's indent, read from its leading whitespace (as a file's lines are: a level per
/// 4 spaces, rounded up, a tab counting as 4), and the rest of it.
pub(crate) fn indent_of(text: &str) -> (u8, &str) {
    let rest = text.trim_start_matches([' ', '\t']);
    let width: usize = text[..text.len() - rest.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
    (u8::try_from(width.div_ceil(4)).unwrap_or(u8::MAX), rest)
}

/// Set line `id`'s color (the gutter dot, and its plot's).
#[must_use]
pub fn set_color(doc: &Document, id: ObjectId, color: Color) -> Outcome {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let line = Line { color, ..line.clone() };
    quietly(doc.with_line(id, line).expect("the line exists"), ())
}

// ---- subplots (E4: the row's "+") -------------------------------------------------------

/// A way to draw a formula row, as its "+" menu offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subplot {
    Plot,
    Contour,
    Gradient,
    Tangent,
    Hessdet,
    /// A differential equation's solution from a point (Step 5).
    From,
    Arrows,
    Slopes,
    /// Its particles, moving (Step 5e3).
    Particles,
}

impl Subplot {
    pub const ALL: [Subplot; 9] = [
        Subplot::Plot,
        Subplot::Contour,
        Subplot::Gradient,
        Subplot::Tangent,
        Subplot::Hessdet,
        Subplot::From,
        Subplot::Arrows,
        Subplot::Slopes,
        Subplot::Particles,
    ];

    /// The menu's word for it, which is also how its line starts.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Subplot::Plot => "plot",
            Subplot::Contour => "contour",
            Subplot::Gradient => "gradient",
            Subplot::Tangent => "tangent",
            Subplot::Hessdet => "hessdet",
            Subplot::From => "from",
            Subplot::Arrows => "arrows",
            Subplot::Slopes => "slopes",
            Subplot::Particles => "particles",
        }
    }

    /// The lines that would draw a row this way, tried in order: a tangent starts at the
    /// origin, or at 1 where the origin doesn't work (`ln(x)`); a plane's point has two
    /// coordinates, a line's one.
    fn candidates(self) -> &'static [&'static str] {
        match self {
            Subplot::Plot => &["plot"],
            Subplot::Contour => &["contour"],
            Subplot::Gradient => &["gradient"],
            Subplot::Hessdet => &["hessdet"],
            // y(0) = 1 for one equation, (0, 1) for a system; y(0) = 1, y'(0) = 0 for
            // second order; a 3-variable system starts at (0, 1, 0) too
            Subplot::From => &["from (0, 1)", "from (0, 1, 0)"],
            // a second-order equation's field is in its phase plane (5d)
            Subplot::Arrows => &["arrows", "arrows phase"],
            Subplot::Slopes => &["slopes", "slopes phase"],
            Subplot::Particles => &["particles", "particles phase"],
            Subplot::Tangent => &["tangent at (0, 0)", "tangent at 0", "tangent at (1, 1)", "tangent at 1"],
        }
    }
}

/// The ways row `row` can be drawn that it isn't drawn already: what its "+" menu lists.
/// Empty for anything but a formula row that reads without an error (a definition,
/// comment, simulation, indented line, …). Whether a way fits is decided by the reader
/// itself: the line is tried at the end of the row's block, and fits if it reads as a
/// plot with no warning. So these rules live in one place, `reading.rs`.
#[must_use]
pub fn subplot_choices(doc: &Document, row: ObjectId) -> Vec<Subplot> {
    Subplot::ALL.into_iter().filter(|&way| subplot_line(doc, row, way).is_some()).collect()
}

/// Draw row `row` another way (`way`): an indented line at the end of its block, with the
/// next palette color. Quiet, like the editor's other line actions. The value is the new
/// line's id, or `None` (and no change) if the row can't be drawn that way.
#[must_use]
pub fn add_subplot(doc: &Document, row: ObjectId, way: Subplot) -> Outcome<Option<ObjectId>> {
    match subplot_line(doc, row, way) {
        Some((new_doc, id)) => quietly(new_doc, Some(id)),
        None => quietly(doc.clone(), None),
    }
}

/// The document with row `row` drawn `way`, and the new line's id: the first of the way's
/// candidate lines that reads as a plot with no warning. `None` if none does, if the row
/// isn't a working formula row, or for `plot` when a `plot` line is already under it.
fn subplot_line(doc: &Document, row: ObjectId, way: Subplot) -> Option<(Document, ObjectId)> {
    let line = doc.line(row)?;
    let is_formula_row =
        line.indent == 0 && matches!(doc.reading_of(row)?.item, Item::Function(_) | Item::Plot(_));
    if !is_formula_row {
        return None;
    }
    let block = doc.block(row);
    let plotted_below = block.iter().any(|&id| {
        doc.line(id)
            .is_some_and(|l| matches!(shape_of(l), Shape::Indented { style: Style::Plot { .. }, own: None }))
    });
    if way == Subplot::Plot && plotted_below {
        return None;
    }
    let last = block.last().copied().unwrap_or(row);
    let index = doc.entries().iter().position(|e| e.id == last)? + 1;
    way.candidates().iter().find_map(|text| {
        let (new_doc, id) = doc.insert_line(index, Line::new(1, *text, next_color(doc)));
        let reading = new_doc.reading_of(id)?;
        (matches!(reading.item, Item::Plot(_)) && reading.warning.is_none()).then_some((new_doc, id))
    })
}

// ---- definitions --------------------------------------------------------------------

/// Words commands use, which can't be defined names: `remove a` and `contour … every 2`
/// must mean one thing, and so must `for t from 0 to k` and `tangent … at (a, b)`. (A test checks every command in
/// `HELP` is here, and every kind name.)
pub const RESERVED_NAMES: [&str; 44] = [
    "help",
    "plot",
    "contour",
    "tangent",
    "point",
    "gradient",
    "normed",
    "at",
    "remove",
    "hide",
    "unhide",
    "clear",
    "show",
    "solve",
    "steps",
    "add",
    "set",
    "view",
    "range",
    "undo",
    "redo",
    "save",
    "open",
    "new",
    "slider",
    "every",
    "color",
    "auto",
    "hidden",
    "step",
    "lorenz",
    "preset",
    "curve",
    "surface",
    "parametric",
    "for",
    "from",
    "to",
    "hessdet",
    "colormap",
    "solution",
    "arrows",
    "slopes",
    "particles",
];

/// Define a constant (`a = 2`) or a function (`f(x) = x^2 + a`). Defining a name that
/// exists changes it. Every plot that uses it changes too; if any would stop working,
/// nothing changes. The value is the definition's id.
#[must_use]
pub fn define(doc: &Document, text: &str) -> Outcome<Option<ObjectId>> {
    match checked_definition(text) {
        Ok(definition) => define_parsed(doc, definition),
        Err(message) => fail(doc, message),
    }
}

/// `define`, for a definition already read (and checked) by `commands::parse`.
#[must_use]
pub fn define_parsed(doc: &Document, definition: Definition) -> Outcome<Option<ObjectId>> {
    if let Some((id, _)) = doc.definition_named(definition.name()) {
        return change_definition(doc, id, definition);
    }
    let line = Line::new(0, definition.to_string(), next_color(doc));
    match doc.add_definition(definition.clone(), line) {
        Ok((new_doc, id)) => done(new_doc, Some(id), format!("Defined {definition}")),
        Err(rejected) => fail(doc, refusal(&format!("define {}", definition.name()), rejected)),
    }
}

/// Change the definition `id` to `text` (which may rename it).
#[must_use]
pub fn edit_definition(doc: &Document, id: ObjectId, text: &str) -> Outcome<Option<ObjectId>> {
    if doc.definition(id).is_none() {
        return fail(doc, "That definition no longer exists.");
    }
    match checked_definition(text) {
        Ok(definition) => change_definition(doc, id, definition),
        Err(message) => fail(doc, message),
    }
}

fn change_definition(doc: &Document, id: ObjectId, definition: Definition) -> Outcome<Option<ObjectId>> {
    let Some(old) = doc.definition(id) else {
        return fail(doc, "That definition no longer exists.");
    };
    if *old == definition {
        return nothing(doc, Some(id));
    }
    if let Some((other, _)) = doc.definition_named(definition.name())
        && other != id
    {
        return fail(doc, format!("{} is already defined.", definition.name()));
    }
    match doc.replace_definition(id, definition.clone()) {
        Ok(Some(new_doc)) => done(new_doc, Some(id), format!("Changed {old} → {definition}")),
        Ok(None) => fail(doc, "That definition no longer exists."),
        Err(rejected) => fail(doc, refusal(&format!("change {}", old.name()), rejected)),
    }
}

/// Remove the definition `id`, unless something uses it.
pub fn remove_definition(doc: &Document, id: ObjectId) -> Outcome {
    let Some(definition) = doc.definition(id) else {
        return fail(doc, "That definition no longer exists.");
    };
    let name = definition.name();
    match doc.remove_definition(id) {
        Ok(Some(new_doc)) => done(new_doc, (), format!("Removed {definition}")),
        Ok(None) => fail(doc, "That definition no longer exists."),
        Err(Rejected::Plots(broken)) => {
            let users: Vec<String> = broken.into_iter().map(|(label, _)| label).collect();
            fail(doc, format!("Can't remove {name}: used by {}", users.join(", ")))
        }
        Err(Rejected::Definitions(e)) => {
            let all: Vec<Definition> = doc.definitions().iter().map(|e| e.definition.clone()).collect();
            let users: Vec<&str> =
                all.iter().filter(|d| d.references(&all).contains(name)).map(Definition::name).collect();
            if users.is_empty() {
                fail(doc, format!("Can't remove {name}: {e}"))
            } else {
                fail(doc, format!("Can't remove {name}: used by {}", users.join(", ")))
            }
        }
    }
}

/// Set the slider range of the constant `name`: `slider a 0 5 step 0.1` (`step: None`: 100
/// steps). Only a constant that's a plain number has a slider.
#[must_use]
pub fn set_slider(doc: &Document, name: &str, lo: f64, hi: f64, step: Option<f64>) -> Outcome {
    let Some((id, definition)) = doc.definition_named(name) else {
        return fail(doc, format!("Nothing is named {name}. Define it first: {name} = 1"));
    };
    if definition.number().is_none() {
        return fail(
            doc,
            format!("Only a constant set to a number has a slider, and {definition} isn't one."),
        );
    }
    let range = match Slider::new(lo, hi, step) {
        Ok(range) => range,
        Err(message) => return fail(doc, message),
    };
    if doc.definitions().iter().any(|e| e.id == id && e.slider_range == Some(range)) {
        return nothing(doc, ());
    }
    match doc.with_slider_range(id, range) {
        Some(new_doc) => {
            let message = format!(
                "Slider {name}: {} to {}, step {}",
                format_g(range.lo(), 6),
                format_g(range.hi(), 6),
                format_g(range.step(), 6)
            );
            done(new_doc, (), message)
        }
        None => fail(doc, "That definition no longer exists."),
    }
}

/// Move the slider of constant `id` to `value`: the constant becomes that number (tidied:
/// 0.30000000000000004 is written 0.3), and every plot that uses it follows.
#[must_use]
pub fn slide(doc: &Document, id: ObjectId, value: f64) -> Outcome {
    let Some(definition) = doc.definition(id) else {
        return fail(doc, "That definition no longer exists.");
    };
    if definition.number().is_none() {
        return fail(doc, format!("{} has no slider.", definition.name()));
    }
    if !value.is_finite() || value.abs() > MAX_COORDINATE {
        return fail(
            doc,
            format!("{} must be a number within ±{}.", definition.name(), format_g(MAX_COORDINATE, 3)),
        );
    }
    let text = format!("{} = {}", definition.name(), tidy(value));
    let new = match parse_definition(&text) {
        Ok(new) => new,
        Err(e) => return fail(doc, e.to_string()),
    };
    if new == *definition {
        return nothing(doc, ());
    }
    match doc.replace_definition(id, new) {
        Ok(Some(new_doc)) => done(new_doc, (), text),
        Ok(None) => fail(doc, "That definition no longer exists."),
        Err(rejected) => fail(doc, refusal(&format!("change {}", definition.name()), rejected)),
    }
}

/// `text` as a definition, with a name commands don't use; or the error message.
pub(crate) fn checked_definition(text: &str) -> Result<Definition, String> {
    let definition = parse_definition(text).map_err(|e| format!("Can't define '{}': {e}", text.trim()))?;
    if RESERVED_NAMES.contains(&definition.name()) {
        return Err(format!("'{}' is a command word, so it can't be defined.", definition.name()));
    }
    Ok(definition)
}

/// "Can't define b: In b: …" or "Can't change a: y = a*x would stop working (…)".
fn refusal(what: &str, rejected: Rejected) -> String {
    match rejected {
        Rejected::Definitions(e) => format!("Can't {what}: {e}"),
        Rejected::Plots(broken) => {
            let labels: Vec<&str> = broken.iter().map(|(label, _)| label.as_str()).collect();
            let why = broken.first().map(|(_, e)| e.to_string()).unwrap_or_default();
            format!("Can't {what}: {} would stop working ({why})", labels.join(", "))
        }
    }
}

// ---- math ---------------------------------------------------------------------------

/// Work out the calculus in an expression. The value is the result text.
///
/// `show diff(x^2*y, x)` → `2*x*y`
/// `show integrate(t^2, t, 0, 3)` → `9`  (no variables left, so it's evaluated)
#[must_use]
pub fn show(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let worked_out = parse_with(text, doc.resolved()).and_then(|e| expand_calculus(&e));
    let result = worked_out.and_then(|expr| {
        // a line that asks for a form (`factor(…)`, `expand(…)`) is shown in it, never
        // swapped for a smaller one (C2 decision 12)
        let simplified = if asks_for_a_form(text) { simplify_keeping_form(&expr) } else { simplify(&expr) };
        // a complex number is shown exactly, a + b·i, since nothing evaluates i yet (C4b)
        let complex = mentions(&simplified.expr, Constant::I);
        if free_vars(&simplified.expr).is_empty() && !matches!(simplified.expr, Expr::Num(_)) && !complex {
            // a value: from the expression as worked out, which is undefined wherever a
            // guard would fail
            Ok(format_g(compile(&expr, &[])?.eval(&[]), 10))
        } else {
            // with its guards: `show diff(x^2/x)` → `1 {x ≠ 0}`
            Ok(simplified.to_string())
        }
    });
    match result {
        Err(e) => fail(doc, e.to_string()),
        Ok(result) => {
            let message = format!("{} = {result}", text.trim());
            done(doc.clone(), Some(result), message)
        }
    }
}

/// Solve an equation exactly (C4): `text` is the whole call, `solve(x^2 = 2, x)`. The
/// value is the answer as printed, `x = -sqrt(2) or x = sqrt(2)`; nothing in the document
/// changes (C4 decision 2: a printed answer).
#[must_use]
pub fn solve(doc: &Document, text: &str) -> Outcome<Option<String>> {
    match solve_in(text, doc.resolved(), Some(doc.view().x_range())) {
        Err(e) => fail(doc, e.to_string()),
        Ok(solutions) => {
            let answer = solutions.to_string();
            let message = format!("{}: {answer}", text.trim());
            done(doc.clone(), Some(answer), message)
        }
    }
}

/// Whether `text` is one call to `factor`, `expand` or `apart`, as a whole: `factor(x^2 - 1)`, but not
/// `factor(x) + 1` or `factor(x)*expand(y)`.
fn asks_for_a_form(text: &str) -> bool {
    let text = text.trim();
    let Some(inside) = ["factor(", "expand(", "apart("].iter().find_map(|name| text.strip_prefix(name))
    else {
        return false;
    };
    let mut depth = 1usize; // the parenthesis after the name closes at the very end
    for (i, ch) in inside.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == inside.len();
                }
            }
            _ => {}
        }
    }
    false
}

// ---- presets (Step 5e5) -----------------------------------------------------------------

/// Write a preset's lines and settings (decision 9): for Lorenz, its constants with
/// sliders, its system and its particles, then the 3D view with the box fitted to it, in
/// one undo step. Already there (its system's row): says so. Refused if one of its
/// constants' names is defined already.
#[must_use]
pub fn add_preset(doc: &Document, preset: Preset) -> Outcome {
    match preset {
        Preset::Lorenz => add_lorenz(doc, LorenzSettings::default()),
    }
}

fn add_lorenz(doc: &Document, settings: LorenzSettings) -> Outcome {
    let label = Preset::Lorenz.label();
    if lorenz_row(doc).is_some() {
        return note(doc, format!("The {label} is already running."));
    }
    let taken: Vec<String> = doc
        .definitions()
        .iter()
        .map(|entry| entry.definition.name().to_string())
        .filter(|name| LORENZ_NAMES.contains(&name.as_str()))
        .collect();
    if !taken.is_empty() {
        return fail(
            doc,
            format!(
                "The {label} defines {}; {} already defined. Rename or remove {} first.",
                LORENZ_NAMES.join(", "),
                taken.join(" and "),
                if taken.len() == 1 { "it" } else { "them" }
            ),
        );
    }
    let (with_lines, _) = doc.push_lines(settings.lines(next_color(doc)));
    let mut view = with_lines.view().with_mode(ViewMode::ThreeD);
    for (axis, (lo, hi)) in Axis::ALL.into_iter().zip(settings.reach()) {
        view = view.with_range(axis, lo, hi);
    }
    done(with_lines.with_view(view), (), format!("Added the {label}."))
}

/// The Lorenz preset's system row, by its text.
fn lorenz_row(doc: &Document) -> Option<ObjectId> {
    doc.entries().iter().find(|e| e.line.indent == 0 && e.line.text.trim() == LORENZ_SYSTEM).map(|e| e.id)
}

/// Remove a preset's lines: for Lorenz, its system row with the lines under it, and its
/// constants. The view stays as it is.
#[must_use]
pub fn remove_preset(doc: &Document, preset: Preset) -> Outcome {
    let label = preset.label();
    let Some(row) = lorenz_row(doc) else {
        return note(doc, format!("No {label} in the scene."));
    };
    let mut new_doc = doc.remove_line(row).expect("the row was just found");
    for entry in new_doc.definitions() {
        if LORENZ_NAMES.contains(&entry.definition.name()) {
            new_doc = new_doc.remove_line(entry.id).expect("a definition's line exists");
        }
    }
    done(new_doc, (), format!("Removed the {label}."))
}

// ---- view ---------------------------------------------------------------------------

#[must_use]
pub fn set_view(doc: &Document, mode: ViewMode) -> Outcome {
    if mode == doc.view().mode {
        return nothing(doc, ());
    }
    let message = match mode {
        ViewMode::ThreeD => "Switched to 3D view.".to_string(),
        ViewMode::Plane(plane) => format!("Switched to 2D view ({} plane).", plane.name().to_uppercase()),
    };
    done(doc.with_view(doc.view().with_mode(mode)), (), message)
}

/// Fix `axis`'s range in the current view: in 2D, what part of the plane shows; in 3D, the
/// box's walls along that axis. The two are kept apart (see `ViewState`).
#[must_use]
pub fn set_range(doc: &Document, axis: Axis, lo: f64, hi: f64) -> Outcome {
    if !(lo.is_finite() && hi.is_finite()) {
        return fail(doc, "Ranges must be finite numbers.");
    }
    if lo >= hi {
        return fail(doc, "The minimum must be less than the maximum.");
    }
    if !(hi - lo).is_finite() || lo.abs().max(hi.abs()) > MAX_COORDINATE {
        return fail(
            doc,
            format!("That range is too wide: keep it within ±{}.", format_g(MAX_COORDINATE, 3)),
        );
    }
    // The GPU draws with 32-bit floats, about 7 significant digits: a narrower range than
    // this, this far from 0, would draw as a blur.
    let narrowest = 1e-6 * lo.abs().max(hi.abs()).max(1.0);
    if hi - lo < narrowest {
        return fail(
            doc,
            format!("That range is too narrow to draw: make it at least {} wide.", format_g(narrowest, 3)),
        );
    }
    let message = format!("Set {axis} range to [{}, {}].", format_g(lo, 6), format_g(hi, 6));
    done(doc.with_view(doc.view().with_range(axis, lo, hi)), (), message)
}

#[must_use]
pub fn auto_range(doc: &Document) -> Outcome {
    if !doc.view().has_ranges() {
        return nothing(doc, ());
    }
    done(doc.with_view(doc.view().without_ranges()), (), "Back to automatic ranges.")
}
