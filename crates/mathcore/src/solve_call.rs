//! `solve(x^2 = 2, x)` read and solved (C4, docs/design/cas/c4-solving.md): the text of the
//! call split into the equation and its unknown, each side worked out like `show`'s
//! expression (definitions inlined), then `cas::solve`. A command's printed answer, not an
//! `Expr` (decision 2). Several equations and unknowns, `solve(x + y = 3, x - y = 1, x,
//! y)`, are a linear system (C4e, `cas::system`).

use std::fmt;

use crate::cas::calculus::expand_calculus;
use crate::cas::solve::{Solutions, solve_equation};
use crate::cas::system::{SystemSolutions, solve_system};
use crate::cas::words::{Piece, verdict_pieces};
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Var, format_number, free_vars};
use crate::lang::verdict::{CantTell, Coverage, Exactness, Found, Rigour, Verdict};
use crate::numeric::compile::compile;
use crate::numeric::find_roots::find_roots;
use crate::plot::parametric::split_tuple;
use crate::work_out::{parse, parse_with};

const USAGE: &str = "solve takes an equation and its unknown: solve(x^2 = 2, x), \
                     or equations and their unknowns: solve(x + y = 3, x - y = 1, x, y)";

/// What `solve(…)` found (O9a: the value of a found verdict): one equation's roots, a
/// system's solutions (C4e), or an equation's numeric roots in a range, where the exact
/// methods gave up (7c).
#[derive(Debug, Clone, PartialEq)]
pub enum Solved {
    Equation(Solutions),
    System(SystemSolutions),
    Numeric(NumericRoots),
}

/// The real roots of an equation found numerically in `lo ≤ x ≤ hi`: approximate, and only
/// those the search saw (see `numeric/find_roots.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct NumericRoots {
    pub unknown: String,
    pub lo: f64,
    pub hi: f64,
    /// Smallest first.
    pub roots: Vec<f64>,
    /// Whether there were more than `MAX_ROOTS` (the first ones are listed).
    pub truncated: bool,
    /// Whether the equation also holds all along one or more intervals, not listed.
    pub interval: bool,
}

impl fmt::Display for NumericRoots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let x = &self.unknown;
        let range = format!("{} ≤ {x} ≤ {}", six_digits(self.lo), six_digits(self.hi));
        if self.roots.is_empty() {
            return if self.interval {
                write!(f, "can't tell: the roots form an interval in {range}")
            } else {
                write!(f, "no roots found in {range}, approximate")
            };
        }
        let listed: Vec<String> = self.roots.iter().map(|r| format!("{x} ≈ {}", shortened(*r))).collect();
        write!(f, "roots found in {range}, approximate: {}", listed.join(" or "))?;
        if self.truncated {
            write!(f, " (the first {} of more)", self.roots.len())?;
        }
        if self.interval {
            write!(f, "; can't tell: some roots form an interval")?;
        }
        Ok(())
    }
}

/// An end of the searched range to six significant digits, as the point lists print theirs
/// (a view's ends have all of an f64's digits).
fn six_digits(value: f64) -> String {
    format_number(format!("{value:.5e}").parse().unwrap_or(value))
}

/// `value` to ten significant digits, as short as it goes (`0.7390851332`, `-3`, `1e-20`).
fn shortened(value: f64) -> String {
    let rounded: f64 = format!("{value:.9e}").parse().unwrap_or(value);
    // a root that is zero to rounding reads as 0, not −0
    format_number(if rounded == 0.0 { 0.0 } else { rounded })
}

/// The answer's pieces (O9a stage 3, `cas/words.rs`): an equation's or a system's as
/// words and values; numeric roots, "none" and "can't tell" as their words.
#[must_use]
pub fn solved_pieces(answer: &Verdict<Solved>) -> Vec<Piece> {
    verdict_pieces(answer, |solved| match solved {
        Solved::Equation(solutions) => solutions.pieces(),
        Solved::System(solutions) => solutions.pieces(),
        // the numbers are approximate and few: words, with the range it searched
        Solved::Numeric(roots) => vec![Piece::Words(roots.to_string())],
    })
}

impl fmt::Display for Solved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Solved::Equation(solutions) => solutions.fmt(f),
            Solved::System(solutions) => solutions.fmt(f),
            Solved::Numeric(roots) => roots.fmt(f),
        }
    }
}

/// `solve_in` with no view to search when the exact methods give up (and a range written
/// in the call still searched).
pub fn solve_with(text: &str, defs: &Definitions) -> Result<Verdict<Solved>> {
    solve_in(text, defs, None)
}

