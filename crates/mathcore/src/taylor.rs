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
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::poly::Poly;
use crate::cas::simplify::simplify;
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Var, free_vars};
use crate::lang::number::Number;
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
    if free_vars(a).contains(x.as_str()) {
        return Err(MathError::new(format!(
            "taylor's point can't use {x}, the variable: {a} has to be a number"
        )));
    }
    taylor(f, x.as_str(), a, order)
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
    Var::new(x)?;
    if order as i64 > MAX_TAYLOR_ORDER {
        return Err(MathError::new(format!("taylor's order can't be more than {MAX_TAYLOR_ORDER}")));
    }
    let shift = shift(x, a);
    if let Some(coefficients) = series_coefficients(f, x, a, order)? {
        let mut result: Option<Expr> = None;
        for (k, c) in coefficients.into_iter().enumerate() {
            if !matches!(&c, Expr::Num(n) if n.is_int(0)) {
                result = Some(add_term(result, c, &shift, k));
            }
        }
        return Ok(result.unwrap_or(Expr::int(0)));
    }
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

/// The longest numerator or denominator the series path takes (a longer one goes the
/// derivative way, which refuses it if it's too big).
const MAX_SERIES_DEGREE: usize = 200;

/// The exact coefficients c₀..c_order of f's Taylor polynomial when f (or its derivative, so
/// `atan(x)` and `ln(x + 1)` too) is a fraction of polynomials in `x` with exact
/// coefficients and a rational point `a`; `None` when it isn't, and the derivative way takes
/// over. Power-series division, not `diff`: the quotient rule squares the denominator each
/// time, so `1/(1 + x²)` was out of reach past order 7 (docs/design/analysis.md, 7b).
fn series_coefficients(f: &Expr, x: &str, a: &Expr, order: usize) -> Result<Option<Vec<Expr>>> {
    let Some(point) = rational_point(a) else { return Ok(None) };
    if let Some(c) = series_of_fraction(f, x, &point, order) {
        return Ok(Some(c.into_iter().map(|q| Expr::Num(Number::Exact(q))).collect()));
    }
    // f' a fraction: c_k = f'⁽ᵏ⁻¹⁾(a)/(k − 1)!/k, and c₀ = f(a) from the usual way
    if order == 0 {
        return Ok(None);
    }
    let Ok(slope) = diff(f, x) else { return Ok(None) };
    let Some(rest) = series_of_fraction(&slope, x, &point, order - 1) else { return Ok(None) };
    // f(a) may not be a fraction (atan(1) = pi/4): then it's written as the usual way does
    let at_a = divided(substitute(f, x, a)?, 1);
    check_finite(f, x, a, 0, &at_a)?;
    let mut coefficients = Vec::with_capacity(order + 1);
    coefficients.push(at_a);
    for (k, d) in rest.iter().enumerate() {
        let divisor = Rational::integer(k as i128 + 1);
        let Some(c) = d.checked_div(&divisor) else { return Ok(None) };
        coefficients.push(Expr::Num(Number::Exact(c)));
    }
    Ok(Some(coefficients))
}

/// `a` as an exact fraction, if it's a number (negative ones included).
fn rational_point(a: &Expr) -> Option<Rational> {
    let (negative, magnitude) = split_sign(a.clone());
    let Expr::Num(Number::Exact(q)) = magnitude else { return None };
    Some(if negative { -q } else { q })
}

