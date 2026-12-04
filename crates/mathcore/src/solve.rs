//! `solve(x^2 = 2, x)` read and solved (C4, docs/design/cas/c4-solving.md): the text of the
//! call split into the equation and its unknown, each side worked out like `show`'s
//! expression (definitions inlined), then `cas::solve`. A command's printed answer, not an
//! `Expr` (decision 2). Several equations and unknowns, `solve(x + y = 3, x - y = 1, x,
//! y)`, are a linear system (C4e, `cas::system`).

use std::fmt;

use crate::cas::calculus::expand_calculus;
use crate::cas::solve::{Solutions, solve_equation};
use crate::cas::system::{SystemSolutions, solve_system};
use crate::definitions::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::parametric::split_tuple;
use crate::work_out::{parse, parse_with};

const USAGE: &str = "solve takes an equation and its unknown: solve(x^2 = 2, x), \
                     or equations and their unknowns: solve(x + y = 3, x - y = 1, x, y)";

/// What `solve(…)` answers: one equation's roots, or a system's solutions (C4e).
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Equation(Solutions),
    System(SystemSolutions),
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Equation(solutions) => solutions.fmt(f),
            Answer::System(solutions) => solutions.fmt(f),
        }
    }
}

/// Solves the call `text`, inlining `defs`: `solve(<equation>, <unknown>)`, where an
/// equation without `=` means `= 0`; or a system, `solve(<equation>, …, <unknown>, …)`
/// with more than two arguments, each equation with its `=`, then the unknowns.
pub fn solve_with(text: &str, defs: &Definitions) -> Result<Answer> {
    let text = text.trim();
    let args = text
        .strip_prefix("solve")
        .and_then(split_tuple)
        .filter(|(_, rest)| rest.is_empty())
        .map(|(args, _)| args)
        .ok_or_else(|| MathError::new(USAGE))?;
    let args: Vec<&str> = args.iter().map(|a| a.trim()).collect();
    let side = |s: &str| parse_with(s, defs).and_then(|e| expand_calculus(&e));
    match args.as_slice() {
        [equation, unknown] => {
            let unknown = unknown_name(unknown, defs)?;
            let (lhs, rhs) = sides(equation)?;
            solve_equation(&side(lhs)?, &side(rhs)?, unknown).map(Answer::Equation)
        }
        [equation] => Err(MathError::new(format!("solve needs its unknown named: solve({equation}, x)"))),
        [] => Err(MathError::new(USAGE)),
        args => {
            // the equations, each with its `=`, then the unknowns
            let count = args.iter().take_while(|a| !equals_signs(a).is_empty()).count();
            let (equations, unknowns) = args.split_at(count);
            if equations.is_empty()
                || unknowns.is_empty()
                || unknowns.iter().any(|u| !equals_signs(u).is_empty())
            {
                return Err(MathError::new(
                    "a system is its equations, each with its '=', then its unknowns: \
                     solve(x + y = 3, x - y = 1, x, y)",
                ));
            }
            let mut names: Vec<String> = Vec::with_capacity(unknowns.len());
            for unknown in unknowns {
                let name = unknown_name(unknown, defs)?.to_string();
                if names.contains(&name) {
                    return Err(MathError::new(format!("solve's unknown {name} is named twice")));
                }
                names.push(name);
            }
            let mut sided = Vec::with_capacity(equations.len());
            for equation in equations {
                let (lhs, rhs) = sides(equation)?;
                sided.push((side(lhs)?, side(rhs)?));
            }
            solve_system(&sided, &names).map(Answer::System)
        }
    }
}

/// `unknown`, when it's a variable name that isn't defined.
fn unknown_name<'a>(unknown: &'a str, defs: &Definitions) -> Result<&'a str> {
    if parse(unknown).ok() != Some(Expr::var(unknown)) {
        return Err(MathError::new(format!("solve's unknown must be a variable name, not '{unknown}'")));
    }
    if defs.order().iter().any(|name| name == unknown) {
        return Err(MathError::new(format!("{unknown} is defined, so it can't be the unknown")));
    }
    Ok(unknown)
}

/// `lhs = rhs` split at its one `=`; `rhs` is "0" when there's none.
fn sides(equation: &str) -> Result<(&str, &str)> {
    match equals_signs(equation).as_slice() {
        [] => Ok((equation, "0")),
        [i] => Ok((&equation[..*i], &equation[i + 1..])),
        _ => Err(MathError::new("An equation can have at most one '='")),
    }
}

/// Where `equation`'s `=` signs are, not counting those of `<=`, `>=` or `!=`.
fn equals_signs(equation: &str) -> Vec<usize> {
    let bytes = equation.as_bytes();
    equation
        .char_indices()
        .filter(|&(i, c)| c == '=' && !(i > 0 && matches!(bytes[i - 1], b'<' | b'>' | b'!')))
        .map(|(i, _)| i)
        .collect()
}
