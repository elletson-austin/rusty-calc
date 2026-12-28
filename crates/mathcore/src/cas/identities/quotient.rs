//! A quotient of the two functions of a Pythagorean pair cancels as a whole
//! (c5-trig-identities.md): cos²x/(1 − sin x) is sin x + 1, the even powers of one written by
//! the other and the factor the two then share taken out. Taken only where the term gets
//! shorter with no more terms, above and below, and no higher degree; `simplify` keeps what
//! was cancelled as a guard.

use super::{Replacement, degree, replaced, replacements};
use crate::cas::canon::Canon;
use crate::cas::poly::Poly;
use crate::lang::expr::{Expr, size};
use crate::lang::number::Number;

/// `e` with each term's quotient cancelled where one does. `None` when none does.
#[inline(never)]
pub(super) fn cancelled(e: &Expr) -> Option<Expr> {
    let mut terms = Vec::new();
    let mut changed = false;
    for (coefficient, factors) in Canon::of(e)?.term_views() {
        let term = Canon::product(coefficient.clone(), &factors)?;
        match cancelled_term(&coefficient, &factors, &term) {
            Some(found) => {
                changed = true;
                terms.push(found);
            }
            None => terms.push(term),
        }
    }
    if !changed {
        return None;
    }
    Canon::sum(&terms)?.to_expr()
}

/// What makes a quotient no worse: its terms above and below (none below for a 1 there), and
/// the higher of their degrees.
fn measure(top: &Canon, bottom: &Canon) -> Option<(usize, i64)> {
    let one = bottom.exact_number().is_some();
    let below = if one { 0 } else { bottom.term_views().len() };
    Some((top.term_views().len() + below, degree(top)?.max(degree(bottom)?)))
}

/// The term c·factors with the smallest of the cancellations, over every argument and both
/// ways round.
fn cancelled_term(coefficient: &Number, factors: &[(Canon, i64)], term: &Canon) -> Option<Canon> {
    let side = |up: bool| {
        let side: Vec<(Canon, i64)> =
            factors.iter().filter(|(_, k)| (*k > 0) == up).map(|(f, k)| (f.clone(), k.abs())).collect();
        (!side.is_empty()).then(|| Canon::product(Number::int(1), &side)?.expanded_on_top().ok()).flatten()
    };
    let (top, bottom) = (side(true)?, side(false)?);
    let (terms, most) = measure(&top, &bottom)?;
    let mut ways: Vec<[Replacement; 2]> = replacements(&top)?;
    ways.extend(replacements(&bottom)?);
    let mut best = size(&term.to_expr()?);
    let mut found = None;
    for [first, second] in &ways {
        // one function's squares written by the other, which is then the variable
        for (replacement, x) in [(first, &second.square), (second, &first.square)] {
            let one = std::slice::from_ref(replacement);
            let (Some(top), Some(bottom)) = (replaced(&top, one), replaced(&bottom, one)) else { continue };
            let Some((top, bottom)) = divided(&top, &bottom, x) else { continue };
            let Some((t, d)) = measure(&top, &bottom) else { continue };
            let whole = Canon::product(coefficient.clone(), &[(top, 1), (bottom, -1)]);
            let Some(whole) = whole else { continue };
            let Some(printed) = whole.to_expr() else { continue };
            if t <= terms && d <= most && size(&printed) < best {
                best = size(&printed);
                found = Some(whole);
            }
        }
    }
    found
}

/// top and bottom, polynomials in x, with their common factor divided out, if they have one.
fn divided(top: &Canon, bottom: &Canon, x: &Canon) -> Option<(Canon, Canon)> {
    let (top, bottom) = (Poly::of(top, x)?, Poly::of(bottom, x)?);
    // a 0 below (x/0) shares every factor, and there's nothing to cancel it with
    bottom.degree().filter(|&d| d > 0)?;
    let g = top.gcd(&bottom).filter(|g| g.degree().is_some_and(|d| d > 0))?;
    let (top, bottom) = (top.div_rem(&g)?.0, bottom.div_rem(&g)?.0);
    Some((top.to_canon(x)?, bottom.to_canon(x)?))
}
