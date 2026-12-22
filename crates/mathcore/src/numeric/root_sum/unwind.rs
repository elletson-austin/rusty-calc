//! The unwound logarithm of `root_sum.rs` (I3i, mixed generators): ln S(x) for a complex S
//! that mixes several functions of x, continuous along the line.
//!
//! **The path.** The argument of S is followed from a fixed base point (a *seed*), outwards,
//! step by step. A step [a, b] is taken only when the box holding all of S([a, b]) (interval
//! arithmetic, `Range`) stays off 0: a box off 0 lies in a half-plane, so arg S turns by less
//! than π across it and the turn is exactly Arg(S(b)/S(a)). No crossing of the negative reals
//! can be missed, however the sample points fall. A step whose box holds 0 is halved, down to
//! a least width; then the walk stops. The walks are done once, when compiling; at a point x
//! the argument is arg S(a) + Arg(S(x)/S(a)) for the step [a, b] holding x. So F(x) depends on
//! x alone, and a sample needs no neighbours.
//!
//! Where no walk reaches (beyond a zero of S from every seed, outside the atoms' domain, or
//! past `FURTHEST`) the value is NaN: the branch isn't known there.

use std::f64::consts::{PI, TAU};
use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::lang::expr::{Func, Func2};
use crate::numeric::complex::Complex;
use crate::numeric::scalar::Scalar;

/// The base points, in the order they're tried; one already reached is skipped. Spread over
/// scales and both signs, so that domains such as x > 0, x > 1 or x < 0 hold one.
const SEEDS: [f64; 14] =
    [1.0, -1.0, 0.5, -0.5, 2.0, -2.0, 0.03125, -0.03125, 8.0, -8.0, 64.0, -64.0, 1024.0, -1024.0];

/// The most steps tried in one direction from one seed.
const MAX_STEPS: usize = 1 << 15;

/// The least width of a step, relative to 1 + |x|.
const LEAST_STEP: f64 = 1e-13;

/// How far a walk goes.
const FURTHEST: f64 = 1e12;

/// A box this close to 0, relative to the size of S's terms, holds 0 (rounding).
const NEAR_ZERO: f64 = 1e-12;

/// A zero of S is stepped over: the widths tried, relative to 1 + |x|, and how far S's
/// direction on the other side may be from ± its direction before, in radians.
const HOPS: [f64; 3] = [4e-12, 6.4e-11, 1e-9];
const HOP_TURN: f64 = 0.05;

/// The reals from lo to hi, rounded outwards: what the atoms are evaluated on over a step.
/// NaN ends are "no bound": undefined somewhere, or a function it can't bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Range {
    lo: f64,
    hi: f64,
}

impl Range {
    const NONE: Range = Range { lo: f64::NAN, hi: f64::NAN };

    /// The range from a to b (a ≤ b), both exact.
    pub(super) fn between(a: f64, b: f64) -> Range {
        Range { lo: a, hi: b }
    }

    /// lo to hi, each end moved two floats out (more than libm and one operation err by).
    fn out(lo: f64, hi: f64) -> Range {
        if lo.is_nan() || hi.is_nan() {
            return Range::NONE;
        }
        Range { lo: lo.next_down().next_down(), hi: hi.next_up().next_up() }
    }

