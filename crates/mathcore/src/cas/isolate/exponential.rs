//! c^u = t undone: the logarithm to a base above 0, and the whole powers of one below it.

use super::{Needs, add, div, exact, ln_of, mul, number};
use crate::exact::Rational;
use crate::lang::expr::{Condition, Expr, Func};
use crate::lang::number::Number;

/// The largest exponent tried in turn.
const MAX_EXPONENT: i64 = 64;

/// ln(t)/ln(c) for a base c that isn't e, with one sign in front: log₁⸝₂(3) is −ln 3/ln 2.
pub(super) fn log_to_base(t: Expr, c: &Expr) -> Expr {
    let ((t_turned, over), (c_turned, under)) = (turned_over(t), turned_over(c.clone()));
    let quotient = div(ln_of(over), Expr::call(Func::Ln, under));
    if t_turned == c_turned { quotient } else { Expr::negate(quotient) }
}

/// 1/t and true for an exact t between 0 and 1, whose log is written −ln(1/t) as Canon does
/// (`canon/rules.rs`); else t and false.
pub(super) fn turned_over(t: Expr) -> (bool, Expr) {
    match exact(&t).filter(|r| r.signum() > 0 && *r < Rational::ONE).and_then(|r| r.recip()) {
        Some(r) => (true, Expr::Num(Number::Exact(r))),
        None => (false, t),
    }
}

/// The whole k with c^k = t, for exact c and t > 0 (c ≠ 1): 2^x = 8 is x = 3, not
/// ln(8)/ln(2). Tried up to |k| = `MAX_EXPONENT`, while c^k is no bigger than t.
pub(super) fn exact_log(c: &Expr, t: &Expr) -> Option<i64> {
    let (c, t) = (exact(c)?, exact(t)?);
    if c.signum() <= 0 || t.signum() <= 0 || c == Rational::ONE {
        return None;
    }
    if t == Rational::ONE {
        return Some(0);
    }
    let height = |q: &Rational| q.numer().bits() + q.denom().bits();
    let mut power = Rational::ONE;
    for k in 1..=MAX_EXPONENT {
        power = power.checked_mul(&c)?;
        if power == t {
            return Some(k);
        }
        if power.recip()? == t {
            return Some(-k);
        }
        if height(&power) > height(&t) {
            return None;
        }
    }
    None
}

/// Whether c^u = t holds at every other whole u: c = −1 and t = ±1.
pub(super) fn every_other(c: &Rational, t: &Expr) -> bool {
    *c == -Rational::ONE && exact(t).is_some_and(|t| t == Rational::ONE || t == -Rational::ONE)
}

/// c^u = t for c below 0: (−2)^u has a real value only at a whole u, where it is
/// (−1)^u·2^u (domain.md: a negative base has no real power), so u is the whole k with
/// |c|^k = |t| and the sign of (−1)^k that of t, or there is none. Decided for exact t; for
/// c = −1 and t = ±1 every other k does, u = 2n or 2n + 1 in the whole number `n`, which
/// `every_other` says this step needs.
pub(super) fn negative_base(
    c: &Rational,
    t: &Expr,
    n: Option<&str>,
    needs: &mut Needs,
) -> Vec<(Expr, Vec<Condition>)> {
    let Some(t) = exact(t) else {
        needs.unknown = true;
        return Vec::new();
    };
    let none = |needs: &mut Needs| {
        needs.fails = true;
        // c^u is never 0; any other t it takes at some u that isn't real
        needs.not_real |= !t.is_zero();
        Vec::new()
    };
    if t.is_zero() {
        return none(needs);
    }
    let (base, size) = (-c, if t.signum() < 0 { -&t } else { t.clone() });
    if base == Rational::ONE {
        if size != Rational::ONE {
            return none(needs);
        }
        let n = n.expect("such a step names its whole number first");
        let even = mul(Expr::int(2), Expr::var(n));
        let k = if t.signum() > 0 { even } else { add(even, Expr::int(1)) };
        return vec![(k, Vec::new())];
    }
    let found = exact_log(&number(base), &number(size.clone()));
    let Some(k) = found else {
        // a power past `MAX_EXPONENT` has more bits than that
        needs.unknown = size.numer().bits().max(size.denom().bits()) > MAX_EXPONENT.unsigned_abs();
        return if needs.unknown { Vec::new() } else { none(needs) };
    };
    if (k % 2 == 0) == (t.signum() > 0) { vec![(Expr::int(k), Vec::new())] } else { none(needs) }
}
