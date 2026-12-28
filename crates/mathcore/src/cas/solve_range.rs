//! An exact answer cut to the range written in the call, `solve(x^2 = 2, x, 0, 5)`
//! (docs/design/cas/c4-solving.md, "A range on an exact answer"): the roots in it, an end
//! counting. Membership is decided exactly or by intervals (`decided`); what can't be
//! decided (a parameter, too close to an end) stays on the root as `{lo ≤ … ≤ hi}`, which
//! says so. A family in a whole number n, with no parameter, gives its members there, at
//! most `MAX_CASES` of them: n's bounds come from n = (x − offset)/period when it stands
//! linearly, else from carrying the range back through the operations around it
//! (`solve_preimage.rs`). Any other family, or a longer list, stays a family under that
//! condition. Roots in ℂ aren't in a real range.

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::decimals::with_decimals;
use crate::cas::enclose::{MAX_SERIES, over, series};
use crate::cas::isolate::MAX_CASES;
use crate::cas::join::{Family, in_order, same};
use crate::cas::simplify::simplify;
use crate::cas::solve::{Solutions, decided_simplified, judge, unguarded};
use crate::cas::solve_preimage::numbers_reaching;
use crate::cas::solve_spans::{End, Span, meet, order};
use crate::exact::{Integer, Interval, Precision, Rational};
use crate::lang::cause::{Cause, SearchedRange};
use crate::lang::error::Result;
use crate::lang::expr::{BinOp, Condition, Expr, Rel, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::{Proof, Verdict};

/// The range: its ends as exact expressions with no variables, and as it is shown.
pub(crate) struct Range<'a> {
    pub lo: &'a Expr,
    pub hi: &'a Expr,
    pub shown: SearchedRange,
}

/// `verdict` with only what lies in `range`. What isn't an answer stays as it is.
pub(crate) fn in_range(verdict: Verdict<Solutions>, range: &Range<'_>) -> Result<Verdict<Solutions>> {
    let Verdict::Found(found) = verdict else { return Ok(verdict) };
    let Some(restricted) = restricted(found.value, range)? else {
        return Ok(Verdict::CantTell(Cause::RangeEndsNotProvable.into()));
    };
    // the decimals are beside the roots that are listed now
    Ok(match judge(with_decimals(restricted)) {
        Verdict::None(Proof::Exhausted(_) | Proof::NotReal) => {
            Verdict::None(Proof::NoneInRange(range.shown.to_string()))
        }
        other => other,
    })
}