    /// The range holding all of `values`.
    fn around(values: [f64; 4]) -> Range {
        if values.iter().any(|v| v.is_nan()) {
            return Range::NONE;
        }
        Range::out(
            values.iter().copied().fold(f64::INFINITY, f64::min),
            values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    }

    fn holds_zero(self) -> bool {
        !(self.lo > 0.0 || self.hi < 0.0)
    }

    fn middle(self) -> f64 {
        self.lo / 2.0 + self.hi / 2.0
    }

    fn size(self) -> f64 {
        self.lo.abs().max(self.hi.abs())
    }

    /// An increasing function, at both ends.
    fn rising(self, f: impl Fn(f64) -> f64) -> Range {
        Range::out(f(self.lo), f(self.hi))
    }
}

impl Add for Range {
    type Output = Range;
    fn add(self, o: Range) -> Range {
        Range::out(self.lo + o.lo, self.hi + o.hi)
    }
}

impl Sub for Range {
    type Output = Range;
    fn sub(self, o: Range) -> Range {
        Range::out(self.lo - o.hi, self.hi - o.lo)
    }
}

impl Mul for Range {
    type Output = Range;
    fn mul(self, o: Range) -> Range {
        Range::around([self.lo * o.lo, self.lo * o.hi, self.hi * o.lo, self.hi * o.hi])
    }
}

impl Div for Range {
    type Output = Range;
    fn div(self, o: Range) -> Range {
        if o.holds_zero() {
            return Range::NONE;
        }
        Range::around([self.lo / o.lo, self.lo / o.hi, self.hi / o.lo, self.hi / o.hi])
    }
}

impl Neg for Range {
    type Output = Range;
    fn neg(self) -> Range {
        Range { lo: -self.hi, hi: -self.lo }
    }
}

/// The evaluator run on ranges: each result holds every value the point evaluator gives on
/// the inputs' ranges, or is `NONE`.
impl Scalar for Range {
    fn constant(x: f64) -> Range {
        Range { lo: x, hi: x }
    }

    fn undefined() -> Range {
        Range::NONE
    }

    /// Only a single number is one (so a condition over a wider range fails: no bound).
    fn value(self) -> f64 {
        if self.lo == self.hi { self.lo } else { f64::NAN }
    }

    fn pow(self, exponent: Range) -> Range {
        let k = exponent.value();
        if k.fract() == 0.0 && k.abs() <= 1e6 {
            if k < 0.0 && self.holds_zero() {
                return Range::NONE;
            }
            let (a, b) = (self.lo.powf(k), self.hi.powf(k));
            // an even power turns at 0
            let turn = if k > 0.0 && k % 2.0 == 0.0 && self.holds_zero() { 0.0 } else { a };
            return Range::around([a, b, turn, turn]);
        }
        if self.lo > 0.0 {
            return (exponent * self.rising(f64::ln)).rising(f64::exp);
        }
        Range::NONE
    }

    fn apply(func: Func, u: Range) -> Range {
        match func {
            Func::Exp => u.rising(f64::exp),
            Func::Ln | Func::Log if u.lo > 0.0 => u.rising(f64::ln),
            Func::Atan => u.rising(f64::atan),
            Func::Sqrt if u.lo >= 0.0 => u.rising(f64::sqrt),
            Func::Abs if !u.holds_zero() => {
                if u.lo > 0.0 {
                    u
                } else {
                    -u
                }
            }
            Func::Abs => Range::around([0.0, -u.lo, u.hi, u.hi]),
            // outside the domain, or a function it has no bound for (`bounded`)
            Func::Ln
            | Func::Log
            | Func::Sqrt
            | Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Asin
            | Func::Acos
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Asinh
            | Func::Acosh
            | Func::Atanh
            | Func::Sec
            | Func::Csc
            | Func::Cot
            | Func::Asec
            | Func::Acsc
            | Func::Acot
            | Func::Sech
            | Func::Csch
            | Func::Coth
            | Func::Asech
            | Func::Acsch
            | Func::Acoth
            | Func::Cbrt
            | Func::Floor
            | Func::Ceil
            | Func::Sign
            | Func::Gamma
            | Func::Lgamma
            | Func::Digamma
            | Func::Factorial
            | Func::Erf
            | Func::Erfc => Range::NONE,
        }
    }

    fn apply2(_: Func2, _: Range, _: Range) -> Range {
        Range::NONE
    }
}

/// Whether the evaluator on ranges bounds this one-argument function.
pub(super) fn bounded(func: Func) -> bool {
    matches!(func, Func::Exp | Func::Ln | Func::Log | Func::Atan | Func::Sqrt | Func::Abs)
}

/// S over a range of x: the box holding its values, and the size of its terms (what rounding
/// is measured against).
pub(super) struct Boxed {
    pub(super) value: Complex<Range>,
    pub(super) size: f64,
}

impl Boxed {
    /// The sum of `terms`, each a coefficient and the factors' ranges.
    pub(super) fn sum(terms: impl Iterator<Item = (Complex<f64>, Range)>) -> Boxed {
        let mut value = Complex::real(Range::constant(0.0));
        let mut size = 0.0;
        for (c, product) in terms {
            value = value + Complex::new(Range::constant(c.re) * product, Range::constant(c.im) * product);
            size += c.abs() * product.size();
        }
        Boxed { value, size }
    }

