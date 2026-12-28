//! Every zero of two equations in two unknowns over a rectangle, proven (front V, V2;
//! docs/design/confidence.md, "V2 as built").
//!
//! For F = (f, g) on a box X, with x̂ its middle and C an approximate inverse of the Jacobian
//! J at x̂, the Krawczyk operator is
//!
//! ```text
//! K(X) = x̂ − C·F(x̂) + (I − C·J(X))·(X − x̂)
//! ```
//!
//! For F continuously differentiable on X and any matrix C (R. E. Moore, R. B. Kearfott and
//! M. J. Cloud, "Introduction to Interval Analysis", SIAM 2009, §8.2; A. Neumaier,
//! "Interval Methods for Systems of Equations", Cambridge 1990, Theorem 5.1.8):
//!
//! - every zero of F in X is in K(X), so K(X) ∩ X = ∅ means there is none;
//! - K(X) inside the interior of X means there is exactly one zero in X, and it is in K(X).
//!
//! The rectangle is cut into boxes until each is decided. A box where f or g excludes 0 (on
//! the part of it where it has a value) holds none. A box that holds exactly one zero is
//! kept, and cut out of every later box, so no zero is counted twice; a zero on a cut is
//! caught by a box laid around it, wider than the boxes that meet there. A box that stays
//! undecided at the smallest width (a degenerate zero, a curve of them, the edge of a
//! domain) makes the whole search "can't tell": part of a rectangle is never claimed.
//!
//! The intervals are `exact::Span`'s short ones (`enclose/tape.rs`), so that thousands of
//! boxes cost little. Where the domain gives a sign (x > 0 under ln x), a box's ranges are
//! cut to it to show that it holds no zero; a zero is only ever claimed from the uncut ones,
//! which need a value all over the box. An exponential factor shared by every term of f is
//! divided out first:
//! it is never 0, and its range over a box far from 0 would hide the sign of the rest.
//!
//! Bounded: at most `MAX_BOXES` boxes and `MAX_WORK` operations, expressions of at most
//! `MAX_NODES` nodes, boxes no narrower than 2^-`MIN_BITS` of the rectangle.

use crate::cas::calculus::diff;
use crate::cas::certify::form::{with_exp, without_exp_factor};
use crate::cas::enclose::{Clip, Slot, Tape, Value};
use crate::cas::simplify;
use crate::exact::{Dyadic, Interval, Rational, Span};
use crate::lang::cause::Cause;
use crate::lang::expr::{Condition, Expr, Rel, size};
use crate::lang::number::Number;
use crate::lang::verdict::CantTell;

/// The most boxes looked at.
const MAX_BOXES: usize = 5000;

/// The most work, in operations run (a series counts for `tape`'s `SERIES_WORK`).
const MAX_WORK: usize = 300_000;

/// The most nodes of each function.
const MAX_NODES: usize = 600;

/// A box narrower than 2^-`MIN_BITS` of the rectangle's side isn't cut again.
const MIN_BITS: i32 = 30;

/// The rectangle is widened by 2^-`SLACK_BITS` of an end's size, so that a zero on an edge
/// is inside a box.
const SLACK_BITS: i32 = 30;

/// The most times a box that holds a zero is shrunk onto it.
const CONTRACTIONS: usize = 8;

/// A box, one range for each unknown.
type Box2 = [Span; 2];

/// Why the proof stops where it does.
#[derive(Debug, Clone, Copy)]
enum Stuck {
    /// f or g has no value at some of the box.
    Edge,
    /// f or g may not be differentiable on it.
    Kink,
    /// Both may be 0 and the box can't be shown to hold one zero or none.
    Flat,
}

impl Stuck {
    fn cause(self) -> Cause {
        match self {
            Stuck::Edge => Cause::DomainEdge,
            Stuck::Kink => Cause::NoDerivativeThere,
            Stuck::Flat => Cause::FlatRoot,
        }
    }
}

/// What a look at one box found.
enum Look {
    NoZero,
    /// Exactly one zero in the box, and it is in this.
    OneZero(Box2),
    /// Undecided; the operator's box where there is one.
    Unknown(Stuck, Option<Box2>),
}

