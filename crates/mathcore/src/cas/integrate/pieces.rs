//! A definite integral split where the integrand or its antiderivative fails or jumps
//! (docs/design/cas/c3-integration.md, "Across a singularity or a jump"). The points found
//! here are only candidates: each piece is then proven continuous between its ends by the
//! same reading as a whole interval (`definite::on_interval`, `ends::inside`), so a point
//! that was missed leaves the integral undecided, never wrong.

use std::cmp::Ordering;

use super::definite::{
    Prospect, antiderivative_for, conditions_of, defined_everywhere, inverse_values, on_interval, prospect,
    without_root_sums,
};
use super::ends::{Need, needs};
use super::{Integrated, depends_on, mul, poly_in, rational, sqrt_of};
use crate::cas::calculus::{diff, substitute};
use crate::cas::enclose::{self, Fail};
use crate::cas::isolate::isolate;
use crate::cas::simplify::simplify;
use crate::exact::{Integer, Interval, Precision, Rational};
use crate::lang::cause::Cause;
use crate::lang::error::MathError;
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Rel, children, depth, free_vars, infinite_bound, mentions, size,
};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;

/// The most points an interval is split at.
const MAX_POINTS: usize = 32;

/// The members of a periodic family of roots read: n from −this to this.
const MAX_PERIODS: i64 = 40;

/// The largest and deepest integrand read piece by piece: each piece costs what the whole
/// did, and the search for F grows fast with nesting (sin(sin(…|t|…)) is a node a level).
pub(super) const MAX_SPLIT: usize = 100;
pub(super) const MAX_SPLIT_DEPTH: usize = 16;

/// The most floors, ceils, signs and |·| of t an integrand may have: each is solved for and
/// then proven on every piece (90 nested floors took 3 s).
const MAX_STEPS: usize = 8;

/// The largest expression (in nodes) solved for its zeros.
const MAX_SOLVED: usize = 100;

const BITS: u64 = 64;

/// The antiderivative of a piece's integrand, as `antiderivative_verdict` gives it.
type Antiderivative = Result<Verdict<Integrated>, MathError>;

