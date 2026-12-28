//! Every root in a range, proven (front V, V1; docs/design/confidence.md §5, "V1 as built").
//! The range is cut into boxes until each is decided by intervals with rational ends:
//!
//! - no root: f(X) excludes 0, or so does the mean value form f(x̂) + f′(X)·(X − x̂), or f is
//!   proven to have no value anywhere in X, or f′(X) excludes 0 (f is monotone on X) and f has
//!   one sign at both ends. On a box that runs over the edge of f's domain, f(X) is read on
//!   the part inside (`enclose::zeros_inside`): that can only prove there is no root;
//! - exactly one root: f′(X) excludes 0 and the signs at the ends differ.
//!
//! These are Krawczyk's two conclusions in one variable, on larger boxes: K(X) ⊆ int X needs a
//! monotone f with a sign change, and K(X) ∩ X = ∅ needs the mean value form to exclude 0.
//! The ends of boxes are chosen where f's sign is known, so no root is on one, and the boxes
//! (which only share ends) hold different roots.
//!
//! What is proven is about f as written: a quotient is read as numerator over denominator (a
//! root is where the numerator is 0 *and* the denominator isn't), a polynomial is replaced by
//! its square-free part (same roots, all simple, so it is always decided). Boxes that stay
//! undecided (a root of even order, a pole, a root at the edge of a domain, an interval of
//! roots) make the whole search "can't tell": `roots_in` never claims part of a range.
//!
//! Bounded: at most `MAX_BOXES` boxes and `MAX_WORK` units of evaluation, trees of at most
//! `MAX_NODES` nodes and `enclose::MAX_SERIES` series, boxes no narrower than 2^-`MIN_BITS`
//! of their size; the first box that can't be decided ends the search.

mod corner;
mod edge;
mod form;
pub(crate) mod plane;

use std::cmp::Ordering;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::certify::form::{fraction, square_free_part, with_exp, with_sign};
use crate::cas::enclose::{self, Fail, Inside};
use crate::cas::poly::Poly;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::cause::Cause;
use crate::lang::expr::{Expr, Func, children, size};
use crate::lang::number::Number;
use crate::lang::verdict::CantTell;

/// The most boxes looked at.
const MAX_BOXES: usize = 3000;

/// The most work, in units of one evaluated node (a series counts `SERIES_WORK` more).
const MAX_WORK: usize = 24_000;

/// The most work after the first edge of a domain is passed (`edge.rs`). The search used to
/// end at that box, so what's hard elsewhere in the range would now cost the whole
/// `MAX_WORK` on every keystroke; the functions an edge was all that stopped need far less.
const AFTER_EDGE_WORK: usize = 8_000;

/// What a series (sin, exp, ln, …) costs beside a plain node.
const SERIES_WORK: usize = 12;

/// A box holding an edge, stuck and no wider than 2^-`PROBE_BITS`, asks whether halving
/// it can ever end (`hopeless_at`): wider ones are mostly decided by a few more cuts.
const PROBE_BITS: i32 = 4;

/// The width of that question's boxes is 2^-`PROBE_DEPTH` of the edge's size: inside every
/// box the halving could reach (`MIN_BITS`).
const PROBE_DEPTH: i32 = 56;

/// The most nodes of the function and of its derivative.
const MAX_NODES: usize = 400;

/// A box narrower than 2^-`MIN_BITS` of its ends' size (at least 1) isn't cut again.
const MIN_BITS: i32 = 44;

/// The largest degree taken as a polynomial (and replaced by its square-free part).
const MAX_DEGREE: usize = 64;

/// The most a polynomial's square-free part may cost to work out, in `Poly::work`.
const MAX_POLY_WORK: usize = 20_000;

/// The range is widened by 2^-`SLACK_BITS` of an end's size, so that a root at an end is
/// inside a box, and one that close outside it isn't taken as settled.
const SLACK_BITS: i32 = 40;

/// Where a box is cut, in 128ths of its width: not the middle, where a root of a symmetric
/// equation sits, and the others for when f's sign isn't known at the first.
const CUTS: [i128; 5] = [63, 65, 48, 80, 71];

/// What one box was proved to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Certified {
    OneRoot,
    NoRoot,
    Unknown(Stuck),
}