struct Search {
    tape: Tape,
    /// Functions that must have a value where a zero is: the domain's (if any), and f and g
    /// as written where an exponential factor was divided out of them.
    domain: Vec<Slot>,
    /// Where f and g are.
    functions: [Slot; 2],
    /// ∂f_i/∂x_j.
    jacobian: [[Slot; 2]; 2],
    /// The operations up to f and g: what a first look takes.
    first: usize,
    values: Vec<Value>,
    /// The values up to f and g with the domain's signs, when they were asked for.
    cut: Vec<Value>,
    spent: usize,
    /// A zero's box this narrow each way isn't shrunk further.
    fine: [Dyadic; 2],
    /// Regions that hold exactly one zero, each with which of `zeros` it is.
    covers: Vec<(Box2, usize)>,
    /// A box for each zero found, once.
    zeros: Vec<Box2>,
}

/// The zeros of `f` = (f₀, f₁) = 0 in `inner` (a range for each of `names`), each in a box of
/// its own: all of them, proven. `outer` (holding `inner`) is where no other may be: the
/// ranges as they are shown, when those are rounded. A zero is left out where `domain`, if
/// given, has no value. `seeds` are points near which zeros are expected (a float search's):
/// they only order the work. `Err` when it isn't proven, with why.
pub fn zeros_in(
    f: [&Expr; 2],
    names: [&str; 2],
    domain: Option<&Expr>,
    inner: &[Interval; 2],
    outer: &[Interval; 2],
    seeds: &[[Rational; 2]],
) -> Result<Vec<[Interval; 2]>, CantTell> {
    let mut search = Search::new(f, names, domain)?;
    let mut start = [Span::whole(0); 2];
    for axis in 0..2 {
        let lo = outer[axis].lo().min(inner[axis].lo());
        let hi = outer[axis].hi().max(inner[axis].hi());
        start[axis] = Span { lo: span_of(&widened(lo, -1)?)?.lo, hi: span_of(&widened(hi, 1)?)?.hi };
    }
    search.fine =
        [0, 1].map(|i| width(start[i]).div(Dyadic::whole(1 << MIN_BITS), true).unwrap_or(Dyadic::ZERO));
    for seed in seeds {
        search.seed(start, seed)?;
    }
    search.cover(start)?;
    let mut held = Vec::new();
    for zero in &search.zeros {
        if let Some(zero) = placed(*zero, inner, outer)? {
            held.push(zero);
        }
    }
    Ok(held)
}

/// `end` moved out (`sign` −1 down, 1 up) by 2^-`SLACK_BITS` of its size (at least 1).
fn widened(end: &Rational, sign: i128) -> Result<Rational, Cause> {
    let size = if end.signum() < 0 { -end } else { end.clone() };
    Rational::integer(2)
        .pow(-SLACK_BITS)
        .and_then(|slack| slack.checked_mul(&size.max(Rational::ONE)))
        .and_then(|slack| slack.checked_mul(&Rational::integer(sign)))
        .and_then(|slack| end.checked_add(&slack))
        .ok_or(Cause::ProofNumbersTooBig)
}

fn span_of(q: &Rational) -> Result<Span, Cause> {
    Span::around(q).ok_or(Cause::ProofNumbersTooBig)
}

/// A zero's box as fractions where it is strictly inside `inner`, `None` where it is clear of what is
/// shown; an error where it is too near an end to say which.
fn placed(
    zero: Box2,
    inner: &[Interval; 2],
    outer: &[Interval; 2],
) -> Result<Option<[Interval; 2]>, CantTell> {
    let mut held = Vec::with_capacity(2);
    let mut outside = false;
    let mut near = false;
    for axis in 0..2 {
        let exact = |d: Dyadic| d.to_rational().ok_or(Cause::ProofNumbersTooBig);
        let (lo, hi) = (exact(zero[axis].lo)?, exact(zero[axis].hi)?);
        if lo > *inner[axis].lo() && hi < *inner[axis].hi() {
            held.push(Interval::new(lo, hi).expect("a box runs up"));
            continue;
        }
        let below = widened(inner[axis].lo(), -1)?.min(outer[axis].lo().clone());
        let above = widened(inner[axis].hi(), 1)?.max(outer[axis].hi().clone());
        if hi < below || lo > above {
            outside = true;
        } else {
            near = true;
        }
    }
    if outside {
        return Ok(None);
    }
    if near {
        return Err(Cause::RootNearEnd.into());
    }
    Ok(<[Interval; 2]>::try_from(held).ok())
}