/// ∫ from lo to hi of f, piece by piece: split at the points between them where a condition
/// of f or F may fail and where a floor, ceil, sign or |·| of f changes, each of those
/// written as what it is on the piece. `own` is F for f itself, if it was already asked
/// for. Diverges when one piece does; the sum when every piece converges; `None` when there
/// is nothing to split or rewrite, the points can't be put in order or a piece that matters
/// isn't decided.
pub(super) fn split(
    f: &Expr,
    own: Option<Antiderivative>,
    t: &str,
    lo: &Expr,
    hi: &Expr,
) -> Option<Verdict<Expr>> {
    if size(f) > MAX_SPLIT || depth(f) > MAX_SPLIT_DEPTH || steps(f, t) > MAX_STEPS || unprovable(f, t) {
        return None;
    }
    let way = order(lo, hi)?;
    if way == Ordering::Equal {
        return None;
    }
    // every answer comes from F's ends: with no steps each piece has f itself, so with no F
    // for it there's nothing to list
    let own = if steps(f, t) == 0 {
        let found = own.unwrap_or_else(|| antiderivative_for(f, t, lo, hi));
        if !matches!(found, Ok(Verdict::Found(_))) {
            return None;
        }
        Some(found)
    } else {
        own
    };
    let range = Range::between(lo, hi);
    let split_at: Vec<Need> = conditions_of(f)?.iter().flat_map(needs).collect();
    let mut candidates = Vec::new();
    for need in &split_at {
        zeros(&need.d, t, &range, &mut candidates)?;
    }
    step_points(f, t, lo, hi, &mut candidates)?;
    let outer = inside_in_order(candidates, lo, hi, way)?;
    // each piece's middle, read once
    let spans: Vec<Option<Span>> =
        outer.windows(2).map(|pair| pair.first().zip(pair.last()).and_then(|(a, b)| span(a, b))).collect();
    if spans.iter().any(|span| span.as_ref().is_some_and(|span| no_value_on_a_part(f, t, span))) {
        let bounds = Box::new([lo.clone(), hi.clone()]);
        return Some(Verdict::CantTell(Cause::UndefinedOnAPart { bounds }.into()));
    }
    // F for each integrand the pieces have, each asked for once
    let mut known: Vec<(Expr, Antiderivative)> = own.into_iter().map(|a| (f.clone(), a)).collect();
    let mut parts = Vec::new();
    for (pair, span) in outer.windows(2).zip(&spans) {
        let [a, b] = pair else { return None };
        let on_piece = resolved(f, t, a, b, span.as_ref().map(|span| &span.middle))?;
        let found = match known.iter().position(|(g, _)| *g == on_piece) {
            Some(i) => known[i].1.clone(),
            None => {
                let found = antiderivative_for(&on_piece, t, lo, hi);
                known.push((on_piece.clone(), found.clone()));
                found
            }
        };
        // a piece with no F stays undecided, and each further search costs as much again
        let Ok(Verdict::Found(found_f)) = &found else { return None };
        let mut inner = Vec::new();
        let unguarded = match &found_f.value.result {
            Expr::Guarded(value, _) => value,
            other => other,
        };
        // what F asks and f does too is split at already (cos x ≠ 0 for ln|cos x|)
        let conditions = conditions_of(&without_root_sums(unguarded))?;
        let range = Range::between(a, b);
        for need in conditions.iter().flat_map(needs) {
            if !split_at.iter().any(|known| known.same(&need)) {
                zeros(&need.d, t, &range, &mut inner)?;
            }
        }
        for sub in inside_in_order(inner, a, b, way)?.windows(2) {
            let [c, d] = sub else { return None };
            if parts.len() > MAX_POINTS {
                return None;
            }
            parts.push((on_piece.clone(), found.clone(), c.clone(), d.clone()));
        }
    }
    // the whole interval again, as it was
    if let [(g, ..)] = &parts[..]
        && g == f
    {
        return None;
    }
    sum(&parts, t)
}

/// Whether no piece of f could be answered, told before any of the dear work (the search for
/// F on a deeply nested integrand is seconds): a condition with another letter is proven on
/// no interval (√(|s·t| + 1) over t), a floor or |·| with one can't be written out, and an
/// integral of t inside has no F.
fn unprovable(f: &Expr, t: &str) -> bool {
    let another_letter = |e: &Expr| free_vars(e).iter().any(|v| v != t);
    let conditions = conditions_of(f);
    conditions.is_none_or(|cs| cs.iter().any(|c| c.exprs().into_iter().any(another_letter)))
        || has_unreadable(f, t)
}

fn has_unreadable(e: &Expr, t: &str) -> bool {
    let step_with_letters = matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign | Func::Abs, g)
        if depends_on(g, t) && free_vars(g).iter().any(|v| v != t));
    step_with_letters
        || matches!(e, Expr::Integrate { .. }) && depends_on(e, t)
        || children(e).into_iter().any(|c| has_unreadable(c, t))
}

