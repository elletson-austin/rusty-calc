//! Partial fractions (docs/design/cas/c2-polynomials.md, C2e): `apart(f)`, worked out while parsing like
//! `factor`.
//!
//! ```text
//! apart(1/(x^2 - 1))        1/(2*(x - 1)) - 1/(2*(x + 1))
//! apart(x^3/(x^2 - 1))      x + 1/(2*(x - 1)) + 1/(2*(x + 1))
//! apart(1/(x*(x^2 + 1)))    -x/(x^2 + 1) + 1/x
//! ```
//!
//! How, for f = p/q in one variable x with exact coefficients:
//!
//! 1. **Divide**: p = s·q + r, so f = s + r/q with deg r < deg q.
//! 2. **Factor q** (C2c) into linear and quadratic factors with their multiplicities. A
//!    factor of degree 3 or more that doesn't split over the rationals: a `MathError`.
//! 3. **One unknown per numerator coefficient**: a factor (x − a) to the power k gives
//!    A₁/(x − a) + ⋯ + Aₖ/(x − a)ᵏ, a quadratic Q gives (B₁x + C₁)/Q + ⋯; that's deg q
//!    unknowns. Multiplying through by q, r = Σ unknown · (its numerator · q/factorʲ), and
//!    matching the coefficient of each power of x gives a square linear system, solved
//!    exactly (`solve_linear`). One method for every case: the cover-up trick only does
//!    distinct linear factors.
//!
//! Bounded: deg q is at most `MAX_APART_DEGREE` (a system of that many unknowns).

use std::collections::BTreeSet;

use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::linear::solve_linear;
use crate::cas::poly::Poly;
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, MAX_DEPTH, Var, depth, free_vars};
use crate::lang::number::Number;

/// The highest degree of a denominator `apart` splits.
pub const MAX_APART_DEGREE: usize = 30;

/// `expr` split into partial fractions in `var` (given, or else the only variable `expr`
/// has). Other variables can't appear (they'd be parameters, which this doesn't handle).
/// What Canon cancelled reading `expr` stays as a condition (C2c′).
pub fn apart(expr: &Expr, var: Option<&str>) -> Result<Expr> {
    if let Some(name) = var {
        Var::new(name)?;
    }
    let var = the_variable(expr, var)?;
    let canon = Canon::of(expr).ok_or_else(|| MathError::new("apart: a number in it can't be worked out"))?;
    let x = Canon::of(&Expr::var(&var)).expect("a variable has a canonical form");
    let (top, bottom) = over_one_denominator(&canon)
        .ok_or_else(|| MathError::new("apart: too big to put over one denominator"))?;
    let inexact = [&top, &bottom].iter().any(|c| c.term_views().iter().any(|(n, _)| !n.is_exact()));
    if inexact {
        return Err(MathError::new("apart needs exact numbers"));
    }
    let not_a_fraction = || MathError::new(format!("apart needs a fraction of polynomials in {var}"));
    let (p, q) =
        (Poly::of(&top, &x).ok_or_else(not_a_fraction)?, Poly::of(&bottom, &x).ok_or_else(not_a_fraction)?);
    if q.degree().is_some_and(|d| d > MAX_APART_DEGREE) {
        return Err(MathError::new(format!("apart splits a denominator of degree up to {MAX_APART_DEGREE}")));
    }
    let parts = split(&p, &q, &x)?;
    let too_big = || MathError::new("apart: the numbers got too big");
    let too_long = || MathError::new(format!("apart gives too much to write out (deeper than {MAX_DEPTH})"));
    let result = Canon::sum(&parts).ok_or_else(too_big)?.to_expr().ok_or_else(too_long)?;
    let result = crate::cas::simplify::keeping_domain(expr, result);
    if depth(&result) > MAX_DEPTH {
        return Err(too_long());
    }
    Ok(result)
}