    /// Finite and off 0.
    fn off_zero(&self) -> bool {
        let (re, im, margin) = (self.value.re, self.value.im, NEAR_ZERO * self.size);
        [re.lo, re.hi, im.lo, im.hi].iter().all(|v| v.is_finite())
            && (re.lo > margin || re.hi < -margin || im.lo > margin || im.hi < -margin)
    }

    /// The middle of the box over its own length: S's direction at a point.
    fn direction(&self) -> Complex<f64> {
        let middle = Complex::new(self.value.re.middle(), self.value.im.middle());
        let length = middle.abs();
        Complex::new(middle.re / length, middle.im / length)
    }
}

/// The end of a step: where, S's direction there, and its argument on the continuous branch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Knot {
    pub(super) x: f64,
    /// S(x)/|S(x)|.
    pub(super) direction: Complex<f64>,
    pub(super) theta: f64,
}

impl Knot {
    /// arg S at a neighbouring point where S's direction is `direction`: turned by less
    /// than π from here.
    fn turned_to(&self, direction: Complex<f64>) -> f64 {
        let (d, k) = (direction, self.direction);
        let turn = Complex::new(d.re * k.re + d.im * k.im, d.im * k.re - d.re * k.im).ln().im;
        self.theta + turn
    }
}

/// The steps taken: runs of knots, sorted, each run continuous from end to end.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Table {
    pieces: Vec<Vec<Knot>>,
    /// The steps over a zero of S: no value strictly inside one.
    gaps: Vec<(f64, f64)>,
}

/// The work left for all the walks of one root sum.
#[derive(Debug)]
pub(super) struct Work(pub(super) usize);

/// Why a table wasn't built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stopped {
    /// S is 0, too near it or not bounded at every seed.
    Nowhere,
    /// `Work` ran out.
    TooCostly,
}

impl Table {
    /// The run of knots whose ends hold x.
    fn piece(&self, x: f64) -> Option<&[Knot]> {
        let holds = |p: &&Vec<Knot>| p.first().is_some_and(|k| k.x <= x) && x <= p[p.len() - 1].x;
        self.pieces.iter().find(holds).map(Vec::as_slice)
    }

    /// The knot of the step holding x, if a walk reached x.
    pub(super) fn knot(&self, x: f64) -> Option<&Knot> {
        if self.gaps.iter().any(|&(a, b)| a < x && x < b) {
            return None;
        }
        let piece = self.piece(x)?;
        let after = piece.partition_point(|k| k.x <= x);
        piece.get(after - 1)
    }

    /// Walks from every seed not yet reached. `s(a, b)` is S over [a, b], at the cost of
    /// `cost` units of work.
    pub(super) fn build(
        s: &dyn Fn(f64, f64) -> Boxed,
        cost: usize,
        work: &mut Work,
    ) -> Result<Table, Stopped> {
        let mut table = Table::default();
        for seed in SEEDS {
            if table.piece(seed).is_none() {
                table.grow(seed, s, cost, work)?;
            }
        }
        if table.pieces.is_empty() {
            return Err(Stopped::Nowhere);
        }
        Ok(table)
    }

