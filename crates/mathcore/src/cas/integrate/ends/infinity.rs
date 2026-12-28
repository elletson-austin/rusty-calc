//! What F does as t → ±∞ (docs/design/cas/c3-integration.md, "Infinite bounds, as built"),
//! and whether a condition holds all the way out. With x = |t|, F is read term by term as
//! c·e^(q(x))·xᵖ·lnᵏx·(ln ln x)ˡ, q a polynomial, or as bounded by such a term and
//! swinging (sin and cos of a polynomial); what isn't of those shapes is "not known".
//! The same reading gives the sign a derivative keeps far out, for `fades.rs`.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::{Limit, Need, Want, is_zero, jumps, numerator, sign, tidy};
use crate::cas::calculus::substitute;
use crate::cas::canon::{Canon, expand};
use crate::cas::enclose::{self, Inside};
use crate::cas::integrate::definite::conditions_of;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, free_vars, infinite_bound, size};
use crate::lang::number::Number;

/// The cuts tried beyond which a condition is read all at once.
const FAR: [i64; 4] = [1, 8, 64, 1024];

/// The largest F read, in nodes, the most terms of it, and how deep `lead` reads it.
const MAX_SIZE: usize = 200;
const MAX_TERMS: usize = 32;
const MAX_DEPTH: usize = 40;

/// The highest power of t in an exponent.
const MAX_DEGREE: i64 = 16;

/// The cuts to try for an end at `toward`·∞: past `near` when the other end is finite.
fn cuts(near: Option<&Interval>, toward: i64) -> Vec<Rational> {
    let from = near.and_then(|near| {
        let out = if toward > 0 { near.hi().clone() } else { -near.lo() };
        out.floor()?.checked_add(&1_i64.into())
    });
    FAR.iter()
        .filter_map(|&step| {
            let step = Rational::integer(i128::from(step));
            match &from {
                Some(from) => {
                    let from = Rational::of(from.clone(), 1_i64.into())?;
                    let past = if from.signum() > 0 { from } else { Rational::ZERO };
                    past.checked_add(&step)
                }
                None => Some(step),
            }
        })
        .collect()
}

/// Whether the need holds at every t with toward·t ≥ cut: written in u = toward/t, it
/// keeps off 0 for u from 0 (left out) to 1/cut, and has the wanted sign at the cut.
fn holds_beyond(
    need: &Need,
    t: &str,
    toward: i64,
    cut: &Rational,
    forms: &mut BTreeMap<(usize, i64), [Expr; 3]>,
    index: usize,
) -> bool {
    if need.op == Want::Closed || size(&need.d) > MAX_SIZE || jumps(&need.d) {
        return false;
    }
    let p = Precision::new(super::BITS);
    let at = if toward > 0 { cut.clone() } else { -cut };
    let Ok(there) = enclose::over(&need.d, p, t, &Interval::point(at)) else { return false };
    let wanted = match need.op {
        Want::NonZero => there.sign().is_some(),
        Want::Positive | Want::NotNegative => there.lo().signum() > 0,
        Want::Closed => false,
    };
    if !wanted {
        return false;
    }
    if !free_vars(&need.d).contains(t) {
        return true;
    }
    let written = match forms.entry((index, toward)) {
        Entry::Occupied(found) => found.into_mut(),
        Entry::Vacant(empty) => {
            let inverse = Expr::bin(BinOp::Div, Expr::int(toward), Expr::var(t));
            let Ok(in_u) = substitute(&need.d, t, &inverse) else { return false };
            // over one denominator, what's on top keeps the interval from reading ∞ − ∞
            let written = tidy(in_u.clone());
            empty.insert([numerator(&written), written, in_u])
        }
    };
    let Some(range) = cut.recip().and_then(|edge| Interval::new(Rational::ZERO, edge)) else { return false };
    written.iter().any(|d| {
        enclose::series(d) <= enclose::MAX_SERIES
            && enclose::zeros_inside(d, p, t, &range) == Ok(Inside::NonZero)
    })
}

