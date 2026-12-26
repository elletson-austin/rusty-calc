//! Math as it would be written by hand (front U, docs/design/display.md): a display tree,
//! built from mathcore's `Syntax` (what was written) or `Expr` (a result), and its layout
//! into positioned glyphs and rules. Pure: no font and no GPU; the app gives it glyph sizes
//! (`Metrics`) and paints what comes back.
//!
//! ```text
//! math         Math, the tree: rows, atoms, fractions, scripts, radicals, Σ/∏/∫, cases,
//!              matrices, accents, fences; the caps (depth, atoms) and TooBig
//! from_syntax  Syntax → Math: `sum(1/n^2, n, 1, x)` is Σ with limits, `div(F)` is ∇·F⃗
//! from_expr    Expr → Math, for results
//! layout       Math + size + Metrics → Layout: glyphs, rules and strokes in points
//! ```
//!
//! Which names are vectors comes in as an argument, never looked up.

mod build;
mod calls;
mod from_expr;
mod from_syntax;
mod layout;
mod math;

pub use from_expr::{from_condition, from_expr};
pub use from_syntax::from_syntax;
pub use layout::{Face, Glyph, GlyphSize, Item, Layout, Metrics, Rule, Stroke, layout};
pub use math::{AccentKind, Atom, AtomKind, BigOpKind, Fence, MAX_ATOMS, MAX_MATH_DEPTH, Math};
