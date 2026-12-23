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
//!
//! The braces are the same language as a formula's conditions (C2c′, C2 decision 11): a
//! group with `≠` or `defined` (`{x ≠ 0}`, `{tan(x) defined}`) rules out points, a *hole*:
//! m is +∞ where one fails, so it's outside, but holes make no region of their own (no
//! outline, no ∫: `has_region`). `≤` and `≥` read as `<=` and `>=`.

use std::collections::BTreeSet;

use crate::cas::calculus::diff;
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, MAX_DEPTH, depth, free_vars};
use crate::numeric::compile::{Compiled, compile};
use crate::work_out::parse_with;

/// The most `{…}` groups one line can have.
pub const MAX_RESTRICTIONS: usize = 8;
/// The most comparisons in all of them (a chain `a < b < c` is two).
pub const MAX_COMPARISONS: usize = 32;

const USAGE: &str =
    "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}, or rules out points: {x ≠ 0}";
const BRACES: &str = "a restriction is written in braces: {x > 0}";

/// A region, as the comparisons that make it: each one g ≤ 0. Empty: everywhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Restriction {
    /// As written: `{0 <= x <= 1}{y > 0}`.
    text: String,
    /// Each comparison as g, meaning g ≤ 0.
    conditions: Vec<Expr>,
    /// The groups that rule out points (`{x ≠ 0}`): outside wherever one fails.
    holes: Vec<Condition>,
}

/// A restriction ready to evaluate over some variables.
#[derive(Debug, Clone)]
pub struct CompiledRestriction {
    parts: Vec<Compiled>,
    /// One expression for all the holes: 0 where every one holds, NaN elsewhere.
    holes: Option<Compiled>,
}

impl Restriction {
    /// As written, braces and all (empty for no restriction).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Each comparison as g, meaning g ≤ 0.
    #[must_use]
    pub fn conditions(&self) -> &[Expr] {
        &self.conditions
    }

    /// The groups that rule out points (`{x ≠ 0}`).
    #[must_use]
    pub fn holes(&self) -> &[Condition] {
        &self.holes
    }

    /// No restriction at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.conditions.is_empty() && self.holes.is_empty()
    }

    /// Whether it has comparisons, so a region with an outline and an integral (holes
    /// alone rule out points, which bound nothing).
    #[must_use]
    pub fn has_region(&self) -> bool {
        !self.conditions.is_empty()
    }

    /// The interval its comparisons put on `var` alone, if they bound it on both sides: each
    /// comparison in `var` only and linear in it (`{lo <= x <= hi}` is `lo - x ≤ 0` and
    /// `x - hi ≤ 0`; `{a - 4 <= x}` with `a` defined) bounds one side, the tightest each
    /// side wins. Other comparisons are left out (a disk bounds x too, but not as written).
    /// `None` without both sides, or if they leave nothing (lo ≥ hi). What a search over a
    /// restricted plot covers (R3d5: critical points and extrema search their guards).
    #[must_use]
    pub fn interval_of(&self, var: &str) -> Option<(f64, f64)> {
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        for g in &self.conditions {
            let vars = free_vars(g);
            if vars.len() != 1 || !vars.contains(var) {
                continue;
            }
            // linear: g's slope in var is a number s ≠ 0, and g = s·(var − root)
            let Ok(slope) = diff(g, var) else { continue };
            if !free_vars(&slope).is_empty() {
                continue;
            }
            let (Ok(slope), Ok(g)) = (compile(&slope, &[]), compile(g, &[var])) else { continue };
            let (s, at_zero) = (slope.eval(&[]), g.eval(&[0.0]));
            let root = -at_zero / s;
            if !(root.is_finite() && s != 0.0) {
                continue;
            }
            if s > 0.0 {
                hi = hi.min(root); // var ≤ root
            } else {
                lo = lo.max(root); // var ≥ root
            }
        }
        (lo.is_finite() && hi.is_finite() && lo < hi).then_some((lo, hi))
    }

    /// The variables it uses, in order.
    pub fn uses(&self) -> Vec<String> {
        let mut names: BTreeSet<String> = self.conditions.iter().flat_map(free_vars).collect();
        names.extend(self.holes_expr().iter().flat_map(free_vars));
        names.into_iter().collect()
    }

    /// 0 under every hole condition (`None` without any).
    fn holes_expr(&self) -> Option<Expr> {
        (!self.holes.is_empty()).then(|| Expr::Guarded(Box::new(Expr::int(0)), self.holes.clone()))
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
        let holes = self.holes_expr().map(|e| compile(&e, vars)).transpose()?;
        Ok(CompiledRestriction { parts, holes })
    }
}

