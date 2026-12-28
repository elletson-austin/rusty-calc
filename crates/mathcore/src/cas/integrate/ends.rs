//! Integrals improper at an end (docs/design/cas/c3-integration.md, "Improper at an end"):
//! whether a condition holds all over the open interval (`inside`), and what F does as t
//! nears an end from inside (`limit`). Nothing here is a general limit engine: F is read
//! term by term as c·xᵖ·|ln x|ᵏ·(ln |ln x|)ˡ with x = |t − s|, and what isn't of that
//! shape is "not known".

use std::cmp::Ordering;

use super::definite::{completed_square, inverse_values};

mod infinity;
mod logs;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::enclose::{self, Fail, Inside};
use crate::cas::factor::over_one_denominator;
use crate::cas::simplify::simplify;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Rel, children, free_vars, infinite_bound, size,
};
use crate::lang::number::Number;

/// How many derivatives are taken to find the order of a zero.
const MAX_ORDER: u32 = 4;

/// How deep `lead` reads F.
const MAX_LEAD_DEPTH: usize = 40;

/// The most conditions that fail at an end that are followed to it, and the largest
/// expression (in nodes) read at one: what bounds the work here.
const MAX_NEEDS: usize = 8;
const MAX_SIZE: usize = 200;

/// The points tried between the ends to break a need (k/8), and the precision there.
const SAMPLES: i128 = 8;
const SAMPLE_BITS: u64 = 32;

/// How often the middle of a range may be halved.
const HALVINGS: u32 = 4;

/// The cuts tried between an end and the other: 2⁻ʲ of the way along.
const CUTS: [u32; 4] = [1, 3, 6, 12];

/// How near the end a function must have a value for its behaviour to be read there.
const NEAR: u32 = 20;

const BITS: u64 = 64;

/// What F does as t nears an end from inside.
pub(super) enum Limit {
    Value(Expr),
    /// +∞ or −∞; at an infinite bound, or no limit at all.
    Infinite,
    Unknown,
}

/// One end of the integral, seen from inside.
struct End<'a> {
    t: &'a str,
    /// The end as written.
    at: &'a Expr,
    /// An interval around it, and one around the other end.
    here: Interval,
    there: Interval,
    /// 1 when t is above the end, −1 when below.
    side: i64,
}

impl<'a> End<'a> {
    /// The end `at` of the interval to `other`; `None` unless `at` is a number and `other`
    /// one shown to differ from it, or infinite.
    fn new(t: &'a str, at: &'a Expr, other: &Expr) -> Option<End<'a>> {
        let p = Precision::new(BITS);
        let nowhere = Interval::point(Rational::ZERO);
        let number = |e: &Expr| {
            (free_vars(e).is_empty() && enclose::series(e) <= enclose::MAX_SERIES)
                .then(|| enclose::over(e, p, t, &nowhere).ok())
                .flatten()
        };
        let here = number(at)?;
        // towards an infinite bound, the cuts are of the way to a point 1 off
        let there = match infinite_bound(other) {
            Some(toward) => {
                let edge = if toward > 0 { here.hi() } else { here.lo() };
                Interval::point(edge.checked_add(&Rational::integer(i128::from(toward)))?)
            }
            None => number(other)?,
        };
        let side = if here.hi() < there.lo() {
            1
        } else if there.hi() < here.lo() {
            -1
        } else {
            return None;
        };
        Some(End { t, at, here, there, side })
    }

    /// The point k/n of the way from this end to the other.
    fn between(&self, k: i128, n: i128) -> Option<Rational> {
        let step = self.there.lo().checked_sub(self.here.lo())?;
        let part = step.checked_mul(&Rational::new(k, n)?)?;
        self.here.lo().checked_add(&part)
    }

    /// The point 2⁻ʲ of the way from this end to the other.
    fn cut(&self, j: u32) -> Option<Rational> {
        self.between(1, 1_i128.checked_shl(j)?)
    }

    /// From the end to the cut: the end's own interval and the cut.
    fn range(&self, j: u32) -> Option<Interval> {
        Some(self.here.hull(&Interval::point(self.cut(j)?)))
    }

    /// The value of `e` at the end, simplified, when it can be put in.
    fn value(&self, e: &Expr) -> Option<Expr> {
        let put = substitute(e, self.t, self.at).ok()?;
        let found = simplify(&put).to_expr();
        let written = inverse_values(&found);
        Some(if written == found { found } else { simplify(&written).to_expr() })
    }

    /// Whether `e` has a value, within bounds, at every point of `range`.
    fn has_value(&self, e: &Expr, range: &Interval) -> Option<Interval> {
        if enclose::series(e) > enclose::MAX_SERIES {
            return None;
        }
        enclose::over(e, Precision::new(BITS), self.t, range).ok()
    }
}