/// The pieces' answer, `None` when they give none. A proof of continuity is the dear part
/// (some 100 ms beside a pole), and reading a limit is next, so what's cheap goes first:
/// each piece's ends are read, and one that can diverge is proven at once, the first that
/// holds ending it. Nothing more is proven when some end can't be read.
fn sum(parts: &[(Expr, Antiderivative, Expr, Expr)], t: &str) -> Option<Verdict<Expr>> {
    // a piece the integrand has no value on makes it no integral at all
    if !parts.iter().all(|(f, _, a, b)| has_value_between(f, t, a, b)) {
        return None;
    }
    let prove = |(f, antiderivative, a, b): &(Expr, Antiderivative, Expr, Expr)| {
        on_interval(f, &mut || antiderivative.clone(), t, a, b)
    };
    // an end piece first: it has one point to be proven beside, not two
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|&i| i != 0 && i + 1 != parts.len());
    let mut unproven = false;
    for part in order.into_iter().map(|i| &parts[i]) {
        let (_, found, a, b) = part;
        match prospect(found, t, a, b) {
            Prospect::MayDiverge => match prove(part) {
                // one infinite piece is enough (there is no principal value)
                Verdict::None(proof) => return Some(Verdict::None(proof)),
                Verdict::Found(_) | Verdict::CantTell(_) => unproven = true,
            },
            Prospect::Hopeless => unproven = true,
            Prospect::Finite => {}
        }
    }
    if unproven {
        return None;
    }
    let mut total = Vec::new();
    for part in parts {
        let Verdict::Found(found) = prove(part) else { return None };
        total.push(found.value);
    }
    let exact = total.into_iter().reduce(|a, b| Expr::bin(BinOp::Add, a, b))?;
    let exact = simplify(&exact).to_expr();
    let written = inverse_values(&exact);
    let exact = if written == exact { exact } else { simplify(&written).to_expr() };
    defined_everywhere(&exact).then(|| Verdict::exact(exact))
}

// --- the points ------------------------------------------------------------------------

/// Which of two bounds is greater; `None` when that isn't decided.
pub(super) fn order(a: &Expr, b: &Expr) -> Option<Ordering> {
    let (to_a, to_b) = (infinite_bound(a), infinite_bound(b));
    if to_a.is_some() || to_b.is_some() {
        return Some(to_a.unwrap_or(0).cmp(&to_b.unwrap_or(0)));
    }
    if !free_vars(a).is_empty()
        || !free_vars(b).is_empty()
        || mentions(a, Constant::I)
        || mentions(b, Constant::I)
    {
        return None;
    }
    let difference = simplify(&Expr::bin(BinOp::Sub, a.clone(), b.clone())).to_expr();
    if matches!(&difference, Expr::Num(n) if n.is_int(0)) {
        return Some(Ordering::Equal);
    }
    enclose::sign(&difference)
}

/// A point, and an interval around it where it has one: read once, since most pairs of points
/// are told apart by theirs, and simplifying a − b is the dear way.
struct Point {
    at: Expr,
    around: Option<Interval>,
}

impl Point {
    fn new(at: Expr) -> Point {
        let cheap = infinite_bound(&at).is_none() && enclose::series(&at) <= enclose::MAX_SERIES;
        let nowhere = Interval::point(Rational::ZERO);
        let around = cheap.then(|| enclose::over(&at, Precision::new(32), "", &nowhere).ok()).flatten();
        Point { at, around }
    }

    fn against(&self, other: &Point) -> Option<Ordering> {
        match (&self.around, &other.around) {
            (Some(x), Some(y)) if x.hi() < y.lo() => Some(Ordering::Less),
            (Some(x), Some(y)) if y.hi() < x.lo() => Some(Ordering::Greater),
            (Some(_) | None, Some(_) | None) => order(&self.at, &other.at),
        }
    }
}

/// lo, the candidates strictly between lo and hi from lo to hi (each once), hi. `None` when
/// one can't be placed, or there are too many.
pub(super) fn inside_in_order(
    candidates: Vec<Expr>,
    lo: &Expr,
    hi: &Expr,
    way: Ordering,
) -> Option<Vec<Expr>> {
    let (lo, hi) = (Point::new(lo.clone()), Point::new(hi.clone()));
    let mut points: Vec<Point> = Vec::new();
    'next: for p in candidates {
        // not a real number (ln of a negative root): no point
        if mentions(&p, Constant::I) {
            continue;
        }
        let p = Point::new(p);
        if p.around.is_none() && !enclose::is_defined(&p.at) {
            continue;
        }
        // `way` is lo against hi: a point between is on hi's side of lo and lo's of hi
        let (from_lo, from_hi) = (p.against(&lo)?, p.against(&hi)?);
        if from_lo != way.reverse() || from_hi != way {
            continue;
        }
        let mut at = 0;
        while at < points.len() {
            match p.against(&points[at])? {
                Ordering::Equal => continue 'next,
                side @ (Ordering::Less | Ordering::Greater) if side == way => break,
                Ordering::Less | Ordering::Greater => at += 1,
            }
        }
        points.insert(at, p);
        // lo counts among them
        if points.len() >= MAX_POINTS {
            return None;
        }
    }
    let between = points.into_iter().map(|p| p.at);
    Some(std::iter::once(lo.at).chain(between).chain([hi.at]).collect())
}

