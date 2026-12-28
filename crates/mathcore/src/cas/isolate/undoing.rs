//! Which operations are undone, and how each is read off the tree (C4d).

use super::{MAX_POWER, compare, exact, occurrences, sub};
use crate::cas::simplify::decided;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel};

/// One operation undone, applied to the other side t.
#[derive(Debug, Clone)]
pub(super) enum Undo {
    /// u + c = t: u = t − c.
    Minus(Expr),
    /// u − c = t: u = t + c.
    Plus(Expr),
    /// c − u = t: u = c − t.
    From(Expr),
    /// −u = t.
    Negate,
    /// u·c = t: u = t/c, where c ≠ 0.
    Over(Expr),
    /// u/c = t: u = t·c (c ≠ 0 is the equation's domain).
    Times(Expr),
    /// c/u = t: u = c/t, where t ≠ 0 and c ≠ 0.
    Into(Expr),
    /// u^k = t, k whole and not 0.
    Power(i64),
    /// u^q = t, q exact and not whole (sqrt is q = 1/2): u ≥ 0, u = t^(1/q).
    Root(Rational),
    /// cbrt(u) = t: u = t³.
    Cube,
    /// c^u = t, c > 0 and c ≠ 1 (e^u when `None`): u = ln(t)/ln(c), where t > 0.
    Exponential(Option<Expr>),
    /// c^u = t, c an exact number below 0: (−2)^u has a real value only at a whole u.
    NegativeBase(Rational),
    /// ln(u) = t: u = e^t.
    Log,
    /// |u| = t: u = ±t, where t ≥ 0.
    Abs,
    /// A periodic function: families in n.
    Periodic(Wave),
    /// A function undone by one other, where t is in its range.
    Inverse(Inverse),
}

/// The periodic functions undone (sec and csc go through 1/t to cos and sin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wave {
    Sin,
    Cos,
    Tan,
    Cot,
}

/// The functions undone by an inverse: asin(u) = t is u = sin(t), sinh(u) = t is
/// u = asinh(t), cosh(u) = t is u = ±acosh(t).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Inverse {
    Asin,
    Acos,
    Atan,
    Acot,
    Asec,
    Acsc,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
}

/// The operation at the top of `node` as undos (sec(u) = t is 1/cos(u) = t, two), and the
/// part with x in it; `None` when it can't be undone. A guard on the way goes to `guards`.
pub(super) fn undoing<'a>(
    node: &'a Expr,
    x: &str,
    guards: &mut Vec<Condition>,
) -> Option<(Vec<Undo>, &'a Expr)> {
    Some(match node {
        Expr::Neg(u) => (vec![Undo::Negate], u),
        Expr::Bin(op, a, b) => {
            let left = occurrences(a, x) > 0;
            let (inside, other) = if left { (&**a, (**b).clone()) } else { (&**b, (**a).clone()) };
            let undo = match op {
                BinOp::Add => Undo::Minus(other),
                BinOp::Sub if left => Undo::Plus(other),
                BinOp::Sub => Undo::From(other),
                BinOp::Mul => Undo::Over(other),
                BinOp::Div if left => Undo::Times(other),
                BinOp::Div => Undo::Into(other),
                BinOp::Pow if left => {
                    let q = exact(&other)?;
                    match q.to_integer().map(|k| k.to_i64()) {
                        Some(Some(k)) if k != 0 && k.abs() <= MAX_POWER => Undo::Power(k),
                        Some(_) => return None,
                        None => Undo::Root(q),
                    }
                }
                BinOp::Pow if other == Expr::Const(Constant::E) => Undo::Exponential(None),
                BinOp::Pow if exact(&other).is_some_and(|c| c.signum() < 0) => {
                    Undo::NegativeBase(exact(&other)?)
                }
                BinOp::Pow => {
                    // a base known not to be positive, or to be 1, can't be undone
                    let fails = |c: Condition| decided(&c) == Some(false);
                    if fails(compare(other.clone(), Rel::Greater, Expr::int(0)))
                        || fails(Condition::NonZero(sub(other.clone(), Expr::int(1))))
                    {
                        return None;
                    }
                    Undo::Exponential(Some(other))
                }
            };
            (vec![undo], inside)
        }
        Expr::Call(f, u) => (call_undos(*f)?, u),
        Expr::Guarded(value, conditions) => {
            guards.extend(conditions.iter().cloned());
            (Vec::new(), value)
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. } => return None,
    })
}

/// How a call is undone, if it can be.
pub(super) fn call_undos(f: Func) -> Option<Vec<Undo>> {
    let inverse = |i: Inverse| vec![Undo::Inverse(i)];
    Some(match f {
        Func::Sqrt => vec![Undo::Root(Rational::new(1, 2).expect("2 isn't 0"))],
        Func::Cbrt => vec![Undo::Cube],
        Func::Exp => vec![Undo::Exponential(None)],
        Func::Ln | Func::Log => vec![Undo::Log],
        Func::Abs => vec![Undo::Abs],
        Func::Sin => vec![Undo::Periodic(Wave::Sin)],
        Func::Cos => vec![Undo::Periodic(Wave::Cos)],
        Func::Tan => vec![Undo::Periodic(Wave::Tan)],
        Func::Cot => vec![Undo::Periodic(Wave::Cot)],
        // sec(u) = t is cos(u) = 1/t
        Func::Sec => vec![Undo::Into(Expr::int(1)), Undo::Periodic(Wave::Cos)],
        Func::Csc => vec![Undo::Into(Expr::int(1)), Undo::Periodic(Wave::Sin)],
        Func::Asin => inverse(Inverse::Asin),
        Func::Acos => inverse(Inverse::Acos),
        Func::Atan => inverse(Inverse::Atan),
        Func::Acot => inverse(Inverse::Acot),
        Func::Asec => inverse(Inverse::Asec),
        Func::Acsc => inverse(Inverse::Acsc),
        Func::Sinh => inverse(Inverse::Sinh),
        Func::Cosh => inverse(Inverse::Cosh),
        Func::Tanh => inverse(Inverse::Tanh),
        Func::Asinh => inverse(Inverse::Asinh),
        Func::Acosh => inverse(Inverse::Acosh),
        Func::Atanh => inverse(Inverse::Atanh),
        Func::Sech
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
        | Func::Erfc => return None,
    })
}
