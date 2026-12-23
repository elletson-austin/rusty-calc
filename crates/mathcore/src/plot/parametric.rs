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

use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::definitions::set::Definitions;
pub use crate::lang::components::split_tuple;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::{Compiled, compile};
use crate::plot::axis::{Axis, Point};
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

/// A named surface's name (R3g, `S(u, v) = (…, …, …)`), alone or with its range (`S for u
/// from 0 to pi`), read as the surface it names: its components with its two parameters
/// renamed u and v (whatever its definition calls them, and whatever u and v are defined
/// as elsewhere), its text kept as written. `None` if `text` doesn't name one.
pub fn parse_named_surface(text: &str, defs: &Definitions) -> Option<Result<ParametricSurface>> {
    let text = text.trim();
    let (name, rest) = text.split_once(' ').unwrap_or((text, ""));
    let (params, parts) = defs.surface(name)?;
    let renamed: BTreeMap<String, Expr> =
        params.iter().cloned().zip(SURFACE_PARAMETERS.map(Expr::var)).collect();
    let surface = || -> Result<ParametricSurface> {
        let mut components = Vec::with_capacity(3);
        let mut compiled = Vec::with_capacity(3);
        for part in &parts {
            let component = substitute_all(part, &renamed)?;
            compiled.push(compile(&component, &SURFACE_PARAMETERS)?);
            components.push(component);
        }
        let (u_range, v_range) = surface_ranges(rest.trim(), defs)?;
        Ok(ParametricSurface { text: text.to_string(), components, u_range, v_range, compiled })
    };
    Some(surface())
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

/// A parametric surface (R3f, decision 6): `(cos(u)*sin(v), sin(u)*sin(v), cos(v))`, a
/// point of ℝ³ for each (u, v) of its square, u and v each from 0 to 2π unless `for u from
/// a to b, v from c to d` says otherwise (either alone keeps the other's default).
#[derive(Debug, Clone, PartialEq)]
pub struct ParametricSurface {
    /// What the user typed.
    pub text: String,
    /// x(u, v), y(u, v), z(u, v).
    pub components: Vec<Expr>,
    pub u_range: (f64, f64),
    pub v_range: (f64, f64),
    compiled: Vec<Compiled>,
}

impl ParametricSurface {
    /// The point at (u, v). NaN where it's undefined.
    #[must_use]
    pub fn point(&self, u: f64, v: f64) -> Point {
        let mut point = [0.0; 3];
        for (coordinate, component) in point.iter_mut().zip(&self.compiled) {
            *coordinate = component.eval(&[u, v]);
        }
        point
    }

    /// How many nodes one point visits (all components together).
    pub fn cost_per_point(&self) -> f64 {
        self.compiled.iter().map(Compiled::cost).sum()
    }
}

/// A list read as what it draws: a curve in t (or a point, with no t), or a surface in u
/// and v (R3f).
#[derive(Debug, Clone, PartialEq)]
pub enum Tuple {
    Curve(Parametric),
    Surface(ParametricSurface),
}

/// The names of a parametric surface's parameters, in the order its points take them.
const SURFACE_PARAMETERS: [&str; 2] = ["u", "v"];

/// Reads a list (`is_parametric`), inlining `defs`: a surface when its components use u or
/// v, or its range names them (`for u from …`); else a curve or a point
/// (`parse_parametric_with`).
pub fn parse_tuple_with(text: &str, defs: &Definitions) -> Result<Tuple> {
    let text = text.trim();
    let Some((parts, rest)) = split_tuple(text) else {
        return parse_parametric_with(text, defs).map(Tuple::Curve);
    };
    let ranged_in_uv = ["for u ", "for v "].iter().any(|start| rest.starts_with(start));
    let uses_uv = parts.iter().any(|part| {
        parse_with(part, defs)
            .is_ok_and(|e| free_vars(&e).iter().any(|v| SURFACE_PARAMETERS.contains(&v.as_str())))
    });
    if !(ranged_in_uv || uses_uv) {
        return parse_parametric_with(text, defs).map(Tuple::Curve);
    }
    if parts.len() != 3 {
        return Err(MathError::new(format!(
            "A parametric surface in u and v has 3 components (x, y and z), not {}",
            parts.len()
        )));
    }
    let mut components = Vec::with_capacity(3);
    let mut compiled = Vec::with_capacity(3);
    for (part, axis) in parts.iter().zip(Axis::ALL) {
        let in_component = |e: MathError| MathError::new(format!("In the {axis} component: {e}"));
        let expr = parse_with(part, defs).map_err(in_component)?;
        let others: Vec<String> =
            free_vars(&expr).into_iter().filter(|v| !SURFACE_PARAMETERS.contains(&v.as_str())).collect();
        if !others.is_empty() {
            return Err(MathError::new(format!(
                "A parametric surface's variables are u and v; the {axis} component uses {}",
                others.join(", ")
            )));
        }
        compiled.push(compile(&expr, &SURFACE_PARAMETERS).map_err(in_component)?);
        components.push(expr);
    }
    let (u_range, v_range) = surface_ranges(rest, defs)?;
    Ok(Tuple::Surface(ParametricSurface { text: text.to_string(), components, u_range, v_range, compiled }))
}

/// A list's range written as guards, for the display: `for t from 0 to 6*pi` →
/// `{0 <= t <= 6*pi}`, `for u from 0 to 1, v from 0 to pi` → `{0 <= u <= 1}{0 <= v <= pi}`,
/// so it's set as math (`0 ≤ t ≤ 6π`) and not a product f·o·r. `None` if it isn't one.
#[must_use]
pub fn range_as_guards(rest: &str) -> Option<String> {
    let after_for = rest.strip_prefix("for ")?;
    let mut guards = String::new();
    for piece in after_for.split(',').map(str::trim) {
        let var = piece.split_whitespace().next()?;
        let (lo, hi) = range_texts_in(&format!("for {piece}"), var, "").ok()??;
        guards.push_str(&format!("{{{lo} <= {var} <= {hi}}}"));
    }
    Some(guards)
}

/// `""` (both from 0 to 2π) or `for u from a to b, v from c to d`, either part alone.
fn surface_ranges(rest: &str, defs: &Definitions) -> Result<((f64, f64), (f64, f64))> {
    let usage = || MathError::new("Write the ranges as: for u from 0 to 2*pi, v from 0 to pi");
    let mut ranges = [None, None];
    if !rest.is_empty() {
        let after_for = rest.strip_prefix("for ").ok_or_else(usage)?;
        let pieces: Vec<&str> = after_for.split(',').map(str::trim).collect();
        if pieces.len() > 2 {
            return Err(usage());
        }
        for piece in pieces {
            let var = piece.split_whitespace().next().ok_or_else(usage)?;
            let Some(i) = SURFACE_PARAMETERS.iter().position(|p| *p == var) else {
                return Err(MathError::new(format!(
                    "A parametric surface's variables are u and v, not '{var}'"
                )));
            };
            if ranges[i].is_some() {
                return Err(MathError::new(format!("{var}'s range is written twice")));
            }
            let whose = "A parametric surface's";
            let (lo, hi) = range_texts_in(&format!("for {piece}"), var, whose)?.ok_or_else(usage)?;
            let what = format!("{var}'s range");
            let (lo, hi) = (number_in(&lo, defs, &what)?, number_in(&hi, defs, &what)?);
            if lo >= hi {
                return Err(MathError::new(format!("{var} has to go from a smaller number to a larger one")));
            }
            ranges[i] = Some((lo, hi));
        }
    }
    let default = (bound(DEFAULT_T_RANGE.0, defs)?, bound(DEFAULT_T_RANGE.1, defs)?);
    Ok((ranges[0].unwrap_or(default), ranges[1].unwrap_or(default)))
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