/// Whether d > 0 at every t past some point: shown by `inside`'s reading beyond a cut, or by
/// d's leading term, d = s·(c + o(1)) with s above 0 and c > 0. What only bounds d, or
/// swings, gives no sign, and nor does a c that cancelled to 0.
pub(super) fn eventually_positive(d: &Expr, t: &str) -> bool {
    leading_sign(d, t) == Some(Ordering::Greater) || positive_beyond_a_cut(d, t)
}

/// The sign of c, where d's reading far out is a true equivalence.
fn leading_sign(d: &Expr, t: &str) -> Option<Ordering> {
    if size(d) > MAX_SIZE {
        return None;
    }
    match lead(d, t, 1, 0)? {
        Far::Like(_, c) => sign(&c).filter(|found| *found != Ordering::Equal),
        Far::Within(..) => None,
    }
}

/// d's own denominators are asked for too: `holds_beyond` reads only what is on top, and
/// 1/(t − 100) changes sign where that doesn't show.
fn positive_beyond_a_cut(d: &Expr, t: &str) -> bool {
    let Some(mut conditions) = conditions_of(d) else { return false };
    conditions.push(Condition::Compare { sides: vec![d.clone(), Expr::int(0)], ops: vec![Rel::Greater] });
    let needs: Vec<Need> = conditions.iter().flat_map(super::needs).collect();
    if needs.len() > super::MAX_NEEDS {
        return false;
    }
    let mut forms = BTreeMap::new();
    FAR.iter().any(|&cut| {
        let cut = Rational::integer(i128::from(cut));
        needs.iter().enumerate().all(|(i, need)| holds_beyond(need, t, 1, &cut, &mut forms, i))
    })
}

// --- F far out ---------------------------------------------------------------------------

/// e^(q(x))·xᵖ·lnᵏx·(ln ln x)ˡ, q without a constant term, its coefficients by degree.
#[derive(Clone)]
struct Scale {
    q: BTreeMap<i64, Expr>,
    p: Rational,
    k: Rational,
    l: Rational,
}

impl Scale {
    fn one() -> Scale {
        Scale { q: BTreeMap::new(), p: Rational::ZERO, k: Rational::ZERO, l: Rational::ZERO }
    }

    /// Which grows faster; `None` when a sign isn't decided.
    fn compare(&self, other: &Scale) -> Option<Ordering> {
        let zero = Expr::int(0);
        let degrees: std::collections::BTreeSet<i64> = self.q.keys().chain(other.q.keys()).copied().collect();
        for degree in degrees.into_iter().rev() {
            let (a, b) = (self.q.get(&degree).unwrap_or(&zero), other.q.get(&degree).unwrap_or(&zero));
            let difference = tidy(Expr::bin(BinOp::Sub, a.clone(), b.clone()));
            if !is_zero(&difference) {
                return sign(&difference);
            }
        }
        Some((&self.p, &self.k, &self.l).cmp(&(&other.p, &other.k, &other.l)))
    }

    fn times(&self, other: &Scale) -> Option<Scale> {
        let mut q = self.q.clone();
        for (degree, c) in &other.q {
            let sum = match q.remove(degree) {
                Some(own) => tidy(Expr::bin(BinOp::Add, own, c.clone())),
                None => c.clone(),
            };
            if !is_zero(&sum) {
                q.insert(*degree, sum);
            }
        }
        let p = self.p.checked_add(&other.p)?;
        let k = self.k.checked_add(&other.k)?;
        Some(Scale { q, p, k, l: self.l.checked_add(&other.l)? })
    }

    fn power(&self, r: &Rational) -> Option<Scale> {
        let q = self
            .q
            .iter()
            .map(|(d, c)| (*d, tidy(Expr::bin(BinOp::Mul, Expr::Num(Number::Exact(r.clone())), c.clone()))))
            .collect();
        let (p, k) = (self.p.checked_mul(r)?, self.k.checked_mul(r)?);
        Some(Scale { q, p, k, l: self.l.checked_mul(r)? })
    }
}