/// Candidates for the zeros of `d`: of each factor, of a polynomial's factors of degree 1
/// and 2, and where t is written once, what undoing gives. Bounded by the tree and by
/// `MAX_POINTS`: `None` when a periodic family alone has more than that in the range.
pub(super) fn zeros(d: &Expr, t: &str, range: &Range, found: &mut Vec<Expr>) -> Option<()> {
    if !depends_on(d, t) || found.len() > 4 * MAX_POINTS {
        return Some(());
    }
    match d {
        Expr::Neg(u) | Expr::Call(Func::Abs | Func::Sqrt | Func::Cbrt, u) => zeros(u, t, range, found),
        Expr::Bin(BinOp::Mul | BinOp::Div, a, b) => {
            zeros(a, t, range, found)?;
            zeros(b, t, range, found)
        }
        Expr::Bin(BinOp::Pow, u, r) if !depends_on(r, t) => zeros(u, t, range, found),
        other => {
            if !polynomial_zeros(other, t, found)
                && size(other) <= MAX_SOLVED
                && !range.keeps_off_zero(other, t)
            {
                solved_zeros(other, t, range, found)?;
            }
            Some(())
        }
    }
}

/// The roots of a polynomial with exact coefficients; false when `d` isn't one, or has a
/// factor of degree 3 or more (t³ − 2 is left to `solved_zeros`).
fn polynomial_zeros(d: &Expr, t: &str, found: &mut Vec<Expr>) -> bool {
    let Some(factored) = poly_in(d, t).and_then(|p| p.factor()) else { return false };
    let mut all = true;
    for (factor, _) in &factored.factors {
        match factor.coeffs() {
            [b, a] => found.extend((-b).checked_div(a).map(rational)),
            [c, b, a] => found.extend(quadratic_roots(a, b, c).into_iter().flatten()),
            // a constant, or degree 3 and up
            [] | [_] | [_, _, _, _, ..] => all = false,
        }
    }
    all
}

fn quadratic_roots(a: &Rational, b: &Rational, c: &Rational) -> Option<[Expr; 2]> {
    let four_ac = Rational::integer(4).checked_mul(a)?.checked_mul(c)?;
    let discriminant = b.checked_mul(b)?.checked_sub(&four_ac)?;
    if discriminant.signum() < 0 {
        return None;
    }
    let twice = Rational::integer(2).checked_mul(a)?;
    let middle = rational((-b).checked_div(&twice)?);
    let half = mul(rational(twice.recip()?), sqrt_of(discriminant));
    Some([BinOp::Add, BinOp::Sub].map(|op| simplify(&Expr::bin(op, middle.clone(), half.clone())).to_expr()))
}

