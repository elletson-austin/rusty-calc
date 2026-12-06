//! How many different real roots a polynomial has, exactly: Sturm's theorem. Which lets
//! `stationary.rs` set aside a factor with no formula for its roots (x⁴ + 1 in x⁹ − x) when it
//! has none that are real.
//!
//! The chain is p, p′, then −(the remainder of each by the next), until 0. The count is the
//! number of sign changes of the chain's leading coefficients at −∞, less those at +∞: each
//! is the sign of the leading coefficient, times (−1)^degree at −∞. Exact (rationals), no
//! evaluation.
//!
//! Bounded: the chain is at most as long as the degree, which `Poly` bounds.

use crate::cas::poly::Poly;

/// The number of different real roots of `p`; `None` for the zero polynomial or when a
/// number overflows.
#[must_use]
pub(crate) fn real_root_count(p: &Poly) -> Option<usize> {
    let degree = p.degree()?;
    if degree == 0 {
        return Some(0);
    }
    let mut chain = vec![p.clone(), p.derivative()?];
    loop {
        let n = chain.len();
        let (_, remainder) = chain[n - 2].div_rem(&chain[n - 1])?;
        if remainder.is_zero() {
            break;
        }
        chain.push(-remainder);
    }
    let changes = |at_minus_infinity: bool| -> Option<usize> {
        let mut signs = Vec::with_capacity(chain.len());
        for s in &chain {
            let lead = s.lead()?.signum();
            let flip = at_minus_infinity && s.degree()? % 2 == 1;
            signs.push(if flip { -lead } else { lead });
        }
        Some(signs.windows(2).filter(|w| w[0] * w[1] < 0).count())
    };
    changes(true)?.checked_sub(changes(false)?)
}
