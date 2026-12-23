//! A linear u times roots of it, integrated as one power.

use super::*;
use crate::cas::identities::radicand;

/// u·√u, x/∛x, …: a linear u times roots of it is one power of u (simplify writes √(x³)
/// as x·√x, c5-trig-identities.md). A factor outside the roots may be a multiple of u:
/// 2x + 1 is printed there as it is, but is 2·(x + 1/2) as a factor.
pub(super) fn one_base(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    // the base and the root's degree: √u is (u, 2)
    let rooted = |f: &Expr| match (radicand(f), f) {
        (Some(u), _) => Some((u.clone(), 2)),
        (None, Expr::Call(Func::Cbrt, u)) => Some(((**u).clone(), 3)),
        (None, _) => None,
    };
    let (u, _) = factors.iter().find_map(|(f, _)| rooted(f))?;
    if factors.len() < 2 {
        return None;
    }
    let (a, b) = linear(&u, x)?;
    let (mut r, mut constant) = (Rational::ZERO, Rational::ONE);
    for (f, k) in factors {
        let n = match rooted(f) {
            Some((base, n)) if base == u => n,
            Some(_) => return None,
            None => {
                // f = c·u
                let (a2, b2) = linear(f, x)?;
                let c = a2.checked_div(&a)?;
                if b.checked_mul(&c)? != b2 {
                    return None;
                }
                constant = constant.checked_mul(&c.pow(i32::try_from(*k).ok()?)?)?;
                1
            }
        };
        r = r.checked_add(&Rational::new(i128::from(*k), n)?)?;
    }
    let found = power_rule(u, r, a)?;
    let found = if constant == Rational::ONE { found } else { mul(rational(constant), found) };
    Some((found, Step::Table("power")))
}
