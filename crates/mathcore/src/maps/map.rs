//! The map row, `name -> formula {conditions}` (docs/design/maps.md): a rule, and how long
//! applying it again and again goes on.
//!
//! ```text
//! x -> cos(x)                           ℝ → ℝ
//! x -> r*x*(1 - x) {0 <= x <= 1}
//! z -> z^2 + c {|z| <= 2}               ℂ → ℂ: c a complex number, or a grid in ℂ
//! ```
//!
//! The name belongs to the row, whatever else it means outside; other names are definitions,
//! inlined as everywhere. A grid's name (`c = grid(…)`) stays in the rule: it is the point
//! the run is made for. The braces are a formula's conditions, so `<` is strict.

use std::collections::BTreeSet;

use crate::definitions::parse::parse_definition;
use crate::definitions::set::{Constants, Definitions};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, Constant, Expr, Func, children, free_vars};
use crate::lang::greek::spell_greek;
use crate::numeric::compile::{Compiled, CompiledComplex, compile, compile_complex, is_complex_modulus};
use crate::numeric::complex::Complex;
use crate::numeric::lanes::Program;
use crate::plot::restrict::split_restrictions;
use crate::work_out::parse_body;

const USAGE: &str = "a map is written x -> f(x), with conditions in braces after it if it can stop";

/// What a row says when it names two sets of points.
pub(crate) const WHICH_POINTS: &str = "which points go together? a map's row takes one grid";

/// The rule and its condition over complex numbers. The inputs are the variable, then the
/// grid's point if there is one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ComplexRule {
    pub(crate) rule: CompiledComplex,
    /// A number (0) where the braces hold, undefined elsewhere. `None` without braces.
    pub(crate) condition: Option<CompiledComplex>,
}

impl ComplexRule {
    /// Whether the braces hold at these inputs.
    pub(crate) fn holds(&self, inputs: &[Complex]) -> bool {
        self.condition.as_ref().is_none_or(|c| !c.eval(inputs).re.is_nan())
    }

    /// The next value; `None` where it isn't a finite number.
    pub(crate) fn next(&self, inputs: &[Complex]) -> Option<Complex> {
        Some(self.rule.eval(inputs)).filter(|z| z.re.is_finite() && z.im.is_finite())
    }

    pub(crate) fn cost(&self) -> f64 {
        self.rule.cost() + self.condition.as_ref().map_or(0.0, CompiledComplex::cost)
    }
}

/// The rule over real numbers. The inputs are the variable, then the grid's point if there is
/// one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RealRule {
    pub(crate) rule: Compiled,
    pub(crate) condition: Option<Compiled>,
}

impl RealRule {
    /// Whether the braces hold at these inputs.
    pub(crate) fn holds(&self, inputs: &[f64]) -> bool {
        self.holds_in(inputs, &mut Vec::new())
    }

    /// `holds`, in the caller's working space (`Compiled::eval_in`).
    pub(crate) fn holds_in(&self, inputs: &[f64], slots: &mut Vec<f64>) -> bool {
        self.condition.as_ref().is_none_or(|c| !c.eval_in(inputs, slots).is_nan())
    }

    /// The next value; `None` where it isn't a finite number.
    pub(crate) fn next(&self, inputs: &[f64]) -> Option<f64> {
        self.next_in(inputs, &mut Vec::new())
    }

    /// `next`, in the caller's working space.
    pub(crate) fn next_in(&self, inputs: &[f64], slots: &mut Vec<f64>) -> Option<f64> {
        Some(self.rule.eval_in(inputs, slots)).filter(|y| y.is_finite())
    }

    /// The rule as a list of operations, for many points at once: only without braces, and
    /// only where the rule takes the same road at every point (`lanes.rs`).
    pub(crate) fn program(&self) -> Option<Program> {
        self.condition.is_none().then(|| Program::new(&self.rule)).flatten()
    }