/// Why a box isn't decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stuck {
    /// f has no value at some of it and may be 0 at the rest (a root at the edge of the
    /// domain, or beside a pole).
    Edge,
    /// f′ has no interval on it: a corner, a jump, an infinite slope.
    Undefined,
    /// The denominator may be 0 where the numerator is.
    Pole,
    /// Both f and f′ may be 0.
    Flat,
}

impl Stuck {
    fn cause(self) -> Cause {
        match self {
            Stuck::Edge => Cause::DomainEdge,
            Stuck::Undefined => Cause::NoDerivativeThere,
            Stuck::Pole => Cause::PoleNearRoot,
            Stuck::Flat => Cause::FlatRoot,
        }
    }
}

/// The function searched: f = num/den, roots where num is 0 and den is defined and isn't.
enum Function {
    /// A polynomial as written: its square-free part and that one's derivative.
    Poly {
        p: Poly,
        slope: Poly,
    },
    Parts {
        num: Expr,
        den: Option<Expr>,
        slope: Expr,
    },
}

/// One box [lo, hi], with num's sign at each end where it has a known one.
struct Cell {
    lo: Rational,
    hi: Rational,
    at_lo: Option<Ordering>,
    at_hi: Option<Ordering>,
}

struct Search {
    f: Function,
    var: String,
    /// What one evaluation of num and of its derivative cost.
    cost: usize,
    spent: usize,
    /// The most `spent` may come to.
    limit: usize,
    /// The edges of the domain not looked at yet (`edge.rs`), each with whether it has
    /// been asked about (`hopeless_at`).
    edges: Vec<(Rational, bool)>,
    /// The whole numbers asked about (`stuck_at_a_whole_number`).
    asked: Vec<Rational>,
}

/// The real roots of `f(var) = 0` in `inner`, each enclosed in a box of its own, smallest
/// first: all of them, proven. `outer` (holding `inner`) is where no other root may be: the
/// range as it is shown, when that is rounded. The boxes may reach a little past `inner`,
/// but each root is proven to be inside it. `Err` when any of that isn't proven, with why.
pub fn roots_in(f: &Expr, var: &str, inner: &Interval, outer: &Interval) -> Result<Vec<Interval>, CantTell> {
    let mut search = Search::new(f, var)?;
    let lo = search.outer_end(outer.lo().min(inner.lo()), -1)?;
    let hi = search.outer_end(outer.hi().max(inner.hi()), 1)?;
    let start = search.cell(lo, hi)?;
    // the parts of the range where a root would be outside `inner`, but too near to drop
    let guard_lo = widened(inner.lo(), -1).ok_or(Cause::ProofNumbersTooBig)?.min(outer.lo().clone());
    let guard_hi = widened(inner.hi(), 1).ok_or(Cause::ProofNumbersTooBig)?.max(outer.hi().clone());
    let range = (start.lo.clone(), start.hi.clone());
    let mut carved: Vec<(Rational, Rational)> = Vec::new();
    let mut cells = vec![start];
    let mut roots = Vec::new();
    let mut boxes = 0;
    while let Some(cell) = cells.pop() {
        // nothing but the edge itself is a root in a neighbourhood already decided
        if carved.iter().any(|(below, above)| *below <= cell.lo && cell.hi <= *above) {
            continue;
        }
        boxes += 1;
        if boxes > MAX_BOXES || search.spent > search.limit {
            return Err(Cause::TooManyBoxes.into());
        }
        match search.certify(&cell)? {
            Certified::NoRoot => {}
            Certified::OneRoot => {
                let after_lo = search.side(&cell, inner.lo())?;
                let before_hi = search.side(&cell, inner.hi())?;
                if after_lo != Some(Ordering::Less) && before_hi != Some(Ordering::Greater) {
                    if after_lo.is_none() || before_hi.is_none() {
                        return Err(Cause::RootNearEnd.into());
                    }
                    roots.push(Interval::new(cell.lo, cell.hi).expect("a box runs up"));
                } else {
                    // outside `inner`: dropped only when it's clear of it and of what's shown
                    let below = search.side(&cell, &guard_lo)?;
                    let above = search.side(&cell, &guard_hi)?;
                    if below != Some(Ordering::Less) && above != Some(Ordering::Greater) {
                        return Err(Cause::RootNearEnd.into());
                    }
                }
            }
            Certified::Unknown(stuck) => {
                // a root no box decides: the search would end there, fifty cuts later
                if let Some(never) = search.stuck_at_a_whole_number(&cell)? {
                    return Err(never.cause().into());
                }
                // an edge no halving would end at is decided now, not fifty cuts later
                let early = search.hopeless_at(&cell, &range)?;
                if early.is_none()
                    && let Some((left, right)) = search.split(&cell)?
                {
                    cells.push(right);
                    cells.push(left);
                    continue;
                }
                // only here, where the search would give up: what it decides by itself
                // is decided as if there were no edges
                let Some(i) = early.or_else(|| search.edge_in(&cell)) else {
                    return Err(stuck.cause().into());
                };
                // the cuts not made are allowed for, so what was proven after them still is
                let skipped = if early.is_some() { search.cuts_left(&cell) } else { 0 };
                let Some((at, beside)) = search.carve(i, &range) else {
                    return Err(stuck.cause().into());
                };
                let allowed = skipped.saturating_add(AFTER_EDGE_WORK);
                search.limit = search.limit.min(search.spent.saturating_add(allowed));
                if beside.root {
                    let root = Interval::point(at.clone());
                    if inner.contains(&at) {
                        roots.push(root);
                    } else if guard_lo <= at && at <= guard_hi {
                        return Err(Cause::RootNearEnd.into());
                    }
                }
                let above = at.checked_add(&beside.delta).ok_or(Cause::ProofNumbersTooBig)?;
                let below = at.checked_sub(&beside.delta).ok_or(Cause::ProofNumbersTooBig)?;
                // what's left of the box on each side of the neighbourhood
                if above < cell.hi {
                    cells.push(search.cell(above.clone(), cell.hi.clone())?);
                }
                if cell.lo < below {
                    cells.push(search.cell(cell.lo.clone(), below.clone())?);
                }
                carved.push((below, above));
            }
        }
    }
    // a root on an edge is found when its box is, not in its turn
    roots.sort_by(|a: &Interval, b: &Interval| a.lo().cmp(b.lo()));
    Ok(roots)
}

