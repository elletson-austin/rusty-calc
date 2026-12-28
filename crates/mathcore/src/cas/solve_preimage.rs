//! Which whole numbers n can put a family's member in a range, when n doesn't stand
//! linearly (docs/design/cas/c4-solving.md, "Families that aren't linear in n"): n occurs
//! once, `sqrt(pi*n - 1)`, so the range is carried back through each operation around it,
//! by intervals that only ever grow. Every n outside what's left is proven to give no
//! member in the range; the ones inside are then checked one by one (`solve_range.rs`).

use crate::cas::isolate::occurrences;
use crate::cas::simplify::decided;
use crate::cas::solve_range::enclosed;
use crate::exact::{Integer, Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, depth, free_vars};
use crate::lang::number::Number;

/// The most pieces a set is in: an even power or a reciprocal doubles them.
const MAX_PIECES: usize = 8;

/// The precision of the ends: they only have to tell whole numbers apart.
const BITS: u64 = 64;

/// The numbers from `lo` to `hi`, `None` for no end on that side.
#[derive(Debug, Clone)]
struct Span {
    lo: Option<Rational>,
    hi: Option<Rational>,
}

/// An increasing function at a number, enclosed; `None` when it isn't.
type Rising<'a> = &'a dyn Fn(&Rational) -> Option<Interval>;

impl Span {
    fn is_empty(&self) -> bool {
        matches!((&self.lo, &self.hi), (Some(lo), Some(hi)) if lo > hi)
    }

    fn neg(&self) -> Span {
        Span { lo: self.hi.as_ref().map(|q| -q), hi: self.lo.as_ref().map(|q| -q) }
    }

    /// The image under an increasing function: an end it can't enclose is no end.
    fn image(&self, f: Rising<'_>) -> Span {
        Span {
            lo: self.lo.as_ref().and_then(f).map(|v| v.lo().clone()),
            hi: self.hi.as_ref().and_then(f).map(|v| v.hi().clone()),
        }
    }

    /// The part at `floor` and above.
    fn at_least(mut self, floor: Rational) -> Span {
        if self.lo.as_ref().is_none_or(|lo| *lo < floor) {
            self.lo = Some(floor);
        }
        self
    }
}

/// The sign an interval proves, `true` for positive; `None` when 0 is in it.
fn positive(c: &Interval) -> Option<bool> {
    c.sign().map(|s| s == std::cmp::Ordering::Greater)
}

/// Every whole number n for which `value`, the member as an expression in `n`, may lie
/// from `lo` to `hi`, smallest first: at most `most` of them. `None` when that isn't
/// bounded, is more, or an operation around n isn't one this carries the range back through.
pub(crate) fn numbers_reaching(value: &Expr, n: &str, lo: &Expr, hi: &Expr, most: usize) -> Option<Vec<i64>> {
    let range = Span { lo: Some(enclosed(lo)?.lo().clone()), hi: Some(enclosed(hi)?.hi().clone()) };
    let spans = carried_back(value, n, range)?;
    let mut found: Vec<i64> = Vec::new();
    for span in spans {
        let (lo, hi) = (span.lo?, span.hi?);
        // the first whole number at or above lo, the last at or below hi
        let first = (-&lo).floor().and_then(|k: Integer| k.to_i64())?.checked_neg()?;
        let last = hi.floor()?.to_i64()?;
        let count = last.checked_sub(first)?.checked_add(1)?;
        if count > i64::try_from(most).ok()? {
            return None;
        }
        for k in first..=last {
            if !found.contains(&k) {
                found.push(k);
            }
        }
        if found.len() > most {
            return None;
        }
    }
    found.sort_unstable();
    Some(found)
}

/// Where n may be for `e` to be in `set`: down the one path to n, one level a turn.
fn carried_back(e: &Expr, n: &str, set: Span) -> Option<Vec<Span>> {
    let mut node = e;
    let mut set = vec![set];
    for _ in 0..depth(e) {
        match node {
            Expr::Var(v) if v.as_str() == n => return Some(set),
            Expr::Guarded(value, _) => node = value,
            Expr::Neg(u) => {
                set = set.iter().map(Span::neg).collect();
                node = u;
            }
            Expr::Bin(op, a, b) => {
                let (in_a, in_b) = (occurrences(a, n), occurrences(b, n));
                let left = (in_a, in_b) == (1, 0);
                if !left && (in_a, in_b) != (0, 1) {
                    return None;
                }
                let (inside, other) = if left { (a, b) } else { (b, a) };
                set = undone(*op, left, other, set)?;
                node = inside;
            }
            Expr::Call(f, u) => {
                set = before_call(*f, set)?;
                node = u;
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. } => return None,
        }
        set.retain(|s| !s.is_empty());
        if set.len() > MAX_PIECES {
            return None;
        }
    }
    matches!(node, Expr::Var(v) if v.as_str() == n).then_some(set)
}

