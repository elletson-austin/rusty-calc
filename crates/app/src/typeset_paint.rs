//! The one place a `typeset::Layout` is measured and painted with egui: the display column
//! and the 2D legend's formulas both come through here (docs/design/display.md,
//! view-2d.md decision 3).
//!
//! `typeset` is pure and knows no font: it asks `Metrics` how big a character is. This module
//! answers from the bundled fonts' own tables (`ttf-parser`) and draws what comes back, one
//! glyph at a time at its baseline, with rules as rectangles and strokes as lines.
//!
//! Two typefaces: [`Typeface::math`] (STIX Two Math; italic letters are its mathematical
//! italic code points) and [`Typeface::mono`] (JetBrains Mono and its italic: the legend).
//! Symbols the mono font lacks (Σ ∫ √ ‖) fall back to STIX in both layout and drawing, the
//! same way egui falls back.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Stroke};
use ttf_parser::Face;
use typeset::{Face as Shape, GlyphSize, Item, Layout, Math, Metrics};

use crate::fonts;

/// Which font a formula is set in.
#[derive(Debug, Clone)]
pub struct Typeface {
    upright: FontFamily,
    italic: FontFamily,
    /// Whether italic letters are the math italic alphabet of the font (STIX has no italic
    /// face of its own; the mono font has).
    math_italic: bool,
    metrics: Metrics,
}

impl Typeface {
    /// STIX Two Math: the display column.
    pub fn math() -> Typeface {
        Typeface {
            upright: fonts::math_family(),
            italic: fonts::math_family(),
            math_italic: true,
            metrics: Metrics { glyph: stix_glyph },
        }
    }

    /// JetBrains Mono, with its italic for variables: the legend.
    pub fn mono() -> Typeface {
        Typeface {
            upright: FontFamily::Monospace,
            italic: fonts::mono_italic_family(),
            math_italic: false,
            metrics: Metrics { glyph: mono_glyph },
        }
    }

    /// `math` laid out at `size` points in this typeface.
    pub fn layout(&self, math: &Math, size: f32) -> Layout {
        typeset::layout(math, size, &self.metrics)
    }

    /// `math` laid out at `size` points, or smaller (down to `min_size`) so that it fits in
    /// `width`; when even that is too wide it stays as wide as it is (the caller clips).
    pub fn layout_within(&self, math: &Math, size: f32, min_size: f32, width: f32) -> Layout {
        let laid = self.layout(math, size);
        if laid.width <= width || laid.width <= 0.0 {
            return laid;
        }
        let smaller = (size * width / laid.width).max(min_size).min(size);
        self.layout(math, smaller)
    }

    fn family(&self, shape: Shape) -> FontFamily {
        match shape {
            Shape::Italic => self.italic.clone(),
            Shape::Upright => self.upright.clone(),
        }
    }

    /// The character to draw for `ch` in `shape`.
    fn drawn(&self, ch: char, shape: Shape) -> char {
        match shape {
            Shape::Italic if self.math_italic => math_italic(ch),
            Shape::Italic | Shape::Upright => ch,
        }
    }

    /// Paints `layout` with its top-left corner at `origin`.
    pub fn paint(&self, painter: &egui::Painter, origin: Pos2, layout: &Layout, color: Color32) {
        for item in &layout.items {
            match *item {
                Item::Glyph(g) => {
                    let font = FontId::new(g.size, self.family(g.face));
                    let galley = painter.layout_no_wrap(self.drawn(g.ch, g.face).to_string(), font, color);
                    // the galley's first glyph says where its baseline is, from the row's top
                    let baseline = galley.rows.first().map_or(0.0, |row| {
                        row.pos.y + row.glyphs.first().map_or(row.row.size.y, |glyph| glyph.pos.y)
                    });
                    painter.galley(Pos2::new(origin.x + g.x, origin.y + g.y - baseline), galley, color);
                }
                Item::Rule(r) => {
                    let rect = Rect::from_min_size(
                        Pos2::new(origin.x + r.x, origin.y + r.y),
                        egui::vec2(r.width, r.height),
                    );
                    painter.rect_filled(rect, 0.0, color);
                }
                Item::Stroke(s) => {
                    let at = |(x, y): (f32, f32)| Pos2::new(origin.x + x, origin.y + y);
                    painter.line_segment([at(s.from), at(s.to)], Stroke::new(s.thickness, color));
                }
            }
        }
    }
}