// --- conditions over the open interval -------------------------------------------------

/// Whether every condition holds at every t strictly between `lo` and `hi` (an end may be
/// left out only as far as the condition needs it to).
pub(super) fn inside(conditions: &[Condition], t: &str, lo: &Expr, hi: &Expr) -> bool {
    if infinite_bound(lo).is_some() || infinite_bound(hi).is_some() {
        return infinity::inside(conditions, t, lo, hi);
    }
    let mut all: Vec<Need> = conditions.iter().flat_map(needs).collect();
    // the cheapest first, so that one that fails ends it early
    all.sort_by_key(|need| (enclose::series(&need.d), size(&need.d)));
    let mut left = MAX_NEEDS;
    all.iter().all(|need| {
        if need.closed_holds(t, lo, hi) {
            return true;
        }
        left = match left.checked_sub(1) {
            Some(left) => left,
            None => return false,
        };
        need.holds_inside(t, lo, hi)
    })
}

/// Whether some condition is shown not to hold by its value at a few points: then it
/// holds neither on the closed interval nor the open one, and nothing dearer is tried.
pub(super) fn broken(conditions: &[Condition], t: &str, lo: &Expr, hi: &Expr) -> bool {
    End::new(t, lo, hi)
        .is_some_and(|end| conditions.iter().flat_map(needs).any(|need| need.broken_between(&end)))
}

/// One thing a condition asks of one expression: ≠ 0, > 0 or ≥ 0.
pub(super) struct Need {
    pub(super) d: Expr,
    op: Want,
    /// The condition it is, for the closed intervals.
    condition: Condition,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    NonZero,
    Positive,
    NotNegative,
    /// Anything else: only where it holds on the closed interval.
    Closed,
}

impl Need {
    /// Whether the two ask the same.
    pub(super) fn same(&self, other: &Need) -> bool {
        self.op == other.op && self.condition == other.condition
    }
}

/// A condition as needs, one per comparison of a chain.
pub(super) fn needs(condition: &Condition) -> Vec<Need> {
    let closed = |c: &Condition| Need { d: Expr::int(0), op: Want::Closed, condition: c.clone() };
    let nonzero = |e: &Expr| {
        let e = numerator(zero_where(e));
        Need { d: e.clone(), op: Want::NonZero, condition: Condition::NonZero(e) }
    };
    match condition {
        Condition::NonZero(e) => vec![nonzero(e)],
        // tan, sec, cot and csc need their denominator
        Condition::Defined(Expr::Call(Func::Tan | Func::Sec, u)) => {
            vec![nonzero(&Expr::Call(Func::Cos, u.clone()))]
        }
        Condition::Defined(Expr::Call(Func::Cot | Func::Csc, u)) => {
            vec![nonzero(&Expr::Call(Func::Sin, u.clone()))]
        }
        Condition::Compare { sides, ops } => sides
            .windows(2)
            .zip(ops)
            .map(|(pair, op)| {
                let (greater, less, want) = match op {
                    Rel::Greater => (&pair[0], &pair[1], Want::Positive),
                    Rel::GreaterEq => (&pair[0], &pair[1], Want::NotNegative),
                    Rel::Less => (&pair[1], &pair[0], Want::Positive),
                    Rel::LessEq => (&pair[1], &pair[0], Want::NotNegative),
                };
                // |g| > 0 is g ≠ 0
                if let Expr::Call(Func::Abs, g) = greater
                    && want == Want::Positive
                    && matches!(less, Expr::Num(n) if n.is_int(0))
                {
                    return nonzero(g);
                }
                let d = Expr::bin(BinOp::Sub, greater.clone(), less.clone());
                let one =
                    Condition::Compare { sides: vec![pair[0].clone(), pair[1].clone()], ops: vec![*op] };
                Need { d, op: want, condition: one }
            })
            .collect(),
        Condition::Defined(_) | Condition::Integer(_) | Condition::NotInteger(_) => vec![closed(condition)],
    }
}

