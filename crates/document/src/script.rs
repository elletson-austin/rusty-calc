//! Saving and opening (Revision R, E2): a file is the editor's lines, written out as text,
//! then a section of the settings that aren't lines.
//!
//! ```text
//! # The Calcutorium, format 1
//! a = 2
//! z = x^2 + a*y^2
//!     plot color #5c9efa
//!     contour 5 color #fa7361 hidden
//! # problem 3
//! z = f(x, q)
//! x' = y, y' = -x
//!     particles 2000 speed
//! # ---- settings ----
//! slider a 0 5 step 0.1
//! view xy
//! range x -5 5
//! ```
//!
//! - Every line is written exactly as it stands: 4 spaces per indent level, then its text.
//!   Comments, blank lines and lines with errors too, so nothing typed is lost.
//! - A line that draws ends with its style: ` color #rrggbb`, and ` hidden` if it's hidden.
//! - After the last settings marker come slider ranges and the view, as commands.
//! - A `lorenz …` line (from before Step 5e5, when Lorenz became a preset) opens as the
//!   preset's lines, with its settings; the view is the file's.
//!
//! Both functions are pure: the app reads and writes the file. Not saved: the camera and
//! the command history. The file records what you made, not where you were looking.

use crate::actions::{Level, Message, Outcome, PALETTE, indent_of};
use crate::commands::{self, Command};
use crate::document::{Document, SliderRange};
use crate::plot::{Color, color_from_hex, color_to_hex};
use crate::presets::LorenzSettings;
use crate::reading::{Item, Line, Shape, shape_of};
use crate::view::{Plane, ViewMode, ViewState};

/// The format this version writes, and the newest it can read.
pub const FORMAT: u32 = 1;
const HEADER_PREFIX: &str = "# The Calcutorium, format ";
/// The line after which a file holds settings, not lines. The last one counts, so an
/// earlier comment with the same words is just a comment.
pub const SETTINGS_MARKER: &str = "# ---- settings ----";
/// Longer files are refused, and documents hold at most this many lines.
pub const MAX_LINES: usize = 10_000;
/// Errors listed one by one when opening; past this, the rest are counted.
pub const MAX_ERRORS: usize = 20;
/// Line numbers listed in "N lines have errors: …"; past this, `…`.
const MAX_LISTED: usize = 10;
/// Spaces per indent level, written (read by `actions::indent_of`: a tab counts as one level).
const INDENT: usize = 4;

/// The file for `doc`: the header, every line, then the settings.
pub fn to_script(doc: &Document) -> String {
    let mut out = vec![format!("{HEADER_PREFIX}{FORMAT}")];
    for entry in doc.entries() {
        let line = &entry.line;
        let mut text = format!("{}{}", " ".repeat(INDENT * usize::from(line.indent)), line.text);
        if draws(line) {
            text.push_str(&format!(" color {}", color_to_hex(line.color)));
            if line.hidden {
                text.push_str(" hidden");
            }
        }
        out.push(text);
    }
    out.push(SETTINGS_MARKER.to_string());
    for entry in doc.definitions() {
        let name = || entry.definition.name().to_string();
        match entry.slider_range {
            Some(SliderRange::Real(range)) => {
                let (lo, hi, step) = (range.lo(), range.hi(), Some(range.step()));
                out.push(Command::Slider { name: name(), lo, hi, step }.to_string());
            }
            Some(SliderRange::Complex { re, im }) => {
                let slider = Command::ComplexSlider {
                    name: name(),
                    re: [re.lo(), re.hi()],
                    im: [im.lo(), im.hi()],
                    step: Some([re.step(), im.step()]),
                };
                out.push(slider.to_string());
            }
            None => {}
        }
    }
    out.extend(view_commands(doc.view()).iter().map(Command::to_string));
    out.join("\n") + "\n"
}

