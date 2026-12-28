//! A corner or an upright tangent inside a box (docs/design/confidence.md §5, "V1 at a
//! domain's edge"): |u| and ∛u have no derivative where u is 0, so halving a box that holds
//! such a point never ends when the root is there (`x·ln x = ∛(2x − 2)` at 1). But a
//! function continuous on a box, whose derivative has one sign everywhere it has a value, and
//! has one everywhere but at finitely many points, rises (or falls) all the way: between two
//! of those points it does by the mean value theorem, and continuity joins the pieces.
//! Finitely many is by u being a polynomial; every other part must be smooth on the box.

use crate::cas::canon::Canon;
use crate::cas::certify::form::degree_bound;
use crate::cas::enclose::{self, Inside};
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Expr, Func, Func2, children};

/// Whether `f`, which has a value all over `x` (and the derivative `slope` where it has
/// one), goes one way on it: `rising` or falling where its signs at the ends say which.
pub(super) fn one_way(
    (f, slope): (&Expr, &Expr),
    var: &str,
    x: &Interval,
    rising: Option<bool>,
    p: Precision,
) -> bool {
    if !smooth_but_at_points(f, var, x, p) {
        return false;
    }
    let slope = signs_written(slope);
    // max(s, 0) is never 0 only where s > 0 throughout; min(s, 0) likewise for s < 0
    let halves: &[Func2] = match rising {
        Some(true) => &[Func2::Max],
        Some(false) => &[Func2::Min],
        None => &[Func2::Max, Func2::Min],
    };
    halves.iter().any(|&half| {
        let part = Expr::Call2(half, Box::new(slope.clone()), Box::new(Expr::int(0)));
        enclose::zeros_inside(&part, p, var, x) == Ok(Inside::NonZero)
    })
}

/// Whether `e` is continuous on `x` and differentiable at all but finitely many points.
fn smooth_but_at_points(e: &Expr, var: &str, x: &Interval, p: Precision) -> bool {
    let range = |u: &Expr| enclose::over(u, p, var, x).ok();
    let all = || children(e).into_iter().all(|c| smooth_but_at_points(c, var, x, p));
    match e {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
        Expr::Neg(_) | Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div, ..) => all(),
        // a power that isn't a whole one needs its base kept off 0
        Expr::Bin(BinOp::Pow, a, b) => {
            let whole = Canon::of(b)
                .and_then(|c| c.exact_number())
                .is_some_and(|q| q.to_integer().is_some() && q.signum() >= 0);
            all() && (whole || range(a).and_then(|v| v.sign()).is_some())
        }
        Expr::Call(f, u) => match f {
            Func::Abs | Func::Cbrt => {
                polynomial(u, var) || (all() && range(u).and_then(|v| v.sign()).is_some())
            }
            Func::Sqrt => all() && range(u).and_then(|v| v.sign()).is_some(),
            Func::Ln
            | Func::Log
            | Func::Exp
            | Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Cot
            | Func::Sec
            | Func::Csc
            | Func::Atan
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Asinh => all(),
            // at ±1 their slope has no value: a u that stays there would leave a stretch unread
            Func::Asin | Func::Acos => {
                polynomial(u, var) || (all() && range(u).is_some_and(|v| within_one(&v)))
            }
            Func::Acot
            | Func::Asec
            | Func::Acsc
            | Func::Acosh
            | Func::Atanh
            | Func::Sech
            | Func::Csch
            | Func::Coth
            | Func::Asech
            | Func::Acsch
            | Func::Acoth
            | Func::Floor
            | Func::Ceil
            | Func::Sign
            | Func::Gamma
            | Func::Lgamma
            | Func::Digamma
            | Func::Factorial
            | Func::Erf
            | Func::Erfc => false,
        },
        Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    }
}

/// Whether `u` is a polynomial as written: smooth, and 0 only at finitely many points or
/// everywhere (where the slope then has no value at all, and `one_way` says no).
fn polynomial(u: &Expr, var: &str) -> bool {
    degree_bound(u, var).is_some()
}

/// Whether `v` is strictly between −1 and 1.
fn within_one(v: &Interval) -> bool {
    *v.lo() > -&Rational::ONE && *v.hi() < Rational::ONE
}

/// The derivative of |u| written u/|u| (`with_sign`), as sign u again: between −1 and 1
/// to the intervals, where the quotient is anything across u = 0.
fn signs_written(e: &Expr) -> Expr {
    if let Expr::Bin(BinOp::Div, a, b) = e
        && let Expr::Call(Func::Abs, u) = &**b
        && u == a
    {
        return Expr::call(Func::Sign, signs_written(a));
    }
    let parts: Vec<Expr> = children(e).into_iter().map(signs_written).collect();
    if parts.is_empty() { e.clone() } else { e.with_children(parts) }
}
