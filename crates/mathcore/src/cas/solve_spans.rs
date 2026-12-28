//! Whole intervals of solutions beside single roots (docs/design/cas/c4-solving.md, "Round
//! 35's solve"): `abs(x) + abs(x - 1) = 1` is `0 ≤ x ≤ 1`, `(abs(x) - x)*(x + 2) = 0` is
//! `x = -2 or x ≥ 0`.
//!
//! A set is written as intervals when its conditions are comparisons in the unknown, each
//! linear in it with fractions. A union (`settle`) is written one way only: spans that touch
//! are one, none holds a root, and one point is a root. Every order it needs must be
//! decided, or there is no claim.

use std::cmp::Ordering;

use crate::cas::canon::Canon;
use crate::cas::isolate::coefficients::coefficients_of;
use crate::cas::join::same;
use crate::cas::solve::{Solutions, decided_simplified};
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Expr, Rel};
use crate::lang::number::Number;

/// An interval of solutions; `None` at a side: no end that way.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub lo: Option<End>,
    pub hi: Option<End>,
}

/// Where a span ends, and whether that number solves too.
#[derive(Debug, Clone, PartialEq)]
pub struct End {
    pub at: Expr,
    pub included: bool,
}

impl Span {
    pub(crate) const LINE: Span = Span { lo: None, hi: None };

    /// The comparison that says x is in the span: `0 ≤ x < 1`, `x ≥ 0`. Not for the whole line.
    pub(crate) fn condition(&self, x: &str) -> Condition {
        let x = Expr::var(x);
        let below = |end: &End| if end.included { Rel::LessEq } else { Rel::Less };
        let (sides, ops) = match (&self.lo, &self.hi) {
            (Some(lo), Some(hi)) => (vec![lo.at.clone(), x, hi.at.clone()], vec![below(lo), below(hi)]),
            (Some(lo), None) => {
                let above = if lo.included { Rel::GreaterEq } else { Rel::Greater };
                (vec![x, lo.at.clone()], vec![above])
            }
            (None, Some(hi)) => (vec![x, hi.at.clone()], vec![below(hi)]),
            (None, None) => unreachable!("the whole line is `every x`, not a span"),
        };
        Condition::Compare { sides, ops }
    }
}

/// How two numbers stand; `None` when that isn't decided.
pub(crate) fn order(a: &Expr, b: &Expr) -> Option<Ordering> {
    if a == b {
        return Some(Ordering::Equal);
    }
    let less = |a: &Expr, b: &Expr| {
        let sides = vec![a.clone(), b.clone()];
        decided_simplified(&Condition::Compare { sides, ops: vec![Rel::Less] }) == Some(true)
    };
    if less(a, b) {
        Some(Ordering::Less)
    } else if less(b, a) {
        Some(Ordering::Greater)
    } else {
        (same(a, b) == Some(true)).then_some(Ordering::Equal)
    }
}

/// Where all of `conditions` hold, as one span. The outer `None`: they aren't all
/// comparisons linear in x with fractions; the inner: they hold nowhere.
pub(crate) fn span_of(conditions: &[Condition], x: &str) -> Option<Option<Span>> {
    let unknown = Canon::of(&Expr::var(x))?;
    let mut all = Some(Span::LINE);
    for condition in conditions {
        let Condition::Compare { sides, ops } = condition else { return None };
        for (pair, rel) in sides.windows(2).zip(ops) {
            let difference = Expr::bin(BinOp::Sub, pair[0].clone(), pair[1].clone());
            let line = coefficients_of(&Canon::of(&difference)?, &unknown, x).ok()??;
            let numbers: Vec<Rational> = line.iter().map(Canon::exact_number).collect::<Option<_>>()?;
            let (b, a) = match numbers.as_slice() {
                [] => (Rational::ZERO, Rational::ZERO),
                [b] => (b.clone(), Rational::ZERO),
                [b, a] => (b.clone(), a.clone()),
                [_, _, _, ..] => return None,
            };
            let included = matches!(rel, Rel::LessEq | Rel::GreaterEq);
            let mut below = matches!(rel, Rel::Less | Rel::LessEq);
            let one = if a.is_zero() {
                // no x left: b rel 0 holds everywhere or nowhere
                let holds = if b.is_zero() { included } else { (b.signum() < 0) == below };
                holds.then_some(Span::LINE)
            } else {
                below ^= a.signum() < 0;
                let at = Expr::Num(Number::Exact((-&b).checked_mul(&a.recip()?)?));
                let end = Some(End { at, included });
                Some(if below { Span { lo: None, hi: end } } else { Span { lo: end, hi: None } })
            };
            all = match (all, one) {
                (Some(all), Some(one)) => meet(&all, &one)?,
                (None, _) | (_, None) => None,
            };
        }
    }
    Some(all)
}

