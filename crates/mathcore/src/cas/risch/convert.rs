//! An integrand as a number of a tower over ℚ(x), and back (I3d, docs/design/cas/i3-risch.md,
//! "I3d decided"): what the Risch algorithm works on. Read bottom-up: each ln, exp or atan
//! met is either already in the tower (the structure theorems, `structure.rs`) or added
//! on top as a new level.
//!
//! ```text
//! x·e^(2x)/ln(x)   →   t₁ = x, t₂ = e^x, t₃ = ln x;   t₁·t₂²/t₃
//! e^x + e^(x/2)    →   t₂ = e^(x/2) (e^x is t₂², and read first: a restart);  t₂² + t₂
//! sinh(x)          →   t₂ = e^x;   (t₂ − 1/t₂)/2
//! ln(x²) + ln(x)   →   t₂ = ln(x²), read first;  ln x = t₂/2, so 3t₂/2
//! e^(ln(x) + x)    →   t₂ = ln x, t₃ = e^(t₂ + t₁): new (no e^x before it)
//! ```
//!
//! Only rational constants (decision 3), and only ln, exp, atan, the hyperbolic functions
//! and their inverses that are logs (decisions 1 and 2): anything else is `Undecided`, with
//! the reason, which the integrator's message gives.
//!
//! When an exp is a fractional power of one already there (e^(x/2) after e^x), the reading
//! starts over with that exp's argument divided (its symbol becomes e^(x/2), and e^x is its
//! square): at most `MAX_RESTARTS` times.

use std::collections::BTreeMap;
use std::fmt;

use crate::cas::integrate::{add, div, mul, power_of, rational};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::levels::{Levels, MAX_TOWER, Monomial};
use crate::cas::risch::structure::{Relation, relation};
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, Func, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::{CantTell, Reason};

/// How many times reading may start over with an exp's argument divided.
const MAX_RESTARTS: usize = 2 * MAX_TOWER;

/// The most an exp's argument may be divided by (e^(x/64)), and the highest power of
/// the denominators in one log relation (ln x = ln(x⁶⁴)/64).
const MAX_DIVISOR: i64 = 64;

/// Why an integrand is outside what the Risch algorithm decides (decision 3: then the
/// message says "may have none", and why).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undecided {
    /// sin, cos, tan and their reciprocals (decision 1: the tan case is out of scope).
    Trig(Func),
    /// A root or a fractional power (decision 2: algebraic integrands are out of scope).
    Root,
    /// asin and the like, whose derivatives have roots.
    InverseWithRoot(Func),
    /// A constant that isn't rational: π, e^2, ln(2) (decision 3).
    Constant(String),
    /// Another letter, a constant to the integral (decision 3: only rational constants).
    Letter(String),
    /// An approximate number (decision 7: a zero test on an f64 decides nothing).
    Approximate,
    /// A function none of the above, `abs`, `gamma`, `integrate`, …
    Function(String),
    /// The structure theorems found a relation this can't use, or couldn't decide one.
    Relation,
    /// A Risch differential equation whose degree bound needs a cancellation this doesn't decide
    /// (a leading coefficient that may be a logarithmic derivative, I3f2).
    Cancellation,
    /// Past a bound: the tower's height, a power, or the numbers.
    TooBig,
}

impl Undecided {
    /// Which of decision 4's reasons this is: past a bound, or a relation the structure
    /// theorem couldn't settle in its own tries (`cas/risch/structure.rs`'s
    /// `Relation::Undecided`: "the points were singular every time, or the numbers got past
    /// a bound" — a work limit, not a missing feature), is too costly; everything else is
    /// decidable but not built here (the tan case, algebraic integrands, constants that
    /// aren't rational, a cancellation not handled: i3-risch.md's decisions).
    #[must_use]
    pub fn reason(&self) -> Reason {
        match self {
            Undecided::TooBig | Undecided::Relation => Reason::TooCostly,
            Undecided::Trig(_)
            | Undecided::Root
            | Undecided::InverseWithRoot(_)
            | Undecided::Constant(_)
            | Undecided::Letter(_)
            | Undecided::Approximate
            | Undecided::Function(_)
            | Undecided::Cancellation => Reason::OutsideScope,
        }
    }