/// d = 0 by undoing (`isolate`), a periodic family's members near 0; else d linear in t
/// with a constant slope (t − π is written once, 2t − πt isn't).
fn solved_zeros(d: &Expr, t: &str, range: &Range, found: &mut Vec<Expr>) -> Option<()> {
    let tidy = |e: Expr| simplify(&e).to_expr();
    if let Ok(Some(solved)) = isolate(d, &Expr::int(0), t) {
        for case in &solved.cases {
            match &solved.integer {
                None => found.push(tidy(case.root.clone())),
                // every n gives the same: one point, or none at a pole
                Some(n) if same_for_every(&case.root, n) => {
                    if let Ok(member) = substitute(&case.root, n, &Expr::int(0))
                        && !at_a_pole(&member)
                    {
                        found.push(tidy(member));
                    }
                }
                Some(n) => {
                    let mut near = Near::default();
                    let family = Family::new(&case.root, n);
                    members(&family, (-MAX_PERIODS, MAX_PERIODS), range, &mut near);
                    // each n is its own point, so the split would be given up on anyway
                    if near.within > MAX_POINTS {
                        return None;
                    }
                    for k in near.ks {
                        if let Ok(member) = substitute(&case.root, n, &Expr::int(k)) {
                            found.push(tidy(member));
                        }
                    }
                }
            }
        }
        return Some(());
    }
    let Ok(slope) = diff(d, t) else { return Some(()) };
    if depends_on(&slope, t) || enclose::sign(&slope).is_none() {
        return Some(());
    }
    let Ok(at_zero) = substitute(d, t, &Expr::int(0)) else { return Some(()) };
    found.push(tidy(Expr::negate(Expr::bin(BinOp::Div, at_zero, slope))));
    Some(())
}

/// Whether `root` is the same for every whole number `n`: n is only in arguments of sin,
/// cos, tan, … that it moves by whole periods. Undoing gives such a family for cos(atan t) =
/// 1/3 (t = tan(±acos(1/3) + 2πn), two points), and tan(π/2 + πn), no number, for = 0.
fn same_for_every(root: &Expr, n: &str) -> bool {
    if !depends_on(root, n) {
        return true;
    }
    // a period in halves of a turn: π for tan and cot, 2π for the rest
    let halves = match root {
        Expr::Call(Func::Tan | Func::Cot, _) => Some(1),
        Expr::Call(Func::Sin | Func::Cos | Func::Sec | Func::Csc, _) => Some(2),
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
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    };
    let moves_by_periods = |halves: i64, u: &Expr| {
        let Ok(step) = diff(u, n) else { return false };
        let in_pi = simplify(&Expr::bin(BinOp::Div, step, Expr::Const(Constant::Pi))).to_expr();
        let in_periods = simplify(&Expr::bin(BinOp::Div, in_pi, Expr::int(halves))).to_expr();
        matches!(&in_periods, Expr::Num(Number::Exact(q)) if q.is_integer())
    };
    if let Some(halves) = halves
        && let Expr::Call(_, u) = root
        && moves_by_periods(halves, u)
    {
        return true;
    }
    let parts = children(root);
    !parts.is_empty() && parts.into_iter().all(|c| same_for_every(c, n))
}

/// Whether `e` takes tan, sec, cot or csc exactly at a pole: then it is no number, which no
/// interval can say at any precision.
pub(super) fn at_a_pole(e: &Expr) -> bool {
    let zero = |f: Func, u: &Expr| matches!(&simplify(&Expr::call(f, u.clone())).to_expr(), Expr::Num(n) if n.is_int(0));
    let pole = match e {
        Expr::Call(Func::Tan | Func::Sec, u) => zero(Func::Cos, u),
        Expr::Call(Func::Cot | Func::Csc, u) => zero(Func::Sin, u),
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
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    };
    pole || children(e).into_iter().any(at_a_pole)
}

/// The members of a periodic family that may lie in the range.
#[derive(Default)]
struct Near {
    ks: Vec<i64>,
    /// How many of them are shown to lie strictly between the bounds.
    within: usize,
}

/// The precision a family's members are sifted at: a member kept that another precision
/// would drop is placed exactly afterwards.
const SIFT_BITS: u64 = 32;

/// A family of roots in the whole number n, ready to be enclosed for a block of n. Most are
/// a + b·n, whose a and b are then enclosed once: an asin in a costs a millisecond, and a
/// block of every n that's looked at paid it again.
struct Family<'a> {
    root: &'a Expr,
    n: &'a str,
    linear: Option<(Interval, Interval)>,
}