    /// The piece around `seed`, walked both ways, joined to a neighbour it reaches.
    fn grow(
        &mut self,
        seed: f64,
        s: &dyn Fn(f64, f64) -> Boxed,
        cost: usize,
        work: &mut Work,
    ) -> Result<(), Stopped> {
        work.0 = work.0.checked_sub(cost).ok_or(Stopped::TooCostly)?;
        let here = s(seed, seed);
        if !here.off_zero() {
            return Ok(());
        }
        let direction = here.direction();
        let start = Knot { x: seed, direction, theta: direction.ln().im };
        // where the new piece goes among the others
        let at = self.pieces.partition_point(|p| p[0].x < seed);
        let below = at.checked_sub(1).map(|i| self.pieces[i][self.pieces[i].len() - 1].x);
        let above = self.pieces.get(at).map(|p| p[0].x);
        let mut piece = walk(start, -1.0, below, s, cost, work, &mut self.gaps)?;
        piece.reverse();
        piece.push(start);
        piece.extend(walk(start, 1.0, above, s, cost, work, &mut self.gaps)?);
        let mut at = at;
        // reached a neighbour: the same point of the same path, so the branches differ by
        // whole turns, which the later piece takes off
        if below.is_some_and(|x| piece[0].x == x) {
            at -= 1;
            let mut joined = self.pieces.remove(at);
            append(&mut joined, &piece);
            piece = joined;
        }
        if above.is_some_and(|x| piece[piece.len() - 1].x == x) {
            let next = self.pieces.remove(at);
            append(&mut piece, &next);
        }
        self.pieces.insert(at, piece);
        Ok(())
    }
}

/// `next`, which starts where `piece` ends, added to it on `piece`'s branch.
fn append(piece: &mut Vec<Knot>, next: &[Knot]) {
    let turns = ((piece[piece.len() - 1].theta - next[0].theta) / TAU).round();
    piece.extend(next[1..].iter().map(|k| Knot { theta: k.theta + turns * TAU, ..*k }));
}

/// The knots from `start` (not included) towards `side` (±1), at most to `limit`; the zeros
/// stepped over go to `gaps`.
fn walk(
    start: Knot,
    side: f64,
    limit: Option<f64>,
    s: &dyn Fn(f64, f64) -> Boxed,
    cost: usize,
    work: &mut Work,
    gaps: &mut Vec<(f64, f64)>,
) -> Result<Vec<Knot>, Stopped> {
    let mut knots = Vec::new();
    let mut last = start;
    let mut width: f64 = 0.125;
    for _ in 0..MAX_STEPS {
        if last.x.abs() >= FURTHEST || Some(last.x) == limit {
            break;
        }
        let towards = |width: f64| {
            let x = last.x + side * width;
            limit.filter(|limit| (x - limit) * side >= 0.0).unwrap_or(x)
        };
        if width < LEAST_STEP * (1.0 + last.x.abs()) {
            let Some(over) = hop(&last, towards, s, cost, work)? else { break };
            gaps.push((last.x.min(over.x), last.x.max(over.x)));
            width = (over.x - last.x).abs();
            last = over;
            knots.push(last);
            continue;
        }
        let x = towards(width);
        work.0 = work.0.checked_sub(2 * cost).ok_or(Stopped::TooCostly)?;
        let (step, end) = (s(last.x.min(x), last.x.max(x)), s(x, x));
        if step.off_zero() && end.off_zero() {
            let direction = end.direction();
            last = Knot { x, direction, theta: last.turned_to(direction) };
            knots.push(last);
            width = (2.0 * width).min(0.5 * (1.0 + x.abs()));
        } else {
            width = (x - last.x).abs() / 2.0;
        }
    }
    Ok(knots)
}

/// The knot beyond a zero of S that the steps have closed in on from `last`, if it is one:
/// S is off 0 again just past it, pointing the same way or the opposite one (a zero of any
/// order, S ≈ a·(x − x₀)ᵏ). The argument carries on from before with that sign dropped: the
/// branch of ln|x − x₀|, which keeps a sum whose logs cancel there (Σ cₖ·k = 0) continuous.
/// `None` for anything else: the end of the atoms' domain, or S turning some other way.
fn hop(
    last: &Knot,
    towards: impl Fn(f64) -> f64,
    s: &dyn Fn(f64, f64) -> Boxed,
    cost: usize,
    work: &mut Work,
) -> Result<Option<Knot>, Stopped> {
    for width in HOPS {
        let x = towards(width * (1.0 + last.x.abs()));
        work.0 = work.0.checked_sub(cost).ok_or(Stopped::TooCostly)?;
        let end = s(x, x);
        if end.off_zero() {
            let direction = end.direction();
            let turn = last.turned_to(direction) - last.theta;
            let turn = turn - PI * (turn / PI).round();
            let there = Knot { x, direction, theta: last.theta + turn };
            return Ok((turn.abs() <= HOP_TURN).then_some(there));
        }
    }
    Ok(None)
}
