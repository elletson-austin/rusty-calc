//! A polynomial in the unknown whose coefficients are expressions in the other variables,
//! the parameters (C4f): `a*x^2 + b*x + c` has the coefficients c, b, a. What `solve` reads
//! when the unknown occurs more than once and the coefficients aren't rational numbers
//! (`a*x + b*x = c`, `a*x^2 + b*x + c = 0`).
//!
//! Only the shape is read here; which coefficient may vanish, and what the answer then
//! needs, is `solve.rs`'s (`by_coefficients`). Degrees above 2 have no formula, so they're
//! left unread, which also bounds the work.

use std::collections::BTreeMap;

use crate::cas::canon::Canon;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::free_vars;
use crate::lang::number::Number;

/// The highest degree read: the quadratic formula is the last one with a formula.
pub(crate) const MAX_DEGREE: i64 = 2;

/// `top` (multiplied out, over no denominator) as c₀ + c₁x + c₂x², lowest power first, the
/// highest one not 0: each cₖ a canonical form without x. `None` when it isn't that: x
/// inside a function, a negative power of x, a degree above 2. `x` is the unknown as an
/// atom, named `name`.
pub(crate) fn coefficients_of(top: &Canon, x: &Canon, name: &str) -> Result<Option<Vec<Canon>>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let top = top.expanded_on_top().map_err(|_| too_big())?;
    let mut parts: BTreeMap<i64, Vec<Canon>> = BTreeMap::new();
    for (c, factors) in top.term_views() {
        let mut power = 0;
        let mut rest = Vec::new();
        for (factor, k) in factors {
            if &factor == x {
                power = k;
            } else if free_vars(&factor.to_expr().ok_or_else(too_big)?).contains(name) {
                return Ok(None);
            } else {
                rest.push((factor, k));
            }
        }
        if !(0..=MAX_DEGREE).contains(&power) {
            return Ok(None);
        }
        parts.entry(power).or_default().push(Canon::product(c, &rest).ok_or_else(too_big)?);
    }
    let mut coefficients = Vec::new();
    for power in 0..=MAX_DEGREE {
        let sum = Canon::sum(parts.get(&power).map_or(&[][..], Vec::as_slice)).ok_or_else(too_big)?;
        coefficients.push(sum);
    }
    while coefficients.last().is_some_and(is_zero) {
        coefficients.pop();
    }
    Ok(Some(coefficients))
}

/// Whether this is exactly 0.
pub(crate) fn is_zero(c: &Canon) -> bool {
    c.exact_number().is_some_and(|q| q.is_zero())
}

/// `c` with its numeric factor made 1, when it's one product (`2*a*b` is `a*b`): the same
/// thing is nonzero. `c` itself otherwise (a sum, or a number alone).
pub(crate) fn without_number(c: &Canon) -> Option<Canon> {
    let views = c.term_views();
    if let [(Number::Exact(_), factors)] = views.as_slice()
        && !factors.is_empty()
    {
        return Canon::product(Number::int(1), factors);
    }
    None
}