/// The variable to split in: `var` when given (then no other may appear), otherwise the
/// only one `expr` has.
fn the_variable(expr: &Expr, var: Option<&str>) -> Result<String> {
    let mut vars: BTreeSet<String> = free_vars(expr);
    match var {
        Some(v) => {
            vars.remove(v);
            if vars.is_empty() {
                Ok(v.to_string())
            } else {
                let others: Vec<String> = vars.into_iter().collect();
                Err(MathError::new(format!(
                    "apart works in one variable, {v}: {} would be a parameter",
                    others.join(", ")
                )))
            }
        }
        None => match vars.len() {
            1 => Ok(vars.pop_first().expect("one variable")),
            0 => Err(MathError::new("apart needs a variable: write apart(f, x)")),
            _ => {
                let names: Vec<String> = vars.into_iter().collect();
                Err(MathError::new(format!(
                    "apart needs a variable when f has variables {}: write apart(f, x)",
                    names.join(", ")
                )))
            }
        },
    }
}

/// One unknown numerator: its factor (primitive), the power j it's over, and whether it's
/// the x coefficient of a quadratic's numerator (else the constant).
struct Unknown<'a> {
    factor: &'a Poly,
    power: u32,
    x_part: bool,
}

/// The parts of p/q, as canonical forms in `x`: the polynomial part (if not 0), then a
/// numerator over each power of each factor of q.
fn split(p: &Poly, q: &Poly, x: &Canon) -> Result<Vec<Canon>> {
    let too_big = || MathError::new("apart: the numbers got too big");
    let in_x = |poly: &Poly| poly.to_canon(x).ok_or_else(too_big);
    let (s, r) = p.div_rem(q).ok_or_else(too_big)?;
    let mut parts = Vec::new();
    if !s.is_zero() {
        parts.push(in_x(&s)?);
    }
    if r.is_zero() {
        return Ok(parts);
    }
    let found = q.factor().ok_or_else(too_big)?;
    let mut unknowns = Vec::new();
    for (f, k) in &found.factors {
        let degree = f.degree().expect("a factor has degree at least 1");
        if degree >= 3 {
            let text = in_x(f)?.to_expr().map(|e| e.to_string()).unwrap_or_else(|| "a factor".to_string());
            return Err(MathError::new(format!("can't split: {text} doesn't factor here")));
        }
        for power in 1..=*k {
            if degree == 2 {
                unknowns.push(Unknown { factor: f, power, x_part: true });
            }
            unknowns.push(Unknown { factor: f, power, x_part: false });
        }
    }
    // column i: what unknown i multiplies once q is cleared, its numerator · q/factor^power
    let n = q.degree().expect("q isn't 0");
    let x_poly = Poly::new(vec![Rational::ZERO, Rational::ONE]).expect("degree 1");
    let mut columns = Vec::new();
    for u in &unknowns {
        let mut below = Poly::constant(Rational::ONE);
        for _ in 0..u.power {
            below = below.checked_mul(u.factor).ok_or_else(too_big)?;
        }
        let (rest, _) = q.div_rem(&below).ok_or_else(too_big)?;
        columns.push(if u.x_part { rest.checked_mul(&x_poly).ok_or_else(too_big)? } else { rest });
    }
    let at = |poly: &Poly, k: usize| poly.coeffs().get(k).cloned().unwrap_or(Rational::ZERO);
    let rows: Vec<Vec<Rational>> = (0..n).map(|k| columns.iter().map(|c| at(c, k)).collect()).collect();
    let rhs: Vec<Rational> = (0..n).map(|k| at(&r, k)).collect();
    let values = solve_linear(&rows, &rhs).ok_or_else(too_big)?;
    // each factor power's numerator: a constant, plus an x term for a quadratic
    let mut i = 0;
    while i < unknowns.len() {
        let u = &unknowns[i];
        let numerator = if u.x_part {
            i += 2;
            Poly::new(vec![values[i - 1].clone(), values[i - 2].clone()]).ok_or_else(too_big)?
        } else {
            i += 1;
            Poly::constant(values[i - 1].clone())
        };
        if numerator.is_zero() {
            continue;
        }
        let power = i64::from(u.power);
        let part = Canon::product(Number::int(1), &[(in_x(&numerator)?, 1), (in_x(u.factor)?, -power)]);
        parts.push(part.ok_or_else(too_big)?);
    }
    Ok(parts)
}