/// A box `roots_in` gave, halved on the root's side until it's too narrow to cut or f's
/// sign at no cut is known: for a root the float search didn't see.
#[must_use]
pub fn narrowed(f: &Expr, var: &str, root: &Interval) -> Interval {
    let Ok(mut search) = Search::new(f, var) else { return root.clone() };
    let Ok(mut cell) = search.cell(root.lo().clone(), root.hi().clone()) else { return root.clone() };
    // each cut takes at least 3/8 off, and a box can't be cut past 2^-MIN_BITS
    while search.spent <= MAX_WORK {
        let Ok(Some((left, right))) = search.split(&cell) else { break };
        cell = if left.at_lo != left.at_hi { left } else { right };
    }
    Interval::new(cell.lo, cell.hi).unwrap_or_else(|| root.clone())
}

/// `end` moved out (`sign` −1 down, 1 up) by 2^-`SLACK_BITS` of its size.
fn widened(end: &Rational, sign: i128) -> Option<Rational> {
    let slack = magnitude_or_one(end).checked_mul(&Rational::integer(2).pow(-SLACK_BITS)?)?;
    end.checked_add(&slack.checked_mul(&Rational::integer(sign))?)
}

fn magnitude_or_one(q: &Rational) -> Rational {
    let size = if q.signum() < 0 { -q } else { q.clone() };
    size.max(Rational::ONE)
}

/// Whether a box is too narrow to cut.
fn is_narrow(x: &Interval) -> bool {
    let Some(width) = x.hi().checked_sub(x.lo()) else { return true };
    let size = magnitude_or_one(x.lo()).max(magnitude_or_one(x.hi()));
    Rational::integer(2)
        .pow(-MIN_BITS)
        .and_then(|least| least.checked_mul(&size))
        .is_none_or(|least| width <= least)
}

/// The precision for a box: finer as it narrows, where the values get near 0.
fn precision(lo: &Rational, hi: &Rational) -> Precision {
    let halvings = hi.checked_sub(lo).map_or(0, |w| w.denom().bits().saturating_sub(w.numer().bits()));
    Precision::new(32 + 2 * halvings.min(70))
}

/// Exact Horner over an interval.
fn horner(p: &Poly, x: &Interval, precision: Precision) -> Result<Interval, Fail> {
    let mut value = Interval::point(Rational::ZERO);
    for c in p.coeffs().iter().rev() {
        value = precision
            .mul(&value, x)
            .and_then(|v| precision.add(&v, &Interval::point(c.clone())))
            .ok_or(Fail::Maybe)?;
    }
    Ok(value)
}