/// Where u may be for u ∘ c (`left`) or c ∘ u to be in `set`, c being `other`.
fn undone(op: BinOp, left: bool, other: &Expr, set: Vec<Span>) -> Option<Vec<Span>> {
    if !free_vars(other).is_empty() {
        return None;
    }
    let p = Precision::new(BITS);
    if op == BinOp::Pow {
        return if left { before_power(other, set) } else { before_exponential(other, set) };
    }
    let c = enclosed(other)?;
    let plus = |s: &Span, c: &Interval| Span {
        lo: s.lo.as_ref().and_then(|q| q.checked_add(c.lo())),
        hi: s.hi.as_ref().and_then(|q| q.checked_add(c.hi())),
    };
    Some(match op {
        BinOp::Add => set.iter().map(|s| plus(s, &c.neg())).collect(),
        BinOp::Sub if left => set.iter().map(|s| plus(s, &c)).collect(),
        BinOp::Sub => set.iter().map(|s| plus(&s.neg(), &c)).collect(),
        BinOp::Mul => {
            let c = p.recip(&c)?;
            set.iter().map(|s| times(s, &c, p)).collect::<Option<_>>()?
        }
        BinOp::Div if left => set.iter().map(|s| times(s, &c, p)).collect::<Option<_>>()?,
        // c/u = s is u = c·(1/s), and no u gives s = 0
        BinOp::Div => {
            let mut found = Vec::new();
            for s in &set {
                for r in reciprocals(s, p) {
                    found.push(times(&r, &c, p)?);
                }
            }
            found
        }
        BinOp::Pow => unreachable!("a power was taken above"),
    })
}

/// s·c for a c proven not 0.
fn times(s: &Span, c: &Interval, p: Precision) -> Option<Span> {
    if !positive(c)? {
        return times(&s.neg(), &c.neg(), p);
    }
    let at = |end: &Rational, factor: &Rational| {
        p.mul(&Interval::point(end.clone()), &Interval::point(factor.clone()))
    };
    let lo = s.lo.as_ref().and_then(|q| at(q, if q.signum() < 0 { c.hi() } else { c.lo() }));
    let hi = s.hi.as_ref().and_then(|q| at(q, if q.signum() < 0 { c.lo() } else { c.hi() }));
    Some(Span { lo: lo.map(|v| v.lo().clone()), hi: hi.map(|v| v.hi().clone()) })
}

/// Every 1/v for the v in `s` but 0: the negative ones and the positive ones apart.
fn reciprocals(s: &Span, p: Precision) -> Vec<Span> {
    let one_over = |q: &Rational| p.recip(&Interval::point(q.clone()));
    let positive_part = |s: &Span| {
        if s.hi.as_ref().is_some_and(|hi| hi.signum() <= 0) {
            return None;
        }
        let lo = s.hi.as_ref().and_then(one_over).map_or(Rational::ZERO, |v| v.lo().clone());
        let hi = s.lo.as_ref().filter(|lo| lo.signum() > 0).and_then(one_over).map(|v| v.hi().clone());
        Some(Span { lo: Some(lo), hi })
    };
    let mut found: Vec<Span> = positive_part(s).into_iter().collect();
    found.extend(positive_part(&s.neg()).map(|r| r.neg()));
    found
}

/// The k-th root of a number that is 0 or more.
fn root(q: &Rational, k: i64, p: Precision) -> Option<Interval> {
    if q.is_zero() {
        return Some(Interval::point(Rational::ZERO));
    }
    let log = p.ln(&Interval::point(q.clone()))?;
    p.exp(&p.div(&log, &Interval::point(Rational::integer(i128::from(k))))?)
}

