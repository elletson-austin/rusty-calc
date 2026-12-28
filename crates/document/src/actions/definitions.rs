//! Actions on definitions and sliders.

use super::*;
use crate::document::SliderRange;

// ---- definitions --------------------------------------------------------------------

/// Words commands use, which can't be defined names: `remove a` and `contour … every 2`
/// must mean one thing, and so must `for t from 0 to k` and `tangent … at (a, b)`. (A test checks every command in
/// `HELP` is here, and every kind name.)
pub const RESERVED_NAMES: [&str; 58] = [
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
    "scale",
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
    "mandelbrot",
    "preset",
    "curve",
    "surface",
    "parametric",
    "for",
    "from",
    "to",
    "hessdet",
    "implicitdiff",
    "critical",
    "colormap",
    "solution",
    "arrows",
    "slopes",
    "particles",
    "arrow",
    "morph",
    "eigen",
    "grid",
    "extrema",
    "types",
    "equilibria",
    "eigenvectors",
    "separatrices",
    "dots",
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

pub(super) fn change_definition(
    doc: &Document,
    id: ObjectId,
    definition: Definition,
) -> Outcome<Option<ObjectId>> {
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
    let (id, definition) = match slider_owner(doc, name) {
        Ok(found) => found,
        Err(message) => return fail(doc, message),
    };
    if definition.number().is_none() {
        return fail(
            doc,
            format!("{name} is complex: slider {name} <re min> <re max> <im min> <im max> sets its two."),
        );
    }
    match Slider::new(lo, hi, step) {
        Ok(range) => {
            let message = format!("Slider {name}: {}", described(range));
            set_range(doc, id, SliderRange::Real(range), message)
        }
        Err(message) => fail(doc, message),
    }
}

/// Set the ranges of the complex constant `name`'s two sliders: `slider c -2 2 -1 1`
/// (`step: None`: 100 steps each).
#[must_use]
pub fn set_complex_slider(
    doc: &Document,
    name: &str,
    re: [f64; 2],
    im: [f64; 2],
    step: Option<[f64; 2]>,
) -> Outcome {
    let (id, definition) = match slider_owner(doc, name) {
        Ok(found) => found,
        Err(message) => return fail(doc, message),
    };
    if definition.complex_number().is_none() {
        return fail(doc, format!("{name} is real: slider {name} <min> <max> sets its one."));
    }
    let part = |[lo, hi]: [f64; 2], i: usize| Slider::new(lo, hi, step.map(|s| s[i]));
    match (part(re, 0), part(im, 1)) {
        (Ok(re), Ok(im)) => {
            let message = format!("Slider {name}: Re {}; Im {}", described(re), described(im));
            set_range(doc, id, SliderRange::Complex { re, im }, message)
        }
        (Err(message), _) | (_, Err(message)) => fail(doc, message),
    }
}

/// The definition `name`, if it has a slider or two.
fn slider_owner<'d>(doc: &'d Document, name: &str) -> Result<(ObjectId, &'d Definition), String> {
    let Some((id, definition)) = doc.definition_named(name) else {
        return Err(format!("Nothing is named {name}. Define it first: {name} = 1"));
    };
    if definition.number().is_none() && definition.complex_number().is_none() {
        return Err(format!("Only a constant set to a number has a slider, and {definition} isn't one."));
    }
    Ok((id, definition))
}

fn described(range: Slider) -> String {
    let [lo, hi, step] = [range.lo(), range.hi(), range.step()].map(|x| format_g(x, 6));
    format!("{lo} to {hi}, step {step}")
}

fn set_range(doc: &Document, id: ObjectId, range: SliderRange, message: String) -> Outcome {
    if doc.definitions().iter().any(|e| e.id == id && e.slider_range == Some(range)) {
        return nothing(doc, ());
    }
    match doc.with_slider_range(id, range) {
        Some(new_doc) => done(new_doc, (), message),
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
    if let Err(message) = slider_value(definition, value) {
        return fail(doc, message);
    }
    let text = format!("{} = {}", definition.name(), tidy(value));
    rewrite(doc, id, definition, text)
}

/// One of a complex constant's two parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderPart {
    Re,
    Im,
}

/// Move one of the two sliders of the complex constant `id` to `value`: that part becomes the
/// number (tidied), the other stays, and the line is written `c = a + bi`.
#[must_use]
pub fn slide_part(doc: &Document, id: ObjectId, part: SliderPart, value: f64) -> Outcome {
    let Some(definition) = doc.definition(id) else {
        return fail(doc, "That definition no longer exists.");
    };
    let Some(parts) = definition.complex_number() else {
        return fail(doc, format!("{} isn't written as a + bi.", definition.name()));
    };
    if let Err(message) = slider_value(definition, value) {
        return fail(doc, message);
    }
    let [mut re, mut im] = parts.map(|n| n.to_string());
    match part {
        SliderPart::Re => re = tidy(value),
        SliderPart::Im => im = tidy(value),
    }
    let (sign, im) = match im.strip_prefix('-') {
        Some(size) => ('-', size),
        None => ('+', im.as_str()),
    };
    let text = format!("{} = {re} {sign} {im}i", definition.name());
    rewrite(doc, id, definition, text)
}

/// Whether a slider may set `definition` to `value`.
fn slider_value(definition: &Definition, value: f64) -> Result<(), String> {
    if value.is_finite() && value.abs() <= MAX_COORDINATE {
        return Ok(());
    }
    Err(format!("{} must be a number within ±{}.", definition.name(), format_g(MAX_COORDINATE, 3)))
}

/// Definition `id` (now `definition`) rewritten as `text`, a slider's move.
fn rewrite(doc: &Document, id: ObjectId, definition: &Definition, text: String) -> Outcome {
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
pub(super) fn refusal(what: &str, rejected: Rejected) -> String {
    match rejected {
        Rejected::Definitions(e) => format!("Can't {what}: {e}"),
        Rejected::Plots(broken) => {
            let labels: Vec<&str> = broken.iter().map(|(label, _)| label.as_str()).collect();
            let why = broken.first().map(|(_, e)| e.to_string()).unwrap_or_default();
            format!("Can't {what}: {} would stop working ({why})", labels.join(", "))
        }
    }
}