/// `None` when roots and spans can't be put in order with the range's ends.
fn restricted(mut s: Solutions, range: &Range<'_>) -> Result<Option<Solutions>> {
    s.within = Some(range.shown.clone());
    s.non_real.clear();
    s.unlisted_non_real = false;
    s.not_real = false;
    s.decimals.clear();
    for case in &mut s.cases {
        let placeholder = Verdict::None(Proof::Contradiction);
        let answer = std::mem::replace(&mut case.answer, placeholder);
        case.answer = in_range(answer, range)?;
    }
    if let Some(conditions) = s.everything.take() {
        // all of the line is a span once cut; a set under other conditions stays as it is
        if conditions.is_empty()
            && let Some(span) = cut(&Span::LINE, range)
        {
            match span {
                Some(span) => s.intervals.push(span),
                None => return Ok(Some(s)),
            }
            if s.settle().is_some() {
                return Ok(Some(s));
            }
            s.intervals.clear();
        }
        let mut conditions = conditions;
        conditions.push(between(Expr::var(&s.unknown), range));
        s.everything = Some(conditions);
        return Ok(Some(s));
    }
    let mut roots = Vec::new();
    for root in std::mem::take(&mut s.roots) {
        let (value, own) = unguarded(root);
        roots.extend(kept(value, own, range));
    }
    let mut families = Vec::new();
    // families that aren't linear share members (±sqrt(pi*n) at 0), so they are listed all
    // together or not at all: a root is never listed beside a family that has it
    let (linear, curved): (Vec<Expr>, Vec<Expr>) =
        std::mem::take(&mut s.families).into_iter().partition(is_linear);
    for family in linear {
        match members(&family, range)?.and_then(|found| merged(&roots, found)) {
            Some(all) => roots = all,
            None => families.push(under_range(family, range)),
        }
    }
    let mut all = Some(roots.clone());
    for family in &curved {
        let Some(so_far) = &all else { break };
        all = members(family, range)?.and_then(|found| merged(so_far, found));
    }
    match all {
        Some(all) => roots = all,
        None => families.extend(curved.into_iter().map(|f| under_range(f, range))),
    }
    s.roots = smallest_first(roots);
    s.families = families;
    if s.intervals.is_empty() {
        return Ok(Some(s));
    }
    let spans = std::mem::take(&mut s.intervals);
    let cut: Option<Vec<Option<Span>>> = spans.iter().map(|span| cut(span, range)).collect();
    if let Some(cut) = cut {
        let mut there = s.clone();
        there.intervals = cut.into_iter().flatten().collect();
        // no span left: the roots stand as they are
        if there.settle().is_some() {
            return Ok(Some(there));
        }
    }
    // one span alone can stay under its comparison and the range, undecided as they are
    match spans.as_slice() {
        [span] if s.roots.is_empty() => {
            let x = s.unknown.clone();
            s.everything = Some(vec![span.condition(&x), between(Expr::var(&x), range)]);
            Ok(Some(s))
        }
        _ => Ok(None),
    }
}

/// The part of `span` in the range, ends counting; the outer `None` when that isn't decided.
fn cut(span: &Span, range: &Range<'_>) -> Option<Option<Span>> {
    let end = |at: &Expr| Some(End { at: at.clone(), included: true });
    // the range's own ends must be in order too
    order(range.lo, range.hi)?;
    meet(span, &Span { lo: end(range.lo), hi: end(range.hi) })
}

/// A listed root and an interval around it, when it has one: worked out once.
type Placed = (Expr, Option<Interval>);

fn placed(root: Expr) -> Placed {
    let value = unguarded(root.clone()).0;
    let around = (series(&value) <= MAX_SERIES)
        .then(|| {
            by_bisection(&value)
                .or_else(|| over(&value, Precision::new(32), "n", &Interval::point(Rational::ZERO)).ok())
        })
        .flatten();
    (root, around)
}

/// The most halvings of `by_bisection`: past 32 bits of the root.
const HALVINGS: u32 = 34;

/// An interval around ±u^(1/k), 3 ≤ k ≤ 8, u proven above 0: by halving an interval on
/// exact k-th powers, a tenth of the time of the series for ln and exp (a curved family's
/// members are mostly such roots, forty of them on every keystroke).
fn by_bisection(value: &Expr) -> Option<Interval> {
    if let Expr::Neg(root) = value {
        return Some(by_bisection(root)?.neg());
    }
    let Expr::Bin(BinOp::Pow, u, exponent) = value else { return None };
    let exponent = Canon::of(exponent)?.exact_number()?;
    let k = exponent.recip()?.to_integer()?.to_i64().filter(|k| (3..=8).contains(k))?;
    if series(u) > MAX_SERIES {
        return None;
    }
    let under = over(u, Precision::new(48), "n", &Interval::point(Rational::ZERO)).ok()?;
    if under.lo().signum() <= 0 {
        return None;
    }
    let k = i32::try_from(k).ok()?;
    // 2^(e−1) < v < 2^(e+1) for v's bits e, so its k-th root is within these
    let bound = |v: &Rational, up: bool| -> Option<Rational> {
        let e = i64::try_from(v.numer().bits()).ok()? - i64::try_from(v.denom().bits()).ok()?;
        let e = i32::try_from(e).ok()?;
        let (mut lo, mut hi) = (
            Rational::integer(2).pow((e - 1).div_euclid(k))?,
            Rational::integer(2).pow((e + 1).div_euclid(k) + 1)?,
        );
        let half = Rational::new(1, 2)?;
        for _ in 0..HALVINGS {
            let middle = lo.checked_add(&hi)?.checked_mul(&half)?;
            if middle.pow(k)? <= *v {
                lo = middle;
            } else {
                hi = middle;
            }
        }
        Some(if up { hi } else { lo })
    };
    Interval::new(bound(under.lo(), false)?, bound(under.hi(), true)?)
}

