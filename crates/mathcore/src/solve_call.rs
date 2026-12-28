//! `solve(x^2 = 2, x)` read and solved (C4, docs/design/cas/c4-solving.md): the text of the
//! call split into the equation and its unknown, each side worked out like `show`'s
//! expression (definitions inlined), then `cas::solve`. A command's printed answer, not an
//! `Expr` (decision 2). Several equations and unknowns, `solve(x + y = 3, x - y = 1, x,
//! y)`, are a linear system (C4e, `cas::system`).

use std::fmt;

use crate::cas::calculus::expand_calculus;
use crate::cas::certify::{narrowed, roots_in};
use crate::cas::solve::{Solutions, solve_equation};
use crate::cas::solve_range::{Range, in_range};
use crate::cas::system::{SystemSolutions, solve_system};
use crate::cas::words::{Piece, verdict_pieces};
use crate::definitions::set::Definitions;
use crate::exact::{Interval, Rational};
use crate::lang::cause::{Cause, SearchedRange};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Var, format_number, free_vars, rounded_to_six};
use crate::lang::verdict::{CantTell, Coverage, Exactness, Found, Proof, Rigour, Verdict};
use crate::numeric::compile::{Compiled, compile};
use crate::numeric::find_roots::{MAX_ROOTS, find_roots};
use crate::numeric::measured::{Measured, supported_value};
use crate::plot::parametric::split_tuple;
use crate::work_out::{parse, parse_with};

const USAGE: &str = "solve takes an equation and its unknown: solve(x^2 = 2, x), \
                     or equations and their unknowns: solve(x + y = 3, x - y = 1, x, y)";

/// What `solve(…)` found (O9a: the value of a found verdict): one equation's roots, a
/// system's solutions (C4e), or an equation's numeric roots in a range, where the exact
/// methods gave up (7c).
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "one answer at a time: a box would save nothing")]
pub enum Solved {
    Equation(Solutions),
    System(SystemSolutions),
    Numeric(NumericRoots),
}

/// The real roots of an equation found numerically in `lo ≤ x ≤ hi`: approximate; all of
/// them when `cas/certify.rs` proved it, else only those the search saw
/// (`numeric/find_roots.rs`).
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
    /// Whether these are proven to be all the roots in the range (V1).
    pub all: bool,
    /// Why a root the search saw isn't listed, where the function has a numeric integral or
    /// an uncertain constant in it (`numeric/measured.rs`).
    pub unsupported: Option<Box<Cause>>,
}

impl NumericRoots {
    /// The range as it is shown: `-5 ≤ x ≤ 5`.
    fn range(&self) -> SearchedRange {
        let unknown = Var::literal(&self.unknown);
        SearchedRange { unknown, lo: rounded_to_six(self.lo), hi: rounded_to_six(self.hi) }
    }

    /// What a search that lists no root found: nothing, or only intervals.
    fn none_listed(&self) -> Cause {
        if let Some(why) = &self.unsupported {
            return (**why).clone();
        }
        let range = Box::new(self.range());
        if self.interval { Cause::RootsFormInterval(range) } else { Cause::NoRootsFound(range) }
    }
}

