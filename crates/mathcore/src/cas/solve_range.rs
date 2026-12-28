//! An exact answer cut to the range written in the call, `solve(x^2 = 2, x, 0, 5)`
//! (docs/design/cas/c4-solving.md, "A range on an exact answer"): the roots in it, an end
//! counting. Membership is decided exactly or by intervals (`decided`); what can't be
//! decided (a parameter, too close to an end) stays on the root as `{lo ≤ … ≤ hi}`, which
//! says so. A family offset + period·n with numbers for both gives its members there, at
//! most `MAX_CASES` of them; any other family, or a longer list, stays a family under that
//! condition. Roots in ℂ aren't in a real range.

use crate::cas::calculus::substitute;
use crate::cas::decimals::with_decimals;
use crate::cas::enclose::{MAX_SERIES, over, series};
use crate::cas::isolate::MAX_CASES;
use crate::cas::join::{Family, in_order};
use crate::cas::simplify::simplify;
use crate::cas::solve::{Solutions, decided_simplified, judge, unguarded};
use crate::exact::{Integer, Interval, Precision, Rational};
use crate::lang::cause::SearchedRange;
use crate::lang::error::Result;
use crate::lang::expr::{Condition, Expr, Rel, free_vars};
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
    let restricted = restricted(found.value, range)?;
    // the decimals are beside the roots that are listed now
    Ok(match judge(with_decimals(restricted)) {
        Verdict::None(Proof::Exhausted(_) | Proof::NotReal) => {
            Verdict::None(Proof::NoneInRange(range.shown.to_string()))
        }
        other => other,
    })
}

fn restricted(mut s: Solutions, range: &Range<'_>) -> Result<Solutions> {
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
    if let Some(conditions) = &mut s.everything {
        conditions.push(between(Expr::var(&s.unknown), range));
        return Ok(s);
    }
    let mut roots = Vec::new();
    for root in std::mem::take(&mut s.roots) {
        let (value, own) = unguarded(root);
        roots.extend(kept(value, own, range));
    }
    let mut families = Vec::new();
    for family in std::mem::take(&mut s.families) {
        match members(&family, range)? {
            Some(found) if roots.len() + found.len() <= MAX_CASES => {
                for root in found {
                    if !roots.contains(&root) {
                        roots.push(root);
                    }
                }
            }
            Some(_) | None => families.push(under_range(family, range)),
        }
    }
    s.roots = in_order(roots);
    s.families = families;
    Ok(s)
}

/// lo ≤ value ≤ hi, as it is written.
fn between(value: Expr, range: &Range<'_>) -> Condition {
    let sides = vec![range.lo.clone(), value, range.hi.clone()];
    Condition::Compare { sides, ops: vec![Rel::LessEq, Rel::LessEq] }
}

/// The root `value` under `own`, when it isn't proven to lie outside the range; with the
/// range as one more condition when it isn't proven to lie inside either.
fn kept(value: Expr, mut own: Vec<Condition>, range: &Range<'_>) -> Option<Expr> {
    let at_most = |a: &Expr, b: &Expr| {
        let sides = vec![a.clone(), b.clone()];
        decided_simplified(&Condition::Compare { sides, ops: vec![Rel::LessEq] })
    };
    match (at_most(range.lo, &value), at_most(&value, range.hi)) {
        (Some(false), _) | (_, Some(false)) => return None,
        (Some(true), Some(true)) => {}
        (None, _) | (_, None) => own.push(between(value.clone(), range)),
    }
    Some(Expr::guarded(value, own))
}

/// A family that isn't listed, with the range among its conditions, before `{n in Z}`.
fn under_range(family: Expr, range: &Range<'_>) -> Expr {
    let (value, mut own) = unguarded(family);
    let at = own.len().saturating_sub(1);
    own.insert(at, between(value.clone(), range));
    Expr::guarded(value, own)
}

/// The numbers of `family` in the range; `None` when they can't be listed: its period or
/// offset has a parameter, n doesn't stand linearly, or there are more than `MAX_CASES`.
fn members(family: &Expr, range: &Range<'_>) -> Result<Option<Vec<Expr>>> {
    let (value, own) = unguarded(family.clone());
    let Some(Condition::Integer(Expr::Var(n))) = own.last() else { return Ok(None) };
    let n = n.to_string();
    let Some(parts) = Family::of(family) else { return Ok(None) };
    if !free_vars(&parts.period).is_empty() || !free_vars(&parts.offset).is_empty() {
        return Ok(None);
    }
    // n = (x − offset)/period at both ends of the range, whichever way it runs
    let at = |end: &Expr| {
        use crate::lang::expr::BinOp;
        let from_offset = Expr::bin(BinOp::Sub, end.clone(), parts.offset.clone());
        enclosed(&Expr::bin(BinOp::Div, from_offset, parts.period.clone()))
    };
    let Some(ends) = at(range.lo).zip(at(range.hi)).map(|(a, b)| a.hull(&b)) else { return Ok(None) };
    // every whole number outside these two is proven outside the range
    let whole = |q: Option<Integer>| q.and_then(|q| q.to_i64());
    let (Some(first), Some(last)) = (whole(ends.lo().floor()), whole((-ends.hi()).floor())) else {
        return Ok(None);
    };
    let Some(last) = last.checked_neg() else { return Ok(None) };
    // the two ends may each be one past
    if last.checked_sub(first).is_none_or(|span| span > MAX_CASES as i64 + 2) {
        return Ok(None);
    }
    let mut found = Vec::new();
    for k in first..=last {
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

/// An interval around the number `e`.
fn enclosed(e: &Expr) -> Option<Interval> {
    if series(e) > MAX_SERIES {
        return None;
    }
    // any name e doesn't have: it has none
    over(e, Precision::new(64), "n", &Interval::point(Rational::ZERO)).ok()
}
