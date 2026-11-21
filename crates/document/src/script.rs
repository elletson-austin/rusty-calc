//! Saving and opening: a document as a script of the commands that would build it.
//!
//! ```text
//! # The Calcutorium, format 1
//! a = 2
//! f(x, y) = sin(x)*cos(a*y)
//! plot z = f(x, y) color #5c9efa
//! contour z = f(x, y) every 0.5 color #fa7361
//! add lorenz
//! set lorenz rho 20
//! view xy
//! range x -5 5
//! range y -2.5 2.5
//! ```
//!
//! `load_script` runs each line through `commands::run`, the same code as the command bar,
//! so a file can only build what typing could. Both functions are pure: the app reads and
//! writes the file.
//!
//! Not saved: plot domains (nothing can set them yet; when something can, it needs a
//! command and a line here), the camera, and the command history. The file records what
//! you made, not where you were looking.

use std::collections::BTreeSet;

use crate::actions::{Level, Message, Outcome};
use crate::commands;
use crate::document::{Document, SceneObject};
use crate::plot::{LorenzAttractor, Plot, PlotKind, color_to_hex};
use crate::view::{Plane, ViewState};

/// The format this version writes, and the newest it can read.
pub const FORMAT: u32 = 1;
const HEADER_PREFIX: &str = "# The Calcutorium, format ";
/// Longer files are refused: each line is a command, and loading is meant to be quick.
pub const MAX_LINES: usize = 10_000;
/// Errors listed one by one when opening; past this, the rest are counted.
pub const MAX_ERRORS: usize = 20;

/// The script that rebuilds `doc`: its definitions (each after the ones it uses, so every
/// line loads), its objects in order, then the view.
pub fn to_script(doc: &Document) -> String {
    let mut lines = vec![format!("{HEADER_PREFIX}{FORMAT}")];
    for name in doc.resolved().order() {
        let (_, definition) = doc.definition_named(name).expect("every resolved name is a definition");
        lines.push(definition.to_string());
    }
    for entry in doc.entries() {
        match &entry.object {
            SceneObject::Plot(plot) => lines.push(plot_line(plot)),
            SceneObject::Lorenz(lorenz) => {
                lines.push("add lorenz".to_string());
                lines.extend(lorenz_line(lorenz));
            }
        }
    }
    lines.extend(view_lines(doc.view()));
    lines.join("\n") + "\n"
}

fn plot_line(plot: &Plot) -> String {
    let color = color_to_hex(plot.color());
    match plot.kind() {
        PlotKind::Curve | PlotKind::Surface => format!("plot {} color {color}", plot.text()),
        PlotKind::Contour { interval: None } => format!("contour {} color {color}", plot.text()),
        PlotKind::Contour { interval: Some(interval) } => {
            format!("contour {} every {} color {color}", plot.text(), number(interval))
        }
    }
}

/// `set lorenz …` with the parameters that differ from the defaults, if any do.
fn lorenz_line(lorenz: &LorenzAttractor) -> Option<String> {
    let defaults = LorenzAttractor::default().params();
    let changed: Vec<String> = lorenz
        .params()
        .into_iter()
        .zip(defaults)
        .filter(|((_, value), (_, default))| value != default)
        .map(|((name, value), _)| format!("{name} {}", number(value)))
        .collect();
    (!changed.is_empty()).then(|| format!("set lorenz {}", changed.join(" ")))
}

/// `view …`, plus a `range` line per manual range. Ranges can only be set in a 2D view, so
/// ranges kept while in 3D are written from the xy view, then the view switches back.
fn view_lines(view: &ViewState) -> Vec<String> {
    let mut lines = Vec::new();
    if view.has_ranges() {
        lines.push(format!("view {}", view.plane().unwrap_or(Plane::Xy).name()));
        for (axis, (lo, hi)) in view.ranges() {
            lines.push(format!("range {axis} {} {}", number(lo), number(hi)));
        }
    }
    if !(view.has_ranges() && view.is_2d()) {
        lines.push(format!("view {}", view.mode.name()));
    }
    lines
}

/// The shortest text that reads back as exactly `x`: `5`, `0.25`, `1e-7`, `1.5e30`.
fn number(x: f64) -> String {
    // Rust prints the shortest digits that round-trip, in either notation
    let plain = format!("{x}");
    let scientific = format!("{x:e}");
    if scientific.len() < plain.len() { scientific } else { plain }
}

