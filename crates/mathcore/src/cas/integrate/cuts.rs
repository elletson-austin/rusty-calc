//! Where a line is cut for an integral by cases (`cases`): wherever what decides (u, a − b,
//! the sides of a condition) may change sign, at its roots and its poles. On each stretch
//! every decider is written as what it is there, *proven* by `ends::inside`, so a cut that
//! was missed leaves the integral unanswered, never wrong.

use std::cmp::Ordering;

use super::definite::{conditions_of, defined_between};
use super::depends_on;
use super::ends::{self, needs};
use super::pieces::{MAX_SPLIT, MAX_SPLIT_DEPTH, Range, inside_in_order, span, zeros};
use crate::cas::calculus::{diff, expand_calculus, substitute};
use crate::cas::canon::Canon;
use crate::cas::enclose;
use crate::cas::factor::over_one_denominator;
use crate::cas::simplify::simplify;
use crate::exact::{Interval, Precision};
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, Rel, children, depth, free_vars, infinite_bound, size,
};

/// The most breakpoints.
const MAX_BREAKPOINTS: usize = 8;

/// The most stretches made on the way, before equal neighbours are joined.
const MAX_STRETCHES: usize = 32;

/// The integrand between two cuts.
#[derive(Debug)]
pub(super) struct Stretch {
    pub(super) lo: Expr,
    pub(super) hi: Expr,
    /// With no |·|, sign, min, max or cases of x left; `None` where it has no value.
    pub(super) value: Option<Expr>,
    /// Which of the written cases it lies in (`Splitter::written`): their number is the
    /// `otherwise`.
    pub(super) cases: Vec<usize>,
}

struct Splitter<'a> {
    x: &'a str,
    /// The integrand's one piecewise in x, when it has exactly one.
    written: Option<Expr>,
    /// The breakpoint with a letter, which is then the only one.
    letter: Option<Expr>,
    stretches: Vec<Stretch>,
}

/// The sign of what decides, wherever it's being asked: `None` when that isn't shown.
pub(super) type SignOf<'s> = dyn Fn(&Expr) -> Option<Ordering> + 's;

/// An expression with its ready deciders written out: `value` is `None` where it has none.
pub(super) struct Resolved {
    pub(super) value: Option<Expr>,
    pub(super) case: Option<usize>,
}

/// Whether `e` is a |·|, sign, min, max or piecewise of x.
pub(super) fn decides(e: &Expr, x: &str) -> bool {
    matches!(
        e,
        Expr::Call(Func::Abs | Func::Sign, _)
            | Expr::Call2(Func2::Min | Func2::Max, ..)
            | Expr::Piecewise { .. }
    ) && depends_on(e, x)
}

pub(super) fn has_decider(e: &Expr, x: &str) -> bool {
    decides(e, x) || children(e).into_iter().any(|c| has_decider(c, x))
}

/// What must be looked into before `e` itself is decided: a piecewise's values wait until
/// one is chosen.
pub(super) fn under(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Piecewise { pieces, .. } => pieces.iter().flat_map(|(c, _)| c.exprs()).collect(),
        other => children(other),
    }
}

/// The deciders with none inside what they decide by.
pub(super) fn ready<'e>(e: &'e Expr, x: &str, out: &mut Vec<&'e Expr>) {
    let before = out.len();
    for child in under(e) {
        ready(child, x, out);
    }
    if out.len() == before && decides(e, x) {
        out.push(e);
    }
}

pub(super) fn difference(a: &Expr, b: &Expr) -> Expr {
    Expr::bin(BinOp::Sub, a.clone(), b.clone())
}

/// What a ready decider decides by.
fn deciding(e: &Expr, x: &str) -> Vec<Expr> {
    let all = match e {
        Expr::Call(_, u) => vec![(**u).clone()],
        Expr::Call2(_, a, b) => vec![difference(a, b)],
        Expr::Piecewise { pieces, .. } => pieces
            .iter()
            .flat_map(|(condition, _)| match condition {
                Condition::Compare { sides, .. } => {
                    sides.windows(2).filter_map(|p| Some(difference(p.first()?, p.last()?))).collect()
                }
                Condition::NonZero(_)
                | Condition::Defined(_)
                | Condition::Integer(_)
                | Condition::NotInteger(_) => Vec::new(),
            })
            .collect(),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Guarded(..) => Vec::new(),
    };
    all.into_iter().filter(|d| depends_on(d, x)).collect()
}