/// An expression that is 0 exactly where `e` is: √u, uʳ (r > 0 or not) and |u| are 0 where
/// u is, their domains being other conditions.
fn zero_where(e: &Expr) -> &Expr {
    match e {
        Expr::Call(Func::Sqrt | Func::Cbrt | Func::Abs, u) => zero_where(u),
        Expr::Bin(BinOp::Pow, u, r) if matches!(&**r, Expr::Num(Number::Exact(_))) => zero_where(u),
        other => other,
    }
}

/// For a quotient, what's on top: csc t + cot t is 0 where 1 + cos t is (its divisors are
/// other conditions), which can be followed to an end where the sum can't.
fn numerator(e: &Expr) -> Expr {
    let written = in_sines(e);
    let top = Canon::of(&written).and_then(|c| over_one_denominator(&c));
    match top.and_then(|(num, den)| Some((num.to_expr()?, den.to_expr()?))) {
        Some((num, den)) if den != Expr::int(1) => num,
        Some(_) | None => e.clone(),
    }
}

/// tan, cot, sec and csc written with sin and cos.
fn in_sines(e: &Expr) -> Expr {
    let parts = children(e);
    if parts.is_empty() {
        return e.clone();
    }
    let e = e.with_children(parts.into_iter().map(in_sines).collect());
    let Expr::Call(f, u) = &e else { return e };
    let call = |g: Func| Expr::call(g, (**u).clone());
    let ratio = |top: Expr, bottom: Expr| Expr::bin(BinOp::Div, top, bottom);
    if *f == Func::Tan {
        ratio(call(Func::Sin), call(Func::Cos))
    } else if *f == Func::Cot {
        ratio(call(Func::Cos), call(Func::Sin))
    } else if *f == Func::Sec {
        ratio(Expr::int(1), call(Func::Cos))
    } else if *f == Func::Csc {
        ratio(Expr::int(1), call(Func::Sin))
    } else {
        e
    }
}

impl Need {
    fn closed_holds(&self, t: &str, lo: &Expr, hi: &Expr) -> bool {
        // no interval can prove it where it is exactly 0, and trying costs every precision
        if self.zero_at(t, lo) || self.zero_at(t, hi) {
            return false;
        }
        let condition = completed_square(self.condition.clone(), t);
        enclose::holds_between(&[condition], t, lo, hi)
    }

    /// Whether the need is ≠ 0 or > 0 and its expression is exactly 0 at this bound.
    pub(super) fn zero_at(&self, t: &str, bound: &Expr) -> bool {
        matches!(self.op, Want::NonZero | Want::Positive)
            && infinite_bound(bound).is_none()
            && size(&self.d) <= MAX_SIZE
            && substitute(&self.d, t, bound).is_ok_and(|put| is_zero(&simplify(&put).to_expr()))
    }

    /// Whether some point shows the need doesn't hold: the wrong sign (or for ≠ 0 both
    /// signs, so a zero or a pole lies between), or between the ends a 0 or no value. A few
    /// points at a low precision. An end only says its sign: it may be left out.
    fn broken_between(&self, end: &End) -> bool {
        if self.op == Want::Closed || jumps(&self.d) || enclose::series(&self.d) > enclose::MAX_SERIES {
            return false;
        }
        let (mut above, mut below) = (false, false);
        for k in 0..=SAMPLES {
            let ends = k == 0 || k == SAMPLES;
            let at = if k == 0 {
                end.here.clone()
            } else if k == SAMPLES {
                end.there.clone()
            } else if let Some(q) = end.between(k, SAMPLES) {
                Interval::point(q)
            } else {
                return false;
            };
            match enclose::over(&self.d, Precision::new(SAMPLE_BITS), end.t, &at) {
                Ok(v) => {
                    above |= v.lo().signum() > 0;
                    below |= v.hi().signum() < 0;
                    let zero = !ends && v.lo().signum() == 0 && v.hi().signum() == 0;
                    let wrong = match self.op {
                        Want::NonZero => zero || (above && below),
                        Want::Positive => zero || below,
                        Want::NotNegative => below,
                        Want::Closed => false,
                    };
                    if wrong {
                        return true;
                    }
                }
                Err(Fail::Undefined) if !ends => return true,
                Err(Fail::Undefined | Fail::Never | Fail::Maybe) => {}
            }
        }
        false
    }