    pub(crate) fn cost(&self) -> f64 {
        self.rule.cost() + self.condition.as_ref().map_or(0.0, Compiled::cost)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Code {
    Real(RealRule),
    Complex(ComplexRule),
}

/// A map row, ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    text: String,
    var: String,
    body: Expr,
    /// The braces' conditions; `None` without braces.
    conditions: Option<Vec<Condition>>,
    /// The grid the row names, if it names one.
    points: Option<String>,
    code: Code,
}

impl Map {
    /// The row as typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The variable before `->`.
    #[must_use]
    pub fn var(&self) -> &str {
        &self.var
    }

    /// The rule, with definitions inlined.
    #[must_use]
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// Whether the rule's numbers are complex: it has `i` (a complex constant is written
    /// out), or names points in ℂ.
    #[must_use]
    pub fn is_complex(&self) -> bool {
        match &self.code {
            Code::Real(_) => false,
            Code::Complex(_) => true,
        }
    }

    /// The grid the row names.
    #[must_use]
    pub fn points(&self) -> Option<&str> {
        self.points.as_deref()
    }

    #[must_use]
    pub fn has_condition(&self) -> bool {
        self.conditions.is_some()
    }

    pub(crate) fn conditions(&self) -> &[Condition] {
        self.conditions.as_deref().unwrap_or_default()
    }

    pub(crate) fn code(&self) -> &Code {
        &self.code
    }

    /// Whether the braces hold at `x`, for a real map without a grid (false for any other).
    #[must_use]
    pub fn holds(&self, x: f64) -> bool {
        match &self.code {
            Code::Real(rule) if self.points.is_none() => rule.holds(&[x]),
            Code::Real(_) | Code::Complex(_) => false,
        }
    }

    /// f(x) for a real map without a grid; `None` where it isn't a finite number (a division
    /// by 0, a number too big), and for any other map.
    #[must_use]
    pub fn next(&self, x: f64) -> Option<f64> {
        match &self.code {
            Code::Real(rule) if self.points.is_none() => rule.next(&[x]),
            Code::Real(_) | Code::Complex(_) => None,
        }
    }

