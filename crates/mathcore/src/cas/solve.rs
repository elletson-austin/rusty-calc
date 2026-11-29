//! Solving (C4, docs/design/cas/c4-solving.md): exact roots of one equation in one unknown.
//! C4a, polynomials over ℝ:
//!
//! ```text
//! x^2 = 2           x² − 2 = 0                     x = -sqrt(2) or x = sqrt(2)
//! x^3 - 2x = 0      x·(x² − 2)                     factor first: 0, ±√2
//! 1/x = 2           (1 − 2x)/x: the top is 0       x = 1/2, and x ≠ 0 holds there
//! x^2/x = 0         x, but x ≠ 0                   no solutions
//! ```
//!
//! Everything goes to one side, Canon puts it over one denominator, and the top is factored
//! over the rationals (`Poly::factor`): each linear factor gives a rational root, each
//! quadratic one two roots by the formula, with the square part of √D taken out (√8 = 2√2).
//! A factor of higher degree is reported unsolved. Each root must lie in the domain of
//! the equation as written (every denominator ≠ 0, every guard): a condition that fails
//! there drops the root; one that can't be decided stays on it in braces.
//!
//! Never numeric (the CAS's rule): approximate numbers are refused, for Step 7c's numeric
//! roots to take later inside the same `solve` (decision 1).

use std::fmt;

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, domain, simplify};
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, Func, free_vars};
use crate::lang::number::Number;

/// What `solve` found: the exact real roots, or that every value solves, plus what it
/// couldn't solve and how many roots aren't real.
#[derive(Debug, Clone, PartialEq)]
pub struct Solutions {
    pub unknown: String,
    /// Exact, no two the same, smallest first. A root carries in braces the conditions of
    /// the equation's domain that couldn't be decided there.
    pub roots: Vec<Expr>,
    /// `Some(conditions)` when every value of the unknown where they hold solves (0 = 0,
    /// x/x = 1 with x ≠ 0); then `roots` is empty.
    pub everything: Option<Vec<Condition>>,
    /// Factors (each `= 0`) with no exact method yet: degree 3 and up without a rational root.
    pub unsolved: Vec<Expr>,
    /// How many roots aren't real (the quadratic factors with D < 0): C4b gives them.
    pub non_real: usize,
}

/// The roots of lhs = rhs in `x`, which must be the only variable. Exact: see the module.
pub fn solve_equation(lhs: &Expr, rhs: &Expr, x: &str) -> Result<Solutions> {
    let difference = Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone());
    let others: Vec<String> = free_vars(&difference).into_iter().filter(|v| v != x).collect();
    if !others.is_empty() {
        return Err(MathError::new(format!(
            "solve works in one unknown, {x}: {} would be a parameter",
            others.join(", ")
        )));
    }
    let too_big = || MathError::new("solve: the numbers got too big");
    let conditions = domain(&difference).ok_or_else(too_big)?;
    let canon = Canon::of(&difference).ok_or_else(too_big)?;
    let (top, _) = over_one_denominator(&canon).ok_or_else(too_big)?;
    if top.term_views().iter().any(|(n, _)| !n.is_exact()) {
        return Err(MathError::new("solve needs exact numbers (numeric roots are for later)"));
    }
    let unknown = Canon::of(&Expr::var(x)).expect("a variable has a canonical form");
    let Some(p) = Poly::of(&top, &unknown) else {
        let shown = simplify(&difference).expr;
        return Err(MathError::new(format!("solve can't solve {shown} = 0 exactly yet")));
    };
    let mut solutions = Solutions {
        unknown: x.to_string(),
        roots: Vec::new(),
        everything: None,
        unsolved: Vec::new(),
        non_real: 0,
    };
    if p.is_zero() {
        solutions.everything = Some(conditions);
        return Ok(solutions);
    }
    let factors = p.factor().ok_or_else(too_big)?;
    let mut roots: Vec<Root> = Vec::new();
    for (f, _) in &factors.factors {
        match f.degree() {
            Some(1) => roots.push(linear_root(f).ok_or_else(too_big)?),
            Some(2) => match quadratic_roots(f).ok_or_else(too_big)? {
                Some(pair) => roots.extend(pair),
                None => solutions.non_real += 2,
            },
            _ => {
                let shown = f.to_canon(&unknown).and_then(|c| c.to_expr()).ok_or_else(too_big)?;
                solutions.unsolved.push(shown);
            }
        }
    }
    roots.sort_by(|a, b| a.approximately().total_cmp(&b.approximately()));
    for root in roots {
        let value = root.to_expr().ok_or_else(too_big)?;
        if let Some(kept) = still_open(&conditions, x, &value)? {
            solutions.roots.push(Expr::guarded(value, kept));
        }
    }
    Ok(solutions)
}

/// The conditions not known to hold at x = value; `None` when one is known to fail.
fn still_open(conditions: &[Condition], x: &str, value: &Expr) -> Result<Option<Vec<Condition>>> {
    let mut open = Vec::new();
    for condition in conditions {
        let exprs: Vec<Expr> =
            condition.exprs().into_iter().map(|e| substitute(e, x, value)).collect::<Result<_>>()?;
        let there = condition.rebuilt(exprs.into_iter());
        match decided(&there) {
            Some(true) => {}
            Some(false) => return Ok(None),
            None => open.push(there),
        }
    }
    Ok(Some(open))
}

