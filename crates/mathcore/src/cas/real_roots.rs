//! How many different real roots a polynomial has, exactly: Sturm's theorem. Which lets
//! `stationary.rs` set aside a factor with no formula for its roots (x⁴ + 1 in x⁹ − x) when it
//! has none that are real, and the exact definite integral (C3, decision 5) see that a
//! denominator has none in [a, b].
//!
//! The chain is p, p′, then −(the remainder of each by the next), until 0. The count is the
//! number of sign changes of the chain's values at one end, less those at the other: at ±∞
//! each is the sign of the leading coefficient, times (−1)^degree at −∞; at a number it's the
//! value there (zeros skipped). Exact (rationals), no evaluation in floats.
//!
//! Bounded: the chain is at most as long as the degree, which `Poly` bounds; on an interval
//! the degree and the chain's size are bounded too (`MAX_SIGN_DEGREE`, `MAX_CHAIN_WORK`).

use crate::cas::poly::Poly;
use crate::exact::Rational;

/// The largest degree `has_root_between` takes.
const MAX_SIGN_DEGREE: usize = 64;

/// The most the chain may cost there, in `Poly::work`: its coefficients can grow with every
/// remainder.
const MAX_CHAIN_WORK: usize = 100_000;

/// The number of different real roots of `p`; `None` for the zero polynomial or when a
/// number overflows.
#[must_use]
pub(crate) fn real_root_count(p: &Poly) -> Option<usize> {
    if p.degree()? == 0 {
        return Some(0);
    }
    let chain = chain(p, usize::MAX)?;
    let changes = |at_minus_infinity: bool| -> Option<usize> {
        let mut signs = Vec::with_capacity(chain.len());
        for s in &chain {
            let lead = s.lead()?.signum();
            let flip = at_minus_infinity && s.degree()? % 2 == 1;
            signs.push(if flip { -lead } else { lead });
        }
        Some(sign_changes(signs))
    };
    changes(true)?.checked_sub(changes(false)?)
}

/// Whether `p` has a real root in [lo, hi] (lo ≤ hi), ends included; `None` when it's the
/// zero polynomial or past the bounds on degree and work ("can't tell").
#[must_use]
pub(crate) fn has_root_between(p: &Poly, lo: &Rational, hi: &Rational) -> Option<bool> {
    let degree = p.degree()?;
    if degree > MAX_SIGN_DEGREE || p.work() > MAX_CHAIN_WORK {
        return None;
    }
    if p.eval(lo)?.signum() == 0 || p.eval(hi)?.signum() == 0 {
        return Some(true);
    }
    if degree == 0 {
        return Some(false);
    }
    let chain = chain(p, MAX_CHAIN_WORK)?;
    let changes = |at: &Rational| -> Option<usize> {
        let signs = chain.iter().map(|s| Some(s.eval(at)?.signum())).collect::<Option<Vec<_>>>()?;
        Some(sign_changes(signs))
    };
    // Sturm: with p(lo), p(hi) ≠ 0, this is the number of different roots between
    Some(changes(lo)? != changes(hi)?)
}

/// p, p′, −rem, … of a `p` of degree at least 1; `None` when a number overflows or the
/// elements' work together passes `budget`.
fn chain(p: &Poly, budget: usize) -> Option<Vec<Poly>> {
    let mut chain = vec![p.clone(), p.derivative()?];
    let mut spent = p.work();
    loop {
        let n = chain.len();
        let (_, remainder) = chain[n - 2].div_rem(&chain[n - 1])?;
        if remainder.is_zero() {
            return Some(chain);
        }
        spent = spent.saturating_add(remainder.work());
        if spent > budget {
            return None;
        }
        chain.push(-remainder);
    }
}

/// The sign changes in a sequence of signs (−1, 0, 1), zeros skipped.
fn sign_changes(signs: impl IntoIterator<Item = i32>) -> usize {
    let mut last = 0;
    let mut changes = 0;
    for sign in signs.into_iter().filter(|&s| s != 0) {
        if last * sign < 0 {
            changes += 1;
        }
        last = sign;
    }
    changes
}
