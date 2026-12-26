//! Every root in a range, proven (front V, V1; docs/design/confidence.md §5, "V1 as built").
//! The range is cut into boxes until each is decided by intervals with rational ends:
//!
//! - no root: f(X) excludes 0, or so does the mean value form f(x̂) + f′(X)·(X − x̂), or f is
//!   proven to have no value anywhere in X, or f′(X) excludes 0 (f is monotone on X) and f has
//!   one sign at both ends;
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
//! undecided (a root of even order, a pole, the edge of a domain, an interval of roots) make
//! the whole search "can't tell": `roots_in` never claims part of a range.
//!
//! Bounded: at most `MAX_BOXES` boxes and `MAX_WORK` units of evaluation, trees of at most
//! `MAX_NODES` nodes and `enclose::MAX_SERIES` series, boxes no narrower than 2^-`MIN_BITS`
//! of their size; the first box that can't be decided ends the search.

use std::cmp::Ordering;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::enclose::{self, Fail};
use crate::cas::poly::Poly;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, Func, children, size};
use crate::lang::number::Number;
use crate::lang::verdict::CantTell;

/// The most boxes looked at.
const MAX_BOXES: usize = 3000;

/// The most work, in units of one evaluated node (a series counts `SERIES_WORK` more).
const MAX_WORK: usize = 24_000;

/// What a series (sin, exp, ln, …) costs beside a plain node.
const SERIES_WORK: usize = 12;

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
    /// f or f′ has no interval on it (a pole inside, the edge of a domain).
    Undefined,
    /// The denominator may be 0 where the numerator is.
    Pole,
    /// Both f and f′ may be 0.
    Flat,
}

impl Stuck {
    fn words(self) -> &'static str {
        match self {
            Stuck::Undefined => {
                "the function may have no value at a point of the range (a pole, or the edge of its domain)"
            }
            Stuck::Pole => "a zero of the denominator can't be told apart from a root",
            Stuck::Flat => {
                "a root where the function is flat (of even or higher order), or a near miss, can't be proven single"
            }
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
}

fn too_costly() -> CantTell {
    CantTell::too_costly("too many boxes would be needed to prove it")
}

fn too_big() -> CantTell {
    CantTell::too_costly("the function is too big to prove it with")
}

fn no_rule() -> CantTell {
    CantTell::outside_scope("a function or number in the equation has no interval bounds here")
}

fn numbers_too_big() -> CantTell {
    CantTell::too_costly("the numbers got too big to prove it")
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
    let guard_lo = widened(inner.lo(), -1).ok_or_else(numbers_too_big)?.min(outer.lo().clone());
    let guard_hi = widened(inner.hi(), 1).ok_or_else(numbers_too_big)?.max(outer.hi().clone());
    let mut cells = vec![start];
    let mut roots = Vec::new();
    let mut boxes = 0;
    while let Some(cell) = cells.pop() {
        boxes += 1;
        if boxes > MAX_BOXES || search.spent > MAX_WORK {
            return Err(too_costly());
        }
        match search.certify(&cell)? {
            Certified::NoRoot => {}
            Certified::OneRoot => {
                let after_lo = search.side(&cell, inner.lo())?;
                let before_hi = search.side(&cell, inner.hi())?;
                if after_lo != Some(Ordering::Less) && before_hi != Some(Ordering::Greater) {
                    if after_lo.is_none() || before_hi.is_none() {
                        return Err(near_end());
                    }
                    roots.push(Interval::new(cell.lo, cell.hi).expect("a box runs up"));
                } else {
                    // outside `inner`: dropped only when it's clear of it and of what's shown
                    let below = search.side(&cell, &guard_lo)?;
                    let above = search.side(&cell, &guard_hi)?;
                    if below != Some(Ordering::Less) && above != Some(Ordering::Greater) {
                        return Err(near_end());
                    }
                }
            }
            Certified::Unknown(stuck) => {
                let Some((left, right)) = search.split(&cell)? else {
                    return Err(CantTell::outside_scope(stuck.words()));
                };
                cells.push(right);
                cells.push(left);
            }
        }
    }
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

fn near_end() -> CantTell {
    CantTell::outside_scope("a root is too near an end of the range to prove which side it is on")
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
            return Err(too_big());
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
                let slope = diff(&num, var)
                    .map_err(|_| CantTell::outside_scope("the function can't be differentiated"))?;
                let slope = with_sign(&slope);
                let mut cost = 0;
                for e in [Some(&num), den.as_ref(), Some(&slope)].into_iter().flatten() {
                    let series = enclose::series(e);
                    if size(e) > MAX_NODES || series > enclose::MAX_SERIES {
                        return Err(too_big());
                    }
                    cost += size(e) + SERIES_WORK * series;
                }
                (Function::Parts { num, den, slope }, cost)
            }
        };
        Ok(Search { f, var: var.to_string(), cost, spent: 0 })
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