/// What e is as x → ∞.
#[derive(Clone)]
enum Far {
    /// e/scale → c. A c of 0 says only that e is smaller than the scale.
    Like(Scale, Expr),
    /// |e| is at most a multiple of the scale. `swings`: e/scale has no limit (it is
    /// c·sin or c·cos of a polynomial, c ≠ 0, plus what has one).
    Within(Scale, bool),
}

impl Far {
    fn constant(c: Expr) -> Far {
        Far::Like(Scale::one(), c)
    }

    fn scale(&self) -> &Scale {
        match self {
            Far::Like(s, _) | Far::Within(s, _) => s,
        }
    }

    /// → 0, whatever its c.
    fn vanishes(&self) -> bool {
        self.scale().compare(&Scale::one()) == Some(Ordering::Less)
    }

    /// The limit, when it's finite.
    fn finite(&self) -> Option<Expr> {
        match (self.scale().compare(&Scale::one())?, self) {
            (Ordering::Less, _) => Some(Expr::int(0)),
            (Ordering::Equal, Far::Like(_, c)) => Some(c.clone()),
            (Ordering::Equal | Ordering::Greater, _) => None,
        }
    }

    fn times(self, other: Far) -> Option<Far> {
        let scale = self.scale().times(other.scale())?;
        Some(match (self, other) {
            (Far::Like(_, a), Far::Like(_, b)) => {
                let zero = is_zero(&a) || is_zero(&b);
                Far::Like(scale, if zero { Expr::int(0) } else { tidy(Expr::bin(BinOp::Mul, a, b)) })
            }
            (Far::Like(_, c), Far::Within(_, swings)) | (Far::Within(_, swings), Far::Like(_, c)) => {
                Far::Within(scale, swings && decided_nonzero(&c))
            }
            (Far::Within(..), Far::Within(..)) => Far::Within(scale, false),
        })
    }

    fn plus(self, other: Far) -> Option<Far> {
        Some(match self.scale().compare(other.scale())? {
            // o(scale) swallows nothing that is as big as the scale
            Ordering::Greater => self,
            Ordering::Less => other,
            Ordering::Equal => match (self, other) {
                (Far::Like(s, a), Far::Like(_, b)) => Far::Like(s, tidy(Expr::bin(BinOp::Add, a, b))),
                (Far::Like(..), Far::Within(s, swings)) | (Far::Within(s, swings), Far::Like(..)) => {
                    Far::Within(s, swings)
                }
                // two swings may cancel
                (Far::Within(s, _), Far::Within(..)) => Far::Within(s, false),
            },
        })
    }

    /// The r-th power.
    fn power(self, r: &Rational) -> Option<Far> {
        match self {
            Far::Like(scale, c) => {
                let whole = r.is_integer() && r.signum() > 0;
                let c = if is_zero(&c) && r.signum() > 0 {
                    Expr::int(0)
                } else {
                    if !whole {
                        let found = sign(&c)?;
                        if found == Ordering::Equal || (!r.is_integer() && found == Ordering::Less) {
                            return None;
                        }
                    }
                    tidy(Expr::bin(BinOp::Pow, c, Expr::Num(Number::Exact(r.clone()))))
                };
                Some(Far::Like(scale.power(r)?, c))
            }
            Far::Within(scale, _) => {
                (r.is_integer() && r.signum() > 0).then(|| scale.power(r).map(|s| Far::Within(s, false)))?
            }
        }
    }
}

fn decided_nonzero(c: &Expr) -> bool {
    matches!(sign(c), Some(Ordering::Less | Ordering::Greater))
}

/// What `f` does as t → toward·∞ (toward is ±1). `Infinite` is +∞, −∞ or no limit: no
/// finite one, which is what proves an integral diverges.
pub(super) fn limit(f: &Expr, t: &str, toward: i64) -> Limit {
    if size(f) > MAX_SIZE {
        return Limit::Unknown;
    }
    match by_terms(f, t, toward) {
        Limit::Unknown => cancelling_logs(f, t, toward).map_or(Limit::Unknown, Limit::Value),
        found => found,
    }
}