    /// As a can't-tell: the reason, and this clause as its detail.
    #[must_use]
    pub fn cant_tell(&self) -> CantTell {
        CantTell { reason: self.reason(), detail: self.to_string() }
    }
}

/// The reason, as a clause after "undecided because" in the integrator's message.
impl fmt::Display for Undecided {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Undecided::Trig(func) => {
                write!(f, "{} is a trig function, and those aren't decided yet", func.name())
            }
            Undecided::Root => write!(f, "roots aren't decided"),
            Undecided::InverseWithRoot(func) => {
                write!(f, "{}'s derivative has a root, and roots aren't decided", func.name())
            }
            Undecided::Constant(c) => {
                write!(f, "the constant {c} isn't rational, and only rational constants are decided")
            }
            Undecided::Letter(a) => {
                write!(f, "the letter {a} is a constant, and only rational constants are decided")
            }
            Undecided::Approximate => write!(f, "approximate numbers aren't decided, only exact ones"),
            Undecided::Function(name) => write!(f, "{name} isn't one of ln, exp and atan"),
            Undecided::Relation => write!(f, "a relation between its ln, exp and atan parts wasn't decided"),
            Undecided::Cancellation => {
                write!(
                    f,
                    "a Risch differential equation on the way has a case that isn't decided (a cancellation)"
                )
            }
            Undecided::TooBig => write!(f, "it's past the Risch algorithm's bounds"),
        }
    }
}

/// Why reading stopped.
enum Stop {
    Undecided(Undecided),
    /// An exp's argument was divided: read again from the start.
    Restart,
}

impl From<Undecided> for Stop {
    fn from(why: Undecided) -> Stop {
        Stop::Undecided(why)
    }
}

/// `f` as a number of a tower over ℚ(x), and the tower's levels; or why not.
pub fn to_tower(f: &Expr, x: &str) -> Result<(Levels, Tower), Undecided> {
    let mut divisors = BTreeMap::new();
    for _ in 0..=MAX_RESTARTS {
        let mut reader = Reader { levels: Levels::new(x), divisors, x };
        match reader.read(f) {
            Ok(t) => return Ok((reader.levels, t)),
            Err(Stop::Undecided(why)) => return Err(why),
            Err(Stop::Restart) => divisors = reader.divisors,
        }
    }
    Err(Undecided::TooBig)
}

/// A number of the tower `levels` as an expression in x (not simplified).
pub fn to_expr(levels: &Levels, t: &Tower) -> Expr {
    let k = t.level();
    if k == 0 {
        let Tower::Number(q) = t else { unreachable!("level 0 is a rational") };
        return rational(q.clone());
    }
    let (num, den) = t.parts(k);
    let top = poly_expr(levels, k, &num);
    if den.degree() == Some(0) { top } else { div(top, poly_expr(levels, k, &den)) }
}

/// Σ cᵢ·tⁱ, level k's symbol written out.
fn poly_expr(levels: &Levels, k: usize, p: &Poly<Tower>) -> Expr {
    let t = symbol_expr(levels, k);
    let mut terms = p.coeffs().iter().enumerate().filter(|(_, c)| !c.is_zero()).map(|(i, c)| {
        let power = power_of(t.clone(), i64::try_from(i).expect("a degree fits an i64"));
        match (i, c) {
            (0, _) => to_expr(levels, c),
            (_, Tower::Number(q)) if *q == Rational::ONE => power,
            _ => mul(to_expr(levels, c), power),
        }
    });
    let first = terms.next().unwrap_or_else(|| rational(Rational::ZERO));
    terms.fold(first, add)
}