    /// num's sign at the point `q`, when the intervals show one.
    fn sign_at(&mut self, q: &Rational, p: Precision) -> Result<Option<Ordering>, CantTell> {
        match self.num(&Interval::point(q.clone()), p) {
            Ok(v) => Ok(v.sign()),
            Err(Fail::Never) => Err(no_rule()),
            Err(Fail::Undefined | Fail::Maybe) => Ok(None),
        }
    }

    /// Where the search starts or ends: `end` moved out a little, so that a root at it is
    /// inside a box; `end` itself when f has no sign there (past the edge of its domain).
    fn outer_end(&mut self, end: &Rational, sign: i128) -> Result<Rational, CantTell> {
        let out = widened(end, sign).ok_or_else(numbers_too_big)?;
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

    /// Whether num is smooth all over `x`: no |u| at u = 0, no √u at u = 0. (Everywhere else
    /// a function that has an interval is differentiable: asin and powers need their
    /// argument strictly inside.)
    fn smooth(&mut self, x: &Interval, p: Precision) -> bool {
        match &self.f {
            Function::Poly { .. } => true,
            Function::Parts { num, .. } => smooth(num, &self.var, x, p),
        }
    }

    fn certify(&mut self, cell: &Cell) -> Result<Certified, CantTell> {
        let x = Interval::new(cell.lo.clone(), cell.hi.clone()).expect("a box runs up");
        let p = precision(&cell.lo, &cell.hi);
        let value = self.num(&x, p);
        match &value {
            Ok(v) if v.sign().is_some() => return Ok(Certified::NoRoot),
            Err(Fail::Undefined) => return Ok(Certified::NoRoot),
            Err(Fail::Never) => return Err(no_rule()),
            Ok(_) | Err(Fail::Maybe) => {}
        }
        let den = match self.den(&x, p) {
            Ok(v) => v.sign().is_some(),
            Err(Fail::Undefined) => return Ok(Certified::NoRoot),
            Err(Fail::Never) => return Err(no_rule()),
            Err(Fail::Maybe) => false,
        };
        if value.is_err() || !self.smooth(&x, p) {
            return Ok(Certified::Unknown(Stuck::Undefined));
        }
        let slope = match self.slope(&x, p) {
            Ok(v) => v,
            Err(Fail::Never) => return Err(no_rule()),
            Err(Fail::Undefined | Fail::Maybe) => return Ok(Certified::Unknown(Stuck::Undefined)),
        };
        if slope.sign().is_some() {
            return Ok(match (cell.at_lo, cell.at_hi) {
                (Some(a), Some(b)) if a == b => Certified::NoRoot,
                (Some(_), Some(_)) if den => Certified::OneRoot,
                (Some(_), Some(_)) => Certified::Unknown(Stuck::Pole),
                (None, Some(_) | None) | (Some(_), None) => Certified::Unknown(Stuck::Flat),
            });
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
            if self.spent > MAX_WORK {
                return Err(too_costly());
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
                Err(Fail::Never) => return Err(no_rule()),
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
            Function::Parts { num, .. } => {
                // defined there, and the exact forms give 0
                enclose::over(num, Precision::new(64), &self.var, &Interval::point(q.clone())).is_ok()
                    && substitute(num, &self.var, &Expr::Num(Number::Exact(q.clone())))
                        .ok()
                        .and_then(|at| Canon::of(&at))
                        .and_then(|c| c.exact_number())
                        .is_some_and(|v| v.is_zero())
            }
        }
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

/// The square-free part of `f` and its derivative, when `f` as written is a polynomial in
/// `var` (no division but by a number, so nothing it could be undefined at).
fn square_free_part(f: &Expr, var: &str) -> Option<(Poly, Poly)> {
    degree_bound(f, var)?;
    let multiplied_out = Canon::of(f)?.expanded_on_top().ok()?;
    let p = Poly::of(&multiplied_out, &Canon::of(&Expr::var(var))?)?;
    if p.work() > MAX_POLY_WORK {
        return None;
    }
    let shared = p.gcd(&p.derivative()?)?;
    let p = p.exact_quotient(&shared)?.primitive()?.1;
    let slope = p.derivative()?;
    Some((p, slope))
}

/// The most `e`'s degree in `var` can be, when `e` as written is a polynomial in it (no
/// division but by a number, so nothing it could be undefined at) of at most `MAX_DEGREE`:
/// checked before anything is multiplied out.
fn degree_bound(e: &Expr, var: &str) -> Option<usize> {
    let bound = match e {
        Expr::Num(Number::Exact(_)) => 0,
        Expr::Var(v) => (v.as_str() == var).then_some(1)?,
        Expr::Neg(a) => degree_bound(a, var)?,
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => degree_bound(a, var)?.max(degree_bound(b, var)?),
        Expr::Bin(BinOp::Mul, a, b) => degree_bound(a, var)? + degree_bound(b, var)?,
        Expr::Bin(BinOp::Div, a, b) => {
            let by_number = matches!(&**b, Expr::Num(Number::Exact(q)) if !q.is_zero());
            by_number.then(|| degree_bound(a, var))??
        }
        Expr::Bin(BinOp::Pow, a, b) => {
            let k = usize::try_from(whole_exponent(b)?).ok().filter(|&k| k <= MAX_DEGREE)?;
            degree_bound(a, var)? * k
        }
        Expr::Num(Number::Approx(_))
        | Expr::Const(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => return None,
    };
    (bound <= MAX_DEGREE).then_some(bound)
}

/// A whole number written as an exponent: `3`, `-2`.
fn whole_exponent(e: &Expr) -> Option<i64> {
    if let Expr::Neg(a) = e {
        whole_exponent(a)?.checked_neg()
    } else if let Expr::Num(Number::Exact(q)) = e {
        q.to_integer()?.to_i64()
    } else {
        None
    }
}

/// A quotient, (num, den). Boxed: the recursion below holds one per level.
type Quotient = Box<(Expr, Expr)>;

/// `e` as one quotient, (num, den): e = num/den wherever e has a value, and den isn't 0
/// there. Nothing is cancelled or dropped, so every part of `e` is still in one of the two.
/// Quotients inside a function stay as they are. `None` past `MAX_NODES`: a common
/// denominator writes parts twice, which nested sums of quotients would double at each level.
///
/// It only dispatches, and builds in other functions: a level's frame in a debug build holds
/// every temporary of its function (`derivatives.md`, "derivative's stack").
fn fraction(e: &Expr) -> Option<Quotient> {
    match e {
        Expr::Neg(a) => fraction(a).map(negated),
        Expr::Bin(BinOp::Pow, a, b) => match whole_exponent(b) {
            Some(k) if k != 0 => raised(fraction(a)?, k),
            Some(_) | None => Some(over_one(e)),
        },
        Expr::Bin(op, a, b) => combined(*op, fraction(a)?, fraction(b)?),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Some(over_one(e)),
    }
}

/// A part that isn't a quotient of others: over 1, or `tan` and its like written as theirs.
#[inline(never)]
fn over_one(e: &Expr) -> Quotient {
    let one = || Expr::int(1);
    if let Expr::Call(f, u) = e {
        let of = |f: Func| Expr::Call(f, u.clone());
        if *f == Func::Tan {
            return Box::new((of(Func::Sin), of(Func::Cos)));
        } else if *f == Func::Cot {
            return Box::new((of(Func::Cos), of(Func::Sin)));
        } else if *f == Func::Sec {
            return Box::new((one(), of(Func::Cos)));
        } else if *f == Func::Csc {
            return Box::new((one(), of(Func::Sin)));
        }
    }
    Box::new((e.clone(), one()))
}

#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn negated(q: Quotient) -> Quotient {
    let (n, d) = *q;
    Box::new((Expr::Neg(Box::new(n)), d))
}

/// a·b, with a factor 1 left out.
fn times(a: Expr, b: Expr) -> Expr {
    if matches!(&a, Expr::Num(n) if n.is_int(1)) {
        b
    } else if matches!(&b, Expr::Num(n) if n.is_int(1)) {
        a
    } else {
        Expr::bin(BinOp::Mul, a, b)
    }
}

#[inline(never)]
fn bounded(num: Expr, den: Expr) -> Option<Quotient> {
    (size(&num) + size(&den) <= MAX_NODES).then(|| Box::new((num, den)))
}

/// a + b, a − b, a·b or a/b of two quotients.
#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn combined(op: BinOp, a: Quotient, b: Quotient) -> Option<Quotient> {
    let ((an, ad), (bn, bd)) = (*a, *b);
    match op {
        BinOp::Add | BinOp::Sub => {
            let num = Expr::bin(op, times(an, bd.clone()), times(bn, ad.clone()));
            bounded(num, times(ad, bd))
        }
        BinOp::Mul => bounded(times(an, bn), times(ad, bd)),
        // a/(c/d) has no value where d = 0, though a·d/c would: d stays in the denominator
        BinOp::Div => bounded(times(an, bd.clone()), times(times(ad, bn), bd)),
        BinOp::Pow => unreachable!("a power is raised, not combined"),
    }
}

/// (n/d)ᵏ for a whole k ≠ 0.
#[allow(clippy::boxed_local, reason = "boxed so the recursion's frames stay small")]
#[inline(never)]
fn raised(q: Quotient, k: i64) -> Option<Quotient> {
    let (n, d) = *q;
    let magnitude = k.unsigned_abs();
    let power = |x: Expr| {
        if magnitude == 1 || matches!(&x, Expr::Num(n) if n.is_int(1)) {
            x
        } else {
            let k = Expr::Num(Number::Exact(Rational::integer(magnitude.into())));
            Expr::bin(BinOp::Pow, x, k)
        }
    };
    if k > 0 {
        bounded(power(n), power(d))
    } else {
        // (n/d)^-k = d^k/n^k, with no value where d = 0 either
        let den = times(power(n), d.clone());
        bounded(power(d), den)
    }
}

/// `e^u` written `exp(u)`: the same function, enclosed with one series instead of three.
fn with_exp(e: &Expr) -> Expr {
    if let Expr::Bin(BinOp::Pow, base, exponent) = e
        && matches!(**base, Expr::Const(Constant::E))
    {
        return Expr::Call(Func::Exp, Box::new(with_exp(exponent)));
    }
    let parts: Vec<Expr> = children(e).into_iter().map(with_exp).collect();
    if parts.is_empty() { e.clone() } else { e.with_children(parts) }
}

/// A derivative made enclosable: sign(u) written u/|u| (it has a value only where u isn't 0,
/// which is where it is one), and the guards taken off (where the function has no derivative
/// is what `smooth` and the intervals themselves check).
fn with_sign(e: &Expr) -> Expr {
    if let Expr::Guarded(value, _) = e {
        return with_sign(value);
    }
    if let Expr::Call(Func::Sign, u) = e {
        let u = with_sign(u);
        return Expr::bin(BinOp::Div, u.clone(), Expr::Call(Func::Abs, Box::new(u)));
    }
    let parts: Vec<Expr> = children(e).into_iter().map(with_sign).collect();
    if parts.is_empty() { e.clone() } else { e.with_children(parts) }
}

/// Whether every |u| and √u in `e` has u ≠ 0 all over `x`.
fn smooth(e: &Expr, var: &str, x: &Interval, p: Precision) -> bool {
    if let Expr::Call(Func::Abs | Func::Sqrt, u) = e
        && enclose::over(u, p, var, x).ok().and_then(|v| v.sign()).is_none()
    {
        return false;
    }
    children(e).into_iter().all(|child| smooth(child, var, x, p))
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
                let boxes = roots_in(&f, "x", &range, &range).unwrap_or_else(|w| panic!("{f}: {}", w.detail));
                assert_eq!(Some(boxes.len()), real_root_count(&p), "{f}: {boxes:?}");
                for held in &boxes {
                    assert_eq!(has_root_between(&p, held.lo(), held.hi()), Some(true), "{f}: {held:?}");
                }
                assert!(boxes.windows(2).all(|pair| pair[0].hi() <= pair[1].lo()), "{f}: {boxes:?}");
            }
        }
    }
}
