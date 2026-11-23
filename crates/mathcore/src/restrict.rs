//! Restrictions, Desmos-style: `{0 <= x <= 1}{x^2 <= y <= x}` at the end of a drawing line
//! keeps a plot to a region (M6d).
//!
//! ```text
//! split_restrictions(line)      the `{…}` groups at its end, split off the rest
//! parse_restrictions(groups)    each group a chain of <, <=, >, >=; several mean "and"
//!   → Restriction               every comparison as g ≤ 0 (`a <= b` is a − b ≤ 0)
//!   .compile(vars) → m          m = the largest g: the region is m ≤ 0
//! ```
//!
//! One function m for the whole region means its outline is m's zero contour, and a
//! point is inside exactly when every comparison holds (a property test checks it). `<`
//! and `<=` mean the same here: a drawing can't tell them apart.

use std::collections::BTreeSet;

use crate::compile::{Compiled, compile};
use crate::definitions::Definitions;
use crate::error::{MathError, Result};
use crate::expr::{BinOp, Expr, MAX_DEPTH, depth, free_vars};
use crate::parser::parse_with;

/// The most `{…}` groups one line can have.
pub const MAX_RESTRICTIONS: usize = 8;
/// The most comparisons in all of them (a chain `a < b < c` is two).
pub const MAX_COMPARISONS: usize = 32;

const USAGE: &str = "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}";
const BRACES: &str = "a restriction is written in braces: {x > 0}";

/// A region, as the comparisons that make it: each one g ≤ 0. Empty: everywhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Restriction {
    /// As written: `{0 <= x <= 1}{y > 0}`.
    text: String,
    /// Each comparison as g, meaning g ≤ 0.
    conditions: Vec<Expr>,
}

/// A restriction ready to evaluate over some variables.
#[derive(Debug, Clone)]
pub struct CompiledRestriction {
    parts: Vec<Compiled>,
}

impl Restriction {
    /// As written, braces and all (empty for no restriction).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Each comparison as g, meaning g ≤ 0.
    pub fn conditions(&self) -> &[Expr] {
        &self.conditions
    }

    pub fn is_empty(&self) -> bool {
        self.conditions.is_empty()
    }

    /// The variables it uses, in order.
    pub fn uses(&self) -> Vec<String> {
        let names: BTreeSet<String> = self.conditions.iter().flat_map(free_vars).collect();
        names.into_iter().collect()
    }

    /// Ready to evaluate at points given in `vars` order (a plot's inputs, and its output
    /// when the restriction uses it). Fails if it uses a variable that isn't in `vars`.
    pub fn compile(&self, vars: &[&str]) -> Result<CompiledRestriction> {
        if let Some(other) = self.uses().into_iter().find(|v| !vars.contains(&v.as_str())) {
            return Err(MathError::new(format!(
                "the restriction uses {other}, which this plot doesn't have"
            )));
        }
        let parts = self.conditions.iter().map(|g| compile(g, vars)).collect::<Result<Vec<_>>>()?;
        Ok(CompiledRestriction { parts })
    }
}

impl CompiledRestriction {
    /// m at `point`: the largest g, so the point is inside exactly when m ≤ 0. Where some
    /// g isn't a number the point is outside (+∞); with no comparisons, everywhere is
    /// inside (−∞).
    pub fn m(&self, point: &[f64]) -> f64 {
        self.parts
            .iter()
            .map(|g| g.eval(point))
            .fold(f64::NEG_INFINITY, |m, g| if g.is_nan() { f64::INFINITY } else { m.max(g) })
    }

    /// Whether `point` is inside.
    pub fn contains(&self, point: &[f64]) -> bool {
        self.m(point) <= 0.0
    }

    /// How many comparisons it has.
    pub fn count(&self) -> usize {
        self.parts.len()
    }

    /// Comparison `i` at `point`, as g (inside it when g ≤ 0; NaN as +∞, outside).
    pub fn g(&self, i: usize, point: &[f64]) -> f64 {
        let g = self.parts[i].eval(point);
        if g.is_nan() { f64::INFINITY } else { g }
    }
}

/// `text` without the `{…}` groups at its end, and those groups (`None` if it has none).
/// Braces mean nothing else in the language, so they start at its first `{`.
pub fn split_restrictions(text: &str) -> (&str, Option<&str>) {
    match text.find('{') {
        Some(i) => (text[..i].trim_end(), Some(text[i..].trim())),
        None => (text, None),
    }
}

/// Reads `{…}{…}` (the groups `split_restrictions` gives) against `defs`, so defined
/// constants can be used and a slider moves the region.
pub fn parse_restrictions(text: &str, defs: &Definitions) -> Result<Restriction> {
    let text = text.trim();
    let mut groups = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let inner = rest.strip_prefix('{').ok_or_else(|| MathError::new(BRACES))?;
        let (group, after) = inner.split_once('}').ok_or_else(|| MathError::new(BRACES))?;
        groups.push(group);
        rest = after.trim_start();
        if groups.len() > MAX_RESTRICTIONS {
            return Err(MathError::new(format!("at most {MAX_RESTRICTIONS} restrictions")));
        }
    }
    let mut conditions = Vec::new();
    for group in groups {
        let (sides, ops) = chain(group)?;
        let sides = sides.iter().map(|s| parse_with(s, defs)).collect::<Result<Vec<Expr>>>()?;
        for (pair, less) in sides.windows(2).zip(ops) {
            let (a, b) = (pair[0].clone(), pair[1].clone());
            // a < b is a − b < 0; a > b is b − a < 0
            let g = if less { sub(a, b) } else { sub(b, a) };
            if depth(&g) > MAX_DEPTH {
                return Err(MathError::new(format!(
                    "The restriction is nested too deeply (more than {MAX_DEPTH} levels)"
                )));
            }
            conditions.push(g);
            if conditions.len() > MAX_COMPARISONS {
                return Err(MathError::new(format!("at most {MAX_COMPARISONS} comparisons")));
            }
        }
    }
    Ok(Restriction { text: text.to_string(), conditions })
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Bin(BinOp::Sub, Box::new(a), Box::new(b))
}

/// A chain `a <= b < c` → its sides (`a`, `b`, `c`) and, between each two, whether the
/// comparison is "less" (`<`, `<=`) or "greater" (`>`, `>=`).
fn chain(group: &str) -> Result<(Vec<&str>, Vec<bool>)> {
    let usage = || MathError::new(USAGE);
    let (mut sides, mut ops) = (Vec::new(), Vec::new());
    let mut start = 0;
    let bytes = group.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'<' | b'>' => {
                sides.push(&group[start..i]);
                ops.push(bytes[i] == b'<');
                i += if bytes.get(i + 1) == Some(&b'=') { 2 } else { 1 };
                start = i;
            }
            b'=' => return Err(usage()),
            _ => i += 1,
        }
    }
    sides.push(&group[start..]);
    if ops.is_empty() {
        return Err(usage());
    }
    Ok((sides, ops))
}
