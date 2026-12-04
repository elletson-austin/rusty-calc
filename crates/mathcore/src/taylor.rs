//! Taylor polynomials (Step 7b, docs/design/analysis.md): `taylor(f, x, a, n)`, written out
//! while parsing like `hessdet`, so the compiler and `diff` never see it.
//!
//! ```text
//! taylor(f, x, a, n)  →  Σₖ f⁽ᵏ⁾(a)/k! · (x − a)ᵏ,  k = 0..n
//! taylor(e^x, x, 1, 2)    e + e*(x - 1) + e/2*(x - 1)^2
//! ```
//!
//! Each derivative is `diff` of the one before, each coefficient is simplified, and terms
//! with a coefficient of 0 drop out. The sum is built as a tree, not simplified as a whole,
//! so it keeps the textbook form in powers of (x − a); `expand(taylor(…))` gives powers of x.

use crate::cas::calculus::{diff, substitute};
use crate::cas::simplify::simplify;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, free_vars};
use crate::numeric::compile::compile;

/// The highest order `taylor` takes: past it `diff`'s results grow too large to be worth
/// writing out (measured in a debug build, docs/design/analysis.md "7b as built").
pub const MAX_TAYLOR_ORDER: i64 = 20;

const USAGE: &str =
    "taylor() is written taylor(f, x, a, n): f's Taylor polynomial in x around a, up to order n";

/// `taylor(f, x, a, n)`'s arguments, read: the polynomial in powers of (x − a).
///
/// `x` is the variable, `a` the point (any expression without x) and `n` a whole number
/// from 0 to `MAX_TAYLOR_ORDER`. Fails where `diff` does, and where f or one of its first
/// n derivatives isn't a finite number at a (`taylor(sqrt(x), x, 0, 1)`).
pub(crate) fn taylor_call(args: &[Expr]) -> Result<Expr> {
    let [f, Expr::Var(x), a, n] = args else { return Err(MathError::new(USAGE)) };
    let order = whole_order(n)?;
    if free_vars(a).contains(x) {
        return Err(MathError::new(format!(
            "taylor's point can't use {x}, the variable: {a} has to be a number"
        )));
    }
    taylor(f, x, a, order)
}

/// n as a count: a whole number in 0..=MAX_TAYLOR_ORDER.
fn whole_order(n: &Expr) -> Result<usize> {
    let whole =
        if let Expr::Num(number) = n { number.exact_integer().and_then(|i| i.to_i64()) } else { None };
    match whole {
        Some(k) if (0..=MAX_TAYLOR_ORDER).contains(&k) => Ok(k as usize),
        Some(k) => {
            Err(MathError::new(format!("taylor's order has to be between 0 and {MAX_TAYLOR_ORDER}, not {k}")))
        }
        None => Err(MathError::new(format!("taylor's order has to be a whole number, not {n}"))),
    }
}

/// The Taylor polynomial of `f` in `x` around `a`, up to order `order` (at most
/// `MAX_TAYLOR_ORDER`): written in powers of `(x − a)`, exact where the CAS can make the
/// coefficients, zero terms dropped (`0` if all are).
pub fn taylor(f: &Expr, x: &str, a: &Expr, order: usize) -> Result<Expr> {
    if order as i64 > MAX_TAYLOR_ORDER {
        return Err(MathError::new(format!("taylor's order can't be more than {MAX_TAYLOR_ORDER}")));
    }
    let shift = shift(x, a);
    let mut derivative = f.clone();
    let mut factorial = 1i64;
    let mut result: Option<Expr> = None;
    for k in 0..=order {
        if k > 0 {
            derivative = diff(&derivative, x)
                .map_err(|e| MathError::new(format!("taylor: the derivative of order {k}: {}", e.message)))?;
            factorial *= k as i64; // 20! fits an i64
        }
        let at_a = substitute(&derivative, x, a)?;
        let coefficient = divided(at_a, factorial);
        check_finite(f, x, a, k, &coefficient)?;
        if matches!(&coefficient, Expr::Num(n) if n.is_int(0)) {
            continue;
        }
        result = Some(add_term(result, coefficient, &shift, k));
    }
    Ok(result.unwrap_or(Expr::int(0)))
}

/// `(x − a)`: `x` itself for a = 0, `x + |a|` for a negative number.
fn shift(x: &str, a: &Expr) -> Expr {
    let (negative, magnitude) = split_sign(a.clone());
    if matches!(&magnitude, Expr::Num(n) if n.is_int(0)) {
        Expr::var(x)
    } else if negative {
        Expr::bin(BinOp::Add, Expr::var(x), magnitude)
    } else {
        Expr::bin(BinOp::Sub, Expr::var(x), magnitude)
    }
}

/// `value / divisor`, simplified: the coefficient f⁽ᵏ⁾(a)/k!.
fn divided(value: Expr, divisor: i64) -> Expr {
    let quotient = if divisor == 1 { value } else { Expr::bin(BinOp::Div, value, Expr::int(divisor)) };
    simplify(&quotient).to_expr()
}

/// An error where a coefficient with no variables isn't a finite number: f or a derivative
/// isn't defined at a, so there is no Taylor polynomial there.
fn check_finite(f: &Expr, x: &str, a: &Expr, k: usize, coefficient: &Expr) -> Result<()> {
    if !free_vars(coefficient).is_empty() {
        return Ok(());
    }
    let Ok(compiled) = compile(coefficient, &[]) else { return Ok(()) };
    if compiled.eval(&[]).is_finite() {
        return Ok(());
    }
    let which = if k == 0 { "isn't defined".to_string() } else { format!("has no derivative of order {k}") };
    Err(MathError::new(format!("taylor: {f} {which} at {x} = {a}")))
}

/// `sum + coefficient·shiftᵏ`, the first term when there's no sum yet; a negative
/// coefficient subtracts, and a coefficient of 1 is just the power.
fn add_term(sum: Option<Expr>, coefficient: Expr, shift: &Expr, k: usize) -> Expr {
    let (negative, magnitude) = split_sign(coefficient);
    let power = if k == 0 {
        None
    } else if k == 1 {
        Some(shift.clone())
    } else {
        Some(Expr::bin(BinOp::Pow, shift.clone(), Expr::int(k as i64)))
    };
    let term = match power {
        None => magnitude,
        Some(power) if matches!(&magnitude, Expr::Num(n) if n.is_int(1)) => power,
        Some(power) => Expr::bin(BinOp::Mul, magnitude, power),
    };
    match (sum, negative) {
        (None, false) => term,
        (None, true) => Expr::negate(term),
        (Some(sum), false) => Expr::bin(BinOp::Add, sum, term),
        (Some(sum), true) => Expr::bin(BinOp::Sub, sum, term),
    }
}

/// Whether `e` is written as a negative (a negative number or `-…`), and what's left.
fn split_sign(e: Expr) -> (bool, Expr) {
    match e {
        Expr::Num(n) if n.is_negative() => (true, Expr::Num(-n)),
        Expr::Neg(inner) => (true, *inner),
        other => (false, other),
    }
}
