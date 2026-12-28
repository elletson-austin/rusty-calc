//! The answers of an equation's factors put together (docs/design/cas/c4-solving.md, "What
//! C4n left"): every root and family once. Two roots are one when their difference
//! simplifies to 0, and two when an interval proves it isn't 0. A family offset + period·n
//! swallows the roots and families inside it. What can't be decided, or two families that
//! overlap only in part, gives no answer at all rather than a list with something twice.

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::simplify::{decided, simplify};
use crate::cas::solve::{Solutions, still_open, unguarded};
use crate::cas::solve_spans::{meet, span_of};
use crate::exact::{Integer, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::Stopped;

/// `from` added to `into`, both of one equation's unknown: the union of what they list.
/// `None` when it can't be told whether two entries are the same.
pub(crate) fn join(into: &mut Solutions, from: Solutions) -> Option<()> {
    if from.everything.is_some() {
        into.everything = from.everything;
    }
    for factor in from.unsolved {
        if !into.unsolved.contains(&factor) {
            into.unsolved.push(factor);
        }
    }
    for root in from.non_real {
        if !into.non_real.contains(&root) {
            into.non_real.push(root);
        }
    }
    into.not_real |= from.not_real;
    into.unlisted_non_real |= from.unlisted_non_real;
    for family in from.families {
        add_family(&mut into.families, family)?;
    }
    for root in from.roots {
        add_root(&mut into.roots, root)?;
    }
    into.intervals.extend(from.intervals);
    let mut kept = Vec::new();
    for root in std::mem::take(&mut into.roots) {
        if !in_a_family(&root, &into.families)? {
            kept.push(root);
        }
    }
    into.roots = in_order(kept);
    if into.everything.is_some() {
        into.roots.clear();
        into.families.clear();
        into.intervals.clear();
    }
    into.settle()
}

/// `root` added unless it's there.
fn add_root(roots: &mut Vec<Expr>, root: Expr) -> Option<()> {
    let (value, own) = unguarded(root.clone());
    for old in roots.iter_mut() {
        let (other, theirs) = unguarded(old.clone());
        if same(&value, &other)? {
            // one equation's root: the same conditions, or none on one of them
            if own.is_empty() {
                *old = root;
            } else if !theirs.is_empty() && own != theirs {
                return None;
            }
            return Some(());
        }
    }
    roots.push(root);
    Some(())
}

/// Whether two values are one number. With a parameter, two values written differently are
/// taken as two, as the formula roots are (C4f).
pub(crate) fn same(a: &Expr, b: &Expr) -> Option<bool> {
    if a == b {
        return Some(true);
    }
    let difference = Expr::bin(BinOp::Sub, a.clone(), b.clone());
    if unguarded(simplify(&difference).expr).0 == Expr::int(0) {
        return Some(true);
    }
    if !free_vars(&difference).is_empty() {
        return Some(false);
    }
    decided(&Condition::NonZero(difference)).and_then(|differs| differs.then_some(false))
}

/// Smallest first, when every pair can be told apart; else as they came.
pub(crate) fn in_order(roots: Vec<Expr>) -> Vec<Expr> {
    let below = |a: &Expr, b: &Expr| {
        let sides = vec![unguarded(a.clone()).0, unguarded(b.clone()).0];
        decided(&Condition::Compare { sides, ops: vec![Rel::Less] })
    };
    // an insertion sort: the lists are short, and each comparison must be decided
    let mut sorted: Vec<Expr> = Vec::new();
    for root in &roots {
        let mut at = sorted.len();
        for (i, other) in sorted.iter().enumerate() {
            match below(root, other) {
                Some(true) => {
                    at = i;
                    break;
                }
                Some(false) => {}
                None => return roots,
            }
        }
        sorted.insert(at, root.clone());
    }
    sorted
}

/// offset + period·n, with the conditions beside `{n in Z}`.
pub(crate) struct Family {
    pub offset: Expr,
    pub period: Expr,
    conditions: Vec<Condition>,
}

impl Family {
    pub(crate) fn of(family: &Expr) -> Option<Family> {
        let (value, mut conditions) = unguarded(family.clone());
        let Some(Condition::Integer(Expr::Var(n))) = conditions.pop() else { return None };
        let n = n.to_string();
        let period = unguarded(simplify(&diff(&value, &n).ok()?).expr).0;
        let offset = unguarded(simplify(&substitute(&value, &n, &Expr::int(0)).ok()?).expr).0;
        Some(Family { offset, period, conditions })
    }
}

/// How the numbers of one family stand to another's.
enum Overlap {
    Apart,
    /// The first's are all among the second's.
    Within,
    /// The second's are all among the first's.
    Holds,
}

/// `None` when it can't be told, or they share only some.
fn overlap(a: &Family, b: &Family) -> Option<Overlap> {
    let exact = |e: Expr| Canon::of(&unguarded(simplify(&e).expr).0)?.exact_number();
    let ratio = exact(Expr::bin(BinOp::Div, a.period.clone(), b.period.clone()))?;
    let ratio = if ratio.signum() < 0 { -&ratio } else { ratio };
    if ratio.is_zero() {
        return None;
    }
    // the largest step both periods are whole multiples of: period b / denom
    let step = Expr::bin(
        BinOp::Div,
        b.period.clone(),
        Expr::Num(Number::Exact(Rational::from(ratio.denom().clone()))),
    );
    let apart = Expr::bin(BinOp::Div, Expr::bin(BinOp::Sub, a.offset.clone(), b.offset.clone()), step);
    let apart = unguarded(simplify(&apart).expr).0;
    let whole = match Canon::of(&apart).and_then(|c| c.exact_number()) {
        Some(q) => q.is_integer(),
        None => {
            // a number that isn't a fraction: not whole when sin(π·it) isn't 0
            let sine = Expr::call(Func::Sin, Expr::bin(BinOp::Mul, Expr::Const(Constant::Pi), apart));
            if decided(&Condition::NonZero(sine)) != Some(true) {
                return None;
            }
            false
        }
    };
    if !whole {
        Some(Overlap::Apart)
    } else if *ratio.denom() == Integer::ONE {
        Some(Overlap::Within)
    } else if *ratio.numer() == Integer::ONE {
        Some(Overlap::Holds)
    } else {
        None
    }
}

/// `family` added, unless one there has it all; those it has all of are dropped.
fn add_family(families: &mut Vec<Expr>, family: Expr) -> Option<()> {
    if families.contains(&family) {
        return Some(());
    }
    let new = Family::of(&family)?;
    // which of those there the new one swallows
    let mut kept = Vec::new();
    for old in families.iter() {
        let other = Family::of(old)?;
        match overlap(&new, &other)? {
            Overlap::Apart => kept.push(old.clone()),
            // dropping one for the other needs the other's conditions to be no stronger
            Overlap::Within if other.conditions.is_empty() => return Some(()),
            Overlap::Holds if new.conditions.is_empty() => {}
            Overlap::Within | Overlap::Holds => return None,
        }
    }
    kept.push(family);
    *families = kept;
    Some(())
}

/// Whether `root` is one of a family's numbers.
fn in_a_family(root: &Expr, families: &[Expr]) -> Option<bool> {
    let (value, _) = unguarded(root.clone());
    for family in families {
        let family = Family::of(family)?;
        let apart = Expr::bin(
            BinOp::Div,
            Expr::bin(BinOp::Sub, value.clone(), family.offset.clone()),
            family.period.clone(),
        );
        let apart = unguarded(simplify(&apart).expr).0;
        let whole = match Canon::of(&apart).and_then(|c| c.exact_number()) {
            Some(q) => q.is_integer(),
            None if !free_vars(&apart).is_empty() => false,
            None => {
                let sine = Expr::call(Func::Sin, Expr::bin(BinOp::Mul, Expr::Const(Constant::Pi), apart));
                if decided(&Condition::NonZero(sine)) != Some(true) {
                    return None;
                }
                false
            }
        };
        if whole {
            return family.conditions.is_empty().then_some(true);
        }
    }
    Some(false)
}

/// Joined answers where the whole equation is defined, with what's still open there beside
/// each root; `None` for an answer that can't be checked this way.
pub(crate) fn within(mut found: Solutions, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    if found.everything.is_some() {
        found.everything = None;
        found.every(conditions.to_vec());
        return Ok(Some(found));
    }
    let checked = |roots: Vec<Expr>, family: bool| -> Stopped<Option<Vec<Expr>>> {
        let mut kept = Vec::new();
        for root in roots {
            let (value, mut own) = unguarded(root);
            // a family's `{n in Z}` stays last
            let (integer, n) = match (family, own.pop()) {
                (true, Some(Condition::Integer(Expr::Var(n)))) => {
                    (Some(Condition::Integer(Expr::Var(n.clone()))), Some(n.to_string()))
                }
                (true, _) => return Ok(None),
                (false, last) => {
                    own.extend(last);
                    (None, None)
                }
            };
            let Some(open) = still_open(conditions, x, &value, n.as_deref())? else { continue };
            for condition in open {
                if !own.contains(&condition) {
                    own.push(condition);
                }
            }
            own.extend(integer);
            kept.push(Expr::guarded(value, own));
        }
        Ok(Some(kept))
    };
    let Some(roots) = checked(std::mem::take(&mut found.roots), false)? else { return Ok(None) };
    let Some(families) = checked(std::mem::take(&mut found.families), true)? else { return Ok(None) };
    // a root that isn't real, dropped or kept, is a root in ℂ all the same
    found.not_real |= !found.non_real.is_empty();
    let Some(non_real) = checked(std::mem::take(&mut found.non_real), false)? else { return Ok(None) };
    found.roots = roots;
    found.families = families;
    found.non_real = non_real;
    // spans are cut to where the equation is defined, which only comparisons say
    if !found.intervals.is_empty() {
        let Some(defined) = span_of(conditions, x) else { return Ok(None) };
        let mut cut = Vec::new();
        for span in std::mem::take(&mut found.intervals) {
            let Some(defined) = &defined else { continue };
            let Some(both) = meet(&span, defined) else { return Ok(None) };
            cut.extend(both);
        }
        found.intervals = cut;
        if found.settle().is_none() {
            return Ok(None);
        }
    }
    Ok(Some(found))
}
