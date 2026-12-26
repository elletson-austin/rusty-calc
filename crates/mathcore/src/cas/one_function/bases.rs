//! Bases that are powers of one number (docs/design/cas/c4-solving.md, "What C4n left"):
//! 4^x and 2^x are both powers of 2^x, (1/3)^x of 3^x. A base that is a fraction is written
//! as g^k with the largest |k| and g > 1; when every base has the same g, the atoms become
//! g^(k·w). 2^x and 3^x have no common g and stay as they are.

use crate::cas::canon::Canon;
use crate::cas::one_function::{Atom, Term, times};
use crate::exact::Rational;
use crate::lang::expr::Expr;
use crate::lang::number::Number;

/// The longest base (bits, over and under) looked at for a root.
const MAX_BASE_BITS: u64 = 256;

/// `terms` with every power over one base, when they have several that allow it; else as
/// they were.
pub(super) fn over_one_base(mut terms: Vec<Term>) -> Vec<Term> {
    let mut bases: Vec<&Expr> = Vec::new();
    for (atom, _) in terms.iter().flat_map(|t| &t.atoms) {
        if let Atom::Power { base, .. } = atom
            && !bases.contains(&base)
        {
            bases.push(base);
        }
    }
    if bases.len() < 2 {
        return terms;
    }
    let mut common: Option<Rational> = None;
    let mut powers: Vec<(Expr, i64)> = Vec::new();
    for base in bases {
        let Some((g, k)) = Canon::of(base).and_then(|c| c.exact_number()).and_then(|q| root_of(&q)) else {
            return terms;
        };
        if common.as_ref().is_some_and(|c| *c != g) {
            return terms;
        }
        common = Some(g);
        powers.push((base.clone(), k));
    }
    let Some(g) = common else { return terms };
    for (atom, _) in terms.iter_mut().flat_map(|t| &mut t.atoms) {
        if let Atom::Power { base, exponent } = atom
            && let Some((_, k)) = powers.iter().find(|(b, _)| b == base)
        {
            *exponent = times(Expr::int(*k), exponent.clone());
            *base = Expr::Num(Number::Exact(g.clone()));
        }
    }
    terms
}

/// b = g^k with g > 1 and |k| as large as it gets; `None` for b ≤ 0, 1, or a long one.
fn root_of(b: &Rational) -> Option<(Rational, i64)> {
    if b.signum() <= 0 || *b == Rational::ONE {
        return None;
    }
    let (b, sign) = if *b > Rational::ONE { (b.clone(), 1) } else { (b.recip()?, -1) };
    let bits = b.numer().bits().max(b.denom().bits());
    if bits > MAX_BASE_BITS {
        return None;
    }
    // g ≥ (n + 1)/n over n, so k is at most about the number's bits times its size; a
    // power of a fraction has a numerator of at least k bits
    let bits = u32::try_from(bits).ok()?;
    let (k, g) = (1..=bits).rev().find_map(|k| Some((k, b.root_exact(k)?)))?;
    Some((g, sign * i64::from(k)))
}
