//! A tower's description (I3d, docs/design/cas/i3-risch.md, "I3d decided", decision 4): what
//! symbol each level of a `Tower` adds, and its derivative. A `Tower` is only a number;
//! this says what its symbols stand for, so it's passed to what needs to know: the
//! derivation D = d/dx, and writing a number back as an `Expr`.
//!
//! ```text
//! level 1   t₁ = x            Dt₁ = 1                 (always: the tower is over ℚ(x))
//! level 2   t₂ = ln x         Dt₂ = 1/x               a log:   Dt = Du/u
//! level 3   t₃ = e^(x²)       Dt₃ = 2x·t₃             an exp:  Dt = Du·t
//! level 4   t₄ = atan(t₂)     Dt₄ = (1/x)/(1 + t₂²)   an atan: Dt = Du/(1 + u²)
//! ```
//!
//! Each u is a number of the levels below. Bronstein, *Symbolic Integration I*, §3.4 and
//! §5.1: every symbol here is a *monomial* (Dt is a polynomial in t over the field below):
//! a log's and an atan's Dt are in the field below, so they're *primitive*; an exp's Dt/t
//! is, so it's *hyperexponential*. That each one is new over the levels below (transcendental:
//! no polynomial relation with them) is for whoever adds it to check (the structure theorems,
//! `structure.rs`); this type only keeps what it's given.

use crate::cas::poly::Poly;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};

/// The most symbols a tower may have above x (i3-risch.md, "Wired into `integrate`": a
/// bound on the work, past which the answer is "undecided").
pub const MAX_TOWER: usize = 8;

/// The largest `Field::size` a derivative may have (terms times their sizes, level by
/// level); past it, `None`, and the integrand is past the bounds. Derivatives grow with the
/// chain rule: eight nested exps of fractions, 1/(e^(1/(… + 1)) + x), triple it per level
/// (3, 9, …, 2 187 at the seventh) and the eighth didn't finish in minutes (I3d's stress
/// test); at 1 000 the slowest tall tower took 5 s in a debug build, at 300 under 1 s.
/// Ordinary integrands stay under 50.
pub const MAX_SIZE: usize = 300;

/// Whether a polynomial in some level's symbol is past `MAX_SIZE`.
fn too_big(p: &Poly<Tower>) -> bool {
    p.coeffs().len().saturating_mul(p.size()) > MAX_SIZE
}

/// What a level's symbol t is, in terms of a number u of the levels below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Monomial {
    /// t = x, the variable of integration: level 1, and only there.
    X,
    /// t = ln u, written `ln(u)`, or `ln(abs(u))` when `abs`: the same derivative Du/u, and
    /// the same symbol (they differ by a constant where both are defined).
    Log { arg: Tower, abs: bool },
    /// t = e^u.
    Exp(Tower),
    /// t = atan u.
    Atan(Tower),
}

impl Monomial {
    /// The number of the levels below that it's made from (none for x).
    pub fn arg(&self) -> Option<&Tower> {
        match self {
            Monomial::X => None,
            Monomial::Log { arg, .. } | Monomial::Exp(arg) | Monomial::Atan(arg) => Some(arg),
        }
    }
}

/// A level: its symbol, and Dt as a polynomial in t (a constant but for an exp).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Level {
    monomial: Monomial,
    dt: Poly<Tower>,
}

/// The levels of a tower over ℚ(x): `levels[k - 1]` is level k, and level 1 is x.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Levels {
    /// The variable's name, what level 1 is written as.
    x: String,
    levels: Vec<Level>,
}

impl Levels {
    /// The tower ℚ(x): one level, x.
    pub fn new(x: &str) -> Levels {
        let dt = Poly::constant(Tower::Number(Rational::ONE));
        Levels { x: x.to_string(), levels: vec![Level { monomial: Monomial::X, dt }] }
    }

    pub fn x(&self) -> &str {
        &self.x
    }

    /// The highest level (1 for ℚ(x)).
    pub fn top(&self) -> usize {
        self.levels.len()
    }

    /// Level k's symbol, for k from 1 to `top`.
    pub fn monomial(&self, k: usize) -> &Monomial {
        &self.levels[k - 1].monomial
    }

    /// Adds a level on top for `monomial` (not x), and returns its number. `None` past
    /// `MAX_TOWER`, or when its derivative is past a bound.
    pub fn push(&mut self, monomial: Monomial) -> Option<usize> {
        let arg = monomial.arg().expect("only level 1 is x");
        assert!(arg.level() <= self.top(), "a symbol is made from the levels below it");
        if self.top() > MAX_TOWER {
            return None;
        }
        let du = self.derivative(arg)?;
        let one = Tower::Number(Rational::ONE);
        let dt = match &monomial {
            Monomial::X => unreachable!("only level 1 is x"),
            Monomial::Log { arg, .. } => Poly::constant(du.checked_div(arg)?),
            Monomial::Exp(_) => Poly::new(vec![one.zero(), du])?,
            Monomial::Atan(arg) => Poly::constant(du.checked_div(&one.checked_add(&arg.checked_mul(arg)?)?)?),
        };
        self.levels.push(Level { monomial, dt });
        Some(self.top())
    }

