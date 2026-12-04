//! ∫ dx/(ax² + bx + c)ⁿ for a quadratic with no real roots and a whole n ≥ 2, by the
//! reduction formula (Stewart, *Calculus*, 9e, §7.3 on trig substitution and §7.4's
//! exercise on ∫ dx/(x² + a²)ⁿ; here in general). With Δ = 4ac − b² > 0 and Q = ax² + bx + c,
//!
//! ```text
//! ∫ dx/Qᵐ⁺¹ = (2ax + b)/(m·Δ·Qᵐ) + 2(2m − 1)·a/(m·Δ) · ∫ dx/Qᵐ
//! ```
//!
//! (differentiate both sides: Q′ = 2ax + b and (2ax + b)′ = 2a give it), starting from
//! m = 1, ∫ dx/Q = 2/√Δ·atan((2ax + b)/√Δ), which `integrate::quadratic` has already.
//! A loop, not calls back into the integrator, so it costs n steps.

use crate::cas::integrate::{Factor, Step, add, div, mul, poly_in, power_of, quadratic, rational, var};
use crate::exact::Rational;
use crate::lang::expr::Expr;

/// The largest n the reduction takes; past it, not found (the answer has n terms).
pub const MAX_QUADRATIC_POWER: i64 = 16;

/// ∫ Q⁻ⁿ dx for the single factor Q^(−n), Q a quadratic in x with a negative discriminant
/// and 2 ≤ n ≤ `MAX_QUADRATIC_POWER`. The step is `Step::Reduction("1/Qⁿ")`.
pub(super) fn quadratic_power(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let [(q, k)] = factors else { return None };
    let n = k.checked_neg()?;
    if !(2..=MAX_QUADRATIC_POWER).contains(&n) {
        return None;
    }
    let poly = poly_in(q, x)?;
    let [c, b, a] = poly.coeffs() else { return None };
    let delta = Rational::integer(4).checked_mul(a)?.checked_mul(c)?.checked_sub(&b.checked_mul(b)?)?;
    if delta.signum() != 1 {
        return None; // real roots: partial fractions take it
    }
    // ∫ 1/Q, from the quadratic method (its atan)
    let (mut integral, _) = quadratic(&[(q.clone(), -1)], x)?;
    let slope = add(mul(rational(Rational::integer(2).checked_mul(a)?), var(x)), rational(b.clone()));
    for m in 1..n {
        let m_r = Rational::integer(i128::from(m));
        let m_delta = m_r.checked_mul(&delta)?;
        let first = div(slope.clone(), mul(rational(m_delta.clone()), power_of(q.clone(), m)));
        let factor = Rational::integer(2 * i128::from(2 * m - 1)).checked_mul(a)?.checked_div(&m_delta)?;
        integral = add(first, mul(rational(factor), integral));
    }
    Some((integral, Step::Reduction("1/Qⁿ")))
}
