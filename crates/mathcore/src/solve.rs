//! `solve(x^2 = 2, x)` read and solved (C4, docs/design/cas/c4-solving.md): the text of the
//! call split into the equation and its unknown, each side worked out like `show`'s
//! expression (definitions inlined), then `cas::solve`. A command's printed answer, not an
//! `Expr` (decision 2).

use crate::cas::calculus::expand_calculus;
use crate::cas::solve::{Solutions, solve_equation};
use crate::definitions::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::parametric::split_tuple;
use crate::work_out::{parse, parse_with};

const USAGE: &str = "solve takes an equation and its unknown: solve(x^2 = 2, x)";

/// Solves the call `text`, `solve(<equation>, <unknown>)`, inlining `defs`. An equation
/// without `=` means `= 0`.
pub fn solve_with(text: &str, defs: &Definitions) -> Result<Solutions> {
    let text = text.trim();
    let args = text
        .strip_prefix("solve")
        .and_then(split_tuple)
        .filter(|(_, rest)| rest.is_empty())
        .map(|(args, _)| args)
        .ok_or_else(|| MathError::new(USAGE))?;
    let (equation, unknown) = match args.as_slice() {
        [equation, unknown] => (equation.trim(), unknown.trim()),
        [equation] => {
            return Err(MathError::new(format!(
                "solve needs its unknown named: solve({}, x)",
                equation.trim()
            )));
        }
        _ => return Err(MathError::new(USAGE)),
    };
    if parse(unknown).ok() != Some(Expr::var(unknown)) {
        return Err(MathError::new(format!("solve's unknown must be a variable name, not '{unknown}'")));
    }
    if defs.order().iter().any(|name| name == unknown) {
        return Err(MathError::new(format!("{unknown} is defined, so it can't be the unknown")));
    }
    let (lhs, rhs) = sides(equation)?;
    let side = |s: &str| parse_with(s, defs).and_then(|e| expand_calculus(&e));
    solve_equation(&side(lhs)?, &side(rhs)?, unknown)
}

/// `lhs = rhs` split at its one `=` (not part of `<=`, `>=` or `!=`); `rhs` is "0" when
/// there's none.
fn sides(equation: &str) -> Result<(&str, &str)> {
    let bytes = equation.as_bytes();
    let equals: Vec<usize> = equation
        .char_indices()
        .filter(|&(i, c)| c == '=' && !(i > 0 && matches!(bytes[i - 1], b'<' | b'>' | b'!')))
        .map(|(i, _)| i)
        .collect();
    match equals.as_slice() {
        [] => Ok((equation, "0")),
        [i] => Ok((&equation[..*i], &equation[i + 1..])),
        _ => Err(MathError::new("An equation can have at most one '='")),
    }
}
