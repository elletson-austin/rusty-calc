//! Sums of logs of exact numbers, combined (docs/design/cas/c5-trig-identities.md):
//! a·ln p + b·ln q is g·ln(P), with g the greatest common divisor of a and b (a fraction),
//! P = p^(a/g)·q^(b/g), and P at least 1 (g takes the sign):
//!
//! ```text
//! ln(2) + ln(3)            →  ln(6)
//! ln(0.5)/2 - ln(1/3)/2    →  ln(3/2)/2
//! ln(8) - 3*ln(2)          →  0
//! x*ln(2) + x*ln(3)        →  x*ln(6)
//! ```
//!
//! Logs combine where the other factors of their terms are the same: x·ln 2 with x·ln 3, not
//! with ln 3 or y·ln 3. Only positive exact numbers: there ln(p·q) = ln p + ln q with no
//! branch to choose, and nothing is lost. A log of an expression in x stays as it is, and so
//! does a term with two logs of numbers (either could be the other's factor).
//!
//! Bounded: at most `MAX_LOGS` terms with the same other factors, whose exponents in P are at
//! most `MAX_EXPONENT` and whose P has at most about `MAX_BITS` bits; past any of those, they
//! stay apart.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::canon::Canon;
use crate::exact::Rational;
use crate::lang::expr::{Expr, Func};
use crate::lang::number::Number;

/// The most logs combined into one.
const MAX_LOGS: usize = 32;
/// The highest power an argument is raised to (ln 2/7 + ln 3/11 is 2^11·3^7 under 1/77).
const MAX_EXPONENT: i64 = 64;
/// The most bits P's numerator and denominator may take, both together.
const MAX_BITS: u64 = 64;

/// The factors of a term beside its log.
type Others = Vec<(Canon, i64)>;

/// q·ln(r).
struct Log {
    multiple: Rational,
    argument: Rational,
}

impl Log {
    /// This times `others`, as a term.
    fn term(self, others: &Others) -> Option<Canon> {
        let log = Canon::of(&Expr::call(Func::Ln, Expr::Num(Number::Exact(self.argument))))?;
        let factors: Others = others.iter().cloned().chain([(log, 1)]).collect();
        Canon::product(Number::Exact(self.multiple), &factors)
    }
}

/// The sum `c` with its logs of positive exact numbers combined, one for each set of other
/// factors; `None` when no two have the same, or they're past the bounds.
pub(crate) fn combined(c: &Canon) -> Option<Canon> {
    let views = c.term_views();
    let mut alike: BTreeMap<Others, (Vec<Log>, Vec<usize>)> = BTreeMap::new();
    for (i, (coefficient, factors)) in views.iter().enumerate() {
        if let Number::Exact(q) = coefficient
            && let Some((argument, others)) = log_of(factors)
        {
            let (logs, places) = alike.entry(others).or_default();
            logs.push(Log { multiple: q.clone(), argument });
            places.push(i);
        }
    }
    let mut terms = Vec::new();
    let mut gone = BTreeSet::new();
    for (others, (logs, places)) in alike {
        if let Some(one) = one_log(&logs) {
            terms.push(one.term(&others)?);
            gone.extend(places);
        }
    }
    if terms.is_empty() {
        return None;
    }
    for (i, (coefficient, factors)) in views.into_iter().enumerate() {
        if !gone.contains(&i) {
            terms.push(Canon::product(coefficient, &factors)?);
        }
    }
    Canon::sum(&terms)
}

/// The sum of `logs` as one, g·ln(P); `None` for a single one, and past the bounds.
fn one_log(logs: &[Log]) -> Option<Log> {
    if !(2..=MAX_LOGS).contains(&logs.len()) {
        return None;
    }
    let multiples: Vec<Rational> = logs.iter().map(|log| log.multiple.clone()).collect();
    let mut common = Rational::content(&multiples)?;
    let mut product = Rational::ONE;
    let mut bits = 0u64;
    for Log { multiple, argument: r } in logs {
        let k = multiple.checked_div(&common)?.to_integer()?.to_i64()?;
        if k.unsigned_abs() > MAX_EXPONENT.unsigned_abs() {
            return None;
        }
        bits = bits.saturating_add((r.numer().bits() + r.denom().bits()).saturating_mul(k.unsigned_abs()));
        if bits > MAX_BITS {
            return None;
        }
        product = product.checked_mul(&r.pow(i32::try_from(k).ok()?)?)?;
    }
    // ln P with P ≥ 1: the sign goes in front
    if product < Rational::ONE {
        product = product.recip()?;
        common = -&common;
    }
    Some(Log { multiple: common, argument: product })
}

/// r and the other factors, when exactly one of a term's factors is ln(r) for an exact
/// r > 0 (not a power of it).
fn log_of(factors: &[(Canon, i64)]) -> Option<(Rational, Others)> {
    let mut found = None;
    let mut others = Vec::new();
    for (f, k) in factors {
        match f.log_argument() {
            Some(r) if *k == 1 && found.is_none() => found = Some(r),
            Some(_) => return None,
            None => others.push((f.clone(), *k)),
        }
    }
    Some((found?, others))
}