fn half() -> Span {
    Span::whole(1).div(Span::whole(2)).expect("2 isn't 0")
}

/// A point near the middle of `x`, inside it.
fn middle(x: Span) -> Dyadic {
    let sum = Span::point(x.lo).add(Span::point(x.hi)).and_then(|s| s.mul(half()));
    sum.map_or(x.lo, |s| s.lo.max(x.lo).min(x.hi))
}

fn width(x: Span) -> Dyadic {
    x.hi.add(x.lo.neg(), true).unwrap_or(x.hi)
}

fn inside(k: Box2, x: Box2) -> bool {
    (0..2).all(|i| k[i].lo > x[i].lo && k[i].hi < x[i].hi)
}

fn within(k: Box2, x: Box2) -> bool {
    (0..2).all(|i| k[i].lo >= x[i].lo && k[i].hi <= x[i].hi)
}

fn meet(a: Box2, b: Box2) -> Option<Box2> {
    let mut both = a;
    for i in 0..2 {
        both[i] = Span { lo: a[i].lo.max(b[i].lo), hi: a[i].hi.min(b[i].hi) };
        if both[i].lo > both[i].hi {
            return None;
        }
    }
    Some(both)
}

/// The parts of `x` outside `cover`, when their interiors meet: at most four boxes.
fn without(x: Box2, cover: Box2) -> Option<Vec<Box2>> {
    if within(x, cover) {
        return Some(Vec::new());
    }
    if !(0..2).all(|i| x[i].lo < cover[i].hi && cover[i].lo < x[i].hi) {
        return None;
    }
    let mut parts = Vec::new();
    let [a, b] = x;
    if a.lo < cover[0].lo {
        parts.push([Span { lo: a.lo, hi: cover[0].lo }, b]);
    }
    if a.hi > cover[0].hi {
        parts.push([Span { lo: cover[0].hi, hi: a.hi }, b]);
    }
    let between = Span { lo: a.lo.max(cover[0].lo), hi: a.hi.min(cover[0].hi) };
    if b.lo < cover[1].lo {
        parts.push([between, Span { lo: b.lo, hi: cover[1].lo }]);
    }
    if b.hi > cover[1].hi {
        parts.push([between, Span { lo: cover[1].hi, hi: b.hi }]);
    }
    Some(parts)
}

/// What `domain`'s conditions say is never below 0 where `domain` has a value: u for each
/// u > 0 or u ≥ 0, written either way round. A `≠` or a comparison without a 0 says nothing.
fn never_below_zero(domain: &Expr) -> Vec<Expr> {
    let zero = |e: &Expr| matches!(e, Expr::Num(Number::Exact(q)) if q.signum() == 0);
    let mut known = Vec::new();
    for condition in simplify::domain(domain).unwrap_or_default() {
        let Condition::Compare { sides, ops } = condition else { continue };
        for (pair, op) in sides.windows(2).zip(ops) {
            let [a, b] = pair else { continue };
            let (high, low) = match op {
                Rel::Greater | Rel::GreaterEq => (a, b),
                Rel::Less | Rel::LessEq => (b, a),
            };
            if zero(low) {
                known.push(high.clone());
            } else if zero(high) {
                known.push(Expr::Neg(Box::new(low.clone())));
            }
        }
    }
    known
}

/// The box around `center` with half-width `radius` in each direction.
fn around(center: [Dyadic; 2], radius: [Dyadic; 2]) -> Option<Box2> {
    let one = |c: Dyadic, r: Dyadic| Some(Span { lo: c.add(r.neg(), false)?, hi: c.add(r, true)? });
    Some([one(center[0], radius[0])?, one(center[1], radius[1])?])
}

