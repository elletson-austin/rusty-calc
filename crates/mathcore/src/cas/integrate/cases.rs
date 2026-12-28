//! Integrals with |u|, sign, min, max or cases (round 35, I1;
//! docs/design/cas/c3-integration.md, "By cases"), tried only where the other methods found
//! nothing. The line is cut into stretches (`cuts`), each is integrated by the other
//! methods, and the constants are worked out left to right so that F is continuous.

use std::cmp::Ordering;

use super::cuts::{
    Cut, Stretch, cut, decides, difference, has_decider, infinity, is_zero, number_sign, ready, resolve,
    under,
};
use super::definite::{
    conditions_of, defined_between, defined_everywhere, definite, root_sums_continuous, without_root_sums,
};
use super::ends::{self, Limit};
use super::pieces::{order, span};
use super::{Integrated, Step, depends_on, plain_verdict};
use crate::cas::calculus::{expand_calculus, substitute};
use crate::cas::simplify::simplify;
use crate::lang::cause::Cause;
use crate::lang::expr::{BinOp, Condition, Expr, Rel, Var, children, free_vars, infinite_bound};
use crate::lang::number::Number;
use crate::lang::verdict::{Proof, Verdict};

// --- F ---------------------------------------------------------------------------------

/// F on the whole line.
struct Primitive {
    result: Expr,
    steps: Vec<Step>,
    /// F on each stretch with its constant (`None` where the integrand has no value).
    formulas: Vec<Option<Expr>>,
    cut: Cut,
    /// Whether some stretch starts again with no constant.
    restarts: bool,
}

/// Why there is no F by cases.
enum Lack {
    /// Nothing to add to today's answer.
    Nothing,
    /// A stretch has no antiderivative found, and why.
    Piece(Box<Cause>),
}

/// F at `at` from the side of `other`.
fn limit_at(f: &Expr, x: &str, at: &Expr, other: &Expr, letter: bool) -> Limit {
    let f = match f {
        Expr::Guarded(value, _) => value,
        other => other,
    };
    let at_point = |f: &Expr| substitute(f, x, at).map_or(Limit::Unknown, Limit::Value);
    if letter {
        return if defined_everywhere(f) { at_point(f) } else { Limit::Unknown };
    }
    if !root_sums_continuous(f, x, at, at) {
        return Limit::Unknown;
    }
    if defined_between(&without_root_sums(f), x, at, at) { at_point(f) } else { ends::limit(f, x, at, other) }
}

/// `f` + `constant`, without the conditions that are the whole integrand's.
fn formula(f: &Expr, constant: &Expr, outer: &[Condition]) -> Expr {
    let (value, conditions) = match f {
        Expr::Guarded(value, conditions) => {
            let own = conditions.iter().filter(|c| !outer.contains(c)).cloned().collect();
            ((**value).clone(), own)
        }
        other => (other.clone(), Vec::new()),
    };
    let value = if is_zero(constant) {
        value
    } else {
        simplify(&Expr::bin(BinOp::Add, value, constant.clone())).to_expr()
    };
    Expr::guarded(value, conditions)
}

fn primitive(f: &Expr, x: &str) -> Result<Primitive, Lack> {
    let whole = cut(f, x, &infinity(-1), &infinity(1)).ok_or(Lack::Nothing)?;
    let outer = expand_calculus(f).map(|e| simplify(&e).guards).map_err(|_| Lack::Nothing)?;
    let mut steps: Vec<Step> = split_step(&whole, x).into_iter().collect();
    let mut formulas: Vec<Option<Expr>> = Vec::new();
    // the stretch before, if F is to go on from it
    let mut before: Option<(Expr, Expr)> = None;
    let mut restarts = false;
    for stretch in &whole.stretches {
        let Some(value) = &stretch.value else {
            before = None;
            formulas.push(None);
            continue;
        };
        let found = match plain_verdict(value, x) {
            Ok(Verdict::Found(found)) => found.value,
            Ok(Verdict::CantTell(why)) => {
                let cause = match why.cause {
                    Cause::NoAntiderivative { why, .. } => *why,
                    other => other,
                };
                return Err(Lack::Piece(Box::new(cause)));
            }
            Ok(Verdict::None(_)) | Err(_) => return Err(Lack::Nothing),
        };
        steps.extend(found.steps);
        let constant = match &before {
            None => Expr::int(0),
            Some((left, from)) => {
                let at = &stretch.lo;
                let below = limit_at(left, x, at, from, whole.letter);
                let above = limit_at(&found.result, x, at, &stretch.hi, whole.letter);
                match (below, above) {
                    (Limit::Infinite, _) | (_, Limit::Infinite) => {
                        restarts = true;
                        Expr::int(0)
                    }
                    (Limit::Value(below), Limit::Value(above)) => {
                        simplify(&difference(&below, &above)).to_expr()
                    }
                    (Limit::Unknown, _) | (_, Limit::Unknown) => return Err(Lack::Nothing),
                }
            }
        };
        let with_constant = formula(&found.result, &constant, &outer);
        before = Some((with_constant.clone(), stretch.lo.clone()));
        formulas.push(Some(with_constant));
    }
    let result = written_form(&whole, x, &formulas)
        .or_else(|| left_to_right(&whole, x, &formulas))
        .ok_or(Lack::Nothing)?;
    Ok(Primitive { result: Expr::guarded(result, outer), steps, formulas, cut: whole, restarts })
}