impl CompiledRestriction {
    /// m at `point`: the largest g, so the point is inside exactly when m ≤ 0. Where some
    /// g isn't a number the point is outside (+∞); with no comparisons, everywhere is
    /// inside (−∞).
    #[must_use]
    pub fn m(&self, point: &[f64]) -> f64 {
        if self.holes.as_ref().is_some_and(|h| h.eval(point).is_nan()) {
            return f64::INFINITY; // a ruled-out point
        }
        self.parts
            .iter()
            .map(|g| g.eval(point))
            .fold(f64::NEG_INFINITY, |m, g| if g.is_nan() { f64::INFINITY } else { m.max(g) })
    }

    /// Whether `point` is inside.
    #[must_use]
    pub fn contains(&self, point: &[f64]) -> bool {
        self.m(point) <= 0.0
    }

    /// How many comparisons it has.
    #[must_use]
    pub fn count(&self) -> usize {
        self.parts.len()
    }

    /// Comparison `i` at `point`, as g (inside it when g ≤ 0; NaN as +∞, outside).
    #[must_use]
    pub fn g(&self, i: usize, point: &[f64]) -> f64 {
        let g = self.parts[i].eval(point);
        if g.is_nan() { f64::INFINITY } else { g }
    }
}

/// `text` without the `{…}` groups at its end, and those groups (`None` if it has none).
/// Only groups outside any parentheses, with nothing after them, count: a condition inside
/// a formula (`sin(x {x ≠ 0})`) is the formula's. An unclosed `{` at the end counts too,
/// so `parse_restrictions` can say how to write one.
#[must_use]
pub fn split_restrictions(text: &str) -> (&str, Option<&str>) {
    let (mut parens, mut braces) = (0usize, 0usize);
    let mut start: Option<usize> = None;
    for (i, ch) in text.char_indices() {
        match ch {
            '(' => parens += 1,
            ')' => parens = parens.saturating_sub(1),
            '{' if parens == 0 => {
                if braces == 0 && start.is_none() && !has_colon(&text[i..]) {
                    start = Some(i);
                }
                braces += 1;
            }
            '}' if parens == 0 => braces = braces.saturating_sub(1),
            // anything outside the groups after them: they weren't at the end
            c if parens == 0 && braces == 0 && !c.is_whitespace() => start = None,
            _ => {}
        }
    }
    match start {
        Some(i) => (text[..i].trim_end(), Some(text[i..].trim())),
        None => (text, None),
    }
}

/// Whether the braces group `text` starts with has a colon directly inside it: a piecewise
/// function's pieces (`{x < 0: -x, x}`, 7d), which no condition has, so that's a value in
/// the formula, not restrictions.
fn has_colon(text: &str) -> bool {
    let mut depth = 0usize;
    for ch in text.chars() {
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return false;
            }
        } else if ch == ':' && depth == 1 {
            return true;
        }
    }
    false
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
    let (mut conditions, mut holes) = (Vec::new(), Vec::new());
    for group in groups {
        // `{n in Z}` too (C4c): a whole number, read as a formula's condition is
        let whole = group.contains('∈') || group.trim_end().ends_with('Z') || group.trim_end().ends_with('ℤ');
        if group.contains('≠') || group.contains("!=") || group.trim_end().ends_with("defined") || whole {
            holes.push(hole(group, defs)?);
            continue;
        }
        let group = group.replace('≤', "<=").replace('≥', ">=");
        let (sides, ops) = chain(&group)?;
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
    Ok(Restriction { text: text.to_string(), conditions, holes })
}

/// A group that rules out points, `{x ≠ 0}` or `{tan(x) defined}`, read the way a
/// formula's condition is (the formula parser reads `0 {…}`).
fn hole(group: &str, defs: &Definitions) -> Result<Condition> {
    match parse_with(&format!("0 {{{group}}}"), defs)? {
        Expr::Guarded(_, mut conditions) if conditions.len() == 1 => Ok(conditions.remove(0)),
        Expr::Guarded(..)
        | Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. } => Err(MathError::new(USAGE)),
    }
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
