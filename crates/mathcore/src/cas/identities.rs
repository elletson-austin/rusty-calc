//! Identities simplify applies on top of the canonical form
//! (docs/design/cas/c5-trig-identities.md): sin²u + cos²u = 1, (√u)² = u, and logs of exact numbers
//! combined (`logs.rs`).
//!
//! sin u and cos u are two variables s and c of a polynomial, reduced modulo s² + c² − 1:
//! c² → 1 − s² (the form in s) or s² → 1 − c² (the form in c). A form is taken only where
//! it's shorter and has fewer terms or a lower degree in sin and cos (neither more):
//!
//! ```text
//! sin(x)^2 + cos(x)^2  →  1
//! 1 - sin(x)^2         →  cos(x)^2
//! sin(x)^4 - cos(x)^4  →  2*sin(x)^2 - 1
//! sqrt(x)^2            →  x   {x ≥ 0}
//! ```
//!
//! Each value is unchanged wherever the input has one; what a rewrite cancels becomes a
//! guard, in `simplify.rs`.
//!
//! Bounded: at most `MAX_SITES` sums are looked at, each only up to `MAX_REDUCED_TERMS`
//! terms after expanding (itself under expanding's work limit) and `MAX_ARGUMENTS`
//! arguments, powers up to `MAX_REDUCED_POWER`, `MAX_ROUNDS` times.

use std::collections::BTreeMap;

use crate::cas::canon::Canon;
use crate::cas::logs;
use crate::cas::simplify;
use crate::lang::expr::{BinOp, Condition, Expr, Func, Rel, children, size};
use crate::lang::func::Constant;
use crate::lang::number::Number;

/// The most sums one expression has reduced (the whole, and those inside calls, products,
/// quotients and powers).
const MAX_SITES: usize = 64;
/// The most arguments u of sin u and cos u reduced in one sum.
const MAX_ARGUMENTS: usize = 8;
/// The most terms of a sum (multiplied out) that's reduced.
const MAX_REDUCED_TERMS: usize = 500;
/// The highest power of sin u or cos u replaced: (1 − s²)^16 has coefficients of a few
/// digits.
const MAX_REDUCED_POWER: i64 = 32;
/// The most times one sum is reduced again (each time strictly smaller).
const MAX_ROUNDS: usize = 4;
/// The largest sum (in nodes) that's looked at, and the largest guard's piece: each look is
/// work in proportion to the size, at every level of a deep nest.
const MAX_SITE_NODES: usize = 1_000;
const MAX_PIECE_NODES: usize = 200;

/// `e` with the identities applied where that makes it smaller; `None` when nothing does.
pub(crate) fn applied(e: &Expr) -> Option<Expr> {
    if !has_work(e) {
        return None;
    }
    let mut left = MAX_SITES;
    let found = walk(e, &mut left);
    let found = site(found, &mut left);
    if found == *e {
        return None;
    }
    let found = Canon::of(&found)?.to_expr()?;
    (size(&found) < size(e)).then_some(found)
}

/// `c` with the identities applied: what a guard's piece is compared by, so a condition on
/// ln(x + sin²x + cos²x) is the one on ln(x + 1).
pub(crate) fn canon(c: &Canon) -> Canon {
    c.to_expr()
        .filter(|e| size(e) <= MAX_PIECE_NODES)
        .and_then(|e| applied(&e))
        .and_then(|e| Canon::of(&e))
        .unwrap_or_else(|| c.clone())
}

/// Whether there's anything an identity could apply to. A sine or cosine that can be
/// squared once multiplied out (two calls, or one under a power), a square root likewise, or
/// two logs of numbers to
/// combine. A necessary condition, found in one walk: a deep nest of ln x or sin x has
/// none, and costs nothing more than before.
pub(crate) fn has_work(e: &Expr) -> bool {
    let mut seen = Seen::default();
    let _ = seen.scan(e, false); // whether it has a variable: only logs' arguments ask
    seen.trig >= 2 || seen.powered || seen.roots >= 2 || seen.root_powered || seen.number_logs >= 2
}

/// What `has_work` counts.
#[derive(Default)]
struct Seen {
    trig: usize,
    /// A sine or cosine under a power, with no call in between.
    powered: bool,
    roots: usize,
    /// A square root under a power.
    root_powered: bool,
    number_logs: usize,
}

