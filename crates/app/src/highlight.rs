//! Syntax coloring, the painting half: `syntax`'s spans → an egui `LayoutJob`. The one
//! table of colors is here.

use eframe::egui::{self, Color32, text::LayoutJob};

use crate::syntax::{Kind, Names, colorize};

/// An error's underline.
pub const UNDERLINE: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);

/// The colors of each kind of text, for the dark theme. `None`: the theme's own text color.
pub fn color(kind: Kind) -> Option<Color32> {
    const BRACKETS: [Color32; 4] = [
        Color32::from_rgb(0xFF, 0xD8, 0x66), // gold
        Color32::from_rgb(0xFF, 0x8F, 0xD0), // pink
        Color32::from_rgb(0x78, 0xDC, 0xE8), // cyan
        Color32::from_rgb(0xA9, 0xDC, 0x76), // green
    ];
    match kind {
        Kind::Plain => None,
        Kind::Number => Some(Color32::from_rgb(0xE8, 0xA1, 0x5A)), // orange
        Kind::Function => Some(Color32::from_rgb(0x6C, 0xB6, 0xFF)), // blue
        Kind::Name => Some(Color32::from_rgb(0x7E, 0xE0, 0xB0)),   // mint
        Kind::Variable => Some(Color32::from_rgb(0xD8, 0xD8, 0xE8)), // near white
        Kind::Keyword => Some(Color32::from_rgb(0xC7, 0x92, 0xEA)), // purple
        Kind::Comment => Some(Color32::from_rgb(0x80, 0x88, 0x90)), // gray
        Kind::Bracket(depth) => Some(BRACKETS[usize::from(depth) % BRACKETS.len()]),
    }
}

/// `text` as one colored line. `indented`: a drawing line (`syntax::colorize`). `error` is
/// the character position of a parse error.
pub fn layout_job(
    text: &str,
    names: &Names,
    indented: bool,
    error: Option<usize>,
    font: &egui::FontId,
    plain: Color32,
    line_height: f32,
) -> LayoutJob {
    let chars: Vec<char> = text.chars().collect();
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    job.wrap.max_rows = 1;
    job.break_on_newline = false;
    job.keep_trailing_whitespace = true;
    for span in colorize(text, names, indented, error) {
        let piece: String = chars[span.range].iter().collect();
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: color(span.kind).unwrap_or(plain),
            underline: if span.underline { egui::Stroke::new(1.5, UNDERLINE) } else { egui::Stroke::NONE },
            line_height: Some(line_height),
            ..Default::default()
        };
        job.append(&piece, 0.0, format);
    }
    job
}