/// `e` with each ready decider written as what it is where `sign` says. `None` when that
/// isn't known.
pub(super) fn resolve(e: &Expr, x: &str, written: Option<&Expr>, sign: &SignOf<'_>) -> Option<Resolved> {
    let mut inner = Vec::new();
    for child in under(e) {
        ready(child, x, &mut inner);
    }
    if inner.is_empty() && decides(e, x) {
        return chosen(e, written, sign);
    }
    if !has_decider(e, x) {
        return Some(Resolved { value: Some(e.clone()), case: None });
    }
    let mut case = None;
    let mut gap = false;
    let mut part = |child: &Expr| -> Option<Expr> {
        let found = resolve(child, x, written, sign)?;
        case = case.or(found.case);
        gap |= found.value.is_none();
        Some(found.value.unwrap_or_else(|| child.clone()))
    };
    let value = if let Expr::Piecewise { pieces, otherwise } = e {
        // only its conditions: the values wait
        let pieces: Option<Vec<(Condition, Expr)>> = pieces
            .iter()
            .map(|(condition, value)| {
                let Condition::Compare { sides, ops } = condition else { return None };
                let sides = sides.iter().map(&mut part).collect::<Option<Vec<Expr>>>()?;
                Some((Condition::Compare { sides, ops: ops.clone() }, value.clone()))
            })
            .collect();
        Expr::Piecewise { pieces: pieces?, otherwise: otherwise.clone() }
    } else {
        let parts = children(e).into_iter().map(&mut part).collect::<Option<Vec<Expr>>>()?;
        e.with_children(parts)
    };
    Some(Resolved { value: (!gap).then_some(value), case })
}

/// A ready decider's value.
fn chosen(e: &Expr, written: Option<&Expr>, sign: &SignOf<'_>) -> Option<Resolved> {
    let plain = |value: Expr| Some(Resolved { value: Some(value), case: None });
    match e {
        Expr::Call(Func::Abs, u) => match sign(u)? {
            Ordering::Less => plain(Expr::negate((**u).clone())),
            Ordering::Equal | Ordering::Greater => plain((**u).clone()),
        },
        Expr::Call(Func::Sign, u) => plain(Expr::int(match sign(u)? {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        })),
        // min: a where a < b, else b; max: b where a < b, else a
        Expr::Call2(f @ (Func2::Min | Func2::Max), a, b) => {
            let below = sign(&difference(a, b))? == Ordering::Less;
            plain(if below == (*f == Func2::Min) { (**a).clone() } else { (**b).clone() })
        }
        Expr::Piecewise { pieces, otherwise } => {
            let index = |i: usize| (written == Some(e)).then_some(i);
            for (i, (condition, value)) in pieces.iter().enumerate() {
                let Condition::Compare { sides, ops } = condition else { return None };
                let mut holds = true;
                for (pair, op) in sides.windows(2).zip(ops) {
                    let [a, b] = pair else { return None };
                    if !op.admits(sign(&difference(a, b))?) {
                        holds = false;
                        break;
                    }
                }
                if holds {
                    return Some(Resolved { value: Some(value.clone()), case: index(i) });
                }
            }
            Some(Resolved { value: otherwise.as_deref().cloned(), case: index(pieces.len()) })
        }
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
        | Expr::Guarded(..) => None,
    }
}

pub(super) fn is_zero(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.is_int(0))
}

/// The sign of a number, if shown.
pub(super) fn number_sign(e: &Expr) -> Option<Ordering> {
    let e = simplify(e).to_expr();
    if is_zero(&e) {
        return Some(Ordering::Equal);
    }
    Canon::of(&e).and_then(|c| c.exact_sign()).or_else(|| enclose::sign(&e))
}

/// Whether `d` has a letter besides x.
fn lettered(d: &Expr, x: &str) -> bool {
    free_vars(d).iter().any(|v| v != x)
}

/// d = kx + c with k a number: k's sign and the root.
fn linear_root_of(d: &Expr, x: &str) -> Option<(Ordering, Expr)> {
    let slope = simplify(&diff(d, x).ok()?).to_expr();
    if !free_vars(&slope).is_empty() {
        return None;
    }
    let way = number_sign(&slope).filter(|s| s.is_ne())?;
    let at_zero = substitute(d, x, &Expr::int(0)).ok()?;
    let root = Expr::negate(Expr::bin(BinOp::Div, at_zero, slope));
    Some((way, simplify(&root).to_expr()))
}

fn same_number(a: &Expr, b: &Expr) -> bool {
    a == b || is_zero(&simplify(&difference(a, b)).to_expr())
}

pub(super) fn infinity(toward: i32) -> Expr {
    let inf = Expr::Const(Constant::Inf);
    if toward > 0 { inf } else { Expr::negate(inf) }
}

/// Candidates for where d may change sign: its roots, and those of what it divides by or
/// needs for a value.
fn candidates(d: &Expr, x: &str, range: &Range, found: &mut Vec<Expr>) -> Option<()> {
    zeros(d, x, range, found)?;
    if let Some((num, den)) = Canon::of(d).and_then(|c| over_one_denominator(&c))
        && let (Some(num), Some(den)) = (num.to_expr(), den.to_expr())
    {
        zeros(&num, x, range, found)?;
        zeros(&den, x, range, found)?;
    }
    for need in conditions_of(d).unwrap_or_default().iter().flat_map(needs) {
        zeros(&need.d, x, range, found)?;
    }
    Some(())
}