/// `roots` and those of `more` that aren't among them; `None` when that is over `MAX_CASES`,
/// or two can't be told to be one number or two (`sqrt(pi*n)` from two branches), so a list
/// would risk having one root twice.
fn merged(roots: &[Placed], more: Vec<Placed>) -> Option<Vec<Placed>> {
    let mut all = roots.to_vec();
    for (root, here) in more {
        if all.iter().any(|(r, _)| *r == root) {
            continue;
        }
        let mut known = false;
        for (other, there) in &all {
            let apart =
                here.as_ref().zip(there.as_ref()).is_some_and(|(a, b)| a.hi() < b.lo() || b.hi() < a.lo());
            if !apart && same(&unguarded(root.clone()).0, &unguarded(other.clone()).0)? {
                known = true;
                break;
            }
        }
        if !known {
            all.push((root, here));
        }
    }
    (all.len() <= MAX_CASES).then_some(all)
}

/// Smallest first: by the intervals where they keep the roots apart, else by `in_order`,
/// which decides every comparison and takes a second for fifty cube roots.
fn smallest_first(mut roots: Vec<Placed>) -> Vec<Expr> {
    if roots.iter().all(|(_, around)| around.is_some()) {
        roots.sort_by(|a, b| a.1.as_ref().map(Interval::lo).cmp(&b.1.as_ref().map(Interval::lo)));
        let apart = |pair: &[Placed]| {
            pair[0].1.as_ref().zip(pair[1].1.as_ref()).is_some_and(|(a, b)| a.hi() < b.lo())
        };
        if roots.windows(2).all(apart) {
            return roots.into_iter().map(|(r, _)| r).collect();
        }
    }
    in_order(roots.into_iter().map(|(r, _)| r).collect())
}

/// lo ≤ value ≤ hi, as it is written.
fn between(value: Expr, range: &Range<'_>) -> Condition {
    let sides = vec![range.lo.clone(), value, range.hi.clone()];
    Condition::Compare { sides, ops: vec![Rel::LessEq, Rel::LessEq] }
}

/// The root `value` under `own`, when it isn't proven to lie outside the range; with the
/// range as one more condition when it isn't proven to lie inside either. Intervals around
/// the three decide it at once where they are apart.
fn kept(value: Expr, mut own: Vec<Condition>, range: &Range<'_>) -> Option<Placed> {
    let (_, around) = placed(value.clone());
    let ends = enclosed(range.lo).zip(enclosed(range.hi));
    let (mut inside, mut outside) = (false, false);
    if let Some((v, (lo, hi))) = around.as_ref().zip(ends.as_ref()) {
        inside = lo.hi() < v.lo() && v.hi() < hi.lo();
        outside = v.hi() < lo.lo() || hi.hi() < v.lo();
    }
    if outside {
        return None;
    }
    if !inside {
        let at_most = |a: &Expr, b: &Expr| {
            let sides = vec![a.clone(), b.clone()];
            decided_simplified(&Condition::Compare { sides, ops: vec![Rel::LessEq] })
        };
        match (at_most(range.lo, &value), at_most(&value, range.hi)) {
            (Some(false), _) | (_, Some(false)) => return None,
            (Some(true), Some(true)) => {}
            (None, _) | (_, None) => own.push(between(value.clone(), range)),
        }
    }
    Some((Expr::guarded(value, own), around))
}