    /// Whether the need, which doesn't hold on the closed interval as one, holds between
    /// the ends. An end is left out only where the need fails at that very point, or is 0
    /// there: an interval next to a 0 may be too loose to say ≥ 0 (sin t from 0).
    fn holds_inside(&self, t: &str, lo: &Expr, hi: &Expr) -> bool {
        if self.op == Want::Closed || size(&self.d) > MAX_SIZE {
            return false;
        }
        let (Some(low), Some(high)) = (End::new(t, lo, hi), End::new(t, hi, lo)) else { return false };
        // the point from which the need holds up to the end, or the end itself when closed
        let from = |end: &End| -> Option<Expr> {
            let holds = self.closed_holds(t, end.at, end.at);
            if holds && !end.value(&self.d).is_some_and(|v| is_zero(&v)) {
                return Some(end.at.clone());
            }
            let cut = CUTS.into_iter().find(|&j| self.holds_near(end, j)).and_then(|j| end.cut(j));
            match cut {
                Some(cut) => Some(Expr::Num(Number::Exact(cut))),
                None => holds.then(|| end.at.clone()),
            }
        };
        let Some(a) = from(&low) else { return false };
        let Some(b) = from(&high) else { return false };
        self.holds_by_halves(t, &a, &b)
    }

    /// `closed_holds`, else on each half: an interval of sin over a wide range is loose.
    fn holds_by_halves(&self, t: &str, lo: &Expr, hi: &Expr) -> bool {
        if self.closed_holds(t, lo, hi) {
            return true;
        }
        let p = Precision::new(BITS);
        let around = Interval::point(Rational::ZERO);
        let number = |e: &Expr| enclose::over(e, p, t, &around).ok();
        let (Some(lo), Some(hi)) = (number(lo), number(hi)) else { return false };
        // the difference to be read, written so that t is in it once where it can be
        let condition = completed_square(self.condition.clone(), t);
        let d = match &condition {
            // one comparison, as `needs` splits a chain
            Condition::Compare { sides, ops } => {
                let ([a, b], [op]) = (&sides[..], &ops[..]) else { return false };
                match op {
                    Rel::Greater | Rel::GreaterEq => Expr::bin(BinOp::Sub, a.clone(), b.clone()),
                    Rel::Less | Rel::LessEq => Expr::bin(BinOp::Sub, b.clone(), a.clone()),
                }
            }
            Condition::NonZero(e) => e.clone(),
            Condition::Defined(_) | Condition::Integer(_) | Condition::NotInteger(_) => return false,
        };
        self.halves(&d, t, &lo.hull(&hi), HALVINGS)
    }

    /// Whether `d` has the sign the need wants on every part of `range`, halved where one
    /// reading doesn't say. At one precision: a loose interval is a wide one, not a coarse
    /// one, and most ranges that are asked here don't hold.
    fn halves(&self, d: &Expr, t: &str, range: &Interval, halvings: u32) -> bool {
        let found = enclose::over(d, Precision::new(BITS), t, range);
        let holds = match &found {
            Ok(v) => match self.op {
                Want::NonZero => v.sign().is_some(),
                Want::Positive => v.lo().signum() > 0,
                Want::NotNegative => v.lo().signum() >= 0,
                Want::Closed => false,
            },
            Err(Fail::Never) => return false,
            Err(Fail::Undefined | Fail::Maybe) => false,
        };
        if holds || halvings == 0 {
            return holds;
        }
        let Some(middle) =
            range.lo().checked_add(range.hi()).and_then(|sum| sum.checked_div(&Rational::integer(2)))
        else {
            return false;
        };
        let part = |lo: &Rational, hi: &Rational| {
            Interval::new(lo.clone(), hi.clone()).is_some_and(|half| self.halves(d, t, &half, halvings - 1))
        };
        part(range.lo(), &middle) && part(&middle, range.hi())
    }

    /// Whether the need holds from the cut to the end, the end left out. (With the end in,
    /// it fails: it does at the end itself.)
    fn holds_near(&self, end: &End, j: u32) -> bool {
        let Some(range) = end.range(j) else { return false };
        // ln t ≠ 0 as t nears 0: bounds with infinite ends
        if self.op == Want::NonZero
            && enclose::series(&self.d) <= enclose::MAX_SERIES
            && enclose::zeros_inside(&self.d, Precision::new(BITS), end.t, &range) == Ok(Inside::NonZero)
        {
            return true;
        }
        match sign_from_end(&self.d, end, &range, 1) {
            Some(Ordering::Greater) => true,
            Some(Ordering::Less) => self.op == Want::NonZero,
            Some(Ordering::Equal) | None => false,
        }
    }
}