impl<'a> Family<'a> {
    fn new(root: &'a Expr, n: &'a str) -> Family<'a> {
        let at =
            |e: &Expr| enclose::over(e, Precision::new(SIFT_BITS), "", &Interval::point(Rational::ZERO)).ok();
        let linear = || {
            let step = simplify(&diff(root, n).ok()?).to_expr();
            if depends_on(&step, n) {
                return None;
            }
            let first = substitute(root, n, &Expr::int(0)).ok()?;
            Some((at(&first)?, at(&step)?))
        };
        Family { root, n, linear: linear() }
    }

    fn over(&self, block: &Interval) -> Result<Interval, Fail> {
        let p = Precision::new(SIFT_BITS);
        match &self.linear {
            Some((first, step)) => {
                p.mul(step, block).and_then(|moved| p.add(first, &moved)).ok_or(Fail::Maybe)
            }
            None => enclose::over(self.root, p, self.n, block),
        }
    }
}

/// The n in `ks` whose members may lie in `range`: most are far off, told by one interval
/// for a whole block of n, before the dearer work of tidying and placing them. Halves the
/// block, so 7 deep at most.
fn members(family: &Family<'_>, ks: (i64, i64), range: &Range, near: &mut Near) {
    let (first, last) = ks;
    if near.within > MAX_POINTS {
        return;
    }
    let count = usize::try_from(last - first + 1).unwrap_or(usize::MAX);
    let whole = |k: i64| Rational::integer(i128::from(k));
    let block = Interval::new(whole(first), whole(last));
    let at = block.map(|block| family.over(&block));
    let within = match at {
        Some(Ok(at)) if range.misses(&at) => return,
        // no real number for any n of the block
        Some(Err(Fail::Undefined)) => return,
        // a block all inside with too many in it needs no halving
        Some(Ok(at)) if range.holds(&at) && near.within.saturating_add(count) > MAX_POINTS => {
            near.within = near.within.saturating_add(count);
            return;
        }
        Some(Ok(at)) => range.holds(&at),
        Some(Err(Fail::Never | Fail::Maybe)) | None => false,
    };
    if first == last {
        near.ks.push(first);
        near.within += usize::from(within);
        return;
    }
    let middle = first + (last - first) / 2;
    members(family, (first, middle), range, near);
    members(family, (middle + 1, last), range, near);
}

/// The bounds' intervals, the lower first; `None` for an infinite one. A finite bound with
/// no interval leaves nothing known of the range.
#[derive(Default)]
pub(super) struct Range {
    lo: Option<Interval>,
    hi: Option<Interval>,
    unknown: bool,
}

impl Range {
    pub(super) fn between(a: &Expr, b: &Expr) -> Range {
        let at = |e: &Expr| infinite_bound(e).is_none().then(|| hull(e, e));
        let (a_at, b_at) = (at(a), at(b));
        if matches!(a_at, Some(None)) || matches!(b_at, Some(None)) {
            return Range { unknown: true, ..Range::default() };
        }
        let (a_at, b_at) = (a_at.flatten(), b_at.flatten());
        let swapped = match (infinite_bound(a), infinite_bound(b)) {
            (Some(toward), _) => toward > 0,
            (None, Some(toward)) => toward < 0,
            (None, None) => a_at.as_ref().zip(b_at.as_ref()).is_some_and(|(a, b)| b.hi() < a.lo()),
        };
        let (lo, hi) = if swapped { (b_at, a_at) } else { (a_at, b_at) };
        Range { lo, hi, unknown: false }
    }

    /// Whether `d` is shown not to be 0 anywhere between two finite bounds, by one interval:
    /// then it has no zero to solve for.
    fn keeps_off_zero(&self, d: &Expr, t: &str) -> bool {
        let Some((lo, hi)) = self.lo.as_ref().zip(self.hi.as_ref()) else { return false };
        enclose::series(d) <= enclose::MAX_SERIES
            && enclose::over(d, Precision::new(BITS), t, &lo.hull(hi)).is_ok_and(|v| v.sign().is_some())
    }