impl Search {
    fn new(f: [&Expr; 2], names: [&str; 2], domain: Option<&Expr>) -> Result<Search, CantTell> {
        let too_big = || CantTell::from(Cause::FunctionTooBigToProve);
        if f.iter().copied().chain(domain).any(|e| size(e) > MAX_NODES) {
            return Err(too_big());
        }
        let written = f.map(with_exp);
        let f = [0, 1].map(|i| without_exp_factor(&written[i]));
        let mut tape = Tape::new(names);
        for u in domain.map(never_below_zero).unwrap_or_default() {
            tape.assume_not_below_zero(&with_exp(&u));
        }
        let mut domain: Vec<Slot> =
            domain.map(|e| tape.read(&with_exp(e))).transpose()?.into_iter().collect();
        // what is divided out may have no value somewhere: e^(ln x) is 0 nowhere, but
        // isn't there for x < 0
        for (written, f) in written.iter().zip(&f) {
            if written != f {
                domain.push(tape.read(written)?);
            }
        }
        let functions = [tape.read(&f[0])?, tape.read(&f[1])?];
        let first = tape.len();
        let mut jacobian = [[0; 2]; 2];
        for (i, f) in f.iter().enumerate() {
            for (j, name) in names.iter().enumerate() {
                let d = diff(f, name).map_err(|_| Cause::NotDifferentiable)?;
                if size(&d) > 4 * MAX_NODES {
                    return Err(too_big());
                }
                jacobian[i][j] = tape.read(&d)?;
            }
        }
        Ok(Search {
            tape,
            domain,
            functions,
            jacobian,
            first,
            values: Vec::new(),
            cut: Vec::new(),
            spent: 0,
            fine: [Dyadic::ZERO; 2],
            covers: Vec::new(),
            zeros: Vec::new(),
        })
    }

    /// Runs the operations from `from` to `len` over `x`, keeping those before.
    fn run(&mut self, x: Box2, from: usize, len: usize) {
        self.spent += self.tape.work(len) - self.tape.work(from);
        self.tape.run(x, from, len, &mut self.values);
    }

    fn spent_out(&self) -> bool {
        self.spent > MAX_WORK || self.zeros.len() > MAX_BOXES / 8
    }

    /// Whether the domain's signs show that there is no zero in `x`, whose values up to f
    /// and g are in `values`. Nothing else is read from the cut ones.
    fn cut_away(&mut self, x: Box2) -> bool {
        match self.tape.clip(x, self.first, &self.values, &mut self.cut) {
            Clip::Uncut => false,
            Clip::Empty => true,
            Clip::From(from) => {
                self.spent += self.tape.work(self.first) - self.tape.work(from);
                let nothing = |at: &Slot| self.cut[*at].range.is_none();
                self.domain.iter().any(nothing)
                    || self.functions.iter().any(|&at| self.cut[at].range.is_none_or(|r| r.excludes_zero()))
            }
        }
    }

    /// Decides one box if it can.
    fn look(&mut self, x: Box2) -> Look {
        self.run(x, 0, self.first);
        let mut whole = true;
        let mut smooth = true;
        for &at in &self.domain {
            let v = self.values[at];
            if v.range.is_none() {
                return Look::NoZero;
            }
            whole &= v.whole;
        }
        for at in self.functions {
            let v = self.values[at];
            match v.range {
                None => return Look::NoZero,
                Some(r) if r.excludes_zero() => return Look::NoZero,
                Some(_) => {}
            }
            whole &= v.whole;
            smooth &= v.smooth;
        }
        if self.cut_away(x) {
            return Look::NoZero;
        }
        if !whole {
            return Look::Unknown(Stuck::Edge, None);
        }
        if !smooth {
            return Look::Unknown(Stuck::Kink, None);
        }
        self.run(x, self.first, self.tape.len());
        let mut over = [[Span::whole(0); 2]; 2];
        for (row, slots) in over.iter_mut().zip(self.jacobian) {
            for (entry, at) in row.iter_mut().zip(slots) {
                let v = self.values[at];
                match v.range.and_then(|r| r.finite()) {
                    Some(span) if v.whole => *entry = span,
                    Some(_) | None => return Look::Unknown(Stuck::Kink, None),
                }
            }
        }
        self.krawczyk(x, over)
    }