impl Seen {
    /// Counts what's in `e`; whether it has a variable.
    fn scan(&mut self, e: &Expr, under_power: bool) -> bool {
        match e {
            Expr::Var(_) => true,
            Expr::Bin(op, a, b) => {
                if radicand(e).is_some() {
                    self.roots += 1;
                    self.root_powered |= under_power;
                }
                let base = self.scan(a, under_power || *op == BinOp::Pow);
                let other = self.scan(b, under_power && *op != BinOp::Pow);
                base || other
            }
            Expr::Neg(a) => self.scan(a, under_power),
            Expr::Call(f, a) => {
                let variable = self.scan(a, false);
                if matches!(f, Func::Sin | Func::Cos) {
                    self.trig += 1;
                    self.powered |= under_power;
                }
                if *f == Func::Sqrt {
                    self.roots += 1;
                    self.root_powered |= under_power;
                }
                if matches!(f, Func::Ln | Func::Log) && !variable {
                    self.number_logs += 1;
                }
                variable
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => {
                // every child counted: no `any`, which would stop at the first variable
                children(e).into_iter().fold(false, |found, child| self.scan(child, false) | found)
            }
        }
    }
}

fn has_trig(e: &Expr) -> bool {
    matches!(e, Expr::Call(Func::Sin | Func::Cos, _)) || children(e).into_iter().any(has_trig)
}

/// `e` with every sum inside a call, product, quotient or power reduced. A small frame: the
/// work is in `site`. Sums, pieces, root sums, derivatives, integrals and guarded parts
/// stay as they are (what they need is needed only where it's used, so it can't be lost
/// into a guard at the top).
fn walk(e: &Expr, left: &mut usize) -> Expr {
    let sites = match e {
        Expr::Bin(BinOp::Mul | BinOp::Div | BinOp::Pow, ..) | Expr::Call(..) | Expr::Call2(..) => true,
        Expr::Neg(_) | Expr::Bin(BinOp::Add | BinOp::Sub, ..) => false,
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => return e.clone(),
    };
    let mut parts = Vec::new();
    for child in children(e) {
        let inner = walk(child, left);
        parts.push(if sites { site(inner, left) } else { inner });
    }
    e.with_children(parts)
}

/// One sum (or product), reduced where that makes it smaller.
#[inline(never)]
fn site(e: Expr, left: &mut usize) -> Expr {
    if *left == 0 || !has_work(&e) || size(&e) > MAX_SITE_NODES {
        return e;
    }
    *left -= 1;
    let mut best = e;
    if let Some(found) = Canon::of(&best).and_then(|c| logs::combined(&c)).and_then(|c| c.to_expr()) {
        best = found;
    }
    if let Some(found) = unrooted(&best) {
        best = found;
    }
    if !has_trig(&best) {
        return best;
    }
    for _ in 0..MAX_ROUNDS {
        match smaller(&best) {
            Some(found) => best = found,
            None => break,
        }
    }
    best
}

/// u, when `e` is √u (written `sqrt(u)` or `u^(1/2)`).
pub(crate) fn radicand(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Call(Func::Sqrt, u) => Some(u),
        Expr::Bin(BinOp::Pow, u, k) => {
            matches!(&**k, Expr::Num(n) if n.fraction_text().as_deref() == Some("1/2")).then_some(u)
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
        | Expr::Guarded(..) => None,
    }
}

/// `e` with every even power of a square root written without it: (√u)^(2n) is uⁿ wherever
/// √u has a value, and `simplify`'s guards keep u ≥ 0. Not for a u with i in it, or one
/// that is certainly negative: no order, or nothing anywhere to say the guard about. `None`
/// when there's no such power.
#[inline(never)]
fn unrooted(e: &Expr) -> Option<Expr> {
    let mut terms = Vec::new();
    let mut changed = false;
    for (coefficient, factors) in Canon::of(e)?.term_views() {
        let mut new = Vec::new();
        for (f, k) in factors {
            let root = (k % 2 == 0 && f.is_polynomial_atom()).then(|| f.to_expr()).flatten();
            match root.as_ref().and_then(radicand).filter(|u| may_be_squared(u)) {
                Some(u) => {
                    changed = true;
                    new.push((Canon::of(u)?, k / 2));
                }
                None => new.push((f, k)),
            }
        }
        terms.push(Canon::product(coefficient, &new)?);
    }
    if !changed {
        return None;
    }
    Canon::sum(&terms)?.to_expr()
}

fn may_be_squared(u: &Expr) -> bool {
    let at_least_0 = Condition::Compare { sides: vec![u.clone(), Expr::int(0)], ops: vec![Rel::GreaterEq] };
    !has_i(u) && simplify::decided(&at_least_0) != Some(false)
}

fn has_i(e: &Expr) -> bool {
    matches!(e, Expr::Const(Constant::I)) || children(e).into_iter().any(has_i)
}

/// The smallest of the reductions of `e`, if one is smaller than it: every argument in the
/// form in s, every one in the form in c, or (with several) one argument alone.
fn smaller(e: &Expr) -> Option<Expr> {
    // the terms with a sine or cosine are the ones multiplied out; the rest stay as they are
    let (mut trig, mut rest) = (Vec::new(), Vec::new());
    for (coefficient, factors) in Canon::of(e)?.term_views() {
        let mut has = false;
        for (f, _) in &factors {
            has |= has_trig(&f.to_expr()?);
        }
        let term = Canon::product(coefficient, &factors)?;
        if has { trig.push(term) } else { rest.push(term) }
    }
    let trig = Canon::sum(&trig)?.expanded_on_top().ok()?;
    let rest = Canon::sum(&rest)?;
    if trig.term_views().len() > MAX_REDUCED_TERMS {
        return None;
    }
    let replacements = replacements(&trig)?;
    let mut choices: Vec<Vec<&Replacement>> = vec![Vec::new(), Vec::new()];
    for pair in &replacements {
        choices[0].push(&pair[0]);
        choices[1].push(&pair[1]);
    }
    if replacements.len() > 1 {
        choices.extend(replacements.iter().flatten().map(|r| vec![r]));
    }
    let before = Measure::of(&Canon::of(e)?)?;
    let mut best: Option<(Measure, usize, Expr)> = None;
    for choice in choices {
        let Some(sum) = replaced(&trig, &choice).and_then(|reduced| Canon::sum(&[rest.clone(), reduced]))
        else {
            continue;
        };
        let (Some(measure), Some(found)) = (Measure::of(&sum), sum.to_expr()) else { continue };
        let nodes = size(&found);
        let better = measure.simpler_than(before) && nodes < size(e);
        if better && best.as_ref().is_none_or(|(m, n, _)| (measure, nodes) < (*m, *n)) {
            best = Some((measure, nodes, found));
        }
    }
    best.map(|(_, _, found)| found)
}

/// What makes one form simpler than another, besides being shorter: fewer terms, or a lower
/// degree in sines and cosines, and neither more. So cos² − sin² isn't rewritten as
/// 1 − 2sin², which is only shorter to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Measure {
    terms: usize,
    degree: i64,
}