/// A family that isn't listed, with the range among its conditions, before `{n in Z}`.
fn under_range(family: Expr, range: &Range<'_>) -> Expr {
    let (value, mut own) = unguarded(family);
    let at = own.len().saturating_sub(1);
    own.insert(at, between(value.clone(), range));
    Expr::guarded(value, own)
}

/// The family as offset + period·n with numbers for both, when it is one.
fn linear_parts(family: &Expr) -> Option<Family> {
    Family::of(family)
        .filter(|parts| free_vars(&parts.period).is_empty() && free_vars(&parts.offset).is_empty())
}

fn is_linear(family: &Expr) -> bool {
    linear_parts(family).is_some()
}

/// The numbers of `family` in the range; `None` when they can't be listed: it has a
/// parameter, n can't be bounded, or there are more than `MAX_CASES`.
fn members(family: &Expr, range: &Range<'_>) -> Result<Option<Vec<Placed>>> {
    let (value, own) = unguarded(family.clone());
    let Some(Condition::Integer(Expr::Var(n))) = own.last() else { return Ok(None) };
    let n = n.to_string();
    if free_vars(&value).iter().any(|v| *v != n) {
        return Ok(None);
    }
    let numbers = match linear_parts(family) {
        Some(parts) => linear_numbers(&parts, range),
        // two to spare, as at the ends of a linear one
        None => numbers_reaching(&value, &n, range.lo, range.hi, MAX_CASES + 2),
    };
    let Some(numbers) = numbers else { return Ok(None) };
    let mut found = Vec::new();
    for k in numbers {
        let put = |e: &Expr| -> Result<Expr> {
            let number = Expr::Num(Number::Exact(Rational::integer(i128::from(k))));
            Ok(unguarded(simplify(&substitute(e, &n, &number)?).expr).0)
        };
        let mut conditions = Vec::new();
        let mut fails = false;
        for condition in &own[..own.len() - 1] {
            let exprs: Vec<Expr> = condition.exprs().into_iter().map(put).collect::<Result<_>>()?;
            let there = condition.rebuilt(exprs.into_iter());
            match decided_simplified(&there) {
                Some(true) => {}
                Some(false) => fails = true,
                None => conditions.push(there),
            }
        }
        if !fails {
            found.extend(kept(put(&value)?, conditions, range));
        }
    }
    Ok((found.len() <= MAX_CASES).then_some(found))
}

/// Every n for which offset + period·n may be in the range, for numbers for both; `None`
/// when that isn't shown, or they are more than `MAX_CASES` + 3.
fn linear_numbers(parts: &Family, range: &Range<'_>) -> Option<Vec<i64>> {
    // n = (x − offset)/period at both ends of the range, whichever way it runs
    let at = |end: &Expr| {
        let from_offset = Expr::bin(BinOp::Sub, end.clone(), parts.offset.clone());
        enclosed(&Expr::bin(BinOp::Div, from_offset, parts.period.clone()))
    };
    let ends = at(range.lo)?.hull(&at(range.hi)?);
    // every whole number outside these two is proven outside the range
    let whole = |q: Option<Integer>| q.and_then(|q| q.to_i64());
    let first = whole(ends.lo().floor())?;
    let last = whole((-ends.hi()).floor())?.checked_neg()?;
    // the two ends may each be one past
    let near = last.checked_sub(first).is_some_and(|span| span <= MAX_CASES as i64 + 2);
    near.then(|| (first..=last).collect())
}

/// An interval around the number `e`.
pub(crate) fn enclosed(e: &Expr) -> Option<Interval> {
    if series(e) > MAX_SERIES {
        return None;
    }
    // any name e doesn't have: it has none
    over(e, Precision::new(64), "n", &Interval::point(Rational::ZERO)).ok()
}