impl Search {
    fn new(f: &Expr, var: &str) -> Result<Search, CantTell> {
        if size(f) > MAX_NODES {
            return Err(Cause::FunctionTooBigToProve.into());
        }
        let (f, cost) = match square_free_part(f, var) {
            Some((p, slope)) => {
                let cost = 2 * p.coeffs().len();
                (Function::Poly { p, slope }, cost)
            }
            None => {
                let f = with_exp(f);
                let (num, den) = *fraction(&f).unwrap_or_else(|| Box::new((f.clone(), Expr::int(1))));
                let den = (!matches!(&den, Expr::Num(n) if n.is_int(1))).then_some(den);
                let slope = diff(&num, var).map_err(|_| Cause::NotDifferentiable)?;
                let slope = with_sign(&slope);
                let mut cost = 0;
                for e in [Some(&num), den.as_ref(), Some(&slope)].into_iter().flatten() {
                    let series = enclose::series(e);
                    if size(e) > MAX_NODES || series > enclose::MAX_SERIES {
                        return Err(Cause::FunctionTooBigToProve.into());
                    }
                    cost += size(e) + SERIES_WORK * series;
                }
                (Function::Parts { num, den, slope }, cost)
            }
        };
        let edges = match &f {
            Function::Poly { .. } => Vec::new(),
            Function::Parts { num, .. } => edge::edges(num, var),
        };
        let edges = edges.into_iter().map(|at| (at, false)).collect();
        Ok(Search { f, var: var.to_string(), cost, spent: 0, limit: MAX_WORK, edges, asked: Vec::new() })
    }

    /// Why no box holding the root at a whole number in the narrow box `cell` is ever
    /// decided, when it isn't: the narrowest box about it isn't (a flat root, `ln x + 1/x =
    /// 1` at 1, or a corner f turns at). Not an edge, whose neighbourhood may still be.
    /// Each whole number is asked about once.
    fn stuck_at_a_whole_number(&mut self, cell: &Cell) -> Result<Option<Stuck>, CantTell> {
        if !is_within(cell, PROBE_BITS) {
            return Ok(None);
        }
        let Some(below) = cell.hi.floor() else { return Ok(None) };
        let q = Rational::from(below);
        if q < cell.lo || self.asked.contains(&q) || self.edges.iter().any(|(at, _)| *at == q) {
            return Ok(None);
        }
        self.asked.push(q.clone());
        let Function::Parts { num, .. } = &self.f else { return Ok(None) };
        if !is_zero_at(num, &self.var, &q) {
            return Ok(None);
        }
        let tiny = probe_width(&q)?;
        let (lo, hi) = q.checked_sub(&tiny).zip(q.checked_add(&tiny)).ok_or(Cause::ProofNumbersTooBig)?;
        let spent = self.spent;
        let probe = self.cell(lo, hi)?;
        let found = self.certify(&probe)?;
        self.spent = spent;
        Ok(match found {
            Certified::Unknown(stuck) => Some(stuck),
            Certified::OneRoot | Certified::NoRoot => None,
        })
    }

    /// The first edge in `cell`, by its place in `edges`.
    fn edge_in(&self, cell: &Cell) -> Option<usize> {
        self.edges.iter().position(|(at, _)| cell.lo <= *at && *at <= cell.hi)
    }

    /// An edge in the narrow box `cell` that no halving ends at: a box beside it, narrower
    /// than any the halving reaches, can't be decided either, so none holding that one can.
    /// Each edge is asked about once.
    fn hopeless_at(&mut self, cell: &Cell, range: &(Rational, Rational)) -> Result<Option<usize>, CantTell> {
        if !is_within(cell, PROBE_BITS) {
            return Ok(None);
        }
        let Some(i) = self.edge_in(cell) else { return Ok(None) };
        let (at, asked) = self.edges[i].clone();
        if asked {
            return Ok(None);
        }
        self.edges[i].1 = true;
        let tiny = probe_width(&at)?;
        let (below, above) = (at.checked_sub(&tiny), at.checked_add(&tiny));
        let (below, above) = below.zip(above).ok_or(Cause::ProofNumbersTooBig)?;
        let spent = self.spent;
        let mut hopeless = false;
        for (lo, hi) in [(below, at.clone()), (at, above)] {
            if lo >= range.0 && hi <= range.1 {
                let probe = self.cell(lo, hi)?;
                hopeless = hopeless || matches!(self.certify(&probe)?, Certified::Unknown(_));
            }
        }
        // a question, not a part of the search: its limit stays what it was
        self.spent = spent;
        Ok(hopeless.then_some(i))
    }