/// Level k's symbol as an expression.
fn symbol_expr(levels: &Levels, k: usize) -> Expr {
    match levels.monomial(k) {
        Monomial::X => Expr::var(levels.x()),
        Monomial::Log { arg, abs: false } => Expr::call(Func::Ln, to_expr(levels, arg)),
        Monomial::Log { arg, abs: true } => Expr::call(Func::Ln, Expr::call(Func::Abs, to_expr(levels, arg))),
        Monomial::Exp(arg) => Expr::bin(BinOp::Pow, Expr::Const(Constant::E), to_expr(levels, arg)),
        Monomial::Atan(arg) => Expr::call(Func::Atan, to_expr(levels, arg)),
    }
}

/// Which levels a relation is asked over (`Reader::span`).
#[derive(Clone, Copy)]
enum Ask {
    /// For an exp or a log: logs and exps.
    ExpOrLog,
    /// For an atan: logs and atans.
    Atan,
}

/// Reading one expression into a tower that grows as it goes.
struct Reader<'a> {
    levels: Levels,
    /// What an exp's argument is divided by, by the level it gets: kept across restarts.
    divisors: BTreeMap<usize, i64>,
    x: &'a str,
}

/// A step's result, `TooBig` when past a bound (`?` turns it into a `Stop` here).
pub fn bounded<T>(value: Option<T>) -> Result<T, Undecided> {
    value.ok_or(Undecided::TooBig)
}

