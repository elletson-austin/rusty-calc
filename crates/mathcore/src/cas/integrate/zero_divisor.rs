//! The integrand with no value at any point: it divides by zero, or a part of it that's the
//! same everywhere has no real value (ln(cos 4) + x). Bad input, not an integral with no
//! answer.

use std::cmp::Ordering;

use super::pieces::at_a_pole;
use crate::cas::calculus::expand_calculus;
use crate::cas::canon::Canon;
use crate::cas::enclose;
use crate::cas::simplify::simplify;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Func, children, free_vars};
use crate::lang::number::Number;

/// The most divisors of an integrand, as written, that are simplified to see if they are 0.
const MAX_DIVISORS: usize = 32;

/// The most constant parts of an integrand that are read for a value.
const MAX_CONSTANTS: usize = 32;

/// An error when a divisor in `f` is exactly 0 once simplified (x/0, x/(ln 3 + ln(1/3))),
/// or a constant part of it is proven to have no real value (ln(−1), asin 2). An undecided
/// one is left in.
pub(crate) fn not_divided_by_zero(f: &Expr) -> Result<()> {
    // a `diff` with no variable is for the integrator to refuse, or for the numeric integral
    let Ok(written) = expand_calculus(f) else { return Ok(()) };
    real_everywhere(&written)?;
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

/// An error for a constant part of `e` with no real value, as written. Each largest constant
/// part is read once (an inner one with no value leaves it none), and the smallest one at
/// fault is named.
fn real_everywhere(e: &Expr) -> Result<()> {
    let mut parts = Vec::new();
    constants(e, &mut parts);
    let Some(at_fault) = parts.into_iter().find_map(fault) else { return Ok(()) };
    Err(MathError::new(format!("the integrand has no real value: {at_fault} has none")))
}

/// The smallest part of a constant `e` proven to have no real value. What holds other
/// expressions under conditions or binds a variable isn't looked into.
fn fault(e: &Expr) -> Option<&Expr> {
    let inner = match e {
        Expr::Neg(_) | Expr::Bin(..) | Expr::Call(..) | Expr::Call2(..) => {
            children(e).into_iter().find_map(fault)
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    };
    inner.or_else(|| (enclose::has_no_value(e) || outside_its_domain(e)).then_some(e))
}

/// Whether a function's argument, once simplified, is shown to be outside its domain: what
/// the intervals don't tell, where the argument is exactly at its edge (ln(sin(1)^2 +
/// cos(1)^2 - 1)) or they don't enclose the function (atanh, acosh), and tan, sec, cot or csc
/// at a pole. An undecided one isn't.
fn outside_its_domain(e: &Expr) -> bool {
    let Expr::Call(f, u) = e else { return false };
    if enclose::series(u) > enclose::MAX_SERIES {
        return false;
    }
    // the sign of u − edge
    let against = |edge: i64| {
        let d = simplify(&Expr::bin(BinOp::Sub, (**u).clone(), Expr::int(edge))).expr;
        if matches!(&d, Expr::Num(n) if n.is_int(0)) {
            return Some(Ordering::Equal);
        }
        Canon::of(&d).and_then(|c| c.exact_sign()).or_else(|| enclose::sign(&d))
    };
    match f {
        Func::Ln | Func::Log => against(0).is_some_and(Ordering::is_le),
        Func::Sqrt => against(0) == Some(Ordering::Less),
        Func::Atanh => against(1).is_some_and(Ordering::is_ge) || against(-1).is_some_and(Ordering::is_le),
        Func::Acosh => against(1) == Some(Ordering::Less),
        Func::Tan | Func::Sec | Func::Cot | Func::Csc => at_a_pole(e),
        Func::Sin
        | Func::Cos
        | Func::Asin
        | Func::Acos
        | Func::Atan
        | Func::Exp
        | Func::Abs
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Cbrt
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Acot
        | Func::Asinh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => false,
    }
}

/// The largest parts of `e` with no variable that have a call or a power in them (nothing
/// else fails for some arguments), and whether `e` is one or may be in one. A piecewise's
/// branches, a sum's terms and what's inside another binder aren't parts of `e` everywhere,
/// so they aren't looked at.
fn constants<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    match e {
        Expr::Piecewise { .. }
        | Expr::Sum { .. }
        | Expr::Integrate { .. }
        | Expr::Diff(..)
        | Expr::RootSum { .. } => {}
        Expr::Guarded(value, _) => constants(value, out),
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => {}
        Expr::Neg(_) | Expr::Bin(..) | Expr::Call(..) | Expr::Call2(..) => {
            if free_vars(e).is_empty() {
                if out.len() < MAX_CONSTANTS && may_have_none(e) {
                    out.push(e);
                }
                return;
            }
            for child in children(e) {
                constants(child, out);
            }
        }
    }
}

/// Whether something in `e` only has a value for some arguments.
fn may_have_none(e: &Expr) -> bool {
    let partial = match e {
        Expr::Call(f, _) => matches!(
            f,
            Func::Ln
                | Func::Log
                | Func::Sqrt
                | Func::Asin
                | Func::Acos
                | Func::Atanh
                | Func::Acosh
                | Func::Tan
                | Func::Sec
                | Func::Cot
                | Func::Csc
        ),
        Expr::Bin(op, ..) => *op == BinOp::Pow,
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    };
    partial || children(e).into_iter().any(may_have_none)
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