/// The mathematical italic code point for a letter (STIX Two Math draws these as italic).
/// Everything else is as it is.
fn math_italic(ch: char) -> char {
    let shifted = |base: u32, first: char| char::from_u32(base + (ch as u32 - first as u32));
    let italic = match ch {
        'h' => Some('ℎ'),
        'A'..='Z' => shifted(0x1D434, 'A'),
        'a'..='z' => shifted(0x1D44E, 'a'),
        'α'..='ω' => shifted(0x1D6FC, 'α'),
        _other => None,
    };
    italic.unwrap_or(ch)
}

/// The fonts' tables, read once from the bundled bytes.
struct Faces {
    stix: Face<'static>,
    mono: Face<'static>,
    mono_italic: Face<'static>,
}

fn faces() -> &'static Faces {
    static FACES: OnceLock<Faces> = OnceLock::new();
    FACES.get_or_init(|| {
        let parse = |bytes: &'static [u8], name: &str| {
            Face::parse(bytes, 0).unwrap_or_else(|e| panic!("the bundled font {name} must parse: {e}"))
        };
        Faces {
            stix: parse(fonts::STIX_MATH, "STIX Two Math"),
            mono: parse(fonts::JETBRAINS_REGULAR, "JetBrains Mono"),
            mono_italic: parse(fonts::JETBRAINS_ITALIC, "JetBrains Mono Italic"),
        }
    })
}

/// What a character without a glyph (a space, a missing one) measures.
const NO_GLYPH: GlyphSize = GlyphSize { advance: 0.5, ascent: 0.0, descent: 0.0 };

/// `ch`'s size in `face`, in ems; `None` when the font has no glyph for it.
fn size_in(face: &Face<'static>, ch: char) -> Option<GlyphSize> {
    let id = face.glyph_index(ch)?;
    let em = f32::from(face.units_per_em());
    let advance = f32::from(face.glyph_hor_advance(id).unwrap_or(0)) / em;
    let (ascent, descent) = face
        .glyph_bounding_box(id)
        .map_or((0.0, 0.0), |b| (f32::from(b.y_max.max(0)) / em, f32::from(b.y_min.min(0)).abs() / em));
    Some(GlyphSize { advance, ascent, descent })
}

fn stix_glyph(ch: char, shape: Shape) -> GlyphSize {
    let ch = match shape {
        Shape::Italic => math_italic(ch),
        Shape::Upright => ch,
    };
    size_in(&faces().stix, ch).unwrap_or(NO_GLYPH)
}

fn mono_glyph(ch: char, shape: Shape) -> GlyphSize {
    let faces = faces();
    let primary = match shape {
        Shape::Italic => &faces.mono_italic,
        Shape::Upright => &faces.mono,
    };
    size_in(primary, ch).or_else(|| size_in(&faces.stix, ch)).unwrap_or(NO_GLYPH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_become_the_math_italic_alphabet() {
        assert_eq!(math_italic('x'), '𝑥');
        assert_eq!(math_italic('A'), '𝐴');
        assert_eq!(math_italic('h'), 'ℎ');
        assert_eq!(math_italic('θ'), '𝜃');
        assert_eq!(math_italic('2'), '2');
        assert_eq!(math_italic('+'), '+');
    }

    #[test]
    fn the_bundled_fonts_have_the_glyphs_the_display_uses() {
        for ch in "x∇Σ∫√‖→ˆ()[]{}|−·×".chars() {
            let size = stix_glyph(ch, Shape::Upright);
            assert!(size.advance > 0.0, "{ch} has no advance in STIX Two Math");
        }
        for ch in ['𝑥', '𝜃', 'ℎ'] {
            assert!(size_in(&faces().stix, ch).is_some(), "{ch} is missing from STIX Two Math");
        }
        // the mono font is 0.6 em a character; a symbol it lacks measures in STIX
        assert!((mono_glyph('x', Shape::Upright).advance - 0.6).abs() < 0.01);
        assert!(mono_glyph('Σ', Shape::Upright).advance > 0.0);
    }
}
