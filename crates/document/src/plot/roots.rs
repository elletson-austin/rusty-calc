//! `dots` under a `solve(…)` row (docs/design/display.md, "Dots under a solve row"): a dot at
//! (r, height) for each real root r of one equation in x, the height the right side's value
//! there, the left side's where the right has none.
//!
//! An exact answer is kept with the plot, as plot/exact.rs keeps a search's: it is the row's.
//! What a range changes is worked out by `dots_over`, when the mesh is built over a sampling
//! window, never per frame: a family's members, a numeric search, and the second exact answer
//! for a family whose members can't be listed by themselves (a range written in the call
//! lists them: cas/solve_range.rs).

use std::collections::BTreeSet;

use mathcore::{
    Condition, Definitions, Expr, MAX_ROOTS, MAX_WINDOW_POINTS, MathError, Solutions, Solved, Verdict,
    compile, expand_calculus, free_vars, members_in, parse_with, solve_in, split_tuple,
};

use super::{Color, Plot, PlotKind, Source};
use crate::display::sides;
use crate::window::searched;

/// The most dots one line draws.
const MAX_DOTS: usize = MAX_WINDOW_POINTS;

const WITH_LETTERS: &str = "roots with letters in them aren't drawn";
const INTERVALS: &str = "intervals of solutions aren't drawn";
const UNLISTED: &str = "some roots aren't drawn: this family can't be listed over the view";
const NONE: &str = "no roots to draw here";

/// The call's range, `solve(…, x, lo, hi)`: each end as written and its value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Written {
    lo: (String, f64),
    hi: (String, f64),
}

/// The row's answer, as far as it holds over every range.
#[derive(Debug, Clone, PartialEq)]
enum Answer {
    Exact(Box<Solutions>),
    /// Proven to have no solution.
    NoRoots,
    /// It searched a range, which is searched again.
    Search,
}

/// What a `dots` line draws the roots of.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Roots {
    call: String,
    /// The equation as written, `lhs = rhs`.
    equation: String,
    lhs: Expr,
    rhs: Expr,
    written: Option<Written>,
    answer: Answer,
    /// What the call reads against, to solve it again.
    defs: Box<Definitions>,
}

/// The dots over one range, and the note for the line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dots {
    /// Left to right, at most `MAX_DOTS`.
    pub at: Vec<[f64; 2]>,
    pub note: Option<String>,
}

/// Why a solve row's answer has no dots.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NoDots {
    /// A system.
    System,
    /// An equation in another unknown.
    Unknown(String),
    Error(MathError),
}

/// Why a root isn't drawn, or what else a line should say.
#[derive(Default)]
struct Left {
    letters: bool,
    intervals: bool,
    unlisted: bool,
}

impl Plot {
    /// The dots of the solve row `call`, whose answer over the default range is `answer`.
    pub(crate) fn roots(
        call: &str,
        answer: &Verdict<Solved>,
        defs: &Definitions,
        color: Color,
    ) -> std::result::Result<Plot, NoDots> {
        let (equation, written) = one_equation(call, answer, defs)?;
        let parts = sides(equation);
        let side = |text: &str| parse_with(text, defs).and_then(|e| expand_calculus(&e));
        let lhs = side(parts.first().copied().unwrap_or(equation)).map_err(NoDots::Error)?;
        let rhs = side(parts.get(1).copied().unwrap_or("0")).map_err(NoDots::Error)?;
        let answer = if searched(answer) {
            Answer::Search
        } else if let Some(Solved::Equation(solutions)) = answer.found() {
            Answer::Exact(Box::new(solutions.clone()))
        } else {
            Answer::NoRoots
        };
        let roots = Roots {
            call: call.trim().to_string(),
            equation: equation.to_string(),
            lhs,
            rhs,
            written,
            answer,
            defs: Box::new(defs.clone()),
        };
        Ok(Plot::of(Source::Roots(Box::new(roots)), color, PlotKind::Roots))
    }

    /// The dots of a `dots` line over `x`, the range the view samples; `None` for every
    /// other plot.
    #[must_use]
    pub fn dots_over(&self, x: (f64, f64)) -> Option<Dots> {
        if let Source::Roots(roots) = &self.source { Some(roots.over(x)) } else { None }
    }
}

/// The one equation in x that the solve row `call` asks about, and its range if it writes
/// one; why it has no dots otherwise.
pub(crate) fn one_equation<'a>(
    call: &'a str,
    answer: &Verdict<Solved>,
    defs: &Definitions,
) -> std::result::Result<(&'a str, Option<Written>), NoDots> {
    let args = split_tuple(&call.trim()[5..]).map(|(args, _)| args).unwrap_or_default();
    let args: Vec<&str> = args.iter().map(|a| a.trim()).collect();
    let constant = |text: &str| -> Option<f64> {
        let value = parse_with(text, defs).ok()?;
        let at = compile(&value, &[]).ok()?.eval(&[]);
        at.is_finite().then_some(at)
    };
    let equations = args.iter().take_while(|a| sides(a).len() > 1).count();
    let written = if let [_, _, lo, hi] = args[..]
        && equations < 2
    {
        constant(lo)
            .zip(constant(hi))
            .map(|(l, h)| Written { lo: (lo.to_string(), l), hi: (hi.to_string(), h) })
    } else {
        None
    };
    let system = matches!(answer.found(), Some(Solved::System(_)))
        || equations > 1
        || (args.len() != 2 && written.is_none());
    let [equation, unknown, ..] = args[..] else { return Err(NoDots::System) };
    if system {
        return Err(NoDots::System);
    }
    if unknown != "x" {
        return Err(NoDots::Unknown(unknown.to_string()));
    }
    Ok((equation, written))
}

impl Roots {
    pub(super) fn call(&self) -> &str {
        &self.call
    }