impl Reader<'_> {
    fn read(&mut self, e: &Expr) -> Result<Tower, Stop> {
        if !free_vars(e).contains(self.x) {
            return Ok(Tower::Number(constant(e)?));
        }
        match e {
            Expr::Num(_) | Expr::Const(_) => Ok(Tower::Number(constant(e)?)),
            Expr::Var(_) => Ok(Tower::symbol(1)),
            Expr::Neg(a) => Ok(self.read(a)?.negate()),
            Expr::Bin(BinOp::Pow, a, b) => self.power(a, b),
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.read(a)?, self.read(b)?);
                Ok(bounded(match op {
                    BinOp::Add => a.checked_add(&b),
                    BinOp::Sub => a.checked_sub(&b),
                    BinOp::Mul => a.checked_mul(&b),
                    BinOp::Div => a.checked_div(&b),
                    BinOp::Pow => unreachable!("matched above"),
                })?)
            }
            Expr::Call(func, u) => self.call(*func, u),
            Expr::Call2(func, ..) => Err(Undecided::Function(func.name().to_string()).into()),
            Expr::Diff(..) => Err(Undecided::Function("diff".to_string()).into()),
            Expr::Integrate { .. } => Err(Undecided::Function("integrate".to_string()).into()),
            Expr::RootSum { .. } => Err(Undecided::Function("rootsum".to_string()).into()),
            Expr::Sum { kind, .. } => Err(Undecided::Function(kind.name().to_string()).into()),
            Expr::Piecewise { .. } => Err(Undecided::Function("a piecewise function".to_string()).into()),
            Expr::Guarded(..) => Err(Undecided::Function("a condition in braces".to_string()).into()),
        }
    }

    /// a^b: e^b, a whole power, or e^(b·ln a) when b has x in it.
    fn power(&mut self, a: &Expr, b: &Expr) -> Result<Tower, Stop> {
        if *a == Expr::Const(Constant::E) {
            let b = self.read(b)?;
            return self.exp(b);
        }
        if !free_vars(b).contains(self.x) {
            let n = constant(b)?;
            let n = whole(&n).ok_or(Undecided::Root)?;
            let a = self.read(a)?;
            return Ok(bounded(a.power(n))?);
        }
        if !free_vars(a).contains(self.x) {
            // a constant base: e^(b·ln a), and ln a is a constant (decision 3)
            return match constant(a)? {
                base if base == Rational::ONE => Ok(Tower::Number(base)),
                _ => Err(Undecided::Constant(format!("ln({a})")).into()),
            };
        }
        let (a, b) = (self.read(a)?, self.read(b)?);
        let ln_a = self.log(a, false)?;
        let exponent = bounded(b.checked_mul(&ln_a))?;
        self.exp(exponent)
    }

    fn call(&mut self, func: Func, u: &Expr) -> Result<Tower, Stop> {
        let one = Tower::Number(Rational::ONE);
        let half = Tower::Number(Rational::new(1, 2).expect("1/2"));
        match func {
            Func::Exp => {
                let u = self.read(u)?;
                self.exp(u)
            }
            Func::Ln | Func::Log => match u {
                Expr::Call(Func::Abs, v) => {
                    let v = self.read(v)?;
                    self.log(v, true)
                }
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
                | Expr::Guarded(..) => {
                    let u = self.read(u)?;
                    self.log(u, false)
                }
            },
            Func::Atan => {
                let u = self.read(u)?;
                self.atan(u)
            }
            Func::Sinh => Ok(self.sinh_cosh(u)?.0),
            Func::Cosh => Ok(self.sinh_cosh(u)?.1),
            Func::Tanh => {
                let (sinh, cosh) = self.sinh_cosh(u)?;
                Ok(bounded(sinh.checked_div(&cosh))?)
            }
            Func::Sech => Ok(bounded(one.checked_div(&self.sinh_cosh(u)?.1))?),
            Func::Csch => Ok(bounded(one.checked_div(&self.sinh_cosh(u)?.0))?),
            Func::Coth => {
                let (sinh, cosh) = self.sinh_cosh(u)?;
                Ok(bounded(cosh.checked_div(&sinh))?)
            }
            Func::Atanh | Func::Acoth => {
                // atanh u = (ln(1 + u) − ln(1 − u))/2, for |u| < 1; acoth u = (ln|u + 1| −
                // ln|u − 1|)/2, for |u| > 1, where both signs occur
                let u = self.read(u)?;
                let (plus, minus) = (bounded(one.checked_add(&u))?, bounded(one.checked_sub(&u))?);
                let abs = func == Func::Acoth;
                let (a, b) = (self.log(plus, abs)?, self.log(minus, abs)?);
                Ok(bounded(a.checked_sub(&b).and_then(|d| d.checked_mul(&half)))?)
            }
            Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot => {
                Err(Undecided::Trig(func).into())
            }
            Func::Asin
            | Func::Acos
            | Func::Asec
            | Func::Acsc
            | Func::Asinh
            | Func::Acosh
            | Func::Asech
            | Func::Acsch => Err(Undecided::InverseWithRoot(func).into()),
            Func::Sqrt | Func::Cbrt => Err(Undecided::Root.into()),
            Func::Acot
            | Func::Abs
            | Func::Floor
            | Func::Ceil
            | Func::Sign
            | Func::Gamma
            | Func::Lgamma
            | Func::Digamma
            | Func::Factorial
            | Func::Erf
            | Func::Erfc => Err(Undecided::Function(func.name().to_string()).into()),
        }
    }

    /// (sinh u, cosh u) = ((e^u − e^(−u))/2, (e^u + e^(−u))/2), over the tower with e^u.
    fn sinh_cosh(&mut self, u: &Expr) -> Result<(Tower, Tower), Stop> {
        let u = self.read(u)?;
        let e = self.exp(u)?;
        let half = Tower::Number(Rational::new(1, 2).expect("1/2"));
        let inverse = bounded(e.one().checked_div(&e))?;
        let sinh = bounded(e.checked_sub(&inverse).and_then(|s| s.checked_mul(&half)))?;
        let cosh = bounded(e.checked_add(&inverse).and_then(|c| c.checked_mul(&half)))?;
        Ok((sinh, cosh))
    }

    /// The derivatives the structure theorems combine, one per level above x: Daᵢ/aᵢ for
    /// a log ln aᵢ, Dbⱼ for an exp e^(bⱼ), D atan cₖ for an atan; with their levels.
    ///
    /// Which levels count depends on what is asked (I3g). An exp or a log is a radical over
    /// the tower exactly when its derivative is a *rational* combination of logs' and exps'
    /// derivatives: an atan's derivative is (1/2i)·Dz/z for a z over ℂ, so r·D atan is
    /// never one for r ≠ 0, and e^(atan x) is a new monomial. An atan, asked about, is a
    /// combination of logs and atans only (an exp's argument b with Db = D atan c would
    /// repeat the atan's own derivative, and a span with repeats is singular).
    fn span(&self, ask: Ask) -> Result<(Vec<Tower>, Vec<usize>), Stop> {
        let (mut span, mut levels) = (Vec::new(), Vec::new());
        for k in 2..=self.levels.top() {
            let derivative = match (self.levels.monomial(k), ask) {
                (Monomial::Exp(arg), Ask::ExpOrLog) => bounded(self.levels.derivative(arg))?,
                (Monomial::Log { .. }, _) | (Monomial::Atan(_), Ask::Atan) => bounded(self.levels.dt(k))?,
                (Monomial::Exp(_), Ask::Atan) | (Monomial::Atan(_), Ask::ExpOrLog) => continue,
                (Monomial::X, _) => unreachable!("the span starts above x"),
            };
            span.push(derivative);
            levels.push(k);
        }
        Ok((span, levels))
    }

    /// The relation of f to the span, or `Relation` when it's undecided.
    fn relation(&self, f: &Tower, ask: Ask) -> Result<(Relation, Vec<usize>), Stop> {
        let (span, levels) = self.span(ask)?;
        match relation(f, &span, self.levels.top()) {
            Relation::Undecided => Err(Undecided::Relation.into()),
            found => Ok((found, levels)),
        }
    }

    /// A new level on top for `monomial`.
    fn push(&mut self, monomial: Monomial) -> Result<usize, Stop> {
        Ok(bounded(self.levels.push(monomial))?)
    }

    /// e^u (the structure theorem's second half).
    fn exp(&mut self, u: Tower) -> Result<Tower, Stop> {
        if let Tower::Number(c) = &u {
            return if c.is_zero() { Ok(u.one()) } else { Err(e_to(c).into()) };
        }
        let du = bounded(self.levels.derivative(&u))?;
        let (found, levels) = self.relation(&du, Ask::ExpOrLog)?;
        let Relation::Holds(r) = found else {
            // new: e^(u/d), when an earlier reading found e^u to be a power of it
            let level = self.levels.top() + 1;
            let d = self.divisors.get(&level).copied().unwrap_or(1);
            let arg = bounded(u.checked_div(&Tower::Number(Rational::integer(i128::from(d)))))?;
            let level = self.push(Monomial::Exp(arg))?;
            return Ok(bounded(Tower::symbol(level).power(d))?);
        };
        // u = Σ rᵢ·ln aᵢ + Σ rⱼ·bⱼ + c, so e^u = e^c·Π aᵢ^rᵢ·Π tⱼ^rⱼ
        let (mut value, mut c, mut restart) = (u.one(), u.clone(), false);
        for (k, r) in levels.into_iter().zip(r).filter(|(_, r)| !r.is_zero()) {
            let r_tower = Tower::Number(r.clone());
            match self.levels.monomial(k).clone() {
                Monomial::Log { arg, .. } => {
                    let n = whole(&r).ok_or(Undecided::Root)?; // e^(ln(x)/2) is √x
                    value = bounded(value.checked_mul(&bounded(arg.power(n))?))?;
                    c = bounded(c.checked_sub(&bounded(Tower::symbol(k).checked_mul(&r_tower))?))?;
                }
                Monomial::Exp(arg) => match whole(&r) {
                    Some(n) => {
                        value = bounded(value.checked_mul(&bounded(Tower::symbol(k).power(n))?))?;
                        c = bounded(c.checked_sub(&bounded(arg.checked_mul(&r_tower))?))?;
                    }
                    None => {
                        // e^u is a fractional power of level k's exp: divide its argument
                        let d = self.divisors.get(&k).copied().unwrap_or(1);
                        let q = r.denom().to_i64().ok_or(Undecided::TooBig)?;
                        let d = d.checked_mul(q).filter(|d| *d <= MAX_DIVISOR).ok_or(Undecided::TooBig)?;
                        self.divisors.insert(k, d);
                        restart = true;
                    }
                },
                Monomial::Atan(_) => unreachable!("an exp or a log is asked about without the atans"),
                Monomial::X => unreachable!("the span starts above x"),
            }
        }
        if restart {
            return Err(Stop::Restart);
        }
        match c {
            Tower::Number(c) if c.is_zero() => Ok(value),
            Tower::Number(c) => Err(e_to(&c).into()), // e^(x + 1) beside e^x
            Tower::Fraction(_) => Err(Undecided::Relation.into()),
        }
    }

    /// ln u, or ln|u| when `abs` (the structure theorem's first half).
    fn log(&mut self, u: Tower, abs: bool) -> Result<Tower, Stop> {
        if let Tower::Number(c) = &u {
            return if is_unit(c) {
                Ok(u.zero())
            } else {
                Err(Undecided::Constant(format!("ln({})", rational(c.clone()))).into())
            };
        }
        let f = bounded(self.levels.derivative(&u).and_then(|du| du.checked_div(&u)))?;
        let (found, levels) = self.relation(&f, Ask::ExpOrLog)?;
        let Relation::Holds(r) = found else {
            let level = self.push(Monomial::Log { arg: u, abs })?;
            return Ok(Tower::symbol(level));
        };
        // ln u = Σ rᵢ·tᵢ + Σ rⱼ·bⱼ + c, where u^q = e^(qc)·Π aᵢ^(q·rᵢ)·Π tⱼ^(q·rⱼ): with q the
        // r's common denominator, what's left after dividing those out is a constant, and
        // c = 0 exactly when it's ±1 (ln|−x| = ln|x|)
        let q = r.iter().try_fold(1i64, |q, r| {
            let d = r.denom().to_i64()?;
            q.checked_mul(d / gcd(q, d)).filter(|q| *q <= MAX_DIVISOR)
        });
        let q = q.ok_or(Undecided::TooBig)?;
        let (mut value, mut rest) = (u.zero(), bounded(u.power(q))?);
        for (k, r) in levels.into_iter().zip(r).filter(|(_, r)| !r.is_zero()) {
            let r_tower = Tower::Number(r.clone());
            let qr = whole(&bounded(Field::checked_mul(&r, &Rational::integer(i128::from(q))))?)
                .ok_or(Undecided::TooBig)?;
            let (term, factor) = match self.levels.monomial(k) {
                Monomial::Log { arg, .. } => (Tower::symbol(k), bounded(arg.power(qr))?),
                Monomial::Exp(arg) => (arg.clone(), bounded(Tower::symbol(k).power(qr))?),
                Monomial::Atan(_) => unreachable!("an exp or a log is asked about without the atans"),
                Monomial::X => unreachable!("the span starts above x"),
            };
            value = bounded(value.checked_add(&bounded(term.checked_mul(&r_tower))?))?;
            rest = bounded(rest.checked_div(&factor))?;
        }
        match rest {
            Tower::Number(k) if is_unit(&k) => Ok(value),
            Tower::Number(k) => {
                // ln|k|/q, named by ln of a number past 1 (ln(1/2) is −ln 2: the same
                // constant to decide), for the message
                let k = if k < Rational::ZERO { k.negate() } else { k };
                let k = if k < Rational::ONE { bounded(Rational::ONE.checked_div(&k))? } else { k };
                let ln = Expr::call(Func::Ln, rational(k));
                let ln = if q == 1 { ln } else { div(ln, Expr::int(q)) };
                Err(Undecided::Constant(ln.to_string()).into()) // ln(2x) beside ln x
            }
            Tower::Fraction(_) => Err(Undecided::Relation.into()),
        }
    }

    /// atan u. The structure theorem finds every relation; the ones used are atan u itself
    /// and atan(−u) = −atan u. Any other (atan(1/x) = π/2 − atan x for x > 0) has a constant
    /// like π in it, which only rational constants rule out.
    fn atan(&mut self, u: Tower) -> Result<Tower, Stop> {
        if let Tower::Number(c) = &u {
            return if c.is_zero() {
                Ok(u)
            } else {
                Err(Undecided::Constant(format!("atan({})", rational(c.clone()))).into())
            };
        }
        let du = bounded(self.levels.derivative(&u))?;
        let f = bounded(
            u.checked_mul(&u).and_then(|u2| u2.checked_add(&u.one())).and_then(|d| du.checked_div(&d)),
        )?;
        let (found, _) = self.relation(&f, Ask::Atan)?;
        if found == Relation::None {
            let level = self.push(Monomial::Atan(u))?;
            return Ok(Tower::symbol(level));
        }
        let minus = u.negate();
        for k in 2..=self.levels.top() {
            match self.levels.monomial(k) {
                Monomial::Atan(arg) if *arg == u => return Ok(Tower::symbol(k)),
                Monomial::Atan(arg) if *arg == minus => return Ok(Tower::symbol(k).negate()),
                Monomial::Atan(_) | Monomial::X | Monomial::Log { .. } | Monomial::Exp(_) => {}
            }
        }
        Err(Undecided::Relation.into())
    }
}