/// The sign of `d` over `range` with the end left out, for a `d` that is 0 at the end: by
/// the mean value theorem, d(t) = d′(ξ)·(t − s), so the sign of d′ (itself found the same
/// way where it is 0 at the end too) gives d's.
fn sign_from_end(d: &Expr, end: &End, range: &Interval, order: u32) -> Option<Ordering> {
    if order > MAX_ORDER || jumps(d) || !is_zero(&end.value(d)?) {
        return None;
    }
    end.has_value(d, range)?;
    let slope = derivative(d, end.t)?;
    let found = match end.has_value(&slope, range).and_then(|v| v.sign()) {
        Some(sign) => sign,
        None => sign_from_end(&slope, end, range, order + 1)?,
    };
    Some(if end.side > 0 { found } else { found.reverse() })
}

/// de/dt, while it stays small enough to read.
fn derivative(e: &Expr, t: &str) -> Option<Expr> {
    diff(e, t).ok().filter(|found| size(found) <= MAX_SIZE)
}

// --- what F does at an end -------------------------------------------------------------

/// What `f` does as t nears `at` from the side of `other`, or goes off to it.
pub(super) fn limit(f: &Expr, t: &str, at: &Expr, other: &Expr) -> Limit {
    if let Some(toward) = infinite_bound(at) {
        return infinity::limit(f, t, toward);
    }
    let Some(end) = End::new(t, at, other) else { return Limit::Unknown };
    if size(f) > MAX_SIZE {
        return Limit::Unknown;
    }
    match by_terms(f, &end) {
        Limit::Unknown => logs::limit(f, &end).map_or(Limit::Unknown, Limit::Value),
        found => found,
    }
}

fn by_terms(f: &Expr, end: &End) -> Limit {
    let Some(found) = lead(f, end, 0) else { return Limit::Unknown };
    match found.rank().cmp(&Lead::flat()) {
        Ordering::Less => Limit::Value(Expr::int(0)),
        Ordering::Equal => Limit::Value(found.c),
        Ordering::Greater => match sign(&found.c) {
            Some(Ordering::Less | Ordering::Greater) => Limit::Infinite,
            Some(Ordering::Equal) | None => Limit::Unknown,
        },
    }
}

/// e/(xᵖ·|ln x|ᵏ·(ln |ln x|)ˡ) → c as x = |t − s| → 0. A c of 0 says only that e is
/// smaller than that.
struct Lead {
    p: Rational,
    k: Rational,
    l: Rational,
    c: Expr,
}

impl Lead {
    fn constant(c: Expr) -> Lead {
        Lead { p: Rational::ZERO, k: Rational::ZERO, l: Rational::ZERO, c }
    }

    /// How fast it grows: the greater is stronger.
    fn rank(&self) -> (Rational, Rational, Rational) {
        (-&self.p, self.k.clone(), self.l.clone())
    }

    /// The rank of a constant.
    fn flat() -> (Rational, Rational, Rational) {
        (Rational::ZERO, Rational::ZERO, Rational::ZERO)
    }

    fn vanishes(&self) -> bool {
        self.rank() < Lead::flat()
    }

    fn times(self, other: Lead) -> Option<Lead> {
        let c = if is_zero(&self.c) || is_zero(&other.c) {
            Expr::int(0)
        } else {
            tidy(Expr::bin(BinOp::Mul, self.c, other.c))
        };
        Some(Lead {
            p: self.p.checked_add(&other.p)?,
            k: self.k.checked_add(&other.k)?,
            l: self.l.checked_add(&other.l)?,
            c,
        })
    }

    /// The r-th power. A negative or fractional one needs c's sign.
    fn power(self, r: &Rational) -> Option<Lead> {
        let zero = is_zero(&self.c);
        let c = if r.is_integer() && r.signum() > 0 {
            tidy(Expr::bin(BinOp::Pow, self.c, Expr::Num(Number::Exact(r.clone()))))
        } else if zero && r.signum() > 0 {
            Expr::int(0)
        } else {
            let wanted = sign(&self.c)?;
            if wanted == Ordering::Equal || (!r.is_integer() && wanted == Ordering::Less) {
                return None;
            }
            tidy(Expr::bin(BinOp::Pow, self.c, Expr::Num(Number::Exact(r.clone()))))
        };
        Some(Lead { p: self.p.checked_mul(r)?, k: self.k.checked_mul(r)?, l: self.l.checked_mul(r)?, c })
    }