impl Splitter<'_> {
    /// The stretches of `e` from `lo` to `hi`, left to right.
    fn split(&mut self, e: &Expr, lo: &Expr, hi: &Expr, case: Option<usize>) -> Option<()> {
        let x = self.x;
        let mut found = Vec::new();
        ready(e, x, &mut found);
        if found.is_empty() {
            return self.push(lo, hi, Some(simplify(e).to_expr()), case);
        }
        let ds: Vec<Expr> = found.iter().flat_map(|node| deciding(node, x)).collect();
        // a floor or ceil in what decides may jump anywhere
        if ds.iter().any(|d| jumps(d, x)) {
            return None;
        }
        let points = if self.letter.is_some() || ds.iter().any(|d| lettered(d, x)) {
            self.letter_points(&ds, lo, hi)?
        } else {
            let range = Range::between(lo, hi);
            let mut all = Vec::new();
            for d in &ds {
                candidates(d, x, &range, &mut all)?;
            }
            let points = inside_in_order(all, lo, hi, Ordering::Less)?;
            // no stretch can be proven beside a root that isn't 0 once simplified (ln 3 of
            // eˣ − 3), and trying costs every precision
            let inner = points.get(1..points.len().saturating_sub(1)).unwrap_or_default();
            if !inner.iter().all(|at| ds.iter().any(|d| zero_or_pole(d, x, at))) {
                return None;
            }
            points
        };
        let written = self.written.clone();
        for pair in points.windows(2) {
            let [a, b] = pair else { return None };
            let sign = |d: &Expr| self.sign_on(d, a, b);
            let resolved = resolve(e, x, written.as_ref(), &sign)?;
            let case = case.or(resolved.case);
            match resolved.value {
                Some(value) => self.split(&value, a, b, case)?,
                None => self.push(a, b, None, case)?,
            }
        }
        Some(())
    }

    fn push(&mut self, lo: &Expr, hi: &Expr, value: Option<Expr>, case: Option<usize>) -> Option<()> {
        if self.stretches.len() >= MAX_STRETCHES {
            return None;
        }
        let (lo, hi) = (lo.clone(), hi.clone());
        self.stretches.push(Stretch { lo, hi, value, cases: case.into_iter().collect() });
        Some(())
    }

    /// The cuts where a letter is in what decides: one breakpoint, the same for all of them,
    /// and no other anywhere.
    fn letter_points(&mut self, ds: &[Expr], lo: &Expr, hi: &Expr) -> Option<Vec<Expr>> {
        for d in ds {
            let (_, root) = linear_root_of(d, self.x)?;
            match &self.letter {
                Some(known) if !same_number(known, &root) => return None,
                Some(_) => {}
                None => self.letter = Some(root),
            }
        }
        let at = self.letter.clone()?;
        let whole = infinite_bound(lo) == Some(-1) && infinite_bound(hi) == Some(1);
        let half = |end: &Expr, other: &Expr| infinite_bound(end).is_some() && *other == at;
        if whole && self.stretches.is_empty() {
            Some(vec![lo.clone(), at, hi.clone()])
        } else if half(lo, hi) || half(hi, lo) {
            Some(vec![lo.clone(), hi.clone()])
        } else {
            None
        }
    }

    /// The sign of `d` all over (lo, hi), proven; `Equal` when it is 0 as written.
    fn sign_on(&self, d: &Expr, lo: &Expr, hi: &Expr) -> Option<Ordering> {
        let x = self.x;
        if is_zero(&simplify(d).to_expr()) {
            return Some(Ordering::Equal);
        }
        if !depends_on(d, x) {
            return number_sign(d);
        }
        if let Some(at) = &self.letter {
            let (way, root) = linear_root_of(d, x)?;
            if !same_number(at, &root) {
                return None;
            }
            return Some(if infinite_bound(lo).is_some() { way.reverse() } else { way });
        }
        // factor by factor: the sign of 1/x or x·eˣ, which no interval shows up to 0
        match d {
            Expr::Neg(u) => return Some(self.sign_on(u, lo, hi)?.reverse()),
            Expr::Bin(op @ (BinOp::Mul | BinOp::Div), a, b) => {
                let (a, b) = (self.sign_on(a, lo, hi)?, self.sign_on(b, lo, hi)?);
                let divides_by_zero = *op == BinOp::Div && b == Ordering::Equal;
                return (!divides_by_zero).then(|| times(a, b));
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Bin(..)
            | Expr::Call(..)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => {}
        }
        proven_sign(d, x, lo, hi).or_else(|| sign_from_a_root(d, x, lo, hi))
    }

    /// Neighbours with the same integrand are one stretch.
    fn joined(&mut self) -> Vec<Stretch> {
        let mut out: Vec<Stretch> = Vec::new();
        for stretch in std::mem::take(&mut self.stretches) {
            match out.last_mut() {
                Some(last) if last.value == stretch.value => {
                    last.hi = stretch.hi;
                    last.cases.extend(stretch.cases);
                }
                Some(_) | None => out.push(stretch),
            }
        }
        out
    }
}

