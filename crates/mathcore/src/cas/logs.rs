//! Sums of logs of exact numbers, combined (docs/design/cas/c5-trig-identities.md):
//! a·ln p + b·ln q is g·ln(P), with g the greatest common divisor of a and b (a fraction),
//! P = p^(a/g)·q^(b/g), and P at least 1 (g takes the sign):
//!
//! ```text
//! ln(2) + ln(3)            →  ln(6)
//! ln(0.5)/2 - ln(1/3)/2    →  ln(1.5)/2
//! ln(8) - 3*ln(2)          →  0
//! ```
//!
//! Only positive exact numbers: there ln(p·q) = ln p + ln q with no branch to choose, and
//! nothing is lost. A log of an expression in x stays as it is.
//!
//! Bounded: at most `MAX_LOGS` terms, whose exponents in P are at most `MAX_EXPONENT` and
//! whose P has at most about `MAX_BITS` bits; past any of those, they stay apart.

use crate::cas::canon::Canon;
use crate::exact::Rational;
use crate::lang::expr::{Expr, Func};
use crate::lang::number::Number;

/// The most logs one sum has combined.
const MAX_LOGS: usize = 32;
/// The highest power an argument is raised to (ln 2/7 + ln 3/11 is 2^11·3^7 under 1/77).
const MAX_EXPONENT: i64 = 64;
/// The most bits P's numerator and denominator may take, both together.
const MAX_BITS: u64 = 64;

/// The sum `c` with its logs of positive exact numbers combined into one; `None` when there
/// are fewer than two, or they're past the bounds.
pub(crate) fn combined(c: &Canon) -> Option<Canon> {
    let (mut multiples, mut arguments, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for (coefficient, factors) in c.term_views() {
        if let Some(argument) = log_of(&factors)
            && let Number::Exact(q) = &coefficient
        {
            multiples.push(q.clone());
            arguments.push(argument);
        } else {
            rest.push(Canon::product(coefficient, &factors)?);
        }
    }
    if !(2..=MAX_LOGS).contains(&multiples.len()) {
        return None;
    }
    let mut common = Rational::content(&multiples)?;
    let mut product = Rational::ONE;
    let mut bits = 0u64;
    for (q, r) in multiples.iter().zip(&arguments) {
        let k = q.checked_div(&common)?.to_integer()?.to_i64()?;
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
    if product.checked_sub(&Rational::ONE)?.signum() < 0 {
        product = product.recip()?;
        common = -&common;
    }
    let log = Canon::of(&Expr::call(Func::Ln, Expr::Num(Number::Exact(product))))?;
    rest.push(Canon::product(Number::Exact(common), &[(log, 1)])?);
    Canon::sum(&rest)
}

/// r, when a term's factors are ln(r) alone for an exact r > 0.
fn log_of(factors: &[(Canon, i64)]) -> Option<Rational> {
    let [(f, 1)] = factors else { return None };
    if !f.is_polynomial_atom() {
        return None;
    }
    let Expr::Call(Func::Ln | Func::Log, argument) = f.to_expr()? else { return None };
    Canon::of(&argument)?.exact_number().filter(|r| r.signum() > 0)
}