/// Does this line draw (or is it written like one that does)? Only those have a dot, so
/// only those are written with their style. Decided by how the line is written, not by
/// whether it works now, so a line with an error keeps its color and hiding.
fn draws(line: &Line) -> bool {
    matches!(shape_of(line), Shape::Row { .. } | Shape::Indented { .. } | Shape::Space(_))
}

/// `view …`, plus a `range` per manual range. `range` sets the ranges of the view it's
/// typed in, so the box's walls are written from 3D and the 2D ranges from a 2D view, then
/// the view is set.
fn view_commands(view: &ViewState) -> Vec<Command> {
    let mut commands = Vec::new();
    let range = |(axis, (lo, hi))| Command::Range { axis, lo, hi };
    if view.box_ranges().next().is_some() {
        commands.push(Command::View(ViewMode::ThreeD));
        commands.extend(view.box_ranges().map(range));
    }
    if view.ranges().next().is_some() {
        commands.push(Command::View(ViewMode::Plane(view.plane().unwrap_or(Plane::Xy))));
        commands.extend(view.ranges().map(range));
    }
    let last_view = commands.iter().rev().find_map(|c| match c {
        Command::View(mode) => Some(*mode),
        _ => None,
    });
    if last_view != Some(view.mode) {
        commands.push(Command::View(view.mode));
    }
    // the box's scales hold in any view
    commands.extend(view.box_scales().map(|(axis, scale)| Command::Scale { axis, scale }));
    // types shown and equal scales are the defaults, so only hiding and stretching are written
    if !view.types_shown() {
        commands.push(Command::Types(false));
    }
    if view.stretched() {
        commands.push(Command::EqualScales(false));
    }
    commands
}

/// Replace `doc` with what the file `text` holds, from a blank document (same id counter).
///
/// Every line before the last settings marker becomes a line of the editor, as written; a
/// line with an error opens as one, and an info message says which lines have errors. Each
/// line after the marker is a setting (`view`, `range`, `slider`); a bad one is an error
/// with its line number and is skipped. The value is whether the file opened at all (it
/// doesn't if a newer version wrote it, or it's too long); if not, `doc` is unchanged.
#[must_use]
pub fn load_script(doc: &Document, text: &str) -> Outcome<bool> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text); // a byte-order mark from some editors
    let refuse = |text: String| Outcome {
        doc: doc.clone(),
        messages: vec![Message { level: Level::Error, text }],
        value: false,
    };
    let file: Vec<&str> = text.lines().collect();
    if let Some(format) = file.first().and_then(|line| format_of(line))
        && format > FORMAT
    {
        return refuse(format!("This file was saved by a newer version (format {format})."));
    }
    if file.len() > MAX_LINES {
        return refuse(format!("This file is too long: {} lines (the most is {MAX_LINES}).", file.len()));
    }

    // each line with its number in the file, the header left out
    let numbered: Vec<(usize, &str)> = file
        .iter()
        .enumerate()
        .filter(|(i, line)| !(*i == 0 && format_of(line).is_some()))
        .map(|(i, line)| (i + 1, *line))
        .collect();
    let marker = numbered.iter().rposition(|(_, line)| line.trim_end() == SETTINGS_MARKER);
    let (lines, settings) = match marker {
        Some(m) => (&numbered[..m], &numbered[m + 1..]),
        None => (&numbered[..], &[][..]),
    };

    // a line written without a color takes the palette's next one
    // A `lorenz …` line from before the preset (5e5) opens as the preset's lines, with its
    // settings (`lorenz rho 20` → rho = 20); each line remembers its number in the file.
    let mut palette = PALETTE.iter().copied().cycle();
    let mut numbered_lines: Vec<(usize, Line)> = Vec::with_capacity(lines.len());
    for &(number, text) in lines {
        let line = line_from(text, || palette.next().expect("the palette cycles"));
        match LorenzSettings::from_old_line(&line.text).filter(|_| line.indent == 0) {
            Some(settings) => {
                numbered_lines.extend(settings.lines(line.color).into_iter().map(|l| (number, l)));
            }
            None => numbered_lines.push((number, line)),
        }
    }
    let editor_lines = numbered_lines.iter().map(|(_, line)| line.clone()).collect();
    let (mut current, ids) = doc.blank().push_lines(editor_lines);
    let lines = &numbered_lines;

    let mut errors = Vec::new();
    for &(number, setting) in settings {
        let setting = setting.trim();
        if setting.is_empty() || setting.starts_with('#') {
            continue;
        }
        match commands::parse(setting) {
            Ok(
                command @ (Command::View(_)
                | Command::Range { .. }
                | Command::AutoRange
                | Command::EqualScales(_)
                | Command::Scale { .. }
                | Command::Slider { .. }
                | Command::ComplexSlider { .. }
                | Command::Types(_)),
            ) => {
                let outcome = commands::run_command(&current, command);
                current = outcome.doc;
                let failed = outcome.messages.into_iter().filter(|m| m.level == Level::Error);
                errors.extend(failed.map(|m| format!("line {number}: {}", m.text)));
            }
            Ok(_) => {
                errors.push(format!(
                    "line {number}: only view, range, scale, slider and types settings go after the settings line"
                ));
            }
            Err(commands::ParseError::Message(message)) => errors.push(format!("line {number}: {message}")),
        }
    }
    let extra = errors.len().saturating_sub(MAX_ERRORS);
    errors.truncate(MAX_ERRORS);
    if extra > 0 {
        errors.push(format!("… and {extra} more errors."));
    }
    let mut messages: Vec<Message> =
        errors.into_iter().map(|text| Message { level: Level::Error, text }).collect();

    let bad: Vec<usize> = ids
        .iter()
        .zip(lines)
        .filter(|(id, _)| matches!(current.reading_of(**id).map(|r| &r.item), Some(Item::Error(_))))
        .map(|(_, (number, _))| *number)
        .collect();
    if let Some(text) = errors_note(&bad) {
        messages.push(Message { level: Level::Info, text });
    }
    Outcome { doc: current, messages, value: true }
}

