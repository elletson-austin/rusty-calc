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

// ---- common factors in several variables --------------------------------------

/// The most times one term's factors are tried against each other.
const MAX_GCDS: usize = 32;

/// The most terms either side of a gcd may have, multiplied out.
const MAX_GCD_TERMS: usize = 64;

/// The most values Brown's algorithm may interpolate from, about: the product of
/// (degree + 1) over the variables.
const MAX_GCD_GRID: u64 = 4096;

/// A term's factors with what a numerator's factor and a denominator's share divided out,
/// in several variables (`MPoly::gcd`, the atoms as independent symbols):
/// `(x^2 - y^2)/(x - y)` is `x + y`. One variable is `simplify`'s `Poly` path, so only a
/// denominator that is a sum, in a pair with two atoms or more, is looked at. Factors with
/// nothing in common stay as written. `None` when nothing cancels, or past a bound.
pub(crate) fn common_cancelled(factors: &[(Canon, i64)]) -> Option<Vec<(Canon, i64)>> {
    let is_sum = |f: &Canon| f.term_views().len() > 1;
    if !factors.iter().any(|(f, k)| *k < 0 && is_sum(f)) || !factors.iter().any(|(_, k)| *k > 0) {
        return None;
    }
    let side = |up: bool| -> Option<Vec<(Canon, i64)>> {
        factors
            .iter()
            .filter(|(_, k)| (*k > 0) == up)
            .map(|(f, k)| Some((f.clone(), k.checked_abs()?)))
            .collect()
    };
    let (mut ups, mut downs) = (side(true)?, side(false)?);
    let mut tries = 0;
    let mut changed = false;
    // each cancellation lowers the denominators' degree, so this ends; `MAX_GCDS` anyway
    'again: loop {
        for i in 0..ups.len() {
            for j in 0..downs.len() {
                let ((u, a), (d, b)) = (&ups[i], &downs[j]);
                if *a == 0 || *b == 0 || !is_sum(d) || one_atom(u, d) {
                    continue;
                }
                tries += 1;
                if tries > MAX_GCDS {
                    break 'again;
                }
                let Some((g, u_left, d_left)) = shared(u, d) else { continue };
                let (a, b) = (*a, *b);
                let both = a.min(b);
                // u^a/d^b = g^(a − b)·(u/g)^a/(d/g)^b
                ups[i] = (u_left, a);
                downs[j] = (d_left, b);
                if a > both {
                    ups.push((g, a - both));
                } else if b > both {
                    downs.push((g, b - both));
                }
                changed = true;
                continue 'again;
            }
        }
        break;
    }
    if !changed {
        return None;
    }
    ups.extend(downs.into_iter().map(|(f, k)| (f, -k)));
    Some(ups)
}

/// Whether `a` and `b` are written in one atom between them (or none).
fn one_atom(a: &Canon, b: &Canon) -> bool {
    let mut first = None;
    for c in [a, b] {
        if c.is_polynomial_atom() {
            if first.get_or_insert_with(|| c.clone()) != c {
                return false;
            }
            continue;
        }
        for (_, factors) in c.term_views() {
            for (atom, _) in factors {
                if *first.get_or_insert_with(|| atom.clone()) != atom {
                    return false;
                }
            }
        }
    }
    true
}

/// (g, u/g, d/g) for the gcd g of `u` and `d` when it isn't a number.
fn shared(u: &Canon, d: &Canon) -> Option<(Canon, Canon, Canon)> {
    let (atoms, mut read) = polynomials(&[vec![u.clone(), d.clone()]]).ok()?;
    let row = read.pop()?;
    let [u, d] = &row[..] else { return None };
    if u.terms().count() > MAX_GCD_TERMS || d.terms().count() > MAX_GCD_TERMS {
        return None;
    }
    let grid = (0..atoms.len())
        .try_fold(1u64, |n, i| n.checked_mul(u64::from(u.degree_in(i).max(d.degree_in(i))) + 1))?;
    if grid > MAX_GCD_GRID {
        return None;
    }
    let g = u.gcd(d).filter(|g| !g.is_constant())?;
    let back = |p| canon_of(p, &atoms).ok();
    Some((back(&g)?, back(&u.div_exact(&g)?)?, back(&d.div_exact(&g)?)?))
}