/// The rational value of an expression with no x in it; or why it isn't one.
fn constant(e: &Expr) -> Result<Rational, Undecided> {
    let unknown = || Undecided::Constant(e.to_string());
    match e {
        Expr::Num(Number::Exact(q)) => Ok(q.clone()),
        Expr::Num(Number::Approx(_)) => Err(Undecided::Approximate),
        Expr::Var(a) => Err(Undecided::Letter(a.as_str().to_string())),
        Expr::Neg(a) => Ok(constant(a)?.negate()),
        Expr::Bin(op, a, b) => {
            let (a, b) = (constant(a)?, constant(b)?);
            match op {
                BinOp::Add => Field::checked_add(&a, &b).ok_or(Undecided::TooBig),
                BinOp::Sub => Field::checked_sub(&a, &b).ok_or(Undecided::TooBig),
                BinOp::Mul => Field::checked_mul(&a, &b).ok_or(Undecided::TooBig),
                BinOp::Div => Field::checked_div(&a, &b).ok_or(Undecided::TooBig),
                BinOp::Pow => a.power(whole(&b).ok_or_else(unknown)?).ok_or(Undecided::TooBig),
            }
        }
        Expr::Const(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Err(unknown()),
    }
}

/// e^c for a rational c ≠ 0: a constant that isn't rational.
fn e_to(c: &Rational) -> Undecided {
    Undecided::Constant(Expr::bin(BinOp::Pow, Expr::Const(Constant::E), rational(c.clone())).to_string())
}

/// r as a whole number of at most `MAX_POLY_DEGREE` in size: a power a tower can take.
fn whole(r: &Rational) -> Option<i64> {
    let n = r.to_integer()?.to_i64()?;
    (n.unsigned_abs() <= MAX_POLY_DEGREE as u64).then_some(n)
}

/// The gcd of two positive denominators (`Integer::gcd`, the one home of gcds).
fn gcd(a: i64, b: i64) -> i64 {
    crate::exact::Integer::from(a)
        .gcd(&crate::exact::Integer::from(b))
        .to_i64()
        .expect("a gcd of i64s is one")
}

/// Whether r is 1 or −1.
fn is_unit(r: &Rational) -> bool {
    *r == Rational::ONE || r.negate() == Rational::ONE
}