fn times(a: Ordering, b: Ordering) -> Ordering {
    match a {
        Ordering::Less => b.reverse(),
        Ordering::Equal => Ordering::Equal,
        Ordering::Greater => b,
    }
}

/// Whether d is 0 at `at` once simplified, or has no value there.
fn zero_or_pole(d: &Expr, x: &str, at: &Expr) -> bool {
    !defined_between(d, x, at, at) || substitute(d, x, at).is_ok_and(|put| is_zero(&simplify(&put).to_expr()))
}

/// The sign of `d` all over (lo, hi): read in the middle, then proven (`ends::inside`).
fn proven_sign(d: &Expr, x: &str, lo: &Expr, hi: &Expr) -> Option<Ordering> {
    let middle = span(lo, hi)?.middle;
    let way = enclose::over(d, Precision::new(64), x, &Interval::point(middle)).ok()?.sign()?;
    let signed = if way == Ordering::Greater { d.clone() } else { Expr::negate(d.clone()) };
    let above = Condition::Compare { sides: vec![signed, Expr::int(0)], ops: vec![Rel::Greater] };
    ends::inside(&[above], x, lo, hi).then_some(way)
}

/// Where d is 0 at an end and d′ keeps one sign, so does d: what shows eˣ − 2 > 0 from ln 2
/// on, which no interval does next to its root.
fn sign_from_a_root(d: &Expr, x: &str, lo: &Expr, hi: &Expr) -> Option<Ordering> {
    let root = |end: &Expr| {
        infinite_bound(end).is_none()
            && defined_between(d, x, end, end)
            && substitute(d, x, end).is_ok_and(|at| is_zero(&simplify(&at).to_expr()))
    };
    let after = root(lo);
    if !after && !root(hi) {
        return None;
    }
    // d must have a value all the way, not only its derivative
    if !conditions_of(d).is_some_and(|c| ends::inside(&c, x, lo, hi)) {
        return None;
    }
    let slope = simplify(&diff(d, x).ok()?).to_expr();
    let rising = proven_sign(&slope, x, lo, hi)?;
    Some(if after { rising } else { rising.reverse() })
}

/// The distinct piecewise functions of x in `e`.
fn piecewises<'e>(e: &'e Expr, x: &str, out: &mut Vec<&'e Expr>) {
    if matches!(e, Expr::Piecewise { .. }) && depends_on(e, x) && !out.contains(&e) {
        out.push(e);
    }
    for child in children(e) {
        piecewises(child, x, out);
    }
}

/// An integrand cut into its stretches.
pub(super) struct Cut {
    /// As written.
    pub(super) f: Expr,
    pub(super) written: Option<Expr>,
    pub(super) stretches: Vec<Stretch>,
    pub(super) letter: bool,
}

/// `f` cut from `lo` to `hi` (`lo` < `hi`); `None` when it has nothing to decide, is too
/// large, or isn't decided.
pub(super) fn cut(f: &Expr, x: &str, lo: &Expr, hi: &Expr) -> Option<Cut> {
    if !has_decider(f, x) || size(f) > MAX_SPLIT || depth(f) > MAX_SPLIT_DEPTH {
        return None;
    }
    let f = match expand_calculus(f).ok()? {
        Expr::Guarded(value, _) => *value,
        other => other,
    };
    let mut found = Vec::new();
    piecewises(&f, x, &mut found);
    let written = found.first().filter(|_| found.len() == 1).map(|&only| only.clone());
    let mut splitter = Splitter { x, written: written.clone(), letter: None, stretches: Vec::new() };
    splitter.split(&f, lo, hi, None)?;
    let stretches = splitter.joined();
    // a step left over (floor) may jump anywhere
    let steps = |s: &Stretch| s.value.as_ref().is_some_and(|v| jumps(v, x));
    if stretches.len() > MAX_BREAKPOINTS + 1 || stretches.iter().any(steps) {
        return None;
    }
    Some(Cut { f, written, stretches, letter: splitter.letter.is_some() })
}

fn jumps(e: &Expr, x: &str) -> bool {
    matches!(e, Expr::Call(Func::Floor | Func::Ceil, _) | Expr::Integrate { .. }) && depends_on(e, x)
        || children(e).into_iter().any(|c| jumps(c, x))
}
