//! ∫ c·e^(−at² + bt + d) by erf, for a definite integral to ±inf only: there's no
//! elementary antiderivative (the indefinite integral still says so), but erf's limits make
//! the value one of a textbook's: ∫₀^∞ e^(−t²) = √π/2.

use super::{add, depends_on, div, mul, poly_in, rational, sqrt_of, var};
use crate::cas::canon::expand;
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Constant, Expr, Func};

/// F = c·√π/(2√a) · e^(d + b²/(4a)) · erf(√a·(t − b/(2a))) for f = c·e^(−at² + bt + d),
/// a > 0, exact coefficients and c without t; `None` for any other f.
pub(super) fn gaussian(f: &Expr, t: &str) -> Option<Expr> {
    let (c, exponent) = split(&simplify(f).expr, t)?;
    let p = poly_in(&expand(&exponent?).ok()?, t)?;
    let [d, b, leading] = p.coeffs() else { return None };
    if leading.signum() >= 0 {
        return None;
    }
    let a = -leading;
    let shift = b.checked_div(&Rational::integer(2).checked_mul(&a)?)?;
    let top = d.checked_add(&b.checked_mul(&shift)?.checked_div(&Rational::integer(2))?)?;
    let root = sqrt_of(a);
    let pi = Expr::call(Func::Sqrt, Expr::Const(Constant::Pi));
    let height = Expr::bin(BinOp::Pow, Expr::Const(Constant::E), rational(top));
    let inside = mul(root.clone(), add(var(t), rational(-&shift)));
    let scale = div(mul(mul(c, height), pi), mul(Expr::int(2), root));
    Some(simplify(&mul(scale, Expr::call(Func::Erf, inside))).to_expr())
}

/// `f` as (c, u) for c·e^u: c without t, u `None` where there's no exponential of t.
fn split(f: &Expr, t: &str) -> Option<(Expr, Option<Expr>)> {
    if !depends_on(f, t) {
        return Some((f.clone(), None));
    }
    let e = |base: &Expr| *base == Expr::Const(Constant::E);
    match f {
        Expr::Call(Func::Exp, u) => Some((Expr::int(1), Some((**u).clone()))),
        Expr::Bin(BinOp::Pow, base, u) if e(base) => Some((Expr::int(1), Some((**u).clone()))),
        Expr::Neg(a) => split(a, t).map(|(c, u)| (Expr::negate(c), u)),
        Expr::Bin(BinOp::Mul, a, b) => {
            let ((c, u), (d, v)) = (split(a, t)?, split(b, t)?);
            let u = match (u, v) {
                (Some(u), Some(v)) => Some(add(u, v)),
                (u, v) => u.or(v),
            };
            Some((mul(c, d), u))
        }
        // over a constant, or over an exponential
        Expr::Bin(BinOp::Div, a, b) => {
            let ((c, u), (d, v)) = (split(a, t)?, split(b, t)?);
            let u = match (u, v) {
                (Some(u), Some(v)) => Some(Expr::bin(BinOp::Sub, u, v)),
                (u, v) => u.or_else(|| v.map(Expr::negate)),
            };
            Some((div(c, d), u))
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}