    /// How many nodes one step visits, the braces included.
    #[must_use]
    pub fn cost(&self) -> f64 {
        match &self.code {
            Code::Real(rule) => rule.cost(),
            Code::Complex(rule) => rule.cost(),
        }
    }
}

/// Whether `text` is written as a map. `->` means nothing else.
#[must_use]
pub fn is_map(text: &str) -> bool {
    text.contains("->")
}

/// Reads `name -> formula {conditions}`, inlining `defs`. Errors have no position.
pub fn parse_map_with(text: &str, defs: &Definitions) -> Result<Map> {
    read(text, defs).map_err(|e| MathError::new(e.message))
}

/// `name`, `formula` and `{conditions}` of a row.
pub(crate) fn split_map(text: &str) -> Result<(String, &str, Option<&str>)> {
    let (name, rest) = text.trim().split_once("->").ok_or_else(|| MathError::new(USAGE))?;
    let var = spell_greek(name.trim());
    if var.is_empty() {
        return Err(MathError::new(USAGE));
    }
    let (rule, braces) = split_restrictions(rest.trim());
    Ok((var, rule, braces))
}

/// The rule and the braces' conditions, read with `params` as variables.
pub(crate) fn read_parts(
    rule: &str,
    braces: Option<&str>,
    defs: &Definitions,
    params: &[String],
    constants: Constants,
) -> Result<(Expr, Option<Vec<Condition>>)> {
    let body = parse_body(rule, defs, params, constants)?;
    let conditions = braces
        .map(|braces| {
            let guarded = parse_body(&format!("0 {braces}"), defs, params, constants)?;
            let conditions = if let Expr::Guarded(_, conditions) = guarded { conditions } else { Vec::new() };
            Ok::<_, MathError>(conditions)
        })
        .transpose()?;
    Ok((body, conditions))
}

/// Every name free in the rule and its conditions.
pub(crate) fn names_in(body: &Expr, conditions: &[Condition]) -> BTreeSet<String> {
    let mut names = free_vars(body);
    if !conditions.is_empty() {
        names.extend(free_vars(&Expr::guarded(Expr::int(0), conditions.to_vec())));
    }
    names
}

/// Whether `expr` has `i` in it, other than in the modulus of a constant.
pub(crate) fn has_i(expr: &Expr) -> bool {
    if is_complex_modulus(expr) {
        return false;
    }
    *expr == Expr::Const(Constant::I) || children(expr).into_iter().any(has_i)
}

fn condition_has_i(conditions: &[Condition]) -> bool {
    !conditions.is_empty() && has_i(&Expr::guarded(Expr::int(0), conditions.to_vec()))
}

/// Whether `expr` can be a complex number when the names in `vars` can: a modulus can't.
fn can_be_complex(expr: &Expr, vars: &[&str]) -> bool {
    if let Expr::Var(v) = expr {
        return vars.iter().any(|name| v == *name);
    }
    !matches!(expr, Expr::Call(Func::Abs, _))
        && (*expr == Expr::Const(Constant::I) || children(expr).into_iter().any(|c| can_be_complex(c, vars)))
}

/// ℂ has no order: refuses `<` and its like between what can be complex.
pub(crate) fn check_order(conditions: &[Condition], vars: &[&str]) -> Result<()> {
    let ordered = conditions.iter().any(|condition| match condition {
        Condition::Compare { sides, .. } => sides.iter().any(|side| can_be_complex(side, vars)),
        Condition::NonZero(_) | Condition::Defined(_) | Condition::Integer(_) | Condition::NotInteger(_) => {
            false
        }
    });
    if ordered {
        let var = vars.first().copied().unwrap_or("z");
        return Err(MathError::new(format!("ℂ has no order: use |{var}|")));
    }
    Ok(())
}

/// The rule compiled over complex numbers, with these inputs.
pub(crate) fn compile_rule(
    body: &Expr,
    conditions: Option<&[Condition]>,
    inputs: &[&str],
) -> Result<ComplexRule> {
    let condition = conditions
        .map(|conditions| compile_complex(&Expr::guarded(Expr::int(0), conditions.to_vec()), inputs))
        .transpose()?;
    Ok(ComplexRule { rule: compile_complex(body, inputs)?, condition })
}

/// The rule compiled over real numbers, with these inputs.
pub(crate) fn compile_real(
    body: &Expr,
    conditions: Option<&[Condition]>,
    inputs: &[&str],
) -> Result<RealRule> {
    let condition = conditions
        .map(|conditions| compile(&Expr::guarded(Expr::int(0), conditions.to_vec()), inputs))
        .transpose()?;
    Ok(RealRule { rule: compile(body, inputs)?, condition })
}

fn read(text: &str, defs: &Definitions) -> Result<Map> {
    let text = text.trim();
    let (var, rule, braces) = split_map(text)?;
    if var.contains(',') {
        return Err(MathError::new("a map has one variable: x -> f(x)"));
    }
    // the rules for a parameter's name: letters, and not a built-in one
    let _ = parse_definition(&format!("maps({var}) = 0"))?;
    if rule.trim().is_empty() {
        return Err(MathError::new(USAGE));
    }
    // every grid may stand in the rule; which ones do is read off the result
    let mut params = vec![var.clone()];
    params.extend(
        defs.constant_names().iter().filter(|name| **name != var && defs.grid(name).is_some()).cloned(),
    );
    let (body, conditions) = read_parts(rule, braces, defs, &params, Constants::Values)?;
    let names = names_in(&body, conditions.as_deref().unwrap_or_default());
    let mut grids = params[1..].iter().filter(|name| names.contains(*name));
    let points = grids.next().cloned();
    if grids.next().is_some() {
        return Err(MathError::new(WHICH_POINTS));
    }
    let complex = has_i(&body)
        || condition_has_i(conditions.as_deref().unwrap_or_default())
        || points.as_ref().and_then(|p| defs.grid(p)).is_some_and(|g| g.is_complex());
    let mut inputs = vec![var.as_str()];
    inputs.extend(points.as_deref());
    let code = if complex {
        check_order(conditions.as_deref().unwrap_or_default(), &inputs)?;
        Code::Complex(compile_rule(&body, conditions.as_deref(), &inputs)?)
    } else {
        Code::Real(compile_real(&body, conditions.as_deref(), &inputs)?)
    };
    Ok(Map { text: text.to_string(), var, body, conditions, points, code })
}