    /// What halving `cell` down to the narrowest box would cost, roughly.
    fn cuts_left(&self, cell: &Cell) -> usize {
        let halvings = cell.hi.checked_sub(&cell.lo).map_or(0, |w| {
            u64::try_from(MIN_BITS)
                .unwrap_or(0)
                .saturating_sub(w.denom().bits().saturating_sub(w.numer().bits()))
        });
        usize::try_from(halvings).unwrap_or(0).saturating_mul(3 * self.cost / 2 + 3)
    }

    /// The neighbourhood of the `i`-th edge, when one is decided. Each is tried once.
    fn carve(&mut self, i: usize, range: &(Rational, Rational)) -> Option<(Rational, edge::Beside)> {
        let (at, _) = self.edges.remove(i);
        let Function::Parts { num, den, slope } = &self.f else { return None };
        self.spent = self.spent.saturating_add(3 * self.cost);
        let room = (at.checked_sub(&range.0)?, range.1.checked_sub(&at)?);
        let found = edge::beside(num, den.as_ref(), slope, &self.var, &at, (&room.0, &room.1))?;
        Some((at, found))
    }

    /// num over `x`.
    fn num(&mut self, x: &Interval, p: Precision) -> Result<Interval, Fail> {
        self.spent = self.spent.saturating_add(self.cost / 2 + 1);
        match &self.f {
            Function::Poly { p: poly, .. } => horner(poly, x, p),
            Function::Parts { num, .. } => enclose::over(num, p, &self.var, x),
        }
    }

    /// num′ over `x`.
    fn slope(&mut self, x: &Interval, p: Precision) -> Result<Interval, Fail> {
        self.spent = self.spent.saturating_add(self.cost / 2 + 1);
        match &self.f {
            Function::Poly { slope, .. } => horner(slope, x, p),
            Function::Parts { slope, .. } => enclose::over(slope, p, &self.var, x),
        }
    }

    /// den over `x` (1 when there is none).
    fn den(&mut self, x: &Interval, p: Precision) -> Result<Interval, Fail> {
        match &self.f {
            Function::Parts { den: Some(den), .. } => {
                self.spent = self.spent.saturating_add(self.cost / 3 + 1);
                enclose::over(den, p, &self.var, x)
            }
            Function::Parts { den: None, .. } | Function::Poly { .. } => Ok(Interval::point(Rational::ONE)),
        }
    }

    /// Where num may be 0 on the part of `x` where it has a value.
    fn num_inside(&mut self, x: &Interval, p: Precision) -> Result<Inside, CantTell> {
        self.spent = self.spent.saturating_add(self.cost / 2 + 1);
        match &self.f {
            Function::Poly { .. } => Ok(Inside::MayVanish),
            Function::Parts { num, .. } => {
                enclose::zeros_inside(num, p, &self.var, x).map_err(|_| Cause::NoIntervalBounds.into())
            }
        }
    }

    /// Whether den is proven to have no value anywhere on `x`.
    fn den_nowhere(&mut self, x: &Interval, p: Precision) -> Result<bool, CantTell> {
        match &self.f {
            Function::Parts { den: Some(den), .. } => {
                self.spent = self.spent.saturating_add(self.cost / 3 + 1);
                let found =
                    enclose::zeros_inside(den, p, &self.var, x).map_err(|_| Cause::NoIntervalBounds)?;
                Ok(found == Inside::Nowhere)
            }
            Function::Parts { den: None, .. } | Function::Poly { .. } => Ok(false),
        }
    }

    /// num's sign at the point `q`, when the intervals show one.
    fn sign_at(&mut self, q: &Rational, p: Precision) -> Result<Option<Ordering>, CantTell> {
        match self.num(&Interval::point(q.clone()), p) {
            Ok(v) => Ok(v.sign()),
            Err(Fail::Never) => Err(Cause::NoIntervalBounds.into()),
            Err(Fail::Undefined | Fail::Maybe) => Ok(None),
        }
    }

    /// Where the search starts or ends: `end` moved out a little, so that a root at it is
    /// inside a box; `end` itself when f has no sign there (past the edge of its domain).
    fn outer_end(&mut self, end: &Rational, sign: i128) -> Result<Rational, CantTell> {
        let out = widened(end, sign).ok_or(Cause::ProofNumbersTooBig)?;
        let shown = self.sign_at(&out, Precision::new(128))?;
        Ok(if shown.is_some() { out } else { end.clone() })
    }

