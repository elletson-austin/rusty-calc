//! Sums of rational terms over one denominator, cancelled (docs/design/cas/c2-polynomials.md,
//! "Rational sums"): what makes `x/(x - 1) - 1/(x - 1)` 1, and `A*inverse(A)` of a matrix of
//! symbols I.
//!
//! ```text
//! x/(x - 1) - 1/(x - 1)          →  1            {x - 1 ≠ 0}
//! x/(x^2 - 1) + 1/(x^2 - 1)      →  1/(x - 1)    {x + 1 ≠ 0}
//! 1/(x - 1) - 1/(x + 1)          →  nothing cancels: left as it is
//! ```
//!
//! Every denominator is split into its irreducible factors (`factor`'s), the terms are put
//! over their lowest common multiple, and the numerator is divided by each factor as often
//! as it goes in (exactly, over the entries' atoms as independent symbols: `MPoly`). Only a
//! sum in which something **cancels** is rewritten; the guards are `simplify`'s, which sees
//! the denominator's factor gone.
//!
//! Bounded: at most `MAX_SUMMANDS` terms, `MAX_DENOMINATOR_POWER` factors in the
//! denominator and `MAX_NUMERATOR_TERMS` terms in the numerator (and `factor`'s and
//! expanding's own limits); past them the sum stays as it is.

use crate::cas::canon::{Canon, TermView};
use crate::cas::factor::{cleared, irreducible_powers, lowest_powers};
use crate::cas::fraction_free::{canon_of, polynomials};
use crate::exact::Rational;
use crate::lang::number::Number;

/// The most terms a sum may have to be put over one denominator.
const MAX_SUMMANDS: usize = 32;

/// The most irreducible factors, with their powers, the common denominator may have.
const MAX_DENOMINATOR_POWER: i64 = 12;

/// The most terms the numerator may have: a division takes the quotient's terms times the
/// numerator's.
const MAX_NUMERATOR_TERMS: usize = 500;

/// `c` with its sum over one denominator, when something cancels there: first in the sums
/// its terms are products of (`2*(x/(x - 1) - 1/(x - 1))`, one level down, no further),
/// then in the whole. `None` when nothing cancels, or past a bound.
pub(crate) fn combined(c: &Canon) -> Option<Canon> {
    let mut changed = false;
    let mut terms = Vec::new();
    for (coefficient, factors) in c.term_views() {
        let factors: Vec<(Canon, i64)> = factors
            .iter()
            .map(|(f, k)| match over_common_denominator(&f.term_views()) {
                // a factor that became 0 stays where it was below the bar
                Some(g) if *k > 0 || g.exact_number().is_none() => {
                    changed = true;
                    (g, *k)
                }
                Some(_) | None => (f.clone(), *k),
            })
            .collect();
        terms.push(Canon::product(coefficient, &factors)?);
    }
    let inner = if changed { Canon::sum(&terms)? } else { c.clone() };
    match over_common_denominator(&inner.term_views()) {
        Some(whole) => Some(whole),
        None => changed.then_some(inner),
    }
}

/// The sum of `views` as one fraction with what's common cancelled, or `None` when nothing
/// cancels.
fn over_common_denominator(views: &[TermView]) -> Option<Canon> {
    let has_denominator = views.iter().any(|(_, fs)| fs.iter().any(|(_, k)| *k < 0));
    if views.len() < 2 || views.len() > MAX_SUMMANDS || !has_denominator {
        return None;
    }
    let split = Canon::sum(&views.iter().map(split_term).collect::<Option<Vec<Canon>>>()?)?;
    let views = split.term_views();
    let denominators: Vec<(Canon, i64)> =
        lowest_powers(&views).into_iter().filter(|&(_, k)| k < 0).map(|(f, k)| (f, -k)).collect();
    let total = denominators.iter().try_fold(0i64, |sum, (_, k)| sum.checked_add(*k))?;
    if total > MAX_DENOMINATOR_POWER {
        return None;
    }
    let numerator = cleared(&views, &denominators)?;
    if numerator.exact_number().is_some_and(|q| q.is_zero()) {
        return Some(numerator);
    }
    if numerator.term_views().len() > MAX_NUMERATOR_TERMS {
        return None;
    }
    let mut row = vec![numerator];
    row.extend(denominators.iter().map(|(f, _)| f.clone()));
    let (atoms, mut read) = polynomials(&[row]).ok()?;
    let mut read = read.pop()?.into_iter();
    let mut numerator = read.next()?;
    let mut left = Vec::new();
    let mut cancelled = false;
    for (divisor, (factor, mut power)) in read.zip(denominators) {
        while power > 0
            && !divisor.is_constant()
            && let Some(quotient) = numerator.div_exact(&divisor)
        {
            numerator = quotient;
            power -= 1;
            cancelled = true;
        }
        if power > 0 {
            left.push((factor, -power));
        }
    }
    if !cancelled {
        return None;
    }
    left.push((canon_of(&numerator, &atoms).ok()?, 1));
    Canon::product(Number::int(1), &left)
}

/// One term with each denominator written as its irreducible factors (the number that
/// comes out going to the coefficient). `None` for what can't be read so: an approximate
/// number, a denominator that's a number kept as written (1/0), or one with a fraction
/// inside it.
fn split_term((coefficient, factors): &TermView) -> Option<Canon> {
    let Number::Exact(coefficient) = coefficient else { return None };
    let mut coefficient: Rational = coefficient.clone();
    let mut split = Vec::new();
    for (f, k) in factors {
        if *k >= 0 {
            split.push((f.clone(), *k));
            continue;
        }
        let is_sum = f.term_views().len() > 1;
        if !is_sum && !f.is_polynomial_atom() {
            return None;
        }
        let (content, parts) = irreducible_powers(f)?;
        let power = content.pow(i32::try_from(*k).ok()?)?;
        coefficient = coefficient.checked_mul(&power)?;
        for (g, m) in parts {
            if m < 0 {
                return None;
            }
            split.push((g, m.checked_mul(*k)?));
        }
    }
    Canon::product(Number::Exact(coefficient), &split)
}
