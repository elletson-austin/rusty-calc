//! The roots of a linear or quadratic factor with rational coefficients (C4a, C4b), written
//! as a textbook does (docs/design/cas/c4-solving.md).

use crate::cas::poly::Poly;
use crate::cas::solve::Listed;
use crate::exact::{Integer, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, Func};
use crate::lang::number::Number;

/// A root r + s·√m, or r + s·√m·i when `imaginary` (C4b): rational r and s, whole m ≥ 1
/// with no square factor (m = 1 and s = 0 for a rational root).
pub(crate) struct Root {
    pub(crate) r: Rational,
    pub(crate) s: Rational,
    pub(crate) m: Rational,
    pub(crate) imaginary: bool,
}

impl Root {
    fn rational(r: Rational) -> Root {
        Root { r, s: Rational::ZERO, m: Rational::ONE, imaginary: false }
    }

    /// As a textbook writes it: `3`, `-sqrt(2)`, `sqrt(2)/2`, `(3 - sqrt(5))/2`,
    /// `1 + 2*sqrt(3)` (one fraction bar over whole numbers); and the same with i after the
    /// radical (C4b): `-i`, `2*i`, `sqrt(2)*i/2`, `(-1 + sqrt(3)*i)/2`. Canon would print
    /// `-sqrt(5)/2 + 1.5`, so this is built as it reads, not simplified. `None` on overflow.
    pub(crate) fn to_expr(&self) -> Option<Expr> {
        let number = |q: Rational| Expr::Num(Number::Exact(q));
        // √m, √m·i or i, left to right
        let mut unit: Vec<Expr> = Vec::new();
        if self.m != Rational::ONE {
            unit.push(Expr::call(Func::Sqrt, number(self.m.clone())));
        }
        if self.imaginary {
            unit.push(Expr::Const(Constant::I));
        }
        let times = |factors: Vec<Expr>| factors.into_iter().reduce(|a, b| Expr::bin(BinOp::Mul, a, b));
        if self.s.is_zero() {
            return Some(number(self.r.clone()));
        }
        // (p ± q·√m)/d with whole p, q > 0, d > 0; ±q·√m/d when p is 0
        let d = Rational::from(self.r.denom().checked_lcm(self.s.denom())?);
        let p = self.r.checked_mul(&d)?;
        let q = self.s.checked_mul(&d)?;
        let negative = q.signum() < 0;
        let size = if negative { -&q } else { q.clone() };
        let mut factors = if size == Rational::ONE { vec![] } else { vec![number(size)] };
        factors.extend(unit);
        if p.is_zero() && negative {
            // the sign on the first factor: -2*sqrt(2), -sqrt(2)*i, not -(2*sqrt(2))
            factors[0] = match &factors[0] {
                Expr::Num(n) => Expr::Num(-n.clone()),
                first => Expr::negate(first.clone()),
            };
        }
        let radical = times(factors)?;
        let top = if p.is_zero() {
            radical
        } else {
            Expr::bin(if negative { BinOp::Sub } else { BinOp::Add }, number(p), radical)
        };
        Some(if d == Rational::ONE { top } else { Expr::bin(BinOp::Div, top, number(d)) })
    }

    /// The root with the other sign.
    pub(crate) fn negated(&self) -> Root {
        Root { r: -&self.r, s: -&self.s, m: self.m.clone(), imaginary: self.imaginary }
    }

    pub(crate) fn listed(&self) -> Option<Listed> {
        let (key, value) = (self.approximately(), self.to_expr()?);
        Some(Listed { key, imaginary: self.imaginary, value, conditions: None })
    }

    /// The real and imaginary parts, only to put roots in order for printing: f64 is close
    /// enough there (the CAS never evaluates to decide anything).
    fn approximately(&self) -> (f64, f64) {
        let radical = self.s.to_f64() * self.m.to_f64().sqrt();
        if self.imaginary { (self.r.to_f64(), radical) } else { (self.r.to_f64() + radical, 0.0) }
    }
}

/// The root of c₀ + c₁x.
pub(crate) fn linear_root(f: &Poly) -> Option<Root> {
    let c = f.coeffs();
    Some(Root::rational((-&c[0]).checked_div(&c[1])?))
}

/// The roots of c₀ + c₁x + c₂x² (primitive: whole coefficients, c₂ > 0), smaller first, by
/// x = (−c₁ ± √D)/(2c₂), D = c₁² − 4c₂c₀; when D < 0, √D = √(−D)·i and the two roots are
/// non-real, the one below the real axis first (C4b). `None` on overflow. f is
/// square-free, so D ≠ 0 and its two roots differ.
pub(crate) fn quadratic_roots(f: &Poly) -> Option<Vec<Root>> {
    let c = f.coeffs();
    let two_a = c[2].checked_add(&c[2])?;
    let four_ac = Rational::integer(4).checked_mul(&c[2])?.checked_mul(&c[0])?;
    let d = c[1].checked_mul(&c[1])?.checked_sub(&four_ac)?;
    let r = (-&c[1]).checked_div(&two_a)?;
    if d.is_zero() {
        return Some(vec![Root::rational(r)]); // never from a square-free factor
    }
    let imaginary = d.signum() < 0;
    let d = if imaginary { -&d } else { d };
    // |D| is whole (the coefficients are), and √|D| = k√m
    let (k, m) = d.to_integer()?.square_part()?;
    let s = Rational::from(k).checked_div(&two_a)?;
    if m == Integer::ONE && !imaginary {
        // rational roots: `factor` splits these off first, unless its search stopped early
        return Some(vec![Root::rational(r.checked_sub(&s)?), Root::rational(r.checked_add(&s)?)]);
    }
    let m = Rational::from(m);
    Some(vec![Root { r: r.clone(), s: -&s, m: m.clone(), imaginary }, Root { r, s, m, imaginary }])
}