    /// A box with f's sign at its ends worked out finely: the range's own ends may be a
    /// hair from a root.
    fn cell(&mut self, lo: Rational, hi: Rational) -> Result<Cell, CantTell> {
        let p = Precision::new(128);
        let at_lo = self.sign_at(&lo, p)?;
        let at_hi = self.sign_at(&hi, p)?;
        Ok(Cell { lo, hi, at_lo, at_hi })
    }

    /// Whether num, continuous on `x` with corners at a few points, rises all the way or
    /// falls all the way (`corner.rs`). Counted only when it decides: a box it can't is
    /// cut as before, within the same limit.
    fn one_way_through(&mut self, cell: &Cell, x: &Interval, p: Precision) -> bool {
        let Some((at_lo, at_hi)) = cell.at_lo.zip(cell.at_hi) else { return false };
        let Function::Parts { num, slope, .. } = &self.f else { return false };
        let rising = (at_lo != at_hi).then_some(at_lo == Ordering::Less);
        let found = corner::one_way((num, slope), &self.var, x, rising, p);
        if found {
            self.spent = self.spent.saturating_add(self.cost / 2 + 1);
        }
        found
    }

    /// Why num may not be smooth all over `x` (`kink`; everywhere else a function that has
    /// an interval is differentiable: asin and powers need their argument strictly inside).
    fn kink(&mut self, x: &Interval, p: Precision) -> Option<Stuck> {
        match &self.f {
            Function::Poly { .. } => None,
            Function::Parts { num, .. } => kink(num, &self.var, x, p),
        }
    }

    fn certify(&mut self, cell: &Cell) -> Result<Certified, CantTell> {
        let x = Interval::new(cell.lo.clone(), cell.hi.clone()).expect("a box runs up");
        let p = precision(&cell.lo, &cell.hi);
        let value = self.num(&x, p);
        match &value {
            Ok(v) if v.sign().is_some() => return Ok(Certified::NoRoot),
            Err(Fail::Undefined) => return Ok(Certified::NoRoot),
            Err(Fail::Never) => return Err(Cause::NoIntervalBounds.into()),
            Ok(_) => {}
            // it may run over the edge of the domain: is there a root on the part inside?
            Err(Fail::Maybe) => match self.num_inside(&x, p)? {
                Inside::Nowhere | Inside::NonZero => return Ok(Certified::NoRoot),
                Inside::MayVanish => {}
            },
        }
        let den = match self.den(&x, p) {
            Ok(v) => v.sign().is_some(),
            Err(Fail::Undefined) => return Ok(Certified::NoRoot),
            Err(Fail::Never) => return Err(Cause::NoIntervalBounds.into()),
            Err(Fail::Maybe) => {
                if self.den_nowhere(&x, p)? {
                    return Ok(Certified::NoRoot);
                }
                false
            }
        };
        // from here on f must have a value, and a derivative, all over the box
        if value.is_err() {
            return Ok(Certified::Unknown(Stuck::Edge));
        }
        if let Some(stuck) = self.kink(&x, p) {
            // at a corner f has no derivative, but it may still go one way through it
            return Ok(match stuck {
                Stuck::Undefined if self.one_way_through(cell, &x, p) => by_ends(cell, den),
                Stuck::Edge | Stuck::Undefined | Stuck::Pole | Stuck::Flat => Certified::Unknown(stuck),
            });
        }
        let slope = match self.slope(&x, p) {
            Ok(v) => v,
            Err(Fail::Never) => return Err(Cause::NoIntervalBounds.into()),
            Err(Fail::Undefined | Fail::Maybe) => return Ok(Certified::Unknown(Stuck::Undefined)),
        };
        if slope.sign().is_some() {
            return Ok(by_ends(cell, den));
        }
        if self.mean_value_excludes(&x, &slope, p)? {
            return Ok(Certified::NoRoot);
        }
        Ok(Certified::Unknown(if den { Stuck::Flat } else { Stuck::Pole }))
    }