/// The integrand at the point `at`: the written case it's in, and whether it has a value.
fn at_point(cut: &Cut, x: &str, at: &Expr) -> Option<(Option<usize>, bool)> {
    let sign = |d: &Expr| number_sign(&substitute(d, x, at).ok()?);
    let mut value = cut.f.clone();
    let mut case = None;
    while has_decider(&value, x) {
        let resolved = resolve(&value, x, cut.written.as_ref(), &sign)?;
        case = case.or(resolved.case);
        match resolved.value {
            Some(next) => value = next,
            None => return Some((case, false)),
        }
    }
    Some((case, true))
}

/// Which way a decider goes at a point: the sign of |u| and sign u, whether min's and
/// max's a < b, the case that holds.
fn branch(node: &Expr, x: &str, at: &Expr) -> Option<i64> {
    let sign = |d: &Expr| number_sign(&substitute(d, x, at).ok()?);
    // the deciders inside it first
    let mut node = node.clone();
    loop {
        let mut inner = Vec::new();
        for child in under(&node) {
            ready(child, x, &mut inner);
        }
        if inner.is_empty() {
            break;
        }
        node = resolve(&node, x, None, &sign)?.value?;
    }
    match &node {
        Expr::Call(_, u) => Some(match sign(u)? {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }),
        Expr::Call2(_, a, b) => Some(i64::from(sign(&difference(a, b))? == Ordering::Less)),
        Expr::Piecewise { pieces, .. } => {
            for (i, (condition, _)) in pieces.iter().enumerate() {
                let Condition::Compare { sides, ops } = condition else { return None };
                let mut holds = true;
                for (pair, op) in sides.windows(2).zip(ops) {
                    let [a, b] = pair else { return None };
                    holds &= op.admits(sign(&difference(a, b))?);
                }
                if holds {
                    return i64::try_from(i).ok();
                }
            }
            i64::try_from(pieces.len()).ok()
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Guarded(..) => None,
    }
}

/// The deciders of `e` in the order they're written.
fn deciders<'e>(e: &'e Expr, x: &str, out: &mut Vec<&'e Expr>) {
    if decides(e, x) && !out.contains(&e) {
        out.push(e);
    }
    for child in children(e) {
        deciders(child, x, out);
    }
}

/// The first line of `steps`: where the line is split and what changes there.
fn split_step(cut: &Cut, x: &str) -> Option<Step> {
    let at: Vec<Expr> = cut.stretches.iter().skip(1).map(|s| s.lo.clone()).collect();
    if at.is_empty() {
        return None;
    }
    let mut all = Vec::new();
    deciders(&cut.f, x, &mut all);
    // a letter's one breakpoint has no point to read on each side: all of them change there
    if !cut.letter {
        let middles: Vec<Expr> = cut
            .stretches
            .iter()
            .filter_map(|s| span(&s.lo, &s.hi))
            .map(|s| Expr::Num(Number::Exact(s.middle)))
            .collect();
        all.retain(|node| {
            let ways: Vec<Option<i64>> = middles.iter().map(|at| branch(node, x, at)).collect();
            ways.windows(2).any(|pair| pair.first() != pair.last())
        });
    }
    let var = Var::new(x).ok()?;
    Some(Step::Split { var, at, changing: all.into_iter().cloned().collect() })
}