/// The numbers in both spans: the outer `None` when an order isn't decided, the inner when
/// there are none. One number is a span with both ends at it.
pub(crate) fn meet(a: &Span, b: &Span) -> Option<Option<Span>> {
    // the narrower end of the two: `towards` is the way a narrower one lies
    let narrower = |a: &Option<End>, b: &Option<End>, towards: Ordering| -> Option<Option<End>> {
        Some(match (a, b) {
            (None, end) | (end, None) => end.clone(),
            (Some(a), Some(b)) => {
                let way = order(&b.at, &a.at)?;
                Some(if way == Ordering::Equal {
                    End { at: a.at.clone(), included: a.included && b.included }
                } else if way == towards {
                    b.clone()
                } else {
                    a.clone()
                })
            }
        })
    };
    let lo = narrower(&a.lo, &b.lo, Ordering::Greater)?;
    let hi = narrower(&a.hi, &b.hi, Ordering::Less)?;
    let span = Span { lo, hi };
    Some(holds_a_number(&span)?.then_some(span))
}

/// Whether the span isn't empty.
fn holds_a_number(span: &Span) -> Option<bool> {
    let (Some(lo), Some(hi)) = (&span.lo, &span.hi) else { return Some(true) };
    Some(match order(&lo.at, &hi.at)? {
        Ordering::Less => true,
        Ordering::Equal => lo.included && hi.included,
        Ordering::Greater => false,
    })
}

/// The one number of a span that has only one.
fn point(span: &Span) -> Option<Option<Expr>> {
    let (Some(lo), Some(hi)) = (&span.lo, &span.hi) else { return Some(None) };
    Some((order(&lo.at, &hi.at)? == Ordering::Equal).then(|| lo.at.clone()))
}

impl Solutions {
    /// Every x where `conditions` hold is a solution, written into an answer that lists no
    /// root yet: as a span (or one root, or nothing) when `span_of` reads them, else as
    /// "every x" under them.
    pub(crate) fn every(&mut self, conditions: Vec<Condition>) {
        let written = span_of(&conditions, &self.unknown).and_then(|span| match span {
            None => Some(()),
            Some(span) if span == Span::LINE => {
                self.everything = Some(Vec::new());
                Some(())
            }
            Some(span) => {
                match point(&span)? {
                    Some(root) => self.roots.push(root),
                    None => self.intervals.push(span),
                }
                Some(())
            }
        });
        if written.is_none() {
            self.everything = Some(conditions);
        }
    }

    /// The spans and roots as one set, written one way: left to right, spans that touch
    /// merged, a root in one (or at its end, which it closes) dropped, one number a root,
    /// the whole line `every x`. `None`, and no claim, when an order isn't decided, a root
    /// has conditions, or there are families. Without spans, nothing changes.
    pub(crate) fn settle(&mut self) -> Option<()> {
        if self.intervals.is_empty() {
            return Some(());
        }
        if !self.families.is_empty() || self.roots.iter().any(|r| matches!(r, Expr::Guarded(..))) {
            return None;
        }
        let points = self.roots.iter().map(|r| {
            let end = Some(End { at: r.clone(), included: true });
            Span { lo: end.clone(), hi: end }
        });
        let mut pieces = Vec::new();
        for span in self.intervals.iter().cloned().chain(points) {
            if holds_a_number(&span)? {
                pieces.push(span);
            }
        }
        let mut union: Vec<Span> = Vec::new();
        for next in in_order(pieces)? {
            let Some(last) = union.last_mut() else {
                union.push(next);
                continue;
            };
            let touch = match (&last.hi, &next.lo) {
                (None, _) | (_, None) => true,
                (Some(hi), Some(lo)) => match order(&lo.at, &hi.at)? {
                    Ordering::Less => true,
                    Ordering::Equal => hi.included || lo.included,
                    Ordering::Greater => false,
                },
            };
            if !touch {
                union.push(next);
                continue;
            }
            last.hi = match (last.hi.take(), next.hi) {
                (None, _) | (_, None) => None,
                (Some(a), Some(b)) => Some(match order(&a.at, &b.at)? {
                    Ordering::Less => b,
                    Ordering::Equal => End { included: a.included || b.included, ..a },
                    Ordering::Greater => a,
                }),
            };
        }
        let (mut roots, mut spans) = (Vec::new(), Vec::new());
        for span in union {
            match point(&span)? {
                Some(root) => roots.push(root),
                None => spans.push(span),
            }
        }
        if spans == [Span::LINE] {
            spans.clear();
            roots.clear();
            self.everything = Some(Vec::new());
        }
        self.roots = roots;
        self.intervals = spans;
        Some(())
    }
}

/// The spans by where they start, one with its start included first.
fn in_order(spans: Vec<Span>) -> Option<Vec<Span>> {
    let mut sorted: Vec<Span> = Vec::new();
    for span in spans {
        // an insertion sort: the lists are short, and each comparison must be decided
        let mut at = sorted.len();
        for (i, other) in sorted.iter().enumerate() {
            let first = match (&span.lo, &other.lo) {
                (None, Some(_)) => true,
                (_, None) => false,
                (Some(a), Some(b)) => match order(&a.at, &b.at)? {
                    Ordering::Less => true,
                    Ordering::Equal => a.included && !b.included,
                    Ordering::Greater => false,
                },
            };
            if first {
                at = i;
                break;
            }
        }
        sorted.insert(at, span);
    }
    Some(sorted)
}