impl fmt::Display for NumericRoots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let x = &self.unknown;
        let range = self.range();
        if self.roots.is_empty() {
            return self.none_listed().fmt(f);
        }
        let listed: Vec<String> = self.roots.iter().map(|r| format!("{x} ≈ {}", shortened(*r))).collect();
        let which = if self.all { "all the roots in" } else { "roots found in" };
        write!(f, "{which} {range}, approximate: {}", listed.join(" or "))?;
        if self.truncated {
            write!(f, " (the first {} of more)", self.roots.len())?;
        }
        if self.interval {
            write!(f, "; can't tell: some roots form an interval")?;
        }
        if let Some(why) = &self.unsupported {
            write!(f, "; can't tell: {why}")?;
        }
        Ok(())
    }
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
    if let (Some(range), [equation, unknown, lo, hi]) = (written, args.as_slice()) {
        if range.0 >= range.1 {
            return Err(MathError::new(format!(
                "solve's range has to run up: {} is not below {}",
                args[2], args[3]
            )));
        }
        // an exact answer is cut to the written range too, with its ends exact
        let ends = (parse_with(lo, defs)?, parse_with(hi, defs)?);
        return equation_answer(equation, unknown, Some(range), Some(&ends), defs);
    }
    match args.as_slice() {
        [equation, unknown] => equation_answer(equation, unknown, view, None, defs),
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
/// real roots numerically in `range`, if there is one (7c). `written` is that range's exact
/// ends when the call has it: an exact answer is then cut to it too (`cas/solve_range.rs`);
/// the view cuts nothing.
fn equation_answer(
    equation: &str,
    unknown: &str,
    range: Option<(f64, f64)>,
    written: Option<&(Expr, Expr)>,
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
        let found = NumericRoots {
            unknown: unknown.to_string(),
            lo: range.0,
            hi: range.1,
            roots: scan.roots,
            truncated: scan.truncated,
            interval: scan.interval,
            all: false,
            unsupported: None,
        };
        // the same equation with the uncertain constants as names: searched as above, and
        // only the digits its errors support are given
        let held = defs.holding().unwrap_or(defs);
        let held_side = |s: &str| parse_with(s, held).and_then(|e| expand_calculus(&e));
        let (lhs_text, rhs_text) = sides(equation)?;
        let held = Expr::bin(BinOp::Sub, held_side(lhs_text)?, held_side(rhs_text)?);
        if let Some(measured) = Measured::of(&[&held], &[unknown], &defs.uncertain)? {
            return measured_answer(&measured, &held, &difference, &f, found);
        }
        // a search that couldn't list them all has nothing to prove complete
        if found.truncated || found.interval {
            return Ok(numeric_verdict(found, None));
        }
        Ok(match proven_roots(&difference, &found) {
            Ok(roots) if roots.is_empty() => Verdict::None(Proof::NoneInRange(found.range().to_string())),
            Ok(roots) => Verdict::Found(Found {
                value: Solved::Numeric(NumericRoots { roots, all: true, ..found }),
                exactness: Exactness::Approximate(Rigour::Enclosed),
                coverage: Coverage::All,
            }),
            Err(why) => numeric_verdict(found, Some(why)),
        })
    };
    // where the exact methods can't tell, or leave a factor unsolved, a range is searched,
    // unless a letter has no value: then what they say stands
    let letters = [&lhs, &rhs].iter().any(|side| free_vars(side).iter().any(|v| v != unknown));
    match (solve_equation(&lhs, &rhs, unknown)?, range.filter(|_| !letters)) {
        (Verdict::Found(found), Some(range)) if !found.value.unsolved.is_empty() => numeric(range),
        (Verdict::CantTell(_), Some(range)) => numeric(range),
        (verdict, _) => {
            let verdict = match (written, range) {
                (Some((lo, hi)), Some(range)) => {
                    let shown = SearchedRange {
                        unknown: Var::literal(unknown),
                        lo: rounded_to_six(range.0),
                        hi: rounded_to_six(range.1),
                    };
                    in_range(verdict, &Range { lo, hi, shown })?
                }
                (Some(_), None) | (None, _) => verdict,
            };
            Ok(said(verdict.map(Solved::Equation)))
        }
    }
}