/// The written cases with F for each, where one formula serves each over all it covers.
fn written_form(cut: &Cut, x: &str, formulas: &[Option<Expr>]) -> Option<Expr> {
    let Expr::Piecewise { pieces, .. } = cut.written.as_ref()? else { return None };
    let mut by_case: Vec<Option<Expr>> = vec![None; pieces.len() + 1];
    for (stretch, formula) in cut.stretches.iter().zip(formulas) {
        let Some(formula) = formula else { continue };
        for &case in &stretch.cases {
            let slot = by_case.get_mut(case)?;
            match slot {
                Some(known) if known != formula => return None,
                Some(_) => {}
                None => *slot = Some(formula.clone()),
            }
        }
    }
    // a case that holds at a breakpoint alone would be lost
    for stretch in cut.stretches.iter().skip(1) {
        if cut.letter {
            break;
        }
        let (case, has_value) = at_point(cut, x, &stretch.lo)?;
        if has_value && case.is_some_and(|i| by_case.get(i).is_none_or(Option::is_none)) {
            return None;
        }
    }
    let otherwise = by_case.pop()?.map(Box::new);
    let kept: Vec<(Condition, Expr)> = pieces
        .iter()
        .zip(by_case)
        .filter_map(|((condition, _), formula)| Some((condition.clone(), formula?)))
        .collect();
    if kept.is_empty() {
        return otherwise.map(|only| *only);
    }
    Some(Expr::Piecewise { pieces: kept, otherwise })
}

/// The stretches as cases from left to right: `x < b` for each and the last as otherwise.
/// Where the integrand has no value on a stretch, the pieces say where they are.
fn left_to_right(cut: &Cut, x: &str, formulas: &[Option<Expr>]) -> Option<Expr> {
    let count = cut.stretches.len();
    let any_gap = formulas.iter().any(Option::is_none);
    let var = || Expr::var(x);
    let mut pieces = Vec::new();
    let mut otherwise = None;
    let mut gap_before = false;
    for (i, (stretch, formula)) in cut.stretches.iter().zip(formulas).enumerate() {
        let Some(formula) = formula else {
            gap_before = true;
            continue;
        };
        let after_gap = i > 0 && formulas.get(i - 1).is_some_and(Option::is_none);
        let before_gap = formulas.get(i + 1).is_some_and(Option::is_none);
        let last = i + 1 == count;
        if last && !any_gap {
            otherwise = Some(Box::new(formula.clone()));
            continue;
        }
        // a lower end has to be said only past a gap; it's left to its left neighbour
        // unless there's none
        let lower = if !gap_before {
            None
        } else if after_gap {
            Some(if at_point(cut, x, &stretch.lo)?.1 { Rel::LessEq } else { Rel::Less })
        } else {
            Some(Rel::LessEq)
        };
        let upper = if before_gap && at_point(cut, x, &stretch.hi)?.1 { Rel::LessEq } else { Rel::Less };
        let condition = match lower {
            Some(op) if last => {
                let op = if op == Rel::LessEq { Rel::GreaterEq } else { Rel::Greater };
                Condition::Compare { sides: vec![var(), stretch.lo.clone()], ops: vec![op] }
            }
            Some(op) => Condition::Compare {
                sides: vec![stretch.lo.clone(), var(), stretch.hi.clone()],
                ops: vec![op, upper],
            },
            None => Condition::Compare { sides: vec![var(), stretch.hi.clone()], ops: vec![upper] },
        };
        pieces.push((condition, formula.clone()));
    }
    if pieces.is_empty() {
        return otherwise.map(|only| *only);
    }
    Some(Expr::Piecewise { pieces, otherwise })
}

/// F for f by cases; `None` where today's answer stands.
pub(super) fn antiderivative(f: &Expr, x: &str) -> Option<Verdict<Integrated>> {
    match primitive(f, x) {
        Ok(found) => Some(Verdict::exact(Integrated { result: found.result, steps: found.steps })),
        Err(Lack::Piece(why)) => {
            let cause = Cause::NoAntiderivative { integrand: Box::new(f.clone()), why };
            Some(Verdict::CantTell(cause.into()))
        }
        Err(Lack::Nothing) => None,
    }
}

// --- definite ----------------------------------------------------------------------------

