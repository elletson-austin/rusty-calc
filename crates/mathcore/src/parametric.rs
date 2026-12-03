//! Parametric curves: `"(cos(t), sin(t), t/4) for t from 0 to 2*pi"` → a point for each t.
//!
//! ```text
//! (x(t), y(t))          z = 0
//! (x(t), y(t), z(t))
//! … for t from a to b   optional; t goes from 0 to 2π without it
//! ```
//!
//! The parameter is always `t`, which can't be defined, so no definition can shadow it.
//! The bounds are expressions with no variables (`2*pi`, or a defined constant).

use crate::definitions::Definitions;
use crate::equation::Axis;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::{Compiled, compile};
use crate::sampling::Point;
use crate::work_out::parse_with;

/// t's range when none is given. Most coursework curves (circles, helices, cycloids)
/// repeat every 2π. Written as text, the one home of the default: it's read like a range
/// that was typed, and `meaning` compares it exactly.
pub const DEFAULT_T_RANGE: (&str, &str) = ("0", "2*pi");

#[derive(Debug, Clone, PartialEq)]
pub struct Parametric {
    /// What the user typed.
    pub text: String,
    /// x(t), y(t), and z(t) if there are three.
    pub components: Vec<Expr>,
    pub t_range: (f64, f64),
    /// Whether a range was written (`for t from …`).
    ranged: bool,
    compiled: Vec<Compiled>,
}

impl Parametric {
    /// A list with no `t` in it and no range is a point, not a curve: `(1, 2, 3)`, `(a, b)`
    /// (z = 0 when there are two). Its coordinates, if so.
    #[must_use]
    pub fn fixed_point(&self) -> Option<[f64; 3]> {
        let uses_t = self.components.iter().any(|c| free_vars(c).contains("t"));
        (!uses_t && !self.ranged).then(|| self.point(0.0))
    }

    /// The point at `t` (z = 0 for a two-component curve). NaN where it's undefined.
    #[must_use]
    pub fn point(&self, t: f64) -> Point {
        let mut point = [0.0; 3];
        for (coordinate, component) in point.iter_mut().zip(&self.compiled) {
            *coordinate = component.eval(&[t]);
        }
        point
    }

    /// How many nodes one point visits (all components together).
    pub fn cost_per_point(&self) -> f64 {
        self.compiled.iter().map(Compiled::cost).sum()
    }

    /// Whether the curve's `axis` coordinate is 0 for every t: it's missing (z of a
    /// two-component curve) or works out to the number 0. Such a curve lies flat in the
    /// plane of the other two axes.
    #[must_use]
    pub fn is_flat_along(&self, axis: Axis) -> bool {
        self.components
            .get(axis.index())
            .is_none_or(|c| crate::cas::simplify::simplify(c).expr == Expr::int(0))
    }
}

/// Whether `text` is written as a parametric curve: a parenthesized list with a comma
/// at its top level, like `(cos(t), sin(t))`. `(x + 1)*2` and `max(x, 1)` aren't.
#[must_use]
pub fn is_parametric(text: &str) -> bool {
    split_tuple(text).is_some_and(|(parts, _)| parts.len() > 1)
}

/// Reads a parametric curve, inlining `defs` (see `parse_with`).
pub fn parse_parametric_with(text: &str, defs: &Definitions) -> Result<Parametric> {
    let text = text.trim();
    let Some((parts, rest)) = split_tuple(text) else {
        return Err(MathError::new("A parametric curve is written (x(t), y(t)) or (x(t), y(t), z(t))"));
    };
    if !(2..=3).contains(&parts.len()) {
        return Err(MathError::new(format!(
            "A parametric curve has 2 or 3 components (x, y, and maybe z), not {}",
            parts.len()
        )));
    }

    let mut components = Vec::with_capacity(parts.len());
    let mut compiled = Vec::with_capacity(parts.len());
    for (part, axis) in parts.iter().zip(Axis::ALL) {
        let in_component = |e: MathError| MathError::new(format!("In the {axis} component: {e}"));
        let expr = parse_with(part, defs).map_err(in_component)?;
        let others: Vec<String> = free_vars(&expr).into_iter().filter(|v| v != "t").collect();
        if !others.is_empty() {
            return Err(MathError::new(format!(
                "A parametric curve's only variable is t; the {axis} component uses {}",
                others.join(", ")
            )));
        }
        compiled.push(compile(&expr, &["t"]).map_err(in_component)?);
        components.push(expr);
    }

    let t_range = parse_range(rest, defs)?;
    let ranged = !rest.is_empty();
    Ok(Parametric { text: text.to_string(), components, t_range, ranged, compiled })
}