fn by_terms(f: &Expr, t: &str, toward: i64) -> Limit {
    let Some(found) = lead(f, t, toward, 0) else { return Limit::Unknown };
    if let Some(value) = found.finite() {
        return Limit::Value(value);
    }
    if one_wave(f, t, toward) == Some(true) {
        return Limit::Infinite;
    }
    let against = found.scale().compare(&Scale::one());
    let no_limit = match &found {
        Far::Like(_, c) => against == Some(Ordering::Greater) && decided_nonzero(c),
        Far::Within(_, swings) => *swings && matches!(against, Some(Ordering::Greater | Ordering::Equal)),
    };
    if no_limit { Limit::Infinite } else { Limit::Unknown }
}

/// Whether F = S·(C + A·sin u + B·cos u + o(1)) with S not shrinking, one u that grows
/// without end and A or B not 0: then F has no limit, since it keeps taking C + A and C − A
/// (or C + B and C − B) times S. (`lead` can't say this of a sum of two swings, which might
/// cancel: e^t·(sin 2t − 2·cos 2t) doesn't.) `None`: F isn't of this shape.
fn one_wave(f: &Expr, t: &str, toward: i64) -> Option<bool> {
    let terms = Canon::of(&tidy(expand(f).ok()?))?.term_views();
    if terms.len() > MAX_TERMS {
        return None;
    }
    let mut argument: Option<Expr> = None;
    // each term: its wave if it has one, and what's beside it
    let mut read = Vec::new();
    for (c, factors) in terms {
        let (mut wave, mut beside) = (None, Expr::Num(c));
        for (factor, k) in factors {
            let base = factor.to_expr()?;
            match &base {
                Expr::Call(func @ (Func::Sin | Func::Cos), u) if k == 1 && free_vars(u).contains(t) => {
                    let same = argument.get_or_insert_with(|| (**u).clone()) == &**u;
                    if !same || wave.replace(*func == Func::Sin).is_some() {
                        return None;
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
                | Expr::Guarded(..) => {
                    beside = Expr::bin(BinOp::Mul, beside, super::super::power_of(base, k))
                }
            }
        }
        read.push((wave, lead(&beside, t, toward, 0)?));
    }
    let grows = |found: &Far| matches!(found, Far::Like(s, c) if s.compare(&Scale::one()) == Some(Ordering::Greater) && decided_nonzero(c));
    if !grows(&lead(&argument?, t, toward, 0)?) {
        return None;
    }
    // the greatest scale beside a wave
    let mut top: Option<Scale> = None;
    for (wave, found) in &read {
        if wave.is_some() {
            let greater = match &top {
                Some(top) => found.scale().compare(top)? == Ordering::Greater,
                None => true,
            };
            if greater {
                top = Some(found.scale().clone());
            }
        }
    }
    let top = top?;
    if top.compare(&Scale::one())? == Ordering::Less {
        return None;
    }
    let (mut sine, mut cosine) = (Expr::int(0), Expr::int(0));
    for (wave, found) in read {
        match (found.scale().compare(&top)?, found) {
            (Ordering::Less, _) => {}
            // a greater term with no wave decides what F does by itself
            (Ordering::Greater, _) | (Ordering::Equal, Far::Within(..)) => return None,
            (Ordering::Equal, Far::Like(_, c)) => match wave {
                Some(true) => sine = Expr::bin(BinOp::Add, sine, c),
                Some(false) => cosine = Expr::bin(BinOp::Add, cosine, c),
                // C, which moves both values alike
                None => {}
            },
        }
    }
    Some(decided_nonzero(&tidy(sine)) || decided_nonzero(&tidy(cosine)))
}

/// F = Σ Aᵢ ln uᵢ + R with constant Aᵢ, each uᵢ like aᵢ·e^(qᵢ)·x^pᵢ, and Σ pᵢAᵢ = 0: then F
/// goes to lim (R + Σ Aᵢ(qᵢ + ln aᵢ)), the qᵢ cancelling what's in R (∫ 1/(t(t + 1)) is
/// ln|t| − ln|t + 1|, ∫ 1/(eᵗ + 1) is t − ln(eᵗ + 1)).
fn cancelling_logs(f: &Expr, t: &str, toward: i64) -> Option<Expr> {
    let mut terms = Vec::new();
    super::logs::split(&tidy(expand(f).ok()?), false, &mut terms)?;
    let (mut total, mut rest) = (Expr::int(0), Expr::int(0));
    let mut found = 0;
    for term in terms.into_iter().take(MAX_TERMS) {
        match log_term(&term, t, toward) {
            Some((times, scale, a)) => {
                found += 1;
                let order = Expr::Num(Number::Exact(scale.p));
                total = Expr::bin(BinOp::Add, total, Expr::bin(BinOp::Mul, order, times.clone()));
                let mut ln_u = Expr::call(Func::Ln, a);
                for (degree, c) in scale.q {
                    let x = Expr::bin(BinOp::Mul, Expr::int(toward), Expr::var(t));
                    let power = Expr::bin(BinOp::Pow, x, Expr::int(degree));
                    ln_u = Expr::bin(BinOp::Add, ln_u, Expr::bin(BinOp::Mul, c, power));
                }
                rest = Expr::bin(BinOp::Add, rest, Expr::bin(BinOp::Mul, times, ln_u));
            }
            None => rest = Expr::bin(BinOp::Add, rest, term),
        }
    }
    if found == 0 || !is_zero(&tidy(total)) {
        return None;
    }
    let Limit::Value(value) = by_terms(&tidy(expand(&rest).ok()?), t, toward) else { return None };
    Some(tidy(value))
}

/// `term` as A·ln u, A without t and ln u growing: (A, u's scale, |a|).
fn log_term(term: &Expr, t: &str, toward: i64) -> Option<(Expr, Scale, Expr)> {
    let mut found = None;
    let times = without_log(term, t, toward, &mut found)?;
    let (scale, a) = found?;
    (!free_vars(&times).contains(t)).then_some((times, scale, a))
}

/// `e` with its logarithm of a growing or vanishing function replaced by 1.
fn without_log(e: &Expr, t: &str, toward: i64, found: &mut Option<(Scale, Expr)>) -> Option<Expr> {
    match e {
        Expr::Neg(a) => Some(Expr::negate(without_log(a, t, toward, found)?)),
        Expr::Bin(op @ (BinOp::Mul | BinOp::Div), a, b) => {
            let a = without_log(a, t, toward, found)?;
            // a logarithm under a division is left where it is
            let b = if *op == BinOp::Mul { without_log(b, t, toward, found)? } else { (**b).clone() };
            Some(Expr::bin(*op, a, b))
        }
        Expr::Call(Func::Ln | Func::Log, u) => {
            let inside = match &**u {
                Expr::Call(Func::Abs, v) => v,
                other => other,
            };
            match lead(inside, t, toward, 0) {
                Some(Far::Like(s, c))
                    if (!s.q.is_empty() || !s.p.is_zero()) && s.k.is_zero() && s.l.is_zero() =>
                {
                    if found.is_some() || !decided_nonzero(&c) {
                        return None;
                    }
                    *found = Some((s, tidy(Expr::call(Func::Abs, c))));
                    Some(Expr::int(1))
                }
                Some(Far::Like(..) | Far::Within(..)) | None => Some(e.clone()),
            }
        }
        other => Some(other.clone()),
    }
}

/// What `e` does far out. This only dispatches: its frames are on a recursion.
fn lead(e: &Expr, t: &str, toward: i64, depth: usize) -> Option<Far> {
    if depth > MAX_DEPTH {
        return None;
    }
    if !free_vars(e).contains(t) {
        return Some(Far::constant(e.clone()));
    }
    let next = depth + 1;
    match e {
        Expr::Var(_) => Some(Far::Like(Scale { p: Rational::ONE, ..Scale::one() }, Expr::int(toward))),
        Expr::Neg(a) => lead(a, t, toward, next)?.times(Far::constant(Expr::int(-1))),
        Expr::Bin(op, a, b) => of_binary(*op, a, b, t, toward, next),
        Expr::Call(f, u) => of_call(*f, u, t, toward, next),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

#[inline(never)]
fn of_binary(op: BinOp, a: &Expr, b: &Expr, t: &str, toward: i64, depth: usize) -> Option<Far> {
    let go = |e: &Expr| lead(e, t, toward, depth);
    match op {
        BinOp::Add => go(a)?.plus(go(b)?),
        BinOp::Sub => go(a)?.plus(go(b)?.times(Far::constant(Expr::int(-1)))?),
        BinOp::Mul => go(a)?.times(go(b)?),
        BinOp::Div => go(a)?.times(go(b)?.power(&-&Rational::ONE)?),
        BinOp::Pow => {
            if let Expr::Num(Number::Exact(r)) = b {
                return go(a)?.power(r);
            }
            if !free_vars(a).contains(t) {
                // b^g = e^(g ln b)
                if matches!(a, Expr::Const(Constant::E)) {
                    return of_exp(b, t, toward, depth);
                }
                if sign(a) != Some(Ordering::Greater) {
                    return None;
                }
                let ln_b = Expr::call(Func::Ln, a.clone());
                return of_exp(&Expr::bin(BinOp::Mul, ln_b, b.clone()), t, toward, depth);
            }
            let (base, exponent) = (go(a)?, go(b)?.finite()?);
            let base = base.finite().filter(|c| sign(c) == Some(Ordering::Greater))?;
            Some(Far::constant(tidy(Expr::bin(BinOp::Pow, base, exponent))))
        }
    }
}

/// e^g: its value where g has a limit; else g must be a polynomial in t.
#[inline(never)]
fn of_exp(g: &Expr, t: &str, toward: i64, depth: usize) -> Option<Far> {
    if let Some(to) = lead(g, t, toward, depth)?.finite() {
        return Some(Far::constant(value_of(Func::Exp, to)));
    }
    let canon = Canon::of(&tidy(expand(g).ok()?))?;
    let variable = Canon::of(&Expr::var(t))?;
    let mut q: BTreeMap<i64, Expr> = BTreeMap::new();
    let mut constant = Expr::int(0);
    for (c, factors) in canon.term_views() {
        let (mut c, mut degree) = (Expr::Num(c.clone()), 0_i64);
        for (factor, k) in factors {
            let base = factor.to_expr()?;
            if factor == variable {
                degree = k;
            } else if free_vars(&base).contains(t) {
                return None;
            } else {
                c = Expr::bin(BinOp::Mul, c, super::super::power_of(base, k));
            }
        }
        if !(0..=MAX_DEGREE).contains(&degree) {
            return None;
        }
        if degree == 0 {
            constant = Expr::bin(BinOp::Add, constant, c);
        } else {
            if toward < 0 && degree % 2 == 1 {
                c = Expr::negate(c);
            }
            let sum = match q.remove(&degree) {
                Some(own) => Expr::bin(BinOp::Add, own, c),
                None => c,
            };
            q.insert(degree, tidy(sum));
        }
    }
    q.retain(|_, c| !is_zero(c));
    if q.is_empty() {
        return None;
    }
    Some(Far::Like(Scale { q, ..Scale::one() }, value_of(Func::Exp, tidy(constant))))
}

/// f(to) as a number, `exp(0)` written 1.
fn value_of(f: Func, to: Expr) -> Expr {
    if f == Func::Exp && is_zero(&to) {
        return Expr::int(1);
    }
    let value = tidy(Expr::call(f, to));
    let written = super::inverse_values(&value);
    if written == value { value } else { tidy(written) }
}

/// The direction u goes off in: ±1 where it grows without bound, not swinging.
fn goes(u: &Far) -> Option<Ordering> {
    match u {
        Far::Like(s, c) if s.compare(&Scale::one()) == Some(Ordering::Greater) => {
            sign(c).filter(|found| *found != Ordering::Equal)
        }
        Far::Like(..) | Far::Within(..) => None,
    }
}

#[inline(never)]
fn of_call(f: Func, u: &Expr, t: &str, toward: i64, depth: usize) -> Option<Far> {
    let go = |e: &Expr| lead(e, t, toward, depth);
    let call = |g: Func| Expr::call(g, u.clone());
    let over = |top: Expr, bottom: Expr| go(&Expr::bin(BinOp::Div, top, bottom));
    let exps = |sign: BinOp| {
        let up = Expr::bin(BinOp::Pow, Expr::Const(Constant::E), u.clone());
        let down = Expr::bin(BinOp::Pow, Expr::Const(Constant::E), Expr::negate(u.clone()));
        go(&Expr::bin(BinOp::Div, Expr::bin(sign, up, down), Expr::int(2)))
    };
    match f {
        Func::Exp => of_exp(u, t, toward, depth),
        Func::Sinh => exps(BinOp::Sub),
        Func::Cosh => exps(BinOp::Add),
        Func::Tan => over(call(Func::Sin), call(Func::Cos)),
        Func::Cot => over(call(Func::Cos), call(Func::Sin)),
        Func::Sec => over(Expr::int(1), call(Func::Cos)),
        Func::Csc => over(Expr::int(1), call(Func::Sin)),
        Func::Sqrt => go(u)?.power(&Rational::new(1, 2)?),
        Func::Cbrt => {
            let inner = go(u)?;
            let third = Rational::new(1, 3)?;
            match inner {
                Far::Like(s, c) => {
                    let c = if is_zero(&c) { c } else { tidy(Expr::call(Func::Cbrt, c)) };
                    Some(Far::Like(s.power(&third)?, c))
                }
                Far::Within(..) => None,
            }
        }
        Func::Abs => Some(match go(u)? {
            Far::Like(s, c) => Far::Like(s, tidy(Expr::call(Func::Abs, c))),
            Far::Within(s, _) => Far::Within(s, false),
        }),
        Func::Ln | Func::Log => of_log(u, go(u)?, t, toward, depth),
        Func::Sin | Func::Cos => {
            let inner = go(u)?;
            if let Some(to) = inner.finite() {
                return Some(match inner {
                    // sin u is u itself near 0
                    Far::Like(..) if f == Func::Sin && inner.vanishes() => inner,
                    Far::Like(..) | Far::Within(..) => Far::constant(value_of(f, to)),
                });
            }
            // bounded whatever u does; a polynomial u takes every value again and again
            let polynomial = super::super::poly_in(u, t).is_some();
            Some(Far::Within(Scale::one(), polynomial))
        }
        Func::Atan | Func::Tanh | Func::Erf | Func::Erfc => {
            let inner = go(u)?;
            if let Some(to) = inner.finite() {
                let near_zero = inner.vanishes() && f != Func::Erfc;
                return Some(match inner {
                    Far::Like(..) if near_zero && f != Func::Erf => inner,
                    Far::Like(..) | Far::Within(..) => Far::constant(value_of(f, to)),
                });
            }
            let up = goes(&inner)? == Ordering::Greater;
            let signed = |e: Expr| if up { e } else { Expr::negate(e) };
            // tanh and erf go to ±1
            let value = if f == Func::Atan {
                signed(Expr::bin(BinOp::Div, Expr::Const(Constant::Pi), Expr::int(2)))
            } else if f == Func::Erfc {
                Expr::int(if up { 0 } else { 2 })
            } else {
                signed(Expr::int(1))
            };
            Some(Far::constant(tidy(value)))
        }
        // ±ln x, times u's order
        Func::Asinh | Func::Acosh => {
            let inner = go(u)?;
            let up = goes(&inner)? == Ordering::Greater;
            if (!up && f == Func::Acosh) || !inner.scale().q.is_empty() || inner.scale().p.signum() <= 0 {
                return None;
            }
            let order = inner.scale().p.clone();
            let c = Expr::Num(Number::Exact(if up { order } else { -&order }));
            Some(Far::Like(Scale { k: Rational::ONE, ..Scale::one() }, c))
        }
        Func::Asin
        | Func::Acos
        | Func::Acot
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial => None,
    }
}

/// ln u: q where u has an exponential, p·ln x where it is like xᵖ, k·ln ln x where like
/// lnᵏ x, u − 1 where u → 1.
#[inline(never)]
fn of_log(u: &Expr, inner: Far, t: &str, toward: i64, depth: usize) -> Option<Far> {
    let Far::Like(s, c) = inner else { return None };
    let number = |r: Rational| Expr::Num(Number::Exact(r));
    if let Some((&degree, top)) = s.q.iter().next_back() {
        let p = Rational::integer(i128::from(degree));
        return (sign(&c) == Some(Ordering::Greater))
            .then(|| Far::Like(Scale { p, ..Scale::one() }, top.clone()));
    }
    let grows = !s.p.is_zero() || !s.k.is_zero();
    if grows || !s.l.is_zero() {
        if !grows || sign(&c) != Some(Ordering::Greater) {
            return None;
        }
        return Some(if s.p.is_zero() {
            Far::Like(Scale { l: Rational::ONE, ..Scale::one() }, number(s.k))
        } else {
            Far::Like(Scale { k: Rational::ONE, ..Scale::one() }, number(s.p))
        });
    }
    if is_zero(&tidy(Expr::bin(BinOp::Sub, c.clone(), Expr::int(1)))) {
        return lead(&Expr::bin(BinOp::Sub, u.clone(), Expr::int(1)), t, toward, depth);
    }
    (sign(&c) == Some(Ordering::Greater)).then(|| Far::constant(value_of(Func::Ln, c)))
}

/// `ends::inside` where a bound is infinite: the finite part up to a cut, and all the way
/// beyond it.
pub(super) fn inside(conditions: &[Condition], t: &str, lo: &Expr, hi: &Expr) -> bool {
    let (below, above) = (infinite_bound(lo), infinite_bound(hi));
    if below.is_some() && below == above {
        return false;
    }
    let needs: Vec<Need> = conditions.iter().flat_map(super::needs).collect();
    if needs.len() > super::MAX_NEEDS {
        return false;
    }
    let finite =
        [(lo, below), (hi, above)].into_iter().find_map(|(bound, toward)| toward.is_none().then_some(bound));
    let around = Interval::point(Rational::ZERO);
    let near = finite.and_then(|x| enclose::over(x, Precision::new(super::BITS), t, &around).ok());
    if finite.is_some() && near.is_none() {
        return false;
    }
    let towards: Vec<i64> = [below, above].into_iter().flatten().collect();
    // the first infinite end sets the cuts; with both, they're the same distance out
    let Some(&first) = towards.first() else { return false };
    // each need's forms in u, written once for every cut
    let mut forms: BTreeMap<(usize, i64), [Expr; 3]> = BTreeMap::new();
    let beyond = |cut: &Rational| {
        towards.iter().all(|&toward| {
            needs.iter().enumerate().all(|(i, need)| holds_beyond(need, t, toward, cut, &mut forms, i))
        })
    };
    // the first cut with everything beyond it: up to a farther one holds no more often
    cuts(near.as_ref(), first).into_iter().find(beyond).is_some_and(|cut| {
        let at = |bound: &Expr, toward: Option<i64>| match toward {
            Some(toward) => {
                let out = if toward > 0 { cut.clone() } else { -&cut };
                Expr::Num(Number::Exact(out))
            }
            None => bound.clone(),
        };
        super::inside(conditions, t, &at(lo, below), &at(hi, above))
    })
}