    /// Whether nothing in `at` is between the bounds.
    fn misses(&self, at: &Interval) -> bool {
        self.lo.as_ref().is_some_and(|lo| at.hi() < lo.lo())
            || self.hi.as_ref().is_some_and(|hi| at.lo() > hi.hi())
    }

    /// Whether everything in `at` is shown to be strictly between the bounds.
    fn holds(&self, at: &Interval) -> bool {
        !self.unknown
            && self.lo.as_ref().is_none_or(|lo| at.lo() > lo.hi())
            && self.hi.as_ref().is_none_or(|hi| at.hi() < hi.lo())
    }
}

/// An interval of each bound, the lower first.
fn hull(lo: &Expr, hi: &Expr) -> Option<Interval> {
    let number = |e: &Expr| enclose::over(e, Precision::new(BITS), "", &Interval::point(Rational::ZERO)).ok();
    let low = number(lo)?;
    Some(if lo == hi { low } else { low.hull(&number(hi)?) })
}

/// How many floors, ceils, signs and |·| of t `e` has.
fn steps(e: &Expr, t: &str) -> usize {
    let own =
        matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign | Func::Abs, g) if depends_on(g, t));
    children(e).into_iter().map(|c| steps(c, t)).sum::<usize>() + usize::from(own)
}