// ---- nested fractions ---------------------------------------------------------

/// The most fractions inside fractions that are unfolded.
const MAX_NESTING: usize = 8;

/// `c` with its nested fractions written as one: `1/(1 + 1/x)` is `x/(x + 1)`. In each term,
/// a sum with a denominator inside it, below the bar (or above a bar with something under it),
/// goes over one denominator of its own, which moves to the term's other side. `None` when
/// there's none, or past a bound (`cleared`'s, `MAX_SUMMANDS`, `MAX_DENOMINATOR_POWER`,
/// `MAX_NUMERATOR_TERMS`).
pub(crate) fn unnested(c: &Canon) -> Option<Canon> {
    let mut changed = false;
    let mut terms = Vec::new();
    for (coefficient, factors) in c.term_views() {
        let factors = match unnested_term(&factors, 0) {
            Some(flat) => {
                changed = true;
                flat
            }
            None => factors,
        };
        terms.push(Canon::product(coefficient, &factors)?);
    }
    if changed { Canon::sum(&terms) } else { None }
}

/// One term's factors with its nested fractions unfolded, or `None` if it has none.
fn unnested_term(factors: &[(Canon, i64)], depth: usize) -> Option<Vec<(Canon, i64)>> {
    let nested: Vec<bool> = factors.iter().map(|(f, _)| has_denominator(f, 0)).collect();
    let below = factors.iter().zip(&nested).any(|((_, k), n)| *k < 0 && *n);
    let above =
        factors.iter().zip(&nested).any(|((_, k), n)| *k > 0 && *n) && factors.iter().any(|(_, k)| *k < 0);
    if depth >= MAX_NESTING || !(below || above) {
        return None;
    }
    let mut flat = Vec::new();
    let mut changed = false;
    for ((f, k), nested) in factors.iter().zip(nested) {
        match nested.then(|| one_fraction(f, depth + 1)).flatten() {
            Some((numerator, denominators)) => {
                changed = true;
                flat.push((numerator, *k));
                for (d, m) in denominators {
                    flat.push((d, m.checked_mul(*k)?.checked_neg()?));
                }
            }
            None => flat.push((f.clone(), *k)),
        }
    }
    changed.then_some(flat)
}

/// Whether `f` is a sum with a denominator in one of its terms, or in a sum inside one.
fn has_denominator(f: &Canon, depth: usize) -> bool {
    let views = f.term_views();
    views.len() > 1
        && views.iter().any(|(_, fs)| {
            fs.iter().any(|(g, k)| *k < 0 || (depth < MAX_NESTING && has_denominator(g, depth + 1)))
        })
}

/// The sum `f` as a numerator over denominators (each with its power), the fractions inside
/// its terms unfolded first. `None` for an approximate number, or past a bound.
fn one_fraction(f: &Canon, depth: usize) -> Option<(Canon, Vec<(Canon, i64)>)> {
    let views = f.term_views();
    if views.len() > MAX_SUMMANDS || views.iter().any(|(c, _)| !matches!(c, Number::Exact(_))) {
        return None;
    }
    let views: Vec<TermView> = views
        .into_iter()
        .map(|(c, fs)| {
            let fs = unnested_term(&fs, depth).unwrap_or(fs);
            (c, fs)
        })
        .collect();
    let denominators: Vec<(Canon, i64)> =
        lowest_powers(&views).into_iter().filter(|&(_, k)| k < 0).map(|(f, k)| (f, -k)).collect();
    let total = denominators.iter().try_fold(0i64, |sum, (_, k)| sum.checked_add(*k))?;
    if denominators.is_empty() || total > MAX_DENOMINATOR_POWER {
        return None;
    }
    let numerator = cleared(&views, &denominators)?;
    (numerator.term_views().len() <= MAX_NUMERATOR_TERMS).then_some((numerator, denominators))
}