/// ∫ from lo to hi of f by cases: number bounds piece by piece, one letter bound by F.
pub(super) fn between(f: &Expr, x: &str, lo: &Expr, hi: &Expr) -> Option<Verdict<Expr>> {
    let number = |b: &Expr| infinite_bound(b).is_some() || free_vars(b).is_empty();
    match (number(lo), number(hi)) {
        (true, true) => by_pieces(f, x, lo, hi),
        (true, false) => from_primitive(f, x, lo, hi, false),
        (false, true) => from_primitive(f, x, hi, lo, true),
        (false, false) => None,
    }
}

fn by_pieces(f: &Expr, x: &str, lo: &Expr, hi: &Expr) -> Option<Verdict<Expr>> {
    let way = order(lo, hi)?;
    let (from, to) = match way {
        Ordering::Less => (lo, hi),
        Ordering::Greater => (hi, lo),
        Ordering::Equal => return None,
    };
    let cut = cut(f, x, from, to)?;
    let mut parts = Vec::new();
    let mut unknown = false;
    // a stretch with no value leaves no integral, so it isn't a divergent one either
    if cut.letter || cut.stretches.iter().any(|s| s.value.is_none()) {
        return None;
    }
    for stretch in &cut.stretches {
        match definite(stretch.value.as_ref()?, x, &stretch.lo, &stretch.hi) {
            Verdict::Found(found) => parts.push(found.value),
            Verdict::None(Proof::Diverges) => return Some(Verdict::None(Proof::Diverges)),
            Verdict::None(_) | Verdict::CantTell(_) => unknown = true,
        }
    }
    if unknown {
        return None;
    }
    let total = parts.into_iter().reduce(|a, b| Expr::bin(BinOp::Add, a, b))?;
    let total = if way == Ordering::Greater { Expr::negate(total) } else { total };
    let total = simplify(&total).to_expr();
    defined_everywhere(&total).then(|| Verdict::exact(total))
}

/// F(letter) − F(number), or the other way round when the letter is the lower bound, where F
/// is shown continuous on the whole line.
fn from_primitive(f: &Expr, x: &str, at: &Expr, letter: &Expr, lower: bool) -> Option<Verdict<Expr>> {
    if infinite_bound(at).is_some() || depends_on(letter, x) {
        return None;
    }
    let found = primitive(f, x).ok()?;
    if found.restarts || found.cut.letter {
        return None;
    }
    let mut here = None;
    for (stretch, formula) in found.cut.stretches.iter().zip(&found.formulas) {
        let formula = formula.as_ref()?;
        if !continuous_on(formula, x, stretch) {
            return None;
        }
        let at_most = |end: &Expr| {
            infinite_bound(end) == Some(1) || order(at, end).is_some_and(|o| o != Ordering::Greater)
        };
        if here.is_none() && at_most(&stretch.hi) {
            here = Some(substitute(formula, x, at).ok()?);
        }
    }
    let here = here?;
    let less = |formula: &Expr| {
        let (a, b) = if lower { (&here, formula) } else { (formula, &here) };
        let value = simplify(&difference(a, b)).to_expr();
        substitute(&value, x, letter).ok()
    };
    let result = match &found.result {
        Expr::Piecewise { pieces, otherwise } => {
            let pieces = pieces
                .iter()
                .map(|(condition, formula)| {
                    let Condition::Compare { sides, ops } = condition else { return None };
                    let sides = sides.iter().map(|s| substitute(s, x, letter).ok());
                    let sides = sides.collect::<Option<Vec<_>>>()?;
                    Some((Condition::Compare { sides, ops: ops.clone() }, less(formula)?))
                })
                .collect::<Option<Vec<_>>>()?;
            let otherwise = match otherwise {
                Some(formula) => Some(Box::new(less(formula)?)),
                None => None,
            };
            Expr::Piecewise { pieces, otherwise }
        }
        // one formula, or one with conditions: F(b) − F(a) is today's to give
        Expr::Num(_)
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
        | Expr::Guarded(..) => return None,
    };
    Some(Verdict::exact(result))
}

/// Whether F on a stretch has a value all over it, its finite ends included.
fn continuous_on(formula: &Expr, x: &str, stretch: &Stretch) -> bool {
    let formula = match formula {
        Expr::Guarded(..) => return false,
        other => other,
    };
    if defined_everywhere(formula) {
        return true;
    }
    let at = |end: &Expr| infinite_bound(end).is_some() || defined_between(formula, x, end, end);
    conditions_of(formula).is_some_and(|c| ends::inside(&c, x, &stretch.lo, &stretch.hi))
        && at(&stretch.lo)
        && at(&stretch.hi)
}