/// `(a, b, c) rest` → (["a", "b", "c"], "rest"), splitting only at commas outside
/// any inner parentheses. `None` if `text` doesn't start with a closed `(`.
#[must_use]
pub fn split_tuple(text: &str) -> Option<(Vec<&str>, &str)> {
    let text = text.trim();
    if !text.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    let mut parts = Vec::new();
    let mut start = 1;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ',' if depth == 1 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    parts.push(&text[start..i]);
                    return Some((parts, text[i + 1..].trim()));
                }
            }
            _ => {}
        }
    }
    None // never closed
}

/// `""` (the default range) or `for t from <a> to <b>`.
fn parse_range(rest: &str, defs: &Definitions) -> Result<(f64, f64)> {
    let (lo, hi) = match range_texts(rest)? {
        Some((lo, hi)) => (bound(&lo, defs)?, bound(&hi, defs)?),
        None => (bound(DEFAULT_T_RANGE.0, defs)?, bound(DEFAULT_T_RANGE.1, defs)?),
    };
    if lo >= hi {
        return Err(MathError::new("t has to go from a smaller number to a larger one"));
    }
    Ok((lo, hi))
}

/// `""` → `None` (the default range); `for t from <a> to <b>` → the texts of a and b.
pub(crate) fn range_texts(rest: &str) -> Result<Option<(String, String)>> {
    range_texts_in(rest, "t", "A parametric curve's")
}

/// `for <var> from <a> to <b>` → the texts of a and b (`None` for `""`), where `var` is
/// the only variable allowed; `whose` starts the message when another is written ("A
/// parametric curve's variable is t, not 's'"). Shared with ODE solutions (Step 5b).
pub(crate) fn range_texts_in(rest: &str, var: &str, whose: &str) -> Result<Option<(String, String)>> {
    if rest.is_empty() {
        return Ok(None);
    }
    let usage = || MathError::new(format!("Write the range as: for {var} from 0 to 2*pi"));
    let words: Vec<&str> = rest.split_whitespace().collect();
    let (head, bounds) = words.split_at_checked(3).ok_or_else(usage)?;
    let is = |word: &str, expected: &str| word.eq_ignore_ascii_case(expected);
    if !(is(head[0], "for") && is(head[2], "from")) {
        return Err(usage());
    }
    if head[1] != var {
        return Err(MathError::new(format!("{whose} variable is {var}, not '{}'", head[1])));
    }
    let Some(to) = bounds.iter().position(|w| is(w, "to")) else {
        return Err(usage());
    };
    let (lo, hi) = (&bounds[..to], &bounds[to + 1..]);
    // a second "to" would read as t·o
    if lo.is_empty() || hi.is_empty() || hi.iter().any(|w| is(w, "to")) {
        return Err(usage());
    }
    Ok(Some((lo.join(" "), hi.join(" "))))
}

/// One end of t's range: an expression with no variables, worked out to a finite number.
fn bound(text: &str, defs: &Definitions) -> Result<f64> {
    number_in(text, defs, "t's range")
}

/// A number written as an expression with no variables (`2*pi`, a defined constant),
/// worked out to a finite number; `what` names it in messages ("t's range has to be
/// numbers"). Shared with ODE solutions' starting points and steps (Step 5b).
pub(crate) fn number_in(text: &str, defs: &Definitions, what: &str) -> Result<f64> {
    let in_range = |e: MathError| MathError::new(format!("In {what}: {e}"));
    let expr = parse_with(text, defs).map_err(in_range)?;
    let vars = free_vars(&expr);
    if !vars.is_empty() {
        let vars: Vec<String> = vars.into_iter().collect();
        return Err(MathError::new(format!("{what} has to be numbers, not {}", vars.join(", "))));
    }
    let value = compile(&expr, &[]).map_err(in_range)?.eval(&[]);
    if !value.is_finite() {
        return Err(MathError::new(format!("{what} has to be finite numbers, not '{text}'")));
    }
    Ok(value)
}