/// The points where a step or |·| of `e` may change: where g is a whole number for
/// floor(g) and ceil(g), 0 for sign(g) and |g|. `None` when there are too many to list.
fn step_points(e: &Expr, t: &str, lo: &Expr, hi: &Expr, found: &mut Vec<Expr>) -> Option<()> {
    for child in children(e) {
        step_points(child, t, lo, hi, found)?;
    }
    match e {
        Expr::Call(Func::Sign | Func::Abs, g) => zeros(g, t, &Range::between(lo, hi), found)?,
        Expr::Call(Func::Floor | Func::Ceil, g) => {
            if !depends_on(g, t) {
                return Some(());
            }
            let range = enclose::over(g, Precision::new(BITS), t, &hull(lo, hi)?).ok()?;
            let mut k = range.lo().floor()?;
            let last = range.hi().floor()?;
            let mut count = 0;
            while k <= last {
                count += 1;
                if count > MAX_POINTS {
                    return None;
                }
                let whole = rational(Rational::of(k.clone(), Integer::from(1_i64))?);
                zeros(&Expr::bin(BinOp::Sub, (**g).clone(), whole), t, &Range::between(lo, hi), found)?;
                k = k.checked_add(&Integer::from(1_i64))?;
            }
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
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {}
    }
    Some(())
}

// --- one piece -------------------------------------------------------------------------

/// A point strictly between two bounds, and how far apart they are shown to be (1 with an
/// infinite one).
pub(super) struct Span {
    pub(super) middle: Rational,
    width: Rational,
}

pub(super) fn span(a: &Expr, b: &Expr) -> Option<Span> {
    let one = Rational::ONE;
    let at = |e: &Expr, bits: u64| {
        enclose::over(e, Precision::new(bits), "", &Interval::point(Rational::ZERO)).ok()
    };
    let out = |toward: i64, from: &Expr| {
        let from = at(from, 32)?;
        let edge = if toward > 0 { from.hi() } else { from.lo() };
        edge.checked_add(&Rational::integer(i128::from(toward)))
    };
    let middle = match (infinite_bound(a), infinite_bound(b)) {
        (Some(_), Some(_)) => Some(Rational::ZERO),
        (Some(toward), None) => out(toward, b),
        (None, Some(toward)) => out(toward, a),
        (None, None) => {
            // 32 bits tell most pairs apart
            return [32, BITS].into_iter().find_map(|bits| {
                let (a, b) = (at(a, bits)?, at(b, bits)?);
                let (low, high) = if a.hi() < b.lo() {
                    (a.hi(), b.lo())
                } else if b.hi() < a.lo() {
                    (b.hi(), a.lo())
                } else {
                    return None;
                };
                let middle = low.checked_add(high)?.checked_div(&Rational::integer(2))?;
                Some(Span { middle, width: high.checked_sub(low)? })
            });
        }
    };
    Some(Span { middle: middle?, width: one })
}

/// Whether `f` is proven to have no value anywhere on the middle half of the piece: then
/// there is no integral over it, whatever the other pieces do (floor(t) = 0 on [0, 1), and
/// it divides).
fn no_value_on_a_part(f: &Expr, t: &str, span: &Span) -> bool {
    let part = span.width.checked_div(&Rational::integer(4)).and_then(|quarter| {
        Interval::new(span.middle.checked_sub(&quarter)?, span.middle.checked_add(&quarter)?)
    });
    part.is_some_and(|part| matches!(enclose::over(f, Precision::new(BITS), t, &part), Err(Fail::Undefined)))
}

/// Whether `f` has a value in the middle of the piece.
fn has_value_between(f: &Expr, t: &str, a: &Expr, b: &Expr) -> bool {
    span(a, b).is_some_and(|span| {
        let found = enclose::over(f, Precision::new(BITS), t, &Interval::point(span.middle));
        !matches!(found, Err(Fail::Undefined))
    })
}

/// `e` with each floor, ceil, sign and |·| of t written as what it is all over (a, b): the
/// value read in the middle, then proven. `None` when a step isn't one value there; a |g|
/// whose sign isn't shown stays as it is.
fn resolved(e: &Expr, t: &str, a: &Expr, b: &Expr, middle: Option<&Rational>) -> Option<Expr> {
    let parts = children(e);
    if parts.is_empty() || !depends_on(e, t) {
        return Some(e.clone());
    }
    let parts: Option<Vec<Expr>> = parts.into_iter().map(|c| resolved(c, t, a, b, middle)).collect();
    let e = e.with_children(parts?);
    let Expr::Call(f @ (Func::Floor | Func::Ceil | Func::Sign | Func::Abs), g) = &e else {
        return Some(e);
    };
    if !depends_on(g, t) {
        return Some(e);
    }
    let above = |greater: Expr, less: Expr| Condition::Compare {
        sides: vec![greater, less],
        ops: vec![Rel::Greater],
    };
    let at_middle =
        middle.and_then(|m| enclose::over(g, Precision::new(BITS), t, &Interval::point(m.clone())).ok());
    let holds = |conditions: &[Condition]| super::ends::inside(conditions, t, a, b);
    if matches!(f, Func::Floor | Func::Ceil) {
        let v = at_middle?;
        let k = v.lo().floor()?;
        if v.hi().floor()? != k {
            return None;
        }
        let k = Rational::of(k, Integer::from(1_i64))?;
        let next = k.checked_add(&Rational::ONE)?;
        let (low, high) = (rational(k.clone()), rational(next.clone()));
        if !holds(&[above((**g).clone(), low), above(high, (**g).clone())]) {
            return None;
        }
        return Some(Expr::Num(Number::Exact(if *f == Func::Ceil { next } else { k })));
    }
    // sign g and |g|
    let sign = at_middle.and_then(|v| v.sign()).and_then(|s| match s {
        Ordering::Greater => Some(1),
        Ordering::Less => Some(-1),
        Ordering::Equal => None,
    });
    let proven = sign.filter(|&s| {
        let signed = if s > 0 { (**g).clone() } else { Expr::negate((**g).clone()) };
        holds(&[above(signed, Expr::int(0))])
    });
    if *f == Func::Sign {
        return proven.map(Expr::int);
    }
    match proven {
        Some(s) if s > 0 => Some((**g).clone()),
        Some(_) => Some(Expr::negate((**g).clone())),
        None => Some(e.clone()),
    }
}