    /// Whether f(x̂) + f′(X)·(X − x̂) excludes 0, x̂ the middle of X: then no root is in X.
    fn mean_value_excludes(
        &mut self,
        x: &Interval,
        slope: &Interval,
        p: Precision,
    ) -> Result<bool, CantTell> {
        let half = Rational::new(1, 2).expect("2 isn't 0");
        let Some(middle) = x.lo().checked_add(x.hi()).and_then(|s| s.checked_mul(&half)) else {
            return Ok(false);
        };
        let middle = Interval::point(middle);
        let Ok(at) = self.num(&middle, p) else { return Ok(false) };
        let form =
            p.sub(x, &middle).and_then(|step| p.mul(slope, &step)).and_then(|change| p.add(&at, &change));
        Ok(form.is_some_and(|v| v.sign().is_some()))
    }

    /// The box's two halves, cut where num's sign is known (or it has no value), so that no
    /// root is on the cut; at the first cut when none is (a range too wide for `sin`: a box
    /// with an end of unknown sign is never taken to hold a root by its ends). `None` when
    /// it's too narrow.
    fn split(&mut self, cell: &Cell) -> Result<Option<(Cell, Cell)>, CantTell> {
        let x = Interval::new(cell.lo.clone(), cell.hi.clone()).expect("a box runs up");
        if is_narrow(&x) {
            return Ok(None);
        }
        let p = precision(&cell.lo, &cell.hi);
        let mut chosen = None;
        for cut in CUTS {
            if self.spent > self.limit {
                return Err(Cause::TooManyBoxes.into());
            }
            let Some(at) = cut_point(&cell.lo, &cell.hi, cut) else { return Ok(None) };
            let value = self.num(&Interval::point(at.clone()), p);
            match value {
                Ok(v) => match v.sign() {
                    Some(sign) => {
                        chosen = Some((at, Some(sign)));
                        break;
                    }
                    None => chosen = chosen.or(Some((at, None))),
                },
                Err(Fail::Undefined) => {
                    chosen = Some((at, None));
                    break;
                }
                Err(Fail::Never) => return Err(Cause::NoIntervalBounds.into()),
                Err(Fail::Maybe) => chosen = chosen.or(Some((at, None))),
            }
        }
        let Some((at, sign)) = chosen else { return Ok(None) };
        let left = Cell { lo: cell.lo.clone(), hi: at.clone(), at_lo: cell.at_lo, at_hi: sign };
        let right = Cell { lo: at, hi: cell.hi.clone(), at_lo: sign, at_hi: cell.at_hi };
        Ok(Some((left, right)))
    }

    /// Where the one root of a certified box is beside `end`: `Greater` for above, `Less`
    /// below, `Equal` at it, `None` when that isn't shown.
    fn side(&mut self, cell: &Cell, end: &Rational) -> Result<Option<Ordering>, CantTell> {
        if *end <= cell.lo {
            return Ok(Some(Ordering::Greater));
        }
        if *end >= cell.hi {
            return Ok(Some(Ordering::Less));
        }
        // monotone, with a sign change: the root is where the sign turns from the low end's
        let p = precision(&cell.lo, &cell.hi);
        for p in [p, Precision::new(256)] {
            if let Some(sign) = self.sign_at(end, p)? {
                let below = Some(sign) == cell.at_lo;
                return Ok(Some(if below { Ordering::Greater } else { Ordering::Less }));
            }
        }
        Ok(self.is_root(end).then_some(Ordering::Equal))
    }

    /// Whether num is exactly 0 at `q`.
    fn is_root(&mut self, q: &Rational) -> bool {
        match &self.f {
            Function::Poly { p, .. } => p.eval(q).is_some_and(|v| v.is_zero()),
            Function::Parts { num, .. } => is_zero_at(num, &self.var, q),
        }
    }
}

/// The width of a question's box beside `at`.
fn probe_width(at: &Rational) -> Result<Rational, CantTell> {
    let width = Rational::integer(2).pow(-PROBE_DEPTH).and_then(|t| t.checked_mul(&magnitude_or_one(at)));
    Ok(width.ok_or(Cause::ProofNumbersTooBig)?)
}

/// Whether `e` has a value at `q` and the exact forms give 0.
fn is_zero_at(e: &Expr, var: &str, q: &Rational) -> bool {
    let there = enclose::over(e, Precision::new(64), var, &Interval::point(q.clone()));
    // the exact forms are asked only where the interval can't say it isn't 0
    there.is_ok_and(|v| v.sign().is_none_or(Ordering::is_eq))
        && substitute(e, var, &Expr::Num(Number::Exact(q.clone())))
            .ok()
            .and_then(|at| Canon::of(&at))
            .and_then(|c| c.exact_number())
            .is_some_and(|v| v.is_zero())
}

