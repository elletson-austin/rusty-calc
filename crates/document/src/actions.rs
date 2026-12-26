//! Every action the user can take. GUI buttons and typed commands both end up here.
//!
//! Each action is a pure function `(&Document, args) → Outcome`: the new document, the
//! messages to show, and a value (such as the new plot's id). Nothing is changed in
//! place; `Session` decides what to do with the outcome.

use mathcore::{
    Axis, Constant, Definition, Expr, compile, free_vars, meaning, mentions, parse_definition,
    parse_equation_with, parse_hessdet_with, parse_tangent_with, solve_in, split_tangent_text,
};

use crate::commands::Command;
use crate::document::{Document, ObjectId, Rejected, Slider};
use crate::format::{format_g, tidy};
use crate::plot::{Color, Plot, PlotKind, rgb};
use crate::presets::{LorenzSettings, MANDELBROT_VIEW, Preset, mandelbrot_lines};
use crate::reading::{Item, Line, Shape, Style, region_of, shape_of, text_of};
use crate::view::ViewMode;
use crate::view::{Plane, ViewState};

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
    // a plain plot is its type's default drawing (R3c): a field's arrows, a point's dot
    add(doc, text, color, line, |color| {
        crate::reading::draw(text, &Style::Plot { colormap: false }, doc.resolved(), color)
    })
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

/// Plot the level curves of a 2-input equation, one every `interval` (`None` = automatic),
/// the level `bold` bold. `color: None` takes the next palette color.
///
/// If that equation already has a contour, just change its levels (not its color).
#[must_use]
pub fn add_contour(
    doc: &Document,
    text: &str,
    interval: Option<f64>,
    bold: Option<f64>,
    color: Option<Color>,
) -> Outcome<Option<ObjectId>> {
    if let Some(id) = existing_plot(doc, "contour", text) {
        return set_contour_levels(doc, id, interval, bold);
    }
    let line =
        Command::Contour { equation: text.trim().to_string(), interval, bold, color: None }.to_string();
    add(doc, text, color, line, |color| {
        Plot::new(parse_equation_with(text, doc.resolved())?, color, PlotKind::Contour { interval, bold })
    })
}

/// The plot named `name` (`Plot::name`) of the same formula as `text`, if there is one.
fn existing_plot(doc: &Document, name: &str, text: &str) -> Option<ObjectId> {
    let target = meaning(text);
    doc.plots().find(|(_, p)| p.name() == name && meaning(p.text()) == target).map(|(id, _)| id)
}

