//! A coefficient whose parts are past f64's range, as the compiler reads it.

use crate::lang::expr::{BinOp, Expr};
use crate::lang::number::Number;

/// c·u / (d·v) with c and d exact, as Canon writes a coefficient (`n*y^18/d`), when c or
/// d alone is past f64's range: (c/d)·u / v, the quotient worked out exactly first, so it
/// isn't ∞/∞. `None` otherwise, to round each number as written.
pub(super) fn coefficient_over(op: BinOp, a: &Expr, b: &Expr) -> Option<(Expr, Expr)> {
    if op != BinOp::Div {
        return None;
    }
    let (Number::Exact(c), Number::Exact(d)) = (leading_number(a)?, leading_number(b)?) else {
        return None;
    };
    if c.to_f64().is_finite() && d.to_f64().is_finite() {
        return None;
    }
    let quotient = Number::Exact(c.checked_div(d)?);
    Some((with_leading_number(a, quotient), with_leading_number(b, Number::int(1))))
}

/// The number a product starts with: e itself, or the leftmost factor of a · b · ….
fn leading_number(e: &Expr) -> Option<&Number> {
    match e {
        Expr::Num(n) => Some(n),
        Expr::Bin(BinOp::Mul, a, _) => leading_number(a),
        Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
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

/// e with `leading_number(e)` replaced by n.
fn with_leading_number(e: &Expr, n: Number) -> Expr {
    match e {
        Expr::Bin(BinOp::Mul, a, b) => Expr::bin(BinOp::Mul, with_leading_number(a, n), (**b).clone()),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Expr::Num(n),
    }
}