/// A real root r + s·√m: rational r and s, whole m ≥ 1 with no square factor (m = 1 and
/// s = 0 for a rational root).
struct Root {
    r: Rational,
    s: Rational,
    m: Rational,
}

impl Root {
    fn rational(r: Rational) -> Root {
        Root { r, s: Rational::ZERO, m: Rational::ONE }
    }

    /// As a textbook writes it: `3`, `-sqrt(2)`, `sqrt(2)/2`, `(3 - sqrt(5))/2`,
    /// `1 + 2*sqrt(3)` (one fraction bar over whole numbers). Canon would print
    /// `-sqrt(5)/2 + 1.5`, so this is built as it reads, not simplified. `None` on overflow.
    fn to_expr(&self) -> Option<Expr> {
        let number = |q: Rational| Expr::Num(Number::Exact(q));
        let root = || Expr::call(Func::Sqrt, number(self.m.clone()));
        if self.s.is_zero() {
            return Some(number(self.r.clone()));
        }
        if self.r.is_zero() {
            return Some(simplify(&Expr::bin(BinOp::Mul, number(self.s.clone()), root())).expr);
        }
        // (p ± q·√m)/d with whole p, q > 0, d > 0
        let d = Rational::from(self.r.denom().checked_lcm(self.s.denom())?);
        let p = self.r.checked_mul(&d)?;
        let q = self.s.checked_mul(&d)?;
        let radical = if q.signum() < 0 { -&q } else { q.clone() };
        let radical =
            if radical == Rational::ONE { root() } else { Expr::bin(BinOp::Mul, number(radical), root()) };
        let op = if q.signum() < 0 { BinOp::Sub } else { BinOp::Add };
        let top = Expr::bin(op, number(p), radical);
        Some(if d == Rational::ONE { top } else { Expr::bin(BinOp::Div, top, number(d)) })
    }

    /// Only to put roots in order for printing: f64 is close enough there (the CAS never
    /// evaluates to decide anything).
    fn approximately(&self) -> f64 {
        self.r.to_f64() + self.s.to_f64() * self.m.to_f64().sqrt()
    }
}

/// The root of c₀ + c₁x.
fn linear_root(f: &Poly) -> Option<Root> {
    let c = f.coeffs();
    Some(Root::rational((-&c[0]).checked_div(&c[1])?))
}

/// The roots of c₀ + c₁x + c₂x² (primitive: whole coefficients, c₂ > 0), smaller first, by
/// x = (−c₁ ± √D)/(2c₂), D = c₁² − 4c₂c₀; `Some(None)` when D < 0 (no real root). `None` on
/// overflow. f is square-free, so D ≠ 0 and its two roots differ.
fn quadratic_roots(f: &Poly) -> Option<Option<Vec<Root>>> {
    let c = f.coeffs();
    let two_a = c[2].checked_add(&c[2])?;
    let four_ac = Rational::integer(4).checked_mul(&c[2])?.checked_mul(&c[0])?;
    let d = c[1].checked_mul(&c[1])?.checked_sub(&four_ac)?;
    let r = (-&c[1]).checked_div(&two_a)?;
    if d.signum() < 0 {
        return Some(None);
    }
    if d.is_zero() {
        return Some(Some(vec![Root::rational(r)])); // never from a square-free factor
    }
    // D is whole (the coefficients are), and √D = k√m
    let (k, m) = d.to_integer()?.square_part()?;
    let s = Rational::from(k).checked_div(&two_a)?;
    if m == Integer::ONE {
        // rational roots: `factor` splits these off first, unless its search stopped early
        return Some(Some(vec![Root::rational(r.checked_sub(&s)?), Root::rational(r.checked_add(&s)?)]));
    }
    let m = Rational::from(m);
    Some(Some(vec![Root { r: r.clone(), s: -&s, m: m.clone() }, Root { r, s, m }]))
}

/// The answer as it's printed: `x = -sqrt(2) or x = sqrt(2)`, `every x {x ≠ 0}`,
/// `no real solutions (2 non-real roots)`, `x = 1; not solved exactly: x^3 - x - 1 = 0`.
impl fmt::Display for Solutions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let x = &self.unknown;
        if let Some(conditions) = &self.everything {
            return write!(f, "every {}", Expr::guarded(Expr::var(x), conditions.clone()));
        }
        let roots: Vec<String> = self.roots.iter().map(|r| format!("{x} = {r}")).collect();
        let mut text = roots.join(" or ");
        if roots.is_empty() && self.unsolved.is_empty() {
            text =
                if self.non_real > 0 { "no real solutions".to_string() } else { "no solutions".to_string() };
        }
        if self.non_real > 0 {
            let and = if roots.is_empty() { "" } else { "and " };
            text.push_str(&format!(" ({and}{} non-real roots)", self.non_real));
        }
        if !self.unsolved.is_empty() {
            if !text.is_empty() {
                text.push_str("; ");
            }
            let factors: Vec<String> = self.unsolved.iter().map(|u| format!("{u} = 0")).collect();
            text.push_str(&format!("not solved exactly: {}", factors.join(", ")));
        }
        f.write_str(&text)
    }
}