    /// The sum: the stronger term, or both where they grow alike.
    fn plus(self, other: Lead) -> Lead {
        match self.rank().cmp(&other.rank()) {
            Ordering::Greater => self,
            Ordering::Less => other,
            Ordering::Equal => Lead { c: tidy(Expr::bin(BinOp::Add, self.c, other.c)), ..self },
        }
    }

    fn negated(self) -> Lead {
        Lead { c: tidy(Expr::negate(self.c)), ..self }
    }
}

fn tidy(e: Expr) -> Expr {
    simplify(&e).to_expr()
}

fn is_zero(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.is_int(0))
}

/// The sign of a number, when it is decided.
fn sign(c: &Expr) -> Option<Ordering> {
    if !free_vars(c).is_empty() {
        return None;
    }
    Canon::of(c).and_then(|canon| canon.exact_sign()).or_else(|| enclose::sign(c))
}

/// Whether `e` has a jump that enclosing it wouldn't show.
fn jumps(e: &Expr) -> bool {
    matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign, _)) || children(e).into_iter().any(jumps)
}

/// What `e` does at the end. This only dispatches: its frames are on a recursion.
fn lead(e: &Expr, end: &End, depth: usize) -> Option<Lead> {
    if depth > MAX_LEAD_DEPTH {
        return None;
    }
    if !free_vars(e).contains(end.t) {
        return Some(Lead::constant(e.clone()));
    }
    if let Some(found) = smooth(e, end) {
        return Some(found);
    }
    let next = depth + 1;
    match e {
        Expr::Neg(a) => Some(lead(a, end, next)?.negated()),
        Expr::Bin(op, a, b) => of_binary(*op, a, b, end, next),
        Expr::Call(f, u) => of_call(*f, u, end, next),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// `e` with a value and derivatives at the end: its value there, or the first derivative
/// that isn't 0 (Taylor's theorem).
#[inline(never)]
fn smooth(e: &Expr, end: &End) -> Option<Lead> {
    let range = end.range(NEAR)?;
    if jumps(e) {
        return None;
    }
    end.has_value(e, &range)?;
    let value = end.value(e)?;
    if !is_zero(&value) {
        return Some(Lead::constant(value));
    }
    let mut slope = e.clone();
    let mut factorial = 1_i64;
    for n in 1..=MAX_ORDER {
        slope = derivative(&slope, end.t)?;
        factorial = factorial.checked_mul(i64::from(n))?;
        end.has_value(&slope, &range)?;
        let at_end = end.value(&slope)?;
        if is_zero(&at_end) {
            continue;
        }
        sign(&at_end)?;
        let turned = if end.side < 0 && n % 2 == 1 { -factorial } else { factorial };
        let c = tidy(Expr::bin(BinOp::Div, at_end, Expr::int(turned)));
        return Some(Lead { p: Rational::integer(i128::from(n)), ..Lead::constant(c) });
    }
    None
}

#[inline(never)]
fn of_binary(op: BinOp, a: &Expr, b: &Expr, end: &End, depth: usize) -> Option<Lead> {
    match op {
        BinOp::Add => Some(lead(a, end, depth)?.plus(lead(b, end, depth)?)),
        BinOp::Sub => Some(lead(a, end, depth)?.plus(lead(b, end, depth)?.negated())),
        BinOp::Mul => lead(a, end, depth)?.times(lead(b, end, depth)?),
        BinOp::Div => lead(a, end, depth)?.times(lead(b, end, depth)?.power(&-&Rational::ONE)?),
        BinOp::Pow => {
            if let Expr::Num(Number::Exact(r)) = b {
                return lead(a, end, depth)?.power(r);
            }
            // a constant base (e^u) or a constant limit of both
            let (base, exponent) = (lead(a, end, depth)?, lead(b, end, depth)?);
            let to = if exponent.vanishes() {
                Expr::int(0)
            } else if exponent.rank() == Lead::flat() {
                exponent.c
            } else {
                return None;
            };
            if base.rank() != Lead::flat() || sign(&base.c) != Some(Ordering::Greater) {
                return None;
            }
            Some(Lead::constant(tidy(Expr::bin(BinOp::Pow, base.c, to))))
        }
    }
}

#[inline(never)]
fn of_call(f: Func, u: &Expr, end: &End, depth: usize) -> Option<Lead> {
    let call = |g: Func| Expr::call(g, u.clone());
    let ratio = |top: Expr, bottom: Expr| lead(&Expr::bin(BinOp::Div, top, bottom), end, depth);
    match f {
        Func::Tan => ratio(call(Func::Sin), call(Func::Cos)),
        Func::Cot => ratio(call(Func::Cos), call(Func::Sin)),
        Func::Sec => ratio(Expr::int(1), call(Func::Cos)),
        Func::Csc => ratio(Expr::int(1), call(Func::Sin)),
        Func::Sqrt => lead(u, end, depth)?.power(&Rational::new(1, 2)?),
        Func::Cbrt => {
            let inner = lead(u, end, depth)?;
            let third = Rational::new(1, 3)?;
            let c = if is_zero(&inner.c) { Expr::int(0) } else { tidy(Expr::call(Func::Cbrt, inner.c)) };
            Some(Lead {
                p: inner.p.checked_mul(&third)?,
                k: inner.k.checked_mul(&third)?,
                l: inner.l.checked_mul(&third)?,
                c,
            })
        }
        Func::Abs => {
            let inner = lead(u, end, depth)?;
            Some(Lead { c: tidy(Expr::call(Func::Abs, inner.c)), ..inner })
        }
        Func::Ln | Func::Log => of_log(u, lead(u, end, depth)?, end, depth),
        // ±π/2 where u grows without bound
        Func::Atan => {
            let inner = lead(u, end, depth)?;
            if inner.rank() <= Lead::flat() {
                return if inner.vanishes() { Some(inner) } else { continuous(f, inner) };
            }
            let half_pi = Expr::bin(BinOp::Div, Expr::Const(Constant::Pi), Expr::int(2));
            match sign(&inner.c)? {
                Ordering::Greater => Some(Lead::constant(half_pi)),
                Ordering::Less => Some(Lead::constant(tidy(Expr::negate(half_pi)))),
                Ordering::Equal => None,
            }
        }
        // near 0 these are u itself
        Func::Sin | Func::Sinh | Func::Tanh | Func::Asin | Func::Asinh => {
            let inner = lead(u, end, depth)?;
            if inner.vanishes() {
                return Some(inner);
            }
            continuous(f, inner)
        }
        Func::Cos | Func::Cosh | Func::Exp | Func::Acos => continuous(f, lead(u, end, depth)?),
        Func::Acot
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => None,
    }
}

/// f(u) for u with a finite limit, f continuous there.
fn continuous(f: Func, inner: Lead) -> Option<Lead> {
    let to = if inner.vanishes() {
        Expr::int(0)
    } else if inner.rank() == Lead::flat() {
        inner.c
    } else {
        return None;
    };
    let value = tidy(Expr::call(f, to));
    let written = inverse_values(&value);
    Some(Lead::constant(if written == value { value } else { tidy(written) }))
}

/// ln u: −p·|ln x| where u is like xᵖ, k·ln |ln x| where it is like |ln x|ᵏ, and u − 1
/// where u → 1.
#[inline(never)]
fn of_log(u: &Expr, inner: Lead, end: &End, depth: usize) -> Option<Lead> {
    let number = |r: Rational| Expr::Num(Number::Exact(r));
    let grows = !inner.p.is_zero() || !inner.k.is_zero();
    if grows || !inner.l.is_zero() {
        if !grows || sign(&inner.c) != Some(Ordering::Greater) {
            return None;
        }
        return Some(if inner.p.is_zero() {
            Lead { l: Rational::ONE, ..Lead::constant(number(inner.k)) }
        } else {
            Lead { k: Rational::ONE, ..Lead::constant(number(-&inner.p)) }
        });
    }
    if is_zero(&tidy(Expr::bin(BinOp::Sub, inner.c.clone(), Expr::int(1)))) {
        let less_one = lead(&Expr::bin(BinOp::Sub, u.clone(), Expr::int(1)), end, depth)?;
        // 0 here would say nothing of which way ln u goes to 0, which is all that's asked
        return Some(less_one);
    }
    (sign(&inner.c) == Some(Ordering::Greater)).then(|| Lead::constant(tidy(Expr::call(Func::Ln, inner.c))))
}
