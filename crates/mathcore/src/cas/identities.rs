//! Identities simplify applies on top of the canonical form
//! (docs/design/cas/c5-trig-identities.md): the Pythagorean identities (sin² + cos² = 1,
//! sec² − tan² = 1, csc² − cot² = 1, cosh² − sinh² = 1), parity, double angles, roots of
//! powers ((√u)² = u, √(u³) = u√u, (∛u)³ = u), and logs of exact numbers combined
//! (`logs.rs`).
//!
//! In a Pythagorean pair the two functions of u are two variables s and c of a polynomial
//! with c² = 1 ± s², reduced to the form in s (c² replaced) or in c (s² replaced). A form
//! is taken only where it's shorter and has fewer terms or a lower degree in these
//! functions (neither more):
//!
//! ```text
//! sin(x)^2 + cos(x)^2  →  1
//! 1 + tan(x)^2         →  sec(x)^2   {tan(x) defined}
//! sin(x)^4 - cos(x)^4  →  2*sin(x)^2 - 1
//! sqrt(x)^2            →  x          {x ≥ 0}
//! sqrt(x^3)            →  x*sqrt(x)
//! cbrt(x)^3            →  x
//! ```
//!
//! Each value is unchanged wherever the input has one; what a rewrite cancels becomes a
//! guard, in `simplify.rs`.
//!
//! Bounded: at most `MAX_SITES` sums are looked at, each only up to `MAX_REDUCED_TERMS`
//! terms after expanding (itself under expanding's work limit) and `MAX_ARGUMENTS`
//! arguments, powers up to `MAX_REDUCED_POWER`, `MAX_ROUNDS` times.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::canon::{Canon, Piece};
use crate::cas::logs;
use crate::cas::simplify;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Expr, Func, Rel, children, free_vars, size};
use crate::lang::func::Constant;
use crate::lang::number::Number;

/// The most sums one expression has reduced (the whole, and those inside calls, products,
/// quotients and powers).
const MAX_SITES: usize = 64;
/// The most arguments u of a Pythagorean pair reduced in one sum.
const MAX_ARGUMENTS: usize = 8;
/// The most terms of a sum (multiplied out) that's reduced.
const MAX_REDUCED_TERMS: usize = 500;
/// The highest power replaced: (1 − s²)^16 has coefficients of a few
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
    // parity and roots first: −sin x is taken though no shorter than sin(−x), and x·√x
    // though no shorter than √(x³). A root's rewrite that's bigger (x²·√x for √(x⁵)) isn't.
    let reflected = parity(e).unwrap_or_else(|| e.clone());
    let found = rooted(&reflected);
    let reflected = if found == reflected {
        reflected
    } else {
        let found = Canon::of(&found)?.to_expr()?;
        if size(&found) <= size(&reflected) { found } else { reflected }
    };
    let mut left = MAX_SITES;
    let found = walk(&reflected, &mut left);
    let found = site(found, &mut left);
    let smaller = (found != reflected)
        .then(|| Canon::of(&found).and_then(|c| c.to_expr()))
        .flatten()
        .filter(|found| size(found) < size(&reflected));
    let found = smaller.unwrap_or(reflected);
    (found != *e).then_some(found)
}

// ---- parity ---------------------------------------------------------------------------

/// cos and sec are even, sin, csc, tan and cot odd: an argument that's negative as a
/// whole (−x, −2x − 1) is negated, and so is one that only starts negative (1 − x) where
/// its negative is an argument too, so the two meet. `None` when nothing changes, and where
/// there's a (−1)ⁿ: Canon writes it by the `{n in Z}` guards, which aren't here.
fn parity(e: &Expr) -> Option<Expr> {
    if has_alternating_sign(e) {
        return None;
    }
    let mut arguments = BTreeSet::new();
    collect_arguments(e, &mut arguments);
    let found = reflected(e, &arguments);
    (found != *e).then(|| Canon::of(&found)?.to_expr()).flatten()
}