    /// The operator on `x`, J over it being `over`.
    fn krawczyk(&mut self, x: Box2, over: [[Span; 2]; 2]) -> Look {
        let center = [middle(x[0]), middle(x[1])];
        self.run(center.map(Span::point), 0, self.tape.len());
        let flat = Look::Unknown(Stuck::Flat, None);
        let finite = |at: Slot| self.values[at].range.and_then(|r| r.finite());
        let (Some(f0), Some(f1)) = (finite(self.functions[0]), finite(self.functions[1])) else {
            return flat;
        };
        let f = [f0, f1];
        let mut away = [Span::whole(0); 2];
        for j in 0..2 {
            let Some(step) = x[j].sub(Span::point(center[j])) else { return flat };
            away[j] = step;
        }
        // the mean value form of each alone
        for i in 0..2 {
            let form = over[i][0]
                .mul(away[0])
                .and_then(|a| a.add(over[i][1].mul(away[1])?))
                .and_then(|change| change.add(f[i]));
            if form.is_some_and(|v| !v.has_zero()) {
                return Look::NoZero;
            }
        }
        let mut at = [[Dyadic::ZERO; 2]; 2];
        for (row, slots) in at.iter_mut().zip(self.jacobian) {
            for (entry, slot) in row.iter_mut().zip(slots) {
                let Some(span) = finite(slot) else { return flat };
                *entry = middle(span);
            }
        }
        let Some(k) = operator(at, center, f, over, away) else { return flat };
        if meet(k, x).is_none() {
            Look::NoZero
        } else if inside(k, x) {
            Look::OneZero(k)
        } else {
            Look::Unknown(Stuck::Flat, Some(k))
        }
    }

    /// The box of a zero shrunk onto it.
    fn contract(&mut self, mut zero: Box2) -> Box2 {
        for _ in 0..CONTRACTIONS {
            let k = match self.look(zero) {
                Look::OneZero(k) | Look::Unknown(_, Some(k)) => k,
                Look::NoZero | Look::Unknown(_, None) => break,
            };
            let Some(both) = meet(k, zero) else { break };
            if both == zero {
                break;
            }
            zero = both;
            if (0..2).all(|i| width(zero[i]) <= self.fine[i]) {
                break;
            }
        }
        zero
    }

    /// Records that `cover` holds exactly one zero, in `zero`.
    fn keep(&mut self, cover: Box2, zero: Box2) -> Result<(), CantTell> {
        let zero = self.contract(zero);
        // a zero already known if one region that holds only one has both boxes
        let known =
            self.covers.iter().find(|&&(other, at)| within(zero, other) || within(self.zeros[at], cover));
        let at = match known {
            Some(&(_, at)) => at,
            None => {
                if self.zeros.iter().any(|other| meet(zero, *other).is_some()) {
                    return Err(Cause::FlatRoot.into());
                }
                self.zeros.push(zero);
                self.zeros.len() - 1
            }
        };
        self.covers.push((cover, at));
        Ok(())
    }

    /// Looks for a region around a float search's point that holds one zero: the larger,
    /// the less there is left to cut.
    fn seed(&mut self, all: Box2, at: &[Rational; 2]) -> Result<(), CantTell> {
        let center = [middle(span_of(&at[0])?), middle(span_of(&at[1])?)];
        if (0..2).any(|i| center[i] < all[i].lo || center[i] > all[i].hi) {
            return Ok(());
        }
        let point = center.map(Span::point);
        if self.covers.iter().any(|(c, _)| within(point, *c)) {
            return Ok(());
        }
        for shift in [32i64, 128, 1024, 1 << 14] {
            if self.spent_out() {
                return Err(Cause::TooManyBoxes.into());
            }
            let radius = |i: usize| width(all[i]).div(Dyadic::whole(shift), false);
            let (Some(a), Some(b)) = (radius(0), radius(1)) else { return Ok(()) };
            let Some(cover) = around(center, [a, b]) else { return Ok(()) };
            if let Look::OneZero(k) = self.look(cover) {
                return self.keep(cover, k);
            }
        }
        Ok(())
    }

    /// Cuts `all` until every part is decided.
    fn cover(&mut self, all: Box2) -> Result<(), CantTell> {
        let small = self.fine;
        // each box with the number of covers it is already clear of
        let mut boxes = vec![(all, 0)];
        let mut looked = 0;
        while let Some((x, clear)) = boxes.pop() {
            looked += 1;
            if looked > MAX_BOXES || self.spent_out() {
                return Err(Cause::TooManyBoxes.into());
            }
            let overlap = (clear..self.covers.len()).find_map(|i| Some((i, without(x, self.covers[i].0)?)));
            if let Some((i, parts)) = overlap {
                boxes.extend(parts.into_iter().map(|p| (p, i + 1)));
                continue;
            }
            let clear = self.covers.len();
            match self.look(x) {
                Look::NoZero => {}
                Look::OneZero(k) => self.keep(x, k)?,
                Look::Unknown(stuck, k) => {
                    let narrowed = k.and_then(|k| meet(k, x));
                    if let Some(near) = narrowed
                        && let Some((cover, k)) = self.lay_around(x, near)
                    {
                        self.keep(cover, k)?;
                        boxes.push((x, clear));
                    } else if let Some(near) = narrowed
                        && (0..2).any(|i| width(x[i]) > self.least(i))
                        && (0..2).all(|i| {
                            width(near[i]) <= width(x[i]).mul(shrunk(), false).unwrap_or(Dyadic::ZERO)
                        })
                    {
                        boxes.push((near, clear));
                    } else {
                        let (a, b) = cut(x, all, small).ok_or(stuck.cause())?;
                        boxes.push((b, clear));
                        boxes.push((a, clear));
                    }
                }
            }
        }
        Ok(())
    }

