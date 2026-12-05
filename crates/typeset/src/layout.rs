//! `Math` + a font size + glyph metrics → positioned glyphs and rules, in points.
//!
//! Coordinates: x grows right from the left edge of the display, y grows down from its top
//! (`Layout::ascent` is the baseline's y). A glyph's `y` is its baseline; a rule's is its top.
//! Nothing here knows a font: `Metrics` says how big each character is, in ems.

use crate::math::{AccentKind, Atom, AtomKind, BigOpKind, Fence, MAX_ATOMS, MAX_MATH_DEPTH, Math};

/// Which face a glyph is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Italic,
    Upright,
}

/// How big one character is, in ems (multiply by the font size for points).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphSize {
    pub advance: f32,
    /// Above the baseline.
    pub ascent: f32,
    /// Below the baseline.
    pub descent: f32,
}

/// What layout needs to know of the font: one function from a character and a face to its
/// size. The app fills it from the bundled font; tests use `Metrics::FIXED`.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub glyph: fn(char, Face) -> GlyphSize,
}

impl Metrics {
    /// Every character half an em wide, 0.7 em above the baseline and 0.2 below: for tests.
    pub const FIXED: Metrics =
        Metrics { glyph: |_, _| GlyphSize { advance: 0.5, ascent: 0.7, descent: 0.2 } };
}

/// One character, drawn at `size` points with its baseline at `y` and its left edge at `x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub face: Face,
    pub size: f32,
    pub x: f32,
    pub y: f32,
}

/// A filled rectangle: a fraction bar, the top of a radical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A straight stroke of some thickness: the slanted parts of a radical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub thickness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item {
    Glyph(Glyph),
    Rule(Rule),
    Stroke(Stroke),
}

/// A display, laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    /// From the top to the baseline.
    pub ascent: f32,
    /// From the baseline to the bottom.
    pub descent: f32,
    pub items: Vec<Item>,
}

impl Layout {
    #[must_use]
    pub fn height(&self) -> f32 {
        self.ascent + self.descent
    }
}

/// `math` set at `size` points. A display past the caps (see `Math::capped`) is laid out as
/// "too big to show".
#[must_use]
pub fn layout(math: &Math, size: f32, metrics: &Metrics) -> Layout {
    let size = if size.is_finite() && size > 0.0 { size } else { 1.0 };
    let too_big = Math::atom(AtomKind::Upright, "too big to show");
    let math = if math.depth_up_to(MAX_MATH_DEPTH) > MAX_MATH_DEPTH || math.atom_count() > MAX_ATOMS {
        &too_big
    } else {
        math
    };
    let laid = Laid { metrics, root: size }.place(math, size);
    let ascent = laid.ascent;
    let items = laid.items.into_iter().map(|item| shifted(item, 0.0, ascent)).collect();
    Layout { width: laid.width, ascent, descent: laid.descent, items }
}

/// A piece of the display: its size and its items, relative to its left edge and baseline.
struct Boxed {
    width: f32,
    ascent: f32,
    descent: f32,
    items: Vec<Item>,
}

impl Boxed {
    fn empty() -> Boxed {
        Boxed { width: 0.0, ascent: 0.0, descent: 0.0, items: Vec::new() }
    }

    /// Puts `other` into this one with its origin (left, baseline) at (`x`, `y`), y down.
    fn put(&mut self, other: Boxed, x: f32, y: f32) {
        self.ascent = self.ascent.max(other.ascent - y);
        self.descent = self.descent.max(other.descent + y);
        self.width = self.width.max(x + other.width);
        self.items.extend(other.items.into_iter().map(|item| shifted(item, x, y)));
    }
}

fn shifted(item: Item, dx: f32, dy: f32) -> Item {
    match item {
        Item::Glyph(g) => Item::Glyph(Glyph { x: g.x + dx, y: g.y + dy, ..g }),
        Item::Rule(r) => Item::Rule(Rule { x: r.x + dx, y: r.y + dy, ..r }),
        Item::Stroke(s) => {
            Item::Stroke(Stroke { from: (s.from.0 + dx, s.from.1 + dy), to: (s.to.0 + dx, s.to.1 + dy), ..s })
        }
    }
}

/// Em fractions, as TeX sets them.
const AXIS: f32 = 0.25;
const RULE: f32 = 0.05;
const SCRIPT: f32 = 0.7;
const MIN_SCALE: f32 = 0.45;
const OPERATOR_SPACE: f32 = 0.22;
const RELATION_SPACE: f32 = 0.28;
const COMMA_SPACE: f32 = 0.17;
const THIN_SPACE: f32 = 0.17;

struct Laid<'a> {
    metrics: &'a Metrics,
    /// The size the whole display was asked for: scripts never shrink below a fraction of it.
    root: f32,
}