fn has_alternating_sign(e: &Expr) -> bool {
    let minus_one = |b: &Expr| matches!(b, Expr::Num(n) if n.is_int(-1));
    matches!(e, Expr::Bin(BinOp::Pow, b, k) if minus_one(b) && !matches!(**k, Expr::Num(_)))
        || children(e).into_iter().any(has_alternating_sign)
}

fn has_parity(f: Func) -> bool {
    matches!(f, Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot)
}

fn is_even(f: Func) -> bool {
    matches!(f, Func::Cos | Func::Sec)
}

fn collect_arguments(e: &Expr, into: &mut BTreeSet<Canon>) {
    if let Expr::Call(f, u) = e
        && has_parity(*f)
        && let Some(u) = Canon::of(u)
    {
        into.insert(u);
    }
    for child in children(e) {
        collect_arguments(child, into);
    }
}

/// `e` with every argument that should be negated, inside first. A small frame: the work
/// is in `reflect`.
fn reflected(e: &Expr, arguments: &BTreeSet<Canon>) -> Expr {
    let parts = children(e).into_iter().map(|child| reflected(child, arguments)).collect();
    reflect(e.with_children(parts), arguments)
}

#[inline(never)]
fn reflect(e: Expr, arguments: &BTreeSet<Canon>) -> Expr {
    let Expr::Call(f, u) = &e else { return e };
    if !has_parity(*f) {
        return e;
    }
    let written = u;
    let negated = Canon::of(u).and_then(|u| {
        let views = u.term_views();
        let negative = |(c, _): &(Number, Vec<(Canon, i64)>)| c.is_negative();
        let leads = views.first().is_some_and(negative);
        let whole = leads && views.iter().all(negative);
        // negated as a sum, term by term: −u as a product would print (x + 2)/2
        let other = Canon::of(&Expr::negate((**written).clone()))?;
        (whole || (leads && arguments.contains(&other))).then(|| other.to_expr()).flatten()
    });
    match negated {
        Some(v) if is_even(*f) => Expr::call(*f, v),
        Some(v) => Expr::negate(Expr::call(*f, v)),
        None => e,
    }
}