/// All the roots of `difference` in the range `found` searched, proven (`cas/certify.rs`):
/// the search's value for each, or one worked out from its box where the search missed it.
/// `Err` when it isn't proven, or a root the search lists isn't one of the proven ones.
fn proven_roots(difference: &Expr, found: &NumericRoots) -> std::result::Result<Vec<f64>, CantTell> {
    let outside = || CantTell::from(Cause::RangeEndsNotProvable);
    let interval = |lo: f64, hi: f64| {
        Rational::from_f64(lo).zip(Rational::from_f64(hi)).and_then(|(lo, hi)| Interval::new(lo, hi))
    };
    let inner = interval(found.lo, found.hi).ok_or_else(outside)?;
    let outer = interval(rounded_to_six(found.lo), rounded_to_six(found.hi)).ok_or_else(outside)?;
    let boxes = roots_in(difference, &found.unknown, &inner, &outer)?;
    if boxes.len() > MAX_ROOTS {
        return Err(Cause::TooManyRootsToProve(MAX_ROOTS).into());
    }
    let unproven = || CantTell::from(Cause::UnprovenRootListed);
    // both run up, so one pass pairs them
    let mut searched = found.roots.iter().copied().peekable();
    let mut roots = Vec::with_capacity(boxes.len());
    for root in &boxes {
        // the search's value may be a rounding away from its box
        let slack = |end: f64| 1e-12 * end.abs().max(1.0);
        let (lo, hi) = (root.lo().to_f64(), root.hi().to_f64());
        let (lo, hi) = (lo - slack(lo), hi + slack(hi));
        if searched.peek().is_some_and(|&r| r < lo) {
            return Err(unproven());
        }
        let mut inside = Vec::new();
        while let Some(r) = searched.next_if(|&r| r <= hi) {
            inside.push(r);
        }
        roots.push(if let [one] = inside[..] {
            one
        } else if inside.is_empty() {
            let narrow = narrowed(difference, &found.unknown, root);
            (0.5 * (narrow.lo().to_f64() + narrow.hi().to_f64())).clamp(found.lo, found.hi)
        } else {
            return Err(unproven());
        });
    }
    if searched.next().is_some() {
        return Err(unproven());
    }
    Ok(roots)
}

/// A numeric search's roots that weren't proven complete, as a verdict (decision 4): found,
/// approximate, and only those the search saw; none found is can't tell, not "none".
/// `unproven` is why `cas/certify.rs` couldn't say.
#[must_use]
fn numeric_verdict(roots: NumericRoots, unproven: Option<CantTell>) -> Verdict<Solved> {
    if roots.roots.is_empty() {
        let found = roots.none_listed();
        let cause = match unproven {
            Some(unproven) => Cause::NothingProven { found: Box::new(found), why: Box::new(unproven.cause) },
            None => found,
        };
        return Verdict::CantTell(cause.into());
    }
    let why = if let Some(why) = &roots.unsupported {
        (**why).clone()
    } else if let Some(why) = unproven {
        Cause::NotAllProven(Box::new(why.cause))
    } else if roots.interval {
        Cause::IntervalNotListed
    } else if roots.truncated {
        Cause::MoreRootsThanListed(roots.roots.len())
    } else {
        Cause::SearchCanMiss
    };
    Verdict::Found(Found {
        value: Solved::Numeric(roots),
        exactness: Exactness::Approximate(Rigour::Estimated),
        coverage: Coverage::Some(why.into()),
    })
}