/// Where u may be for u^c to be in `set`: c = k or 1/k whole, or their negatives.
fn before_power(exponent: &Expr, set: Vec<Span>) -> Option<Vec<Span>> {
    let Expr::Num(Number::Exact(q)) = exponent else { return None };
    let p = Precision::new(BITS);
    // u^(a/b) = s: u^a = s^b
    let (top, bottom) = (q.numer().to_i64()?, q.denom().to_i64()?);
    if top == 0 || top.unsigned_abs() > 64 || bottom > 64 {
        return None;
    }
    let mut set = set;
    if bottom > 1 {
        // a root has a value for u ≥ 0 only, and is 0 or more
        set = set
            .into_iter()
            .map(|s| s.at_least(Rational::ZERO))
            .filter(|s| !s.is_empty())
            .map(|s| s.image(&|v| p.pow(&Interval::point(v.clone()), bottom)))
            .collect();
    }
    if top < 0 {
        set = set.iter().flat_map(|s| reciprocals(s, p)).collect();
    }
    let k = top.checked_abs()?;
    let mut found = Vec::new();
    for s in set {
        if k == 1 {
            found.push(s);
        } else if k % 2 == 1 {
            let odd = |v: &Rational| {
                if v.signum() < 0 { root(&-v, k, p).map(|r| r.neg()) } else { root(v, k, p) }
            };
            found.push(s.image(&odd));
        } else {
            let half = s.at_least(Rational::ZERO);
            if half.is_empty() {
                continue;
            }
            let roots = half.image(&|v| root(v, k, p));
            found.push(roots.neg());
            found.push(roots);
        }
    }
    if bottom > 1 {
        found = found.into_iter().map(|s| s.at_least(Rational::ZERO)).collect();
    }
    Some(found)
}

/// Where u may be for b^u to be in `set`, b a number proven positive and not 1.
fn before_exponential(base: &Expr, set: Vec<Span>) -> Option<Vec<Span>> {
    let p = Precision::new(BITS);
    let log = if *base == Expr::Const(Constant::E) {
        None
    } else {
        let one = Condition::NonZero(Expr::bin(BinOp::Sub, base.clone(), Expr::int(1)));
        let b = enclosed(base)?;
        if positive(&b) != Some(true) || decided(&one) != Some(true) {
            return None;
        }
        Some(p.ln(&b)?)
    };
    let found: Vec<Span> = set.into_iter().filter_map(|s| logarithms(s, p)).collect();
    match log {
        None => Some(found),
        Some(log) => {
            let over = p.recip(&log)?;
            found.iter().map(|s| times(s, &over, p)).collect()
        }
    }
}

/// ln of the positive part of `s`; `None` when it has none.
fn logarithms(s: Span, p: Precision) -> Option<Span> {
    if s.hi.as_ref().is_some_and(|hi| hi.signum() <= 0) {
        return None;
    }
    let ln = |q: &Rational| p.ln(&Interval::point(q.clone()));
    let positive = Span { lo: s.lo.filter(|lo| lo.signum() > 0), hi: s.hi };
    Some(positive.image(&ln))
}

/// Where u may be for f(u) to be in `set`.
fn before_call(f: Func, set: Vec<Span>) -> Option<Vec<Span>> {
    let p = Precision::new(BITS);
    let power = |s: &Span, k: i64| s.image(&|v| p.pow(&Interval::point(v.clone()), k));
    Some(match f {
        Func::Sqrt => set
            .into_iter()
            .map(|s| s.at_least(Rational::ZERO))
            .filter(|s| !s.is_empty())
            .map(|s| power(&s, 2))
            .collect(),
        Func::Cbrt => set.iter().map(|s| power(s, 3)).collect(),
        Func::Exp => set.into_iter().filter_map(|s| logarithms(s, p)).collect(),
        Func::Ln | Func::Log => set
            .iter()
            .map(|s| {
                let image = s.image(&|v| p.exp(&Interval::point(v.clone())));
                // e^u is above 0, whatever the low end was
                image.at_least(Rational::ZERO)
            })
            .collect(),
        Func::Sin
        | Func::Cos
        | Func::Tan
        | Func::Cot
        | Func::Sec
        | Func::Csc
        | Func::Asin
        | Func::Acos
        | Func::Atan
        | Func::Acot
        | Func::Asec
        | Func::Acsc
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Abs
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => return None,
    })
}