/// Whether `u` has a minus where an argument's sign is decided (not inside its calls).
fn has_minus(u: &Expr) -> bool {
    match u {
        Expr::Neg(_) | Expr::Bin(BinOp::Sub, ..) => true,
        Expr::Num(n) => n.is_negative(),
        // a number written as a call: cos(pi) is −1
        Expr::Call(..) => free_vars(u).is_empty(),
        Expr::Bin(BinOp::Add | BinOp::Mul | BinOp::Div, a, b) => has_minus(a) || has_minus(b),
        // i·i is −1, and so is a power of a negative number
        Expr::Const(c) => *c == Constant::I,
        Expr::Bin(BinOp::Pow, base, _) => has_minus(base),
        Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    }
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

/// Whether there's anything an identity could apply to. A function of a Pythagorean pair
/// that can be squared once multiplied out (two calls, or one under a power), a root
/// likewise or of a power, parity's minus, or two logs of numbers to combine. A necessary
/// condition, found in one walk: a deep nest of ln x has none, and costs nothing more than
/// before.
pub(crate) fn has_work(e: &Expr) -> bool {
    let mut seen = Seen::default();
    let _ = seen.scan(e, false); // whether it has a variable: only logs' arguments ask
    seen.negated
        || seen.trig >= 2
        || seen.others.iter().any(|&n| n >= 2)
        || seen.powered
        || seen.roots >= 2
        || seen.root_powered
        || seen.number_logs >= 2
}

/// The functions counted one by one: they meet only their own pair.
const COUNTED_ALONE: [Func; 6] = [Func::Tan, Func::Sec, Func::Cot, Func::Csc, Func::Sinh, Func::Cosh];

/// What `has_work` counts.
#[derive(Default)]
struct Seen {
    /// Sines and cosines, counted together: a double angle makes one of the other.
    trig: usize,
    others: [usize; COUNTED_ALONE.len()],
    /// A function with parity, of an argument with a minus in it.
    negated: bool,
    /// A function of a Pythagorean pair under a power, with no call in between.
    powered: bool,
    roots: usize,
    /// A root under a power, or of a power that comes out of it.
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
                self.call(*f, a, under_power);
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

    fn call(&mut self, f: Func, a: &Expr, under_power: bool) {
        self.negated |= has_parity(f) && has_minus(a);
        if matches!(f, Func::Sin | Func::Cos) {
            self.trig += 1;
            self.powered |= under_power;
        }
        if let Some(i) = COUNTED_ALONE.iter().position(|&g| g == f) {
            self.others[i] += 1;
            self.powered |= under_power;
        }
        if matches!(f, Func::Sqrt | Func::Cbrt) {
            self.roots += 1;
            self.root_powered |= under_power || whole_power(a).is_some_and(|(_, m)| m >= 2);
        }
    }
}

/// w and m, when `e` is w^m with m an exact whole number above 1.
pub(crate) fn whole_power(e: &Expr) -> Option<(&Expr, i64)> {
    let Expr::Bin(BinOp::Pow, w, m) = e else { return None };
    let Expr::Num(m) = &**m else { return None };
    let m = m.exact_integer()?.to_i64()?;
    (m > 1).then_some((&**w, m))
}

/// The Pythagorean pairs (s, c, σ): c² = 1 + σ·s², and so s² = σ·c² − σ.
const FAMILIES: [(Func, Func, i64); 4] = [
    (Func::Sin, Func::Cos, -1),
    (Func::Tan, Func::Sec, 1),
    (Func::Cot, Func::Csc, 1),
    (Func::Sinh, Func::Cosh, 1),
];

/// Which of `FAMILIES` f is in.
fn family(f: Func) -> Option<usize> {
    FAMILIES.iter().position(|&(s, c, _)| f == s || f == c)
}

fn has_pair(e: &Expr) -> bool {
    matches!(e, Expr::Call(f, _) if family(*f).is_some()) || children(e).into_iter().any(has_pair)
}

/// Functions defined at the same places, tan u and sec u (cos u ≠ 0), cot u and csc u
/// (sin u ≠ 0): the one whose condition goes, its twin, and whether it goes when both do.
const TWINS: [(Func, Func, bool); 4] = [
    (Func::Tan, Func::Sec, true),
    (Func::Cot, Func::Csc, true),
    (Func::Sec, Func::Tan, false),
    (Func::Csc, Func::Cot, false),
];

/// Whether `piece` needs no condition because its twin's says the same (`TWINS`). Of a pair
/// lost together, sec's and csc's condition stays.
pub(crate) fn said_by_twin(piece: &Piece, before: &BTreeSet<Piece>, after: &BTreeSet<Piece>) -> bool {
    let Piece::Defined(c) = piece else { return false };
    let Some(Expr::Call(f, u)) = c.to_expr() else { return false };
    let Some(&(_, twin, goes)) = TWINS.iter().find(|&&(g, ..)| g == f) else { return false };
    let Some(twin) = Canon::of(&Expr::Call(twin, u)).map(Piece::Defined) else { return false };
    after.contains(&twin) || (goes && before.contains(&twin))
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
    // (√u)³ as u·√u, taken only where the whole gets shorter for it
    if let Some(found) = unrooted(&best) {
        best = found;
    }
    if !has_pair(&best) {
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

/// `e` with what comes out of its roots written outside them (`without_root`), inside
/// first. Not inside sums, pieces, derivatives, integrals or guarded parts, as `walk`. A
/// small frame: the work is in `unroot`.
fn rooted(e: &Expr) -> Expr {
    match e {
        Expr::Neg(_) | Expr::Bin(..) | Expr::Call(..) | Expr::Call2(..) => {
            unroot(e.with_children(children(e).into_iter().map(rooted).collect()))
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => e.clone(),
    }
}

/// `e` itself, when it's no root or power of one that something comes out of.
#[inline(never)]
fn unroot(e: Expr) -> Expr {
    let (atom, k) = match whole_power(&e) {
        Some((w, k)) if is_root(w) => (w, k),
        Some(_) | None if is_root(&e) => (&e, 1),
        Some(_) | None => return e,
    };
    let found =
        without_root(atom, k, false).and_then(|factors| Canon::product(Number::int(1), &factors)?.to_expr());
    found.filter(|found| size(found) <= size(&e)).unwrap_or(e)
}

fn has_root(e: &Expr) -> bool {
    is_root(e) || children(e).into_iter().any(has_root)
}

/// √u or ∛u.
pub(crate) fn is_root(e: &Expr) -> bool {
    radicand(e).is_some() || matches!(e, Expr::Call(Func::Cbrt, _))
}

/// `e` with every root's power in its terms reduced, (√u)³ as u·√u too: for `site`, which
/// keeps it only where the whole gets shorter. `None` when nothing changes.
#[inline(never)]
fn unrooted(e: &Expr) -> Option<Expr> {
    let mut terms = Vec::new();
    let mut changed = false;
    for (coefficient, factors) in Canon::of(e)?.term_views() {
        let mut new = Vec::new();
        for (f, k) in factors {
            let atom = f.is_polynomial_atom().then(|| f.to_expr()).flatten();
            match atom.and_then(|atom| without_root(&atom, k, true)) {
                Some(parts) => {
                    changed = true;
                    new.extend(parts);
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

/// The factors of atom^k, when `atom` is a square or cube root ⁿ√u that something comes
/// out of. A power under it: ⁿ√(w^m) is w^(m div n)·ⁿ√(w^(m mod n)), for a square root
/// only with m odd (both sides need w ≥ 0; √(w²) is |w|, left as it is), for a cube root
/// always. The root's own power: (ⁿ√v)^k is v^(k div n)·(ⁿ√v)^(k mod n), where the root's
/// condition on v stays as a guard; only when n divides k (the root goes) unless `any`,
/// which also writes (√u)³ as u·√u. Not for a u with i in it, or a square root of what's
/// certainly negative: no order, or nothing anywhere to say the guard about.
fn without_root(atom: &Expr, k: i64, any: bool) -> Option<Vec<(Canon, i64)>> {
    let (u, n, func) = match (radicand(atom), atom) {
        (Some(u), _) => (u, 2, Func::Sqrt),
        (None, Expr::Call(Func::Cbrt, u)) => (&**u, 3, Func::Cbrt),
        (None, _) => return None,
    };
    if has_i(u) || (func == Func::Sqrt && !may_be_squared(u)) {
        return None;
    }
    let under = whole_power(u).filter(|&(_, m)| m >= n && (n == 3 || m % 2 == 1));
    let (w, m) = under.unwrap_or((u, 1));
    let (out, left) = (m / n, m % n);
    let taken = if any || k % n == 0 { k / n } else { 0 };
    if out == 0 && taken == 0 {
        return None;
    }
    // what comes out beside a root that stays writes w twice: only for a w with no root of
    // its own, or nested roots would double at every level
    if left != 0 && k != n * taken && has_root(w) {
        return None;
    }
    let mut factors = vec![(Canon::of(w)?, out.checked_mul(k)?)];
    // a whole power under the root comes all the way out: cbrt(w^6) is w^2
    if left == 0 {
        return Some(factors);
    }
    let under_root = if left == 1 { w.clone() } else { Expr::bin(BinOp::Pow, w.clone(), Expr::int(left)) };
    let root = if out == 0 { atom.clone() } else { Expr::call(func, under_root) };
    factors.push((Canon::of(w)?, left.checked_mul(taken)?));
    factors.push((Canon::of(&root)?, k - n * taken));
    Some(factors)
}

fn may_be_squared(u: &Expr) -> bool {
    let at_least_0 = Condition::Compare { sides: vec![u.clone(), Expr::int(0)], ops: vec![Rel::GreaterEq] };
    !has_i(u) && simplify::decided(&at_least_0) != Some(false)
}

pub(crate) fn has_i(e: &Expr) -> bool {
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
            has |= has_pair(&f.to_expr()?);
        }
        let term = Canon::product(coefficient, &factors)?;
        if has { trig.push(term) } else { rest.push(term) }
    }
    let trig = Canon::sum(&trig)?.expanded_on_top().ok()?;
    let rest = Canon::sum(&rest)?;
    if trig.term_views().len() > MAX_REDUCED_TERMS {
        return None;
    }
    let before = Measure::of(&Canon::of(e)?)?;
    let mut best: Option<(Measure, usize, Expr)> = None;
    // as written, and with the double angles that meet their half written in it (where
    // that's no worse in either measure, and shorter)
    let doubled = doubled(&trig);
    for (sum, halved) in [(Some(&trig), false), (doubled.as_ref(), true)] {
        let Some(sum) = sum else { continue };
        for choice in choices(sum, halved)? {
            let Some(whole) = replaced(sum, &choice).and_then(|reduced| Canon::sum(&[rest.clone(), reduced]))
            else {
                continue;
            };
            let (Some(measure), Some(found)) = (Measure::of(&whole), whole.to_expr()) else { continue };
            let nodes = size(&found);
            let simpler = if halved { measure.no_worse_than(before) } else { measure.simpler_than(before) };
            let better = simpler && nodes < size(e);
            if better && best.as_ref().is_none_or(|(m, n, _)| (measure, nodes) < (*m, *n)) {
                best = Some((measure, nodes, found));
            }
        }
    }
    best.map(|(_, _, found)| found)
}

/// What makes one form simpler than another, besides being shorter: fewer terms, or a lower
/// degree in these functions, and neither more. So cos² − sin² isn't rewritten as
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

    fn no_worse_than(self, other: Measure) -> bool {
        self.terms <= other.terms && self.degree <= other.degree
    }

    fn simpler_than(self, other: Measure) -> bool {
        self != other && self.terms <= other.terms && self.degree <= other.degree
    }
}

/// The highest degree in the Pythagorean pairs' functions of a term (a factor below the bar counts 0).
fn degree(sum: &Canon) -> Option<i64> {
    let mut most = 0;
    for (_, factors) in sum.term_views() {
        let mut total: i64 = 0;
        for (f, k) in factors {
            let one = if f.is_polynomial_atom() {
                i64::from(matches!(f.to_expr()?, Expr::Call(g, _) if family(g).is_some()))
            } else if f.term_views().len() > 1 {
                degree(&f)?
            } else {
                // a number that stays a power (the 0 of x/0): its own only factor
                0
            };
            total = total.saturating_add(one.saturating_mul(k.max(0)));
        }
        most = most.max(total);
    }
    Some(most)
}

/// The ways to replace squares in `sum`: every argument in the form in s, every one in the
/// form in c, and (with several) one argument alone; `as_it_is` also none at all.
fn choices(sum: &Canon, as_it_is: bool) -> Option<Vec<Vec<Replacement>>> {
    let replacements = replacements(sum)?;
    let mut choices: Vec<Vec<Replacement>> = Vec::new();
    if as_it_is {
        choices.push(Vec::new());
    }
    if !replacements.is_empty() {
        let (in_s, in_c) = replacements.iter().map(|[s, c]| (s.clone(), c.clone())).unzip();
        choices.extend([in_s, in_c]);
    }
    if replacements.len() > 1 {
        choices.extend(replacements.into_iter().flatten().map(|r| vec![r]));
    }
    Some(choices)
}

/// `sum` with sin 2u as 2·sin u·cos u and cos 2u as cos² u − sin² u, multiplied out, for
/// the u that are arguments of a sine or cosine in it already. `None` when there are none,
/// or past expanding's limits.
fn doubled(sum: &Canon) -> Option<Canon> {
    let mut arguments = BTreeSet::new();
    for (_, factors) in sum.term_views() {
        for (f, _) in &factors {
            if f.is_polynomial_atom()
                && let Expr::Call(Func::Sin | Func::Cos, u) = f.to_expr()?
            {
                arguments.insert(Canon::of(&u)?.expanded_on_top().ok()?);
            }
        }
    }
    let (mut terms, mut changed, mut found) = (Vec::new(), false, 0);
    for (coefficient, factors) in sum.term_views() {
        let mut new = Vec::new();
        for (f, k) in factors {
            match double_angle(&f, &arguments) {
                Some(written) if found < MAX_ARGUMENTS && k.unsigned_abs() <= MAX_ARGUMENTS as u64 => {
                    (changed, found) = (true, found + 1);
                    new.push((written, k));
                }
                Some(_) | None => new.push((f, k)),
            }
        }
        terms.push(Canon::product(coefficient, &new)?);
    }
    if !changed {
        return None;
    }
    Canon::sum(&terms)?.expanded_on_top().ok()
}

/// sin 2u or cos 2u written in u, when `f` is one and u is in `arguments`.
fn double_angle(f: &Canon, arguments: &BTreeSet<Canon>) -> Option<Canon> {
    if !f.is_polynomial_atom() {
        return None;
    }
    let Expr::Call(func @ (Func::Sin | Func::Cos), v) = f.to_expr()? else { return None };
    let half = Number::Exact(Rational::new(1, 2)?);
    let u = Canon::product(half, &[(Canon::of(&v)?, 1)])?.expanded_on_top().ok()?;
    if !arguments.contains(&u) {
        return None;
    }
    let u = u.to_expr()?;
    let sin = Canon::of(&Expr::call(Func::Sin, u.clone()))?;
    let cos = Canon::of(&Expr::call(Func::Cos, u))?;
    if func == Func::Sin {
        Canon::product(Number::int(2), &[(sin, 1), (cos, 1)])
    } else {
        let minus_square = Canon::product(Number::int(-1), &[(sin, 2)])?;
        Canon::sum(&[Canon::product(Number::int(1), &[(cos, 2)])?, minus_square])
    }
}

/// One rewrite: `square`² is `is`, so cos² u is 1 − sin² u.
#[derive(Clone)]
struct Replacement {
    square: Canon,
    is: Canon,
}

/// For each argument u of a Pythagorean pair with a square (or higher power) of one of its
/// functions in `sum`: c² replaced (the form in s), and s² replaced (the form in c).
fn replacements(sum: &Canon) -> Option<Vec<[Replacement; 2]>> {
    let mut arguments: BTreeMap<(usize, Canon), Expr> = BTreeMap::new();
    for (_, factors) in sum.term_views() {
        for (f, k) in factors {
            if k >= 2
                && f.is_polynomial_atom()
                && let Expr::Call(func, u) = f.to_expr()?
                && let Some(pair) = family(func)
            {
                arguments.insert((pair, Canon::of(&u)?), *u);
            }
        }
    }
    let mut all = Vec::new();
    for ((pair, _), u) in arguments.into_iter().take(MAX_ARGUMENTS) {
        let (s, c, sign) = FAMILIES[pair];
        let s = Canon::of(&Expr::call(s, u.clone()))?;
        let c = Canon::of(&Expr::call(c, u))?;
        // a + b·g²
        let square_plus = |a: i64, b: i64, g: &Canon| {
            let square = Canon::product(Number::int(b), &[(g.clone(), 2)])?;
            Canon::sum(&[Canon::product(Number::int(a), &[])?, square])
        };
        let (c_squared, s_squared) = (square_plus(1, sign, &s)?, square_plus(-sign, sign, &c)?);
        all.push([Replacement { square: c, is: c_squared }, Replacement { square: s, is: s_squared }]);
    }
    Some(all)
}

/// `sum` with each replacement's squares replaced, multiplied out. `None` past expanding's
/// limits. A negative power (1/cos²) stays.
fn replaced(sum: &Canon, choice: &[Replacement]) -> Option<Canon> {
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