/// One line of a file: its indent (its leading whitespace, a level per 4 spaces rounded up,
/// a tab counting as 4), its style (a trailing ` color #rrggbb` and ` hidden`, in either
/// order), and the rest, its text. A comment's words all stay in its text. `palette` gives
/// the color of a line written without one.
fn line_from(file_line: &str, palette: impl FnOnce() -> Color) -> Line {
    let (indent, body) = indent_of(file_line);
    let mut text = body;
    let (mut color, mut hidden) = (None, false);
    if !text.starts_with('#') {
        for _ in 0..2 {
            if !hidden && let Some(rest) = text.strip_suffix(" hidden") {
                (text, hidden) = (rest, true);
            } else if color.is_none()
                && let Some((rest, hex)) = text.rsplit_once(" color ")
                && let Some(c) = color_from_hex(hex)
            {
                (text, color) = (rest, Some(c));
            }
        }
    }
    Line { hidden, ..Line::new(indent, text, color.unwrap_or_else(palette)) }
}

/// "2 lines have errors: 4, 9." (numbered as in the file), or nothing if none do.
fn errors_note(lines: &[usize]) -> Option<String> {
    let mut listed: Vec<String> = lines.iter().take(MAX_LISTED).map(usize::to_string).collect();
    let more = lines.len() > MAX_LISTED;
    if more {
        listed.push("…".to_string());
    }
    let end = if more { "" } else { "." };
    match lines.len() {
        0 => None,
        1 => Some(format!("1 line has an error: {}{end}", listed.join(", "))),
        n => Some(format!("{n} lines have errors: {}{end}", listed.join(", "))),
    }
}

/// `# The Calcutorium, format 3` → 3. Any other line → `None` (hand-written files may
/// leave the header out).
fn format_of(line: &str) -> Option<u32> {
    line.trim().strip_prefix(HEADER_PREFIX)?.trim().parse().ok()
}