/// Whether `cell` is no wider than 2^-`bits`.
fn is_within(cell: &Cell, bits: i32) -> bool {
    let width = cell.hi.checked_sub(&cell.lo);
    width.zip(Rational::integer(2).pow(-bits)).is_some_and(|(width, wide)| width <= wide)
}

/// What a box where num goes one way holds, by its signs at the ends; `den` says the
/// denominator is proven not 0 on it.
fn by_ends(cell: &Cell, den: bool) -> Certified {
    match (cell.at_lo, cell.at_hi) {
        (Some(a), Some(b)) if a == b => Certified::NoRoot,
        (Some(_), Some(_)) if den => Certified::OneRoot,
        (Some(_), Some(_)) => Certified::Unknown(Stuck::Pole),
        (None, Some(_) | None) | (Some(_), None) => Certified::Unknown(Stuck::Flat),
    }
}

/// lo + (hi − lo)·cut/128, rounded down to a multiple of a power of two about a 256th of the
/// width or less, so ends stay short.
fn cut_point(lo: &Rational, hi: &Rational, cut: i128) -> Option<Rational> {
    let width = hi.checked_sub(lo)?;
    let at = lo.checked_add(&width.checked_mul(&Rational::new(cut, 128)?)?)?;
    // 2^(e − 1) < width < 2^(e + 1)
    let e = i64::try_from(width.numer().bits()).ok()? - i64::try_from(width.denom().bits()).ok()?;
    let grid = Rational::integer(2).pow(i32::try_from(e - 10).ok()?)?;
    let at = Rational::from(at.checked_div(&grid)?.floor()?).checked_mul(&grid)?;
    (*lo < at && at < *hi).then_some(at)
}

/// Why `e` may not be differentiable all over `x`: |u|, ∛u or sign u needs u ≠ 0, √u
/// needs it too (there it is the edge of the domain), ⌊u⌋ and ⌈u⌉ need u to pass no whole
/// number.
fn kink(e: &Expr, var: &str, x: &Interval, p: Precision) -> Option<Stuck> {
    if let Expr::Call(f, u) = e {
        let range = || enclose::over(u, p, var, x).ok();
        let nonzero = || range().and_then(|v| v.sign()).is_some();
        if *f == Func::Sqrt && !nonzero() {
            return Some(Stuck::Edge);
        }
        let jumps =
            matches!(f, Func::Floor | Func::Ceil) && !range().is_some_and(|v| v.holds_no_whole_number());
        if jumps || (matches!(f, Func::Abs | Func::Cbrt | Func::Sign) && !nonzero()) {
            return Some(Stuck::Undefined);
        }
    }
    children(e).into_iter().find_map(|child| kink(child, var, x, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::real_roots::{has_root_between, real_root_count};

    /// Two exact methods agreeing: on every cubic and quartic with small whole coefficients,
    /// the boxes are as many as Sturm's theorem counts, and each has a root by it.
    #[test]
    fn the_boxes_agree_with_sturm() {
        let whole = |k: i128| Rational::integer(k);
        let x = Canon::of(&Expr::var("x")).expect("a variable");
        // past Cauchy's bound on the roots: 1 + the largest coefficient over a lead of 1
        let range = Interval::new(whole(-5), whole(5)).expect("a range");
        for n in 0..5i128.pow(4) {
            let digit = |i: u32| whole(n / 5i128.pow(i) % 5 - 2);
            for lead in [vec![whole(1)], vec![digit(3), whole(1)]] {
                let mut coefficients = vec![digit(0), digit(1), digit(2)];
                coefficients.extend(lead);
                let p = Poly::new(coefficients).expect("a small degree");
                let f = p.to_canon(&x).and_then(|c| c.to_expr()).expect("a polynomial prints");
                let boxes = roots_in(&f, "x", &range, &range).unwrap_or_else(|w| panic!("{f}: {}", w));
                assert_eq!(Some(boxes.len()), real_root_count(&p), "{f}: {boxes:?}");
                for held in &boxes {
                    assert_eq!(has_root_between(&p, held.lo(), held.hi()), Some(true), "{f}: {held:?}");
                }
                assert!(boxes.windows(2).all(|pair| pair[0].hi() <= pair[1].lo()), "{f}: {boxes:?}");
            }
        }
    }
}