impl Measure {
    fn of(sum: &Canon) -> Option<Measure> {
        let views = sum.term_views();
        // 0 is no terms
        let zero = matches!(&views[..], [(c, factors)] if factors.is_empty() && c.is_int(0));
        let terms = if zero { 0 } else { views.len() };
        Some(Measure { terms, degree: degree(sum)? })
    }

    fn simpler_than(self, other: Measure) -> bool {
        self != other && self.terms <= other.terms && self.degree <= other.degree
    }
}

/// The highest degree in sines and cosines of a term (a factor below the bar counts 0).
fn degree(sum: &Canon) -> Option<i64> {
    let mut most = 0;
    for (_, factors) in sum.term_views() {
        let mut total: i64 = 0;
        for (f, k) in factors {
            let one = if f.is_polynomial_atom() {
                i64::from(matches!(f.to_expr()?, Expr::Call(Func::Sin | Func::Cos, _)))
            } else {
                degree(&f)?
            };
            total = total.saturating_add(one.saturating_mul(k.max(0)));
        }
        most = most.max(total);
    }
    Some(most)
}

/// One rewrite: `square`² is `is`, so cos² u is 1 − sin² u.
struct Replacement {
    square: Canon,
    is: Canon,
}

/// For each argument u with a square (or higher power) of sin u or cos u in `sum`: cos² u
/// replaced (the form in s), and sin² u replaced (the form in c).
fn replacements(sum: &Canon) -> Option<Vec<[Replacement; 2]>> {
    let mut arguments: BTreeMap<Canon, Expr> = BTreeMap::new();
    for (_, factors) in sum.term_views() {
        for (f, k) in factors {
            if k >= 2
                && f.is_polynomial_atom()
                && let Expr::Call(Func::Sin | Func::Cos, u) = f.to_expr()?
            {
                arguments.insert(Canon::of(&u)?, *u);
            }
        }
    }
    let mut all = Vec::new();
    for u in arguments.into_values().take(MAX_ARGUMENTS) {
        let sin = Canon::of(&Expr::call(Func::Sin, u.clone()))?;
        let cos = Canon::of(&Expr::call(Func::Cos, u))?;
        let one_minus = |g: &Canon| {
            let square = Canon::product(Number::int(-1), &[(g.clone(), 2)])?;
            Canon::sum(&[Canon::product(Number::int(1), &[])?, square])
        };
        let (without_sin, without_cos) = (one_minus(&cos)?, one_minus(&sin)?);
        all.push([
            Replacement { square: cos, is: without_cos },
            Replacement { square: sin, is: without_sin },
        ]);
    }
    (!all.is_empty()).then_some(all)
}

/// `sum` with each replacement's squares replaced, multiplied out. `None` past expanding's
/// limits. A negative power (1/cos²) stays.
fn replaced(sum: &Canon, choice: &[&Replacement]) -> Option<Canon> {
    let mut terms = Vec::new();
    for (coefficient, factors) in sum.term_views() {
        let mut new = Vec::new();
        for (f, k) in factors {
            match choice.iter().find(|r| r.square == f) {
                Some(r) if (2..=MAX_REDUCED_POWER).contains(&k) => {
                    new.push((r.is.clone(), k / 2));
                    if k % 2 == 1 {
                        new.push((f, 1));
                    }
                }
                Some(_) | None => new.push((f, k)),
            }
        }
        terms.push(Canon::product(coefficient, &new)?);
    }
    Canon::sum(&terms)?.expanded_on_top().ok()
}