    fn over(&self, view: (f64, f64)) -> Dots {
        // the part of the view inside the call's own range
        let range = match &self.written {
            Some(w) => (view.0.max(w.lo.1), view.1.min(w.hi.1)),
            None => view,
        };
        let mut left = Left::default();
        let mut roots = Vec::new();
        let mut cut = false;
        // the numeric search stopped at its own limit
        let mut searched_short = false;
        match &self.answer {
            Answer::Exact(exact) => cut = self.exact_roots(exact, range, &mut left, &mut roots),
            Answer::NoRoots => {}
            Answer::Search if range.0 < range.1 => match self.solve(range) {
                Some(Verdict::Found(found)) => match found.value {
                    Solved::Numeric(numeric) => {
                        left.intervals = numeric.interval;
                        searched_short = numeric.truncated;
                        roots = numeric.roots;
                    }
                    Solved::Equation(exact) => cut = self.exact_roots(&exact, range, &mut left, &mut roots),
                    Solved::System(_) => {}
                },
                Some(Verdict::None(_) | Verdict::CantTell(_)) | None => {}
            },
            Answer::Search => {}
        }
        roots.sort_by(f64::total_cmp);
        roots.dedup();
        let compiled = [&self.rhs, &self.lhs].map(|side| compile(side, &["x"]).ok());
        let mut at = Vec::new();
        for r in roots {
            let height = compiled.iter().flatten().map(|f| f.eval(&[r])).find(|y| y.is_finite());
            match height {
                Some(y) => at.push([r, y]),
                None => left.letters = true,
            }
        }
        cut |= at.len() > MAX_DOTS;
        at.truncate(MAX_DOTS);
        let said = [(left.letters, WITH_LETTERS), (left.intervals, INTERVALS), (left.unlisted, UNLISTED)];
        let mut notes: Vec<String> =
            said.iter().filter(|(say, _)| *say).map(|(_, words)| (*words).to_string()).collect();
        // one note, with the smaller limit where both apply
        if let Some(most) = [(searched_short, MAX_ROOTS), (cut, MAX_DOTS)]
            .iter()
            .filter_map(|&(applies, most)| applies.then_some(most))
            .min()
        {
            notes.push(format!("only the first {most} roots are drawn"));
        }
        if notes.is_empty() && at.is_empty() {
            notes.push(NONE.to_string());
        }
        let note = (!notes.is_empty()).then(|| notes.join("; "));
        Dots { at, note }
    }

    /// The roots of an exact answer over `range`, into `roots`; `true` when a family has
    /// more than can be drawn. A family whose members can't be listed makes the call be
    /// solved again with `range` written in it, and that answer gives all the dots.
    fn exact_roots(
        &self,
        exact: &Solutions,
        range: (f64, f64),
        left: &mut Left,
        roots: &mut Vec<f64>,
    ) -> bool {
        let listed = |family: &Expr| !has_letters(family) && members_in(family, range).is_ok();
        let unlisted = exact.families.iter().any(|f| !has_letters(f) && !listed(f));
        let again = (unlisted && range.0 < range.1).then(|| self.solve(range)).flatten();
        let exact = match &again {
            Some(Verdict::Found(found)) => match &found.value {
                Solved::Equation(second) => second,
                Solved::Numeric(_) | Solved::System(_) => exact,
            },
            // proven: none in the range
            Some(Verdict::None(_)) => return false,
            Some(Verdict::CantTell(_)) | None => exact,
        };
        left.intervals |= exact.everything.is_some() || !exact.intervals.is_empty();
        for root in &exact.roots {
            match value_of(root) {
                Some(r) => roots.push(r),
                None => left.letters = true,
            }
        }
        let mut cut = false;
        for family in &exact.families {
            if has_letters(family) {
                left.letters = true;
            } else if range.0 < range.1 {
                match members_in(family, range) {
                    Ok((members, more)) => {
                        cut |= more;
                        roots.extend(members);
                    }
                    Err(_) => left.unlisted = true,
                }
            }
        }
        cut
    }

    /// The call solved with `range` written in it: an end the call wrote itself stays as
    /// written where it's the range's.
    fn solve(&self, range: (f64, f64)) -> Option<Verdict<Solved>> {
        let end = |at: f64, written: Option<&(String, f64)>| {
            written.filter(|(_, value)| *value == at).map_or_else(|| at.to_string(), |(text, _)| text.clone())
        };
        let lo = end(range.0, self.written.as_ref().map(|w| &w.lo));
        let hi = end(range.1, self.written.as_ref().map(|w| &w.hi));
        let call = format!("solve({}, x, {lo}, {hi})", self.equation);
        solve_in(&call, &self.defs, None).ok()
    }
}

/// The value of a listed root; `None` for one with a letter in it or in its conditions.
fn value_of(root: &Expr) -> Option<f64> {
    if has_letters(root) {
        return None;
    }
    let value = if let Expr::Guarded(value, _) = root { value } else { root };
    let at = compile(value, &[]).ok()?.eval(&[]);
    at.is_finite().then_some(at)
}

/// Whether a root, or a family, has a letter in its value or its conditions: any name but a
/// family's own whole number.
fn has_letters(root: &Expr) -> bool {
    let (value, conditions) = match root {
        Expr::Guarded(value, conditions) => (&**value, conditions.as_slice()),
        plain => (plain, &[][..]),
    };
    let indices: BTreeSet<String> = conditions
        .iter()
        .filter_map(|c| {
            if let Condition::Integer(Expr::Var(v)) = c { Some(v.as_str().to_string()) } else { None }
        })
        .collect();
    let named = |e: &Expr| free_vars(e).iter().any(|name| !indices.contains(name));
    named(value) || conditions.iter().any(|c| c.exprs().into_iter().any(named))
}