impl Laid<'_> {
    fn size_of(&self, ch: char, face: Face) -> GlyphSize {
        (self.metrics.glyph)(ch, face)
    }

    fn script_size(&self, size: f32) -> f32 {
        (size * SCRIPT).max(self.root * MIN_SCALE)
    }

    fn place(&self, math: &Math, size: f32) -> Boxed {
        match math {
            Math::Row(parts) => self.row(parts, size),
            Math::Atom(atom) => self.atom(atom, size),
            Math::Space => Boxed { width: THIN_SPACE * size, ..Boxed::empty() },
            Math::Frac(top, bottom) => self.fraction(top, bottom, size),
            Math::Script { base, sup, sub } => {
                let base = self.place(base, size);
                self.scripts(base, sup.as_deref(), sub.as_deref(), size)
            }
            Math::Root { index, radicand } => self.root(index.as_deref(), radicand, size),
            Math::BigOp { kind, lower, upper } => self.big_operator(*kind, lower, upper, size),
            Math::Cases(pieces) => self.cases(pieces, size),
            Math::Matrix(rows) => self.matrix(rows, size, ('(', ')')),
            Math::Grid(rows) => self.matrix(rows, size, ('[', ']')),
            Math::Accent(kind, body) => self.accent(*kind, body, size),
            Math::Fenced(fence, body) => self.fenced(*fence, body, size),
            Math::TooBig => {
                self.atom(&Atom { kind: AtomKind::Upright, text: "too big to show".to_string() }, size)
            }
        }
    }

    fn row(&self, parts: &[Math], size: f32) -> Boxed {
        let mut row = Boxed::empty();
        let mut x = 0.0;
        for part in parts {
            let part = self.place(part, size);
            let width = part.width;
            row.put(part, x, 0.0);
            x += width;
        }
        row.width = x;
        row
    }

    fn atom(&self, atom: &Atom, size: f32) -> Boxed {
        let face = match atom.kind {
            AtomKind::Ident => Face::Italic,
            AtomKind::Upright
            | AtomKind::Number
            | AtomKind::Operator
            | AtomKind::Relation
            | AtomKind::Punct
            | AtomKind::Symbol => Face::Upright,
        };
        let (before, after) = match atom.kind {
            AtomKind::Operator => (OPERATOR_SPACE, OPERATOR_SPACE),
            AtomKind::Relation => (RELATION_SPACE, RELATION_SPACE),
            AtomKind::Punct => (0.0, COMMA_SPACE),
            AtomKind::Ident | AtomKind::Upright | AtomKind::Number | AtomKind::Symbol => (0.0, 0.0),
        };
        let mut boxed = Boxed::empty();
        let mut x = before * size;
        for ch in atom.text.chars() {
            let g = self.size_of(ch, face);
            boxed.items.push(Item::Glyph(Glyph { ch, face, size, x, y: 0.0 }));
            boxed.ascent = boxed.ascent.max(g.ascent * size);
            boxed.descent = boxed.descent.max(g.descent * size);
            x += g.advance * size;
        }
        boxed.width = x + after * size;
        boxed
    }

    /// One character stretched to `height` points, centered on the math axis.
    fn stretched(&self, ch: char, height: f32, size: f32) -> Boxed {
        let g = self.size_of(ch, Face::Upright);
        let natural = (g.ascent + g.descent).max(f32::EPSILON);
        let scale = (height / (natural * size)).clamp(1.0, 8.0);
        let big = size * scale;
        let (ascent, descent) = (g.ascent * big, g.descent * big);
        // the glyph's box centered on the axis: baseline at axis + (ascent - descent) / 2 below it
        let baseline = -AXIS * size + (ascent - descent) / 2.0;
        Boxed {
            width: g.advance * big,
            ascent: ascent - baseline,
            descent: descent + baseline,
            items: vec![Item::Glyph(Glyph { ch, face: Face::Upright, size: big, x: 0.0, y: baseline })],
        }
    }

    fn fraction(&self, top: &Math, bottom: &Math, size: f32) -> Boxed {
        let (top, bottom) = (self.place(top, size), self.place(bottom, size));
        let pad = 0.1 * size;
        let width = top.width.max(bottom.width) + 2.0 * pad;
        let thickness = RULE * size;
        let gap = 0.12 * size;
        let bar_top = -AXIS * size - thickness / 2.0;
        let (top_x, bottom_x) = ((width - top.width) / 2.0, (width - bottom.width) / 2.0);
        let top_baseline = bar_top - gap - top.descent;
        let bottom_baseline = bar_top + thickness + gap + bottom.ascent;
        let mut out = Boxed::empty();
        out.put(top, top_x, top_baseline);
        out.put(bottom, bottom_x, bottom_baseline);
        out.items.push(Item::Rule(Rule { x: 0.0, y: bar_top, width, height: thickness }));
        out.ascent = out.ascent.max(-bar_top);
        out.descent = out.descent.max(bar_top + thickness);
        out.width = width;
        out
    }

    /// `base` with a superscript and/or subscript after it.
    fn scripts(&self, base: Boxed, sup: Option<&Math>, sub: Option<&Math>, size: f32) -> Boxed {
        let small = self.script_size(size);
        let sup = sup.map(|m| self.place(m, small));
        let sub = sub.map(|m| self.place(m, small));
        let mut up = (0.4 * size).max(base.ascent - 0.3 * size);
        let mut down = (0.2 * size).max(base.descent + 0.1 * size);
        if let (Some(sup), Some(sub)) = (&sup, &sub) {
            // the superscript's bottom stays a gap above the subscript's top
            let room = (up - sup.descent) - (sub.ascent - down);
            let want = 0.1 * size;
            if room < want {
                down += want - room;
            }
        }
        if let Some(sup) = &sup {
            up = up.max(sup.descent + 0.05 * size);
        }
        let x = base.width;
        let mut out = base;
        let mut right = x;
        if let Some(sup) = sup {
            right = right.max(x + sup.width);
            out.put(sup, x, -up);
        }
        if let Some(sub) = sub {
            right = right.max(x + sub.width);
            out.put(sub, x, down);
        }
        out.width = right;
        out
    }

    fn root(&self, index: Option<&Math>, radicand: &Math, size: f32) -> Boxed {
        let inner = self.place(radicand, size);
        let thickness = RULE * size;
        let gap = 0.12 * size;
        let sign = 0.6 * size;
        let top = -(inner.ascent + gap + thickness);
        let bottom = inner.descent;
        let mid = (top + bottom) / 2.0;
        let index = index.map(|m| self.place(m, self.script_size(size) * 0.8));
        let left = index.as_ref().map_or(0.0, |i| (i.width - 0.4 * sign).max(0.0));
        let mut out = Boxed::empty();
        out.items.push(Item::Stroke(Stroke {
            from: (left, mid),
            to: (left + 0.35 * sign, bottom),
            thickness,
        }));
        out.items.push(Item::Stroke(Stroke {
            from: (left + 0.35 * sign, bottom),
            to: (left + sign, top),
            thickness,
        }));
        let bar_x = left + sign;
        let width = inner.width + 0.1 * size;
        out.items.push(Item::Rule(Rule { x: bar_x, y: top, width, height: thickness }));
        out.ascent = -top;
        out.descent = bottom;
        out.width = bar_x + width;
        out.put(inner, bar_x + 0.05 * size, 0.0);
        if let Some(index) = index {
            let baseline = mid - 0.1 * size - index.descent;
            out.put(index, 0.0, baseline);
        }
        out
    }

    fn big_operator(&self, kind: BigOpKind, lower: &Math, upper: &Math, size: f32) -> Boxed {
        let scale = match kind {
            BigOpKind::Sum | BigOpKind::Product => 1.4,
            BigOpKind::Integral => 1.7,
        };
        let g = self.size_of(kind.symbol(), Face::Upright);
        let big = size * scale;
        let (ascent, descent) = (g.ascent * big, g.descent * big);
        let baseline = -AXIS * size + (ascent - descent) / 2.0;
        let glyph = Boxed {
            width: g.advance * big,
            ascent: ascent - baseline,
            descent: descent + baseline,
            items: vec![Item::Glyph(Glyph {
                ch: kind.symbol(),
                face: Face::Upright,
                size: big,
                x: 0.0,
                y: baseline,
            })],
        };
        let none = |m: &Math| matches!(m, Math::Row(parts) if parts.is_empty());
        if none(lower) && none(upper) {
            return glyph;
        }
        let small = self.script_size(size);
        match kind {
            BigOpKind::Integral => {
                let (up, low) = (Some(upper).filter(|m| !none(m)), Some(lower).filter(|m| !none(m)));
                let mut out = self.scripts(glyph, up, low, size);
                out.width += 0.05 * size;
                out
            }
            BigOpKind::Sum | BigOpKind::Product => {
                let (upper, lower) = (self.place(upper, small), self.place(lower, small));
                let width = glyph.width.max(upper.width).max(lower.width);
                let gap = 0.1 * size;
                let (top, bottom) = (-glyph.ascent - gap - upper.descent, glyph.descent + gap + lower.ascent);
                let glyph_width = glyph.width;
                let mut out = Boxed::empty();
                out.put(glyph, (width - glyph_width) / 2.0, 0.0);
                let (ux, lx) = ((width - upper.width) / 2.0, (width - lower.width) / 2.0);
                out.put(upper, ux, top);
                out.put(lower, lx, bottom);
                out.width = width + 0.05 * size;
                out
            }
        }
    }

    /// The vertical center of a stack of rows lies on the axis: moves `out` so it does.
    fn centered_on_axis(out: &mut Boxed, size: f32) {
        let shift = -AXIS * size - (out.descent - out.ascent) / 2.0;
        for item in std::mem::take(&mut out.items) {
            out.items.push(shifted(item, 0.0, shift));
        }
        out.ascent -= shift;
        out.descent += shift;
    }

    /// Cells in rows and columns: `columns[c]` is the cells of column c, left-aligned or
    /// centered; the result is centered on the axis.
    fn grid(&self, cells: Vec<Vec<Boxed>>, size: f32, gap: f32, center: bool) -> Boxed {
        let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0f32; columns];
        let mut heights = Vec::new();
        for row in &cells {
            let (mut up, mut down) = (0.0f32, 0.0f32);
            for (c, cell) in row.iter().enumerate() {
                widths[c] = widths[c].max(cell.width);
                up = up.max(cell.ascent);
                down = down.max(cell.descent);
            }
            heights.push((up, down));
        }
        let mut out = Boxed::empty();
        let mut y = 0.0;
        let row_gap = 0.25 * size;
        for (row, (up, down)) in cells.into_iter().zip(heights) {
            y += up;
            let mut x = 0.0;
            for (c, cell) in row.into_iter().enumerate() {
                let offset = if center { (widths[c] - cell.width) / 2.0 } else { 0.0 };
                out.put(cell, x + offset, y);
                x += widths[c] + gap;
            }
            y += down + row_gap;
        }
        out.width = (widths.iter().sum::<f32>() + gap * columns.saturating_sub(1) as f32).max(0.0);
        // `put` tracked ascent/descent about the first row's baseline: all rows lie below it
        Laid::centered_on_axis(&mut out, size);
        out
    }

    fn cases(&self, pieces: &[(Math, Math)], size: f32) -> Boxed {
        let cells = pieces.iter().map(|(v, c)| vec![self.place(v, size), self.place(c, size)]).collect();
        let body = self.grid(cells, size, 1.0 * size, false);
        self.with_fences(Some('{'), None, body, size)
    }

    fn matrix(&self, rows: &[Vec<Math>], size: f32, fences: (char, char)) -> Boxed {
        let cells = rows.iter().map(|row| row.iter().map(|m| self.place(m, size)).collect()).collect();
        let body = self.grid(cells, size, 0.8 * size, true);
        self.with_fences(Some(fences.0), Some(fences.1), body, size)
    }

    fn fenced(&self, fence: Fence, body: &Math, size: f32) -> Boxed {
        let (open, close) = fence.chars();
        let body = self.place(body, size);
        self.with_fences(Some(open), Some(close), body, size)
    }

    /// `body` between brackets as tall as it is.
    fn with_fences(&self, open: Option<char>, close: Option<char>, body: Boxed, size: f32) -> Boxed {
        let half = (body.ascent - AXIS * size).max(body.descent + AXIS * size);
        let height = (2.0 * half + 0.1 * size).max(0.0);
        let pad = 0.05 * size;
        let mut out = Boxed::empty();
        let mut x = 0.0;
        if let Some(ch) = open {
            let left = self.stretched(ch, height, size);
            let w = left.width;
            out.put(left, x, 0.0);
            x += w + pad;
        }
        let w = body.width;
        out.put(body, x, 0.0);
        x += w;
        if let Some(ch) = close {
            x += pad;
            let right = self.stretched(ch, height, size);
            let w = right.width;
            out.put(right, x, 0.0);
            x += w;
        }
        out.width = x;
        out
    }

    fn accent(&self, kind: AccentKind, body: &Math, size: f32) -> Boxed {
        let body = self.place(body, size);
        let (ch, scale) = match kind {
            AccentKind::Arrow => ('→', 0.6),
            AccentKind::Hat => ('\u{02C6}', 0.9),
        };
        let small = size * scale;
        let g = self.size_of(ch, Face::Upright);
        let mark_width = g.advance * small;
        let gap = 0.03 * size;
        let baseline = -(body.ascent + gap) - g.descent * small;
        let mark = Boxed {
            width: mark_width,
            ascent: g.ascent * small,
            descent: g.descent * small,
            items: vec![Item::Glyph(Glyph { ch, face: Face::Upright, size: small, x: 0.0, y: 0.0 })],
        };
        let width = body.width.max(mark_width);
        let mut out = Boxed::empty();
        let mark_x = (width - mark_width) / 2.0;
        let body_x = (width - body.width) / 2.0;
        out.put(mark, mark_x, baseline);
        out.put(body, body_x, 0.0);
        out.width = width;
        out
    }
}