/// The first `order + 1` coefficients of f's power series around `a`, for f = p/q with
/// exact coefficients and q(a) ≠ 0. Shift to a (p(y + a), q(y + a)), then divide:
/// c_k = (p_k − Σ_{j=1..k} q_j c_{k−j}) / q₀.
fn series_of_fraction(f: &Expr, x: &str, a: &Rational, order: usize) -> Option<Vec<Rational>> {
    let canon = Canon::of(f)?;
    let var = Canon::of(&Expr::var(x))?;
    let (top, bottom) = over_one_denominator(&canon)?;
    let (p, q) = (Poly::of(&top, &var)?, Poly::of(&bottom, &var)?);
    if p.degree().unwrap_or(0) > MAX_SERIES_DEGREE || q.degree().unwrap_or(0) > MAX_SERIES_DEGREE {
        return None;
    }
    let (p, q) = (shifted(&p, a)?, shifted(&q, a)?);
    let (p, q) = (p.coeffs(), q.coeffs());
    let q0 = q.first().filter(|q0| !q0.is_zero())?;
    let mut series: Vec<Rational> = Vec::with_capacity(order + 1);
    for k in 0..=order {
        let mut c = p.get(k).cloned().unwrap_or(Rational::ZERO);
        for j in 1..=k.min(q.len() - 1) {
            c = c.checked_sub(&q[j].checked_mul(&series[k - j])?)?;
        }
        series.push(c.checked_div(q0)?);
    }
    Some(series)
}

/// p(y + a) as a polynomial in y, by Horner's rule.
fn shifted(p: &Poly, a: &Rational) -> Option<Poly> {
    let step = Poly::new(vec![a.clone(), Rational::ONE])?;
    let mut result = Poly::zero();
    for c in p.coeffs().iter().rev() {
        result = result.checked_mul(&step)?.checked_add(&Poly::constant(c.clone()))?;
    }
    Some(result)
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
    // an exact fraction p/q in front of a power is written p·power/q, `x^2/2`: as a factor
    // an exact ½ would print as the decimal 0.5, beside `1/6*x^3`
    let term = match (power, magnitude) {
        (Some(power), Expr::Num(Number::Exact(q))) if !q.is_integer() => {
            let whole =
                |i: &Integer| Rational::of(i.clone(), Integer::ONE).map(|r| Expr::Num(Number::Exact(r)));
            if let (Some(top), Some(bottom)) = (whole(q.numer()), whole(q.denom())) {
                let numerator = if matches!(&top, Expr::Num(n) if n.is_int(1)) {
                    power
                } else {
                    Expr::bin(BinOp::Mul, top, power)
                };
                Expr::bin(BinOp::Div, numerator, bottom)
            } else {
                plain_term(Some(power), Expr::Num(Number::Exact(q)))
            }
        }
        (power, magnitude) => plain_term(power, magnitude),
    };
    add_to_sum(sum, term, negative)
}

/// `coefficient·power`, the bare power for a coefficient of 1.
fn plain_term(power: Option<Expr>, magnitude: Expr) -> Expr {
    match power {
        None => magnitude,
        Some(power) if matches!(&magnitude, Expr::Num(n) if n.is_int(1)) => power,
        Some(power) => Expr::bin(BinOp::Mul, magnitude, power),
    }
}

fn add_to_sum(sum: Option<Expr>, term: Expr, negative: bool) -> Expr {
    match (sum, negative) {
        (None, false) => term,
        (None, true) => Expr::negate(term),
        (Some(sum), false) => Expr::bin(BinOp::Add, sum, term),
        (Some(sum), true) => Expr::bin(BinOp::Sub, sum, term),
    }
}

/// Whether `e` is written as a negative, and what's left. The sign of a product or quotient
/// sits on its first factor (`-sin(1)/2` is `Div(Neg(sin(1)), 2)`), so that is looked at
/// too: a term whose sign is hidden there would print as `+ -sin(1)/2*…` instead of `- …`.
/// (The printer must keep `a + -b` as written: it prints what parses back to the same tree.)
fn split_sign(e: Expr) -> (bool, Expr) {
    match e {
        Expr::Num(n) if n.is_negative() => (true, Expr::Num(-n)),
        Expr::Neg(inner) => (true, *inner),
        Expr::Bin(op @ (BinOp::Mul | BinOp::Div), left, right) => {
            let (negative, magnitude) = split_sign(*left);
            if !negative {
                return (false, Expr::Bin(op, Box::new(magnitude), right));
            }
            // a factor that was just the sign (`-1*y`) leaves the other side alone
            if op == BinOp::Mul && matches!(&magnitude, Expr::Num(n) if n.is_int(1)) {
                return (true, *right);
            }
            (true, Expr::Bin(op, Box::new(magnitude), right))
        }
        other => (false, other),
    }
}