/// Solves the call `text`, inlining `defs`: `solve(<equation>, <unknown>)`, where an
/// equation without `=` means `= 0`; or a system, `solve(<equation>, …, <unknown>, …)`
/// with more than two arguments, each equation with its `=`, then the unknowns.
///
/// When the exact methods give up on one equation (7c), its real roots are searched for
/// numerically, in the range written in the call, `solve(cos(x) = x, x, -5, 5)`, else in
/// `view` (the x range of the current view); with neither, the exact answer's refusal
/// stands. The range is an argument: mathcore reads no state.
pub fn solve_in(text: &str, defs: &Definitions, view: Option<(f64, f64)>) -> Result<Verdict<Solved>> {
    let text = text.trim();
    let args = text
        .strip_prefix("solve")
        .and_then(split_tuple)
        .filter(|(_, rest)| rest.is_empty())
        .map(|(args, _)| args)
        .ok_or_else(|| MathError::new(USAGE))?;
    let args: Vec<&str> = args.iter().map(|a| a.trim()).collect();
    let side = |s: &str| parse_with(s, defs).and_then(|e| expand_calculus(&e));
    // `solve(equation, x, lo, hi)`: the last two are numbers (an unknown would be a name)
    let written = match args.as_slice() {
        [_, unknown, lo, hi] if equals_signs(unknown).is_empty() => bound(lo, defs).zip(bound(hi, defs)),
        _ => None,
    };
    if let (Some(range), [equation, unknown, ..]) = (written, args.as_slice()) {
        if range.0 >= range.1 {
            return Err(MathError::new(format!(
                "solve's range has to run up: {} is not below {}",
                args[2], args[3]
            )));
        }
        return equation_answer(equation, unknown, Some(range), defs);
    }
    match args.as_slice() {
        [equation, unknown] => equation_answer(equation, unknown, view, defs),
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
            Ok(said(solve_system(&sided, &names)?.map(Solved::System)))
        }
    }
}

/// One equation: its exact roots, or where those give up (or leave a factor unsolved), its
/// real roots numerically in `range`, if there is one (7c).
fn equation_answer(
    equation: &str,
    unknown: &str,
    range: Option<(f64, f64)>,
    defs: &Definitions,
) -> Result<Verdict<Solved>> {
    let unknown = unknown_name(unknown, defs)?;
    let (lhs, rhs) = sides(equation)?;
    let side = |s: &str| parse_with(s, defs).and_then(|e| expand_calculus(&e));
    let (lhs, rhs) = (side(lhs)?, side(rhs)?);
    let numeric = |range: (f64, f64)| -> Result<Verdict<Solved>> {
        let difference = Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone());
        let f = compile(&difference, &[unknown])?;
        let scan = find_roots(&f, range.0, range.1)
            .ok_or_else(|| MathError::new("solve's range has to be finite"))?;
        Ok(numeric_verdict(NumericRoots {
            unknown: unknown.to_string(),
            lo: range.0,
            hi: range.1,
            roots: scan.roots,
            truncated: scan.truncated,
            interval: scan.interval,
        }))
    };
    // where the exact methods can't tell, or leave a factor unsolved, a range is searched
    match (solve_equation(&lhs, &rhs, unknown)?, range) {
        (Verdict::Found(found), Some(range)) if !found.value.unsolved.is_empty() => numeric(range),
        (Verdict::CantTell(_), Some(range)) => numeric(range),
        (verdict, _) => Ok(said(verdict.map(Solved::Equation))),
    }
}

/// A numeric search's roots as a verdict (decision 4): found, approximate, and only those
/// the search saw (it never proves it saw all); none found is can't tell, not "none".
#[must_use]
fn numeric_verdict(roots: NumericRoots) -> Verdict<Solved> {
    if roots.roots.is_empty() {
        return Verdict::CantTell(CantTell::outside_scope(roots.to_string()));
    }
    let why = if roots.interval {
        CantTell::outside_scope("some roots form an interval: they aren't listed")
    } else if roots.truncated {
        CantTell::too_costly(format!("more than {} roots: the first ones are listed", roots.roots.len()))
    } else {
        CantTell::outside_scope(
            "a numeric search finds the roots it sees: one where the sign doesn't change, or between samples, can be missed",
        )
    };
    Verdict::Found(Found {
        value: Solved::Numeric(roots),
        exactness: Exactness::Approximate(Rigour::Estimated),
        coverage: Coverage::Some(why),
    })
}

/// The exact methods' can't-tell, where no numeric search follows, is an answer like any
/// other (the user, 2026-12-23): its reason is what's shown, and it says it can't tell.
fn said(verdict: Verdict<Solved>) -> Verdict<Solved> {
    match verdict {
        Verdict::CantTell(mut why) => {
            if !why.detail.contains("can't") {
                why.detail = format!("can't tell: {}", why.detail);
            }
            Verdict::CantTell(why)
        }
        found_or_none @ (Verdict::Found(_) | Verdict::None(_)) => found_or_none,
    }
}

/// A bound of the range: a number, with defined constants put in (`pi`, a slider).
fn bound(text: &str, defs: &Definitions) -> Option<f64> {
    let e = parse_with(text, defs).ok()?;
    if !free_vars(&e).is_empty() {
        return None;
    }
    Some(compile(&e, &[]).ok()?.eval(&[])).filter(|v| v.is_finite())
}

/// `unknown`, when it's a variable name that isn't defined.
fn unknown_name<'a>(unknown: &'a str, defs: &Definitions) -> Result<&'a str> {
    let is_name = Var::new(unknown).is_ok_and(|v| parse(unknown).ok() == Some(Expr::Var(v)));
    if !is_name {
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