    /// The narrowest region laid around a zero.
    fn least(&self, i: usize) -> Dyadic {
        self.fine[i].mul(Dyadic::whole(1 << 10), true).unwrap_or(self.fine[i])
    }

    /// A region wider than `x`, around where its zero may be, that holds exactly one: for a
    /// zero on or near a side of `x`, which no amount of cutting brings inside a box.
    fn lay_around(&mut self, x: Box2, near: Box2) -> Option<(Box2, Box2)> {
        // where the operator has all but settled where the zero is, or the box is so small
        // that it has nowhere else to be
        let settled =
            (0..2).all(|i| width(near[i]).mul(Dyadic::whole(4), true).is_some_and(|w| w <= width(x[i])));
        let least = |i: usize| self.least(i);
        if !settled && !(0..2).all(|i| width(x[i]) <= least(i)) {
            return None;
        }
        let center = [middle(near[0]), middle(near[1])];
        // never thinner than `least`: a box the operator shrank may have no width at all
        let radius = [0, 1].map(|i| width(x[i]).max(least(i)));
        let cover = around(center, radius)?;
        match self.look(cover) {
            Look::OneZero(k) => Some((cover, k)),
            Look::NoZero | Look::Unknown(..) => None,
        }
    }
}

/// 3/4: a box the operator shrinks to less than this each way is taken as it shrank.
fn shrunk() -> Dyadic {
    Dyadic::whole(3).div(Dyadic::whole(4), false).expect("4 isn't 0")
}

/// `x` in two across its wider side (for `all`'s width there), at 63/128 and not the
/// middle, where the zeros of symmetric equations sit. `None` when it's too narrow.
fn cut(x: Box2, all: Box2, small: [Dyadic; 2]) -> Option<(Box2, Box2)> {
    let relative = |i: usize| width(x[i]).div(width(all[i]), true).unwrap_or(Dyadic::ZERO);
    let axis = usize::from(relative(1) > relative(0));
    if width(x[axis]) <= small[axis] {
        return None;
    }
    let part = Dyadic::whole(63).div(Dyadic::whole(128), false)?;
    let at = x[axis].lo.add(width(x[axis]).mul(part, false)?, false)?;
    if at <= x[axis].lo || at >= x[axis].hi {
        return None;
    }
    let (mut a, mut b) = (x, x);
    a[axis] = Span { lo: x[axis].lo, hi: at };
    b[axis] = Span { lo: at, hi: x[axis].hi };
    Some((a, b))
}

/// x̂ − C·F(x̂) + (I − C·J(X))·(X − x̂), C the inverse of `at` (J at x̂, about).
fn operator(
    at: [[Dyadic; 2]; 2],
    center: [Dyadic; 2],
    f: [Span; 2],
    over: [[Span; 2]; 2],
    away: [Span; 2],
) -> Option<Box2> {
    let [[a, b], [c, d]] = at.map(|row| row.map(Span::point));
    let det = a.mul(d)?.sub(b.mul(c)?)?;
    let entry = |v: Span| Some(Span::point(middle(v.div(det)?)));
    let inverse = [[entry(d)?, entry(b.neg())?], [entry(c.neg())?, entry(a)?]];
    let mut k = [Span::whole(0); 2];
    for i in 0..2 {
        let [p, q] = inverse[i];
        let mut sum = Span::point(center[i]).sub(p.mul(f[0])?.add(q.mul(f[1])?)?)?;
        for j in 0..2 {
            let identity = Span::whole(i64::from(i == j));
            let rest = identity.sub(p.mul(over[0][j])?.add(q.mul(over[1][j])?)?)?;
            sum = sum.add(rest.mul(away[j])?)?;
        }
        k[i] = sum;
    }
    Some(k)
}