/// `numeric`'s answer for a function with errors (`numeric/measured.rs`): `held` is the
/// difference with the uncertain constants as names, `plain` with their values, `f` it
/// compiled and `found` what the search saw. A root is listed where f's sign is shown to
/// change around it, to the digits that pins down; "all" and "none" only where the proof
/// also holds with each constant moved by its error.
fn measured_answer(
    measured: &Measured,
    held: &Expr,
    plain: &Expr,
    f: &Compiled,
    mut found: NumericRoots,
) -> Result<Verdict<Solved>> {
    let at_names = measured.compile(held)?;
    let mut proof = if found.truncated || found.interval {
        None
    } else {
        Some(proven_roots(plain, &found).and_then(|roots| {
            same_count(measured, held, &found, roots.len())?;
            Ok(roots)
        }))
    };
    let candidates = match &proof {
        Some(Ok(roots)) => roots.clone(),
        Some(Err(_)) | None => std::mem::take(&mut found.roots),
    };
    let mut roots: Vec<f64> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        match supported_root(measured, &at_names, f, candidate, &found) {
            Ok(Some(root)) => {
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
            Ok(None) => {}
            Err(why) => found.unsupported = Some(Box::new(why)),
        }
    }
    roots.sort_by(f64::total_cmp);
    found.roots = roots;
    let unproven = match proof.take() {
        Some(Ok(_)) if found.unsupported.is_none() => {
            return Ok(if found.roots.is_empty() {
                Verdict::None(Proof::NoneInRange(found.range().to_string()))
            } else {
                Verdict::Found(Found {
                    value: Solved::Numeric(NumericRoots { all: true, ..found }),
                    exactness: Exactness::Approximate(Rigour::Enclosed),
                    coverage: Coverage::All,
                })
            });
        }
        Some(Ok(_)) | None => None,
        Some(Err(why)) => Some(why),
    };
    Ok(numeric_verdict(found, unproven))
}

/// That `held` has `count` proven roots in the range with each constant moved by its error
/// too.
fn same_count(
    measured: &Measured,
    held: &Expr,
    found: &NumericRoots,
    count: usize,
) -> std::result::Result<(), CantTell> {
    let moved = measured.perturbed(held).map_err(|e| Cause::Error(Box::new(e)))?;
    for difference in &moved {
        let search = NumericRoots { roots: Vec::new(), ..found.clone() };
        if proven_roots(difference, &search)?.len() != count {
            return Err(Cause::ErrorHidesKind.into());
        }
    }
    Ok(())
}

/// The digits of the root near `start` that f's sign changing around it shows: `Ok(None)`
/// when it lies outside the range.
fn supported_root(
    measured: &Measured,
    at_names: &Compiled,
    f: &Compiled,
    start: f64,
    found: &NumericRoots,
) -> std::result::Result<Option<f64>, Cause> {
    let hidden = || Cause::ErrorHidesRoot(Box::new(found.range()));
    let value = |x: f64| measured.value(at_names, &[x]);
    let (mut x, (mut v, mut e)) = (start, value(start)?);
    // the slope is the fixed rule's: it only aims the steps, the signs decide
    let slope = f.eval_jvp(&[start], &[1.0]).1;
    for _ in 0..4 {
        if v == 0.0 && e == 0.0 {
            return Ok(supported_value(x, 0.0, 10));
        }
        let next = x - v / slope;
        if !next.is_finite() || next == x {
            break;
        }
        let (nv, ne) = value(next)?;
        if nv.abs() >= v.abs() {
            break;
        }
        (x, v, e) = (next, nv, ne);
    }
    let reach = if slope.is_finite() && slope != 0.0 { 2.0 * (v.abs() + e) / slope.abs() } else { 0.0 };
    let mut off = reach.max(4.0 * f64::EPSILON * x.abs()).max(1e-300);
    if x == 0.0 {
        off = off.max(1e-15);
    }
    for _ in 0..6 {
        let ((va, ea), (vb, eb)) = (value(x - off)?, value(x + off)?);
        if va.abs() > ea && vb.abs() > eb && (va < 0.0) != (vb < 0.0) {
            if x + off < found.lo || x - off > found.hi {
                return Ok(None);
            }
            return supported_value(x, off, 10).map(Some).ok_or_else(hidden);
        }
        off *= 8.0;
    }
    Err(hidden())
}

/// The exact methods' can't-tell, where no numeric search follows, is an answer like any
/// other (the user, 2026-12-23): its reason is what's shown, and it says it can't tell.
fn said(verdict: Verdict<Solved>) -> Verdict<Solved> {
    match verdict {
        Verdict::CantTell(why) if !why.cause.says_cant() => {
            Verdict::CantTell(Cause::CantTellThat(Box::new(why.cause)).into())
        }
        said @ Verdict::CantTell(_) => said,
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