/// Replace `doc` with what the script `text` builds, from a blank document.
///
/// Every line runs, even after a bad one: the good lines still load, and each error says
/// which line it came from (`line 3: …`). If saving wouldn't write some lines back
/// (comments, `show`, lines with errors), an info message says which, once, on opening.
/// The value is whether the file loaded at all (it doesn't if a newer version wrote it,
/// or it's too long); if not, `doc` is unchanged.
pub fn load_script(doc: &Document, text: &str) -> Outcome<bool> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text); // a byte-order mark from some editors
    let refuse = |text: String| Outcome {
        doc: doc.clone(),
        messages: vec![Message { level: Level::Error, text }],
        value: false,
    };
    if let Some(format) = text.lines().next().and_then(format_of)
        && format > FORMAT
    {
        return refuse(format!("This file was saved by a newer version (format {format})."));
    }
    let line_count = text.lines().count();
    if line_count > MAX_LINES {
        return refuse(format!("This file is too long: {line_count} lines (the most is {MAX_LINES})."));
    }

    let mut current = doc.blank();
    let mut errors = Vec::new();
    let mut lost = Lost::default();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            if !(index == 0 && format_of(line).is_some()) {
                lost.add(number, LostKind::Comment);
            }
            continue;
        }
        let outcome = commands::run(&current, line);
        current = outcome.doc;
        let before = errors.len();
        errors.extend(
            outcome
                .messages
                .into_iter()
                .filter(|m| m.level == Level::Error)
                .map(|m| format!("line {number}: {}", m.text)),
        );
        if errors.len() > before {
            lost.add(number, LostKind::Error);
        } else if is_output_only(line) {
            lost.add(number, LostKind::Output);
        }
    }

    let extra = errors.len().saturating_sub(MAX_ERRORS);
    errors.truncate(MAX_ERRORS);
    if extra > 0 {
        errors.push(format!("… and {extra} more errors."));
    }
    let mut messages: Vec<Message> =
        errors.into_iter().map(|text| Message { level: Level::Error, text }).collect();
    messages.extend(lost.warning().map(|text| Message { level: Level::Info, text }));
    Outcome { doc: current, messages, value: true }
}

/// `show …` and `help` print something but leave nothing in the document, so a saved
/// file doesn't have them.
fn is_output_only(line: &str) -> bool {
    let name = line.split_whitespace().next().unwrap_or("").to_lowercase();
    name == "show" || name == "help"
}

/// Why saving won't write a line of an opened file back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LostKind {
    Comment,
    /// `show` or `help`: output only, nothing in the document.
    Output,
    Error,
}

impl LostKind {
    fn plural(self) -> &'static str {
        match self {
            LostKind::Comment => "comments",
            LostKind::Output => "show and help lines",
            LostKind::Error => "lines with errors",
        }
    }
}

/// The lines of an opened file that saving won't write back, and their kinds.
#[derive(Debug, Default)]
struct Lost {
    lines: Vec<usize>,
    kinds: BTreeSet<LostKind>,
}

impl Lost {
    /// Line numbers listed in the warning; past this, the rest are counted.
    const MAX_LISTED: usize = 10;

    fn add(&mut self, line: usize, kind: LostKind) {
        self.lines.push(line);
        self.kinds.insert(kind);
    }

    /// "Saving rewrites this file from the scene, so its comments and show and help lines
    /// won't be kept (lines 1, 4)."
    fn warning(&self) -> Option<String> {
        let kinds: Vec<&str> = self.kinds.iter().map(|k| k.plural()).collect();
        let (last, first) = kinds.split_last()?; // nothing lost: no warning
        let kinds =
            if first.is_empty() { last.to_string() } else { format!("{} and {last}", first.join(", ")) };
        let mut listed: Vec<String> =
            self.lines.iter().take(Lost::MAX_LISTED).map(usize::to_string).collect();
        if self.lines.len() > Lost::MAX_LISTED {
            listed.push(format!("… {} lines in all", self.lines.len()));
        }
        let which = if self.lines.len() == 1 { "line" } else { "lines" };
        Some(format!(
            "Saving rewrites this file from the scene, so its {kinds} won't be kept ({which} {}).",
            listed.join(", ")
        ))
    }
}

/// `# The Calcutorium, format 3` → 3. Any other line → `None` (hand-written files may
/// leave the header out).
fn format_of(line: &str) -> Option<u32> {
    line.trim().strip_prefix(HEADER_PREFIX)?.trim().parse().ok()
}