/// Plot a surface's Hessian determinant D (the second derivative test) as level curves,
/// one every `interval` (`None`: automatic), the level `bold` bold. `color: None` takes the
/// next palette color. If that surface already has a hessdet, just change its levels.
#[must_use]
pub fn add_hessdet(
    doc: &Document,
    text: &str,
    interval: Option<f64>,
    bold: Option<f64>,
    color: Option<Color>,
) -> Outcome<Option<ObjectId>> {
    if let Some(id) = existing_plot(doc, "hessdet", text) {
        return set_contour_levels(doc, id, interval, bold);
    }
    let line =
        Command::Hessdet { equation: text.trim().to_string(), interval, bold, color: None }.to_string();
    add(doc, text, color, line, |color| {
        Plot::hessdet(parse_hessdet_with(text, doc.resolved())?, color, interval, bold)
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
        Command::Contour { equation, interval, bold, color } => {
            (Command::Contour { equation, interval, bold, color: None }, color)
        }
        Command::Gradient { equation, normed, color } => {
            (Command::Gradient { equation, normed, color: None }, color)
        }
        Command::Hessdet { equation, interval, bold, color } => {
            (Command::Hessdet { equation, interval, bold, color: None }, color)
        }
        Command::Tangent { text, color } => (Command::Tangent { text, color: None }, color),
        other => return fail(doc, format!("'{other}' can't be restricted.")),
    };
    let line = format!("{bare} {region}");
    let color = color.unwrap_or_else(|| next_color(doc));
    let (new_doc, id) = doc.push_line(Line::new(0, line.clone(), color));
    match new_doc.reading_of(id).map(|r| &r.item) {
        Some(Item::Plot(plot)) => {
            let message = format!("Plotted {} {region} ({})", plot.text(), plot.name());
            done(new_doc, Some(id), message)
        }
        Some(item) if let Some(message) = item.failure() => {
            fail(doc, format!("Can't plot '{line}': {message}"))
        }
        _ => fail(doc, format!("Can't plot '{line}'.")),
    }
}

/// Plot the tangent plane to a surface at a point: `text` is `z = x^2 + y^2 at (1, 2)`.
/// The point may use defined constants, so a slider moves it. `color: None` takes the next
/// palette color. A plane's line gets guards around its point (R3d3, decision 4:
/// `{-3 <= x <= 5}{-2 <= y <= 6}`), which can be edited or deleted.
#[must_use]
pub fn add_tangent(doc: &Document, text: &str, color: Option<Color>) -> Outcome<Option<ObjectId>> {
    let tangent = parse_tangent_with(text, doc.resolved());
    let guards = (tangent.as_ref().ok().zip(split_tangent_text(text)))
        .and_then(|(tangent, (_, coords))| crate::guards::guards(tangent, &coords));
    let line = match guards {
        Some(guards) => format!("tangent {} {guards}", text.trim()),
        None => format!("tangent {}", text.trim()),
    };
    add(doc, text, color, line, |color| Plot::tangent(tangent?, color))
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
        Some(item) if let Some(message) = item.failure() => Err(message),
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
    // the guards around a coordinate written as a number move with it (R3d3)
    let literal: Vec<usize> = (0..coords.len()).filter(|&i| coords[i].parse::<f64>().is_ok()).collect();
    let literal_axes: Vec<Axis> = literal.iter().map(|&i| axes[i]).collect();
    let (from, to): (Vec<f64>, Vec<f64>) = literal.iter().map(|&i| (tangent.point[i], point[i])).unzip();
    let apply = |doc: &Document, coords: &[String]| {
        let at = match (coords, in_parentheses) {
            ([one], false) => one.clone(),
            _ => format!("({})", coords.join(", ")),
        };
        let moved = restyle(doc, id, |style| {
            if let Style::Tangent { at: point } = style {
                *point = at;
            }
        })?;
        crate::guards::recenter_line(&moved, id, &literal_axes, &from, &to)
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
    if let (Some(draw), Some(_)) = (plot.shaped_of(), plot.position()) {
        return move_named_point(doc, id, &draw.name, position);
    }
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

/// Drag the named point `name` (R2, Step 9c): its definition is rewritten, `P = (3, 1.5)`, so
/// everything that uses P follows. Each coordinate is moved as a plain point's are
/// (`move_coordinates`): a number is rewritten, a constant slides. A point defined any other
/// way (`P = Q + v`) can't be dragged.
fn move_named_point(doc: &Document, id: ObjectId, name: &str, position: [f64; 3]) -> Outcome {
    let Some((definition_id, definition)) = doc.definition_named(name) else {
        return fail(doc, format!("{name} is no longer defined."));
    };
    let Some((parts, "")) = mathcore::split_tuple(definition.body()) else {
        return fail(
            doc,
            format!(
                "Can't drag {name}: it is {}. Write it as coordinates, {name} = (2, 1), to drag it.",
                definition.body()
            ),
        );
    };
    let parts: Vec<&str> = parts.iter().map(|p| p.trim()).collect();
    let n = parts.len(); // 2 or 3: it read as a point
    let axes = &Axis::ALL[..n.min(3)];
    let apply = |doc: &Document, coords: &[String]| {
        doc.with_line_text(definition_id, &format!("{name} = ({})", coords.join(", ")))
    };
    let moved = move_coordinates(doc, &parts, &position[..n], axes, apply, id);
    let shown: Vec<String> = position[..n].iter().map(|c| tidy(*c)).collect();
    finish_move(doc, moved, format!("Moved {name} to ({})", shown.join(", ")))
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
    let existing = doc.plots().find(|(_, p)| p.gradient_of().is_some() && meaning(p.text()) == target);
    if let Some((id, _)) = existing {
        return set_gradient_normed(doc, id, normed);
    }
    let line = format!("gradient {}{}", text.trim(), if normed { " normed" } else { "" });
    add(doc, text, color, line, |color| {
        Plot::gradient(parse_equation_with(text, doc.resolved())?, normed, color)
    })
}

/// Switch a gradient field's arrows between scaled to |∇f| and all one length.
#[must_use]
pub fn set_gradient_normed(doc: &Document, id: ObjectId, normed: bool) -> Outcome<Option<ObjectId>> {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    let (Some(_), PlotKind::Arrows { normed: current }) = (plot.gradient_of(), plot.kind()) else {
        return fail(doc, format!("{} is a {}, not a gradient field.", plot.text(), plot.name()));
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
    match doc.plot(id).map(Plot::kind) {
        Some(PlotKind::Contour { bold, .. }) => set_contour_levels(doc, id, interval, bold),
        Some(_) | None => set_contour_levels(doc, id, interval, None),
    }
}

/// A contour's (or a hessdet's) levels: every `interval` (`None`: automatic), `bold` bold.
#[must_use]
pub fn set_contour_levels(
    doc: &Document,
    id: ObjectId,
    interval: Option<f64>,
    bold: Option<f64>,
) -> Outcome<Option<ObjectId>> {
    let Some(plot) = doc.plot(id) else {
        return fail(doc, "That plot no longer exists.");
    };
    // a hessdet's level curves are a contour's (R3d)
    let what = if plot.hessdet_of().is_some() { "Hessdet" } else { "Contours" };
    let current = match plot.kind() {
        PlotKind::Contour { interval, bold } => (interval, bold),
        other => return fail(doc, format!("{} is a {}, not a contour.", plot.text(), other.name())),
    };
    if (interval, bold) == current {
        return nothing(doc, Some(id));
    }
    // checked first, so the message is the one the plot itself gives ("must be positive")
    if let Err(e) = plot.with_kind(PlotKind::Contour { interval, bold }) {
        return fail(doc, e.to_string());
    }
    let changed = restyle(doc, id, |style| {
        if let Style::Contour { interval: i, bold: b } | Style::Hessdet { interval: i, bold: b } = style {
            (*i, *b) = (interval, bold);
        }
    });
    match changed.map(|changed| still_drawn(changed, id)) {
        Some(Ok(new_doc)) => {
            let every = interval.map_or("auto".to_string(), |i| format_g(i, 6));
            let bold = bold.map(|b| format!(", {} bold", format_g(b, 6))).unwrap_or_default();
            done(new_doc, Some(id), format!("{what} of {}: every {every}{bold}", plot.text()))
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
    let kind = plot.name();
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
    let changed = if plot.tangent_plane().is_some() {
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
    let owner_error = formula_line(doc, id).and_then(|(owner, _)| changed.reading_of(owner)?.item.failure());
    if let Some(message) = owner_error {
        return refuse(message);
    }
    let new_doc = match still_drawn(changed, id) {
        Ok(new_doc) => new_doc,
        Err(message) => return refuse(message),
    };
    let new_plot = new_doc.plot(id).expect("still drawn");
    if let Some(same) = already_plotted(doc, new_plot, Some(id)) {
        let kind = new_plot.name();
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
        .find(|(id, p)| Some(*id) != except && p.name() == plot.name() && meaning(p.text()) == target)
        .map(|(_, p)| p)
}

/// Remove plot `id`'s line. A row takes the lines indented under it, and the message says
/// which.
pub fn remove_plot(doc: &Document, id: ObjectId) -> Outcome {
    match (doc.plot(id), doc.remove_line(id)) {
        (Some(plot), Some(new_doc)) => {
            let mut message = format!("Removed {} ({})", plot.text(), plot.name());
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
        .filter(|(_, p)| meaning(p.text()) == target && kind.is_none_or(|k| p.name() == k))
        .collect();
    match matches[..] {
        [] => Err(format!("No {} '{text}'", kind.unwrap_or("plot"))),
        [(id, _)] => Ok(id),
        _ => {
            let options: Vec<String> =
                matches.iter().map(|(_, p)| format!("'{verb} {} {text}'", p.name())).collect();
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

// ---- subplots (E4: the row's "+") -------------------------------------------------------

pub use crate::subplots::Subplot;

/// The ways row `row` can be drawn that it isn't drawn already: what its "+" menu lists.
/// Empty for anything but a formula row that reads without an error (a definition,
/// comment, simulation, indented line, …). Whether a way fits is decided by the reader
/// itself: the line is tried at the end of the row's block, and fits if it reads as a
/// plot with no warning. So these rules live in one place, `reading.rs`.
#[must_use]
pub fn subplot_choices(doc: &Document, row: ObjectId) -> Vec<Subplot> {
    // a search's guards don't decide whether it's offered: the box's ranges will do
    let shown = doc.view().bounds();
    Subplot::ALL.into_iter().filter(|&way| subplot_line(doc, row, way, shown).is_some()).collect()
}

/// Draw row `row` another way (`way`): an indented line at the end of its block, with the
/// next palette color. Quiet, like the editor's other line actions. The value is the new
/// line's id, or `None` (and no change) if the row can't be drawn that way. `shown` is the
/// range of each axis (x, y, z) in the view showing when "+" is clicked (in 2D the view's,
/// in 3D the box's): a search's guards are written from it, once, as text (the user,
/// 2026-12-12); they don't follow the view later.
#[must_use]
pub fn add_subplot(
    doc: &Document,
    row: ObjectId,
    way: Subplot,
    shown: [(f64, f64); 3],
) -> Outcome<Option<ObjectId>> {
    match subplot_line(doc, row, way, shown) {
        Some((new_doc, id)) => quietly(new_doc, Some(id)),
        None => quietly(doc.clone(), None),
    }
}

/// The document with row `row` drawn `way`, and the new line's id: the first of the way's
/// candidate lines that reads as a plot with no warning. `None` if none does, if the row
/// isn't a working formula row, or for `plot` when a `plot` line is already under it.
fn subplot_line(
    doc: &Document,
    row: ObjectId,
    way: Subplot,
    shown: [(f64, f64); 3],
) -> Option<(Document, ObjectId)> {
    let line = doc.line(row)?;
    let is_formula_row = line.indent == 0 && crate::vector_rows::is_drawable_row(doc, row);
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
    if crate::subplots::same_as_another(doc, line, way) {
        return None;
    }
    let (index, indent) = if way.is_nested() {
        (crate::subplots::nested_index(doc, &block, way)?, 2)
    } else {
        let last = block.last().copied().unwrap_or(row);
        (doc.entries().iter().position(|e| e.id == last)? + 1, 1)
    };
    if way == Subplot::Morph {
        return crate::subplots::morph_line(doc, index, next_color(doc));
    }
    // a solution's line writes its range, in the system's time (R3e, decision 7)
    let range = if way == Subplot::From { crate::subplots::range_words(doc, line) } else { String::new() };
    way.candidates_for(&line.text, doc.resolved()).iter().find_map(|text| {
        let (new_doc, id) =
            doc.insert_line(index, Line::new(indent, format!("{text}{range}"), next_color(doc)));
        let reading = new_doc.reading_of(id)?;
        if !matches!(reading.item, Item::Plot(_)) || reading.warning.is_some() {
            return None;
        }
        // a tangent plane's line gets its guards (R3d3, decision 4), a search's (R3d5)
        let new_doc = match way {
            Subplot::Tangent => crate::guards::with_guards(new_doc, id)?,
            Subplot::Critical | Subplot::Extrema => crate::guards::with_search_guards(new_doc, id, shown)?,
            Subplot::Plot
            | Subplot::Contour
            | Subplot::Gradient
            | Subplot::Hessdet
            | Subplot::From
            | Subplot::Arrows
            | Subplot::Slopes
            | Subplot::Particles
            | Subplot::Dot
            | Subplot::Arrow
            | Subplot::Morph
            | Subplot::Eigen
            | Subplot::Equilibria
            | Subplot::Eigenvectors
            | Subplot::Separatrices => new_doc,
        };
        Some((new_doc, id))
    })
}

mod definitions;
mod lines;
mod math;
mod settings;

pub use self::definitions::*;
pub use self::lines::*;
pub use self::math::*;
pub use self::settings::*;
