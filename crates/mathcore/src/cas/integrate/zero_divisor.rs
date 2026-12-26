//! The integrand that divides by zero: bad input, not an integral with no answer.

use crate::cas::calculus::expand_calculus;
use crate::cas::canon::Canon;
use crate::cas::simplify::simplify;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, children};
use crate::lang::number::Number;

/// The most divisors of an integrand, as written, that are simplified to see if they are 0.
const MAX_DIVISORS: usize = 32;

/// An error when a divisor in `f` is exactly 0 once simplified: x/0, x/(ln 3 + ln(1/3)).
pub(crate) fn not_divided_by_zero(f: &Expr) -> Result<()> {
    // a `diff` with no variable is for the integrator to refuse, or for the numeric integral
    let Ok(written) = expand_calculus(f) else { return Ok(()) };
    let mut divisors = Vec::new();
    collect(&written, &mut divisors);
    if divisors.is_empty() {
        return Ok(()); // nothing divides, so simplifying can't find a 0 to divide by
    }
    let zero = |e: &Expr| matches!(e, Expr::Num(n) if n.is_int(0));
    // as written (0/(x − x) simplifies to 0), then what simplifying the whole brings out
    let found = divisors.into_iter().any(|d| zero(&simplify(d).expr)) || {
        let mut left = Vec::new();
        let simplified = simplify(&written).expr;
        collect(&simplified, &mut left);
        left.into_iter().any(zero)
    };
    if found { Err(MathError::new("the integrand divides by zero")) } else { Ok(()) }
}

/// What `e` divides by: the denominators, and the bases of negative powers.
fn collect<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if out.len() >= MAX_DIVISORS {
        return;
    }
    if let Expr::Bin(op, a, b) = e {
        match op {
            BinOp::Div => out.push(b),
            BinOp::Pow => {
                if Canon::of(b).and_then(|c| c.exact_number()).is_some_and(|q| q.signum() < 0) {
                    out.push(a);
                }
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul => {}
        }
    }
    if matches!(e, Expr::Num(Number::Exact(_)) | Expr::Var(_)) {
        return;
    }
    for child in children(e) {
        collect(child, out);
    }
}