    /// Dt for level k's symbol: Dx = 1, D ln u = Du/u, D e^u = Du·e^u, D atan u = Du/(1 + u²).
    pub fn dt(&self, k: usize) -> Option<Tower> {
        Tower::poly(k, self.levels[k - 1].dt.clone())
    }

    /// η, Dt's coefficient of t for level k's symbol: Du for t = e^u (Dt = Du·t, so η =
    /// Dt/t), 0 for the rest (their Dt has no t). Where D(tⁿ)/tⁿ = n·η comes from: what the
    /// exp case's logs and Laurent polynomials need (I3f).
    pub fn rate(&self, k: usize) -> Tower {
        let dt = &self.levels[k - 1].dt;
        dt.coeffs().get(1).cloned().unwrap_or(Tower::Number(Rational::ZERO))
    }

    /// D = d/dx of a number of this tower (Bronstein §3.4): a constant's is 0, and a
    /// fraction's follows the quotient rule, with `derivative_poly` for its numerator and
    /// denominator. `None` past a bound, `MAX_SIZE` among them.
    pub fn derivative(&self, f: &Tower) -> Option<Tower> {
        let k = f.level();
        if k == 0 {
            return Some(f.zero());
        }
        let (num, den) = f.parts(k);
        let (dnum, dden) = (self.derivative_poly(k, &num)?, self.derivative_poly(k, &den)?);
        if too_big(&dnum) || too_big(&dden) {
            return None;
        }
        let top = dnum.checked_mul(&den)?.checked_sub(&num.checked_mul(&dden)?)?;
        Tower::of(k, top, den.checked_mul(&den)?).filter(|d| d.size() <= MAX_SIZE)
    }

    /// D of a polynomial p = Σ cᵢtⁱ in level k's symbol t, its coefficients from below
    /// (Bronstein §3.4, the monomial case): Σ D(cᵢ)tⁱ + (dp/dt)·Dt, a polynomial again,
    /// since Dt is one.
    pub fn derivative_poly(&self, k: usize, p: &Poly<Tower>) -> Option<Poly<Tower>> {
        let coeffs = p.coeffs().iter().map(|c| self.derivative(c)).collect::<Option<Vec<_>>>()?;
        let by_t = p.derivative()?.checked_mul(&self.levels[k - 1].dt)?;
        Poly::new(coeffs)?.checked_add(&by_t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    fn add(a: &Tower, b: &Tower) -> Tower {
        a.checked_add(b).unwrap()
    }

    fn mul(a: &Tower, b: &Tower) -> Tower {
        a.checked_mul(b).unwrap()
    }

    fn div(a: &Tower, b: &Tower) -> Tower {
        a.checked_div(b).unwrap()
    }

    #[test]
    fn derivatives_in_a_tower_of_ln_exp_and_atan() {
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        // t₂ = ln x, t₃ = e^(x²), t₄ = atan(t₂)
        let ln = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let x2 = mul(&x, &x);
        let exp = levels.push(Monomial::Exp(x2.clone())).unwrap();
        let (t2, t3) = (Tower::symbol(ln), Tower::symbol(exp));
        let atan = levels.push(Monomial::Atan(t2.clone())).unwrap();
        let t4 = Tower::symbol(atan);
        let d = |f: &Tower| levels.derivative(f).unwrap();
        assert_eq!(d(&q(7)), q(0));
        assert_eq!(d(&x2), x.times(2).unwrap());
        assert_eq!(d(&t2), div(&q(1), &x));
        assert_eq!(d(&t3), mul(&x.times(2).unwrap(), &t3));
        assert_eq!(d(&t4), div(&div(&q(1), &x), &add(&q(1), &mul(&t2, &t2))));
        // (x·ln x − x)′ = ln x
        assert_eq!(d(&mul(&x, &t2).checked_sub(&x).unwrap()), t2.clone());
        // (e^(x²)/x)′ = 2e^(x²) − e^(x²)/x²
        let expected = t3.times(2).unwrap().checked_sub(&div(&t3, &x2)).unwrap();
        assert_eq!(d(&div(&t3, &x)), expected);
        // (1/ln x)′ = −1/(x ln² x)
        assert_eq!(d(&div(&q(1), &t2)), div(&q(-1), &mul(&x, &mul(&t2, &t2))));
        // the product rule across levels: (t₂·t₄)′ = t₂′t₄ + t₂t₄′
        assert_eq!(d(&mul(&t2, &t4)), add(&mul(&d(&t2), &t4), &mul(&t2, &d(&t4))));
    }

    #[test]
    fn a_tower_has_at_most_max_tower_symbols_above_x() {
        let mut levels = Levels::new("x");
        let mut arg = Tower::symbol(1);
        for k in 0..MAX_TOWER {
            let level = levels.push(Monomial::Log { arg: arg.clone(), abs: false }).unwrap();
            assert_eq!(level, k + 2);
            arg = Tower::symbol(level);
        }
        assert_eq!(levels.push(Monomial::Exp(arg)), None);
    }
}
