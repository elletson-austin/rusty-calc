//! A power u^k = t undone (C4d), and the cube roots in ℂ it lists (docs/design/cas/c4-solving.md,
//! "listed for k = 3, as built").

use std::cmp::Ordering;

use super::{Needs, add, compare, div, exact, fold, mul, number, plus_or_minus, sign, sub};
use crate::cas::simplify::simplify;
use crate::cas::solve_complex::roots_of_a_number;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, children, free_vars};

/// The largest power of a number that isn't real whose roots are all listed.
const MAX_LISTED: u32 = 8;

/// u^k = t undone: k < 0 is (1/u)^|k| (t ≠ 0); an even k gives ±t^(1/k), an odd one the
/// real root, t^(1/k) or −(−t)^(1/k) by t's sign (both, each under its sign, when that
/// isn't known).
pub(super) fn power(k: i64, t: Expr, needs: &mut Needs) -> Vec<(Expr, Vec<Condition>)> {
    let t = if k < 0 {
        needs.need(Condition::NonZero(t.clone()));
        fold(div(Expr::int(1), t))
    } else {
        t
    };
    let k = k.unsigned_abs();
    // x³ = i: no root is real, and all k are listed
    if let Some(k) = u32::try_from(k).ok().filter(|k| (3..=MAX_LISTED).contains(k))
        && let Some(roots) = roots_of_a_number(&t, k)
    {
        needs.not_real = true;
        needs.complex.extend(roots.into_iter().map(|r| (r, Vec::new())));
        return Vec::new();
    }
    // k roots in ℂ, and below only the real ones (the pair for k = 3 is added below): unless t
    // is 0 (all of them are)
    needs.unlisted_non_real |= k >= 4 && sign(&t) != Some(Ordering::Equal);
    let root = |t: Expr| {
        if k == 1 {
            t
        } else if k == 2 {
            Expr::call(Func::Sqrt, t)
        } else if let Some(one_root) = root_of_a_root(&t, k) {
            one_root
        } else {
            Expr::bin(BinOp::Pow, t, number(Rational::new(1, i128::from(k)).expect("k ≥ 1")))
        }
    };
    if k.is_multiple_of(2) {
        let r = root(t.clone());
        return plus_or_minus(t, r, needs, true);
    }
    let unplaced = k == 3 && with_i_and_a_letter(&t);
    let negative_root = |t: Expr| Expr::negate(root(fold(Expr::negate(t))));
    let order = sign(&t);
    let real = match order {
        Some(Ordering::Less) => vec![(negative_root(t), Vec::new())],
        Some(Ordering::Equal | Ordering::Greater) => vec![(root(t), Vec::new())],
        None if k == 1 => vec![(t, Vec::new())],
        None => vec![
            (negative_root(t.clone()), vec![compare(t.clone(), Rel::Less, Expr::int(0))]),
            (root(t.clone()), vec![compare(t, Rel::GreaterEq, Expr::int(0))]),
        ],
    };
    // x³ = a·i: the real roots above are right (t ≥ 0 and t < 0 say when t is real), but
    // where the others lie hangs on the argument of a number with a letter in it, which
    // no condition of ours says: r·(−1 ± √3·i)/2 under `{a·i < 0}` is under nothing for
    // a real a, and would read as all of them
    needs.unlisted_non_real |= unplaced;
    if k == 3 && !unplaced && order != Some(Ordering::Equal) {
        // r·(−1 ± √3·i)/2 for the real root r, each under the conditions of its r; with
        // r < 0 the one with + comes first (it has the smaller imaginary part)
        let sqrt_3_i = mul(Expr::call(Func::Sqrt, Expr::int(3)), Expr::Const(Constant::I));
        let minus_first = order != Some(Ordering::Less);
        for (r, own) in &real {
            for first in [true, false] {
                let minus = first == minus_first;
                let top = if minus {
                    sub(Expr::int(-1), sqrt_3_i.clone())
                } else {
                    add(Expr::int(-1), sqrt_3_i.clone())
                };
                needs.complex.push((div(mul(r.clone(), top), Expr::int(2)), own.clone()));
            }
        }
    }
    real
}

/// (q^(1/m))^(1/k) as q^(1/(m·k)), for a number q > 0: `(x^3)^3 = 24` has 24^(1/9), not a root
/// of a root (simplified it is longer, 2^(1/3)·3^(1/9), so it isn't put in for this one).
fn root_of_a_root(t: &Expr, k: u64) -> Option<Expr> {
    let Expr::Bin(BinOp::Pow, q, r) = t else { return None };
    let r = exact(r)?.checked_mul(&Rational::new(1, i128::from(k))?)?;
    (exact(q)?.signum() > 0).then(|| Expr::bin(BinOp::Pow, (**q).clone(), number(r)))
}

/// Whether `t`, simplified (i² is −1), still has both i and a parameter.
fn with_i_and_a_letter(t: &Expr) -> bool {
    let t = simplify(t).expr;
    let mut stack = vec![&t];
    while let Some(e) = stack.pop() {
        if matches!(e, Expr::Const(Constant::I)) {
            return !free_vars(&t).is_empty();
        }
        stack.extend(children(e));
    }
    false
}
