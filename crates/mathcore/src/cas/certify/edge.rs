//! The edge of a domain (docs/design/confidence.md §5, "A root on the edge"), where f has no
//! interval derivative on any box holding it and no sign at it, so halving never ends. An
//! edge x₀ is a rational root of a polynomial g that must not be negative: u under √u,
//! ln u or u^q, 1 ∓ u under asin u and acos u. Where f has a value on one side of x₀ only,
//! (x₀, x₀ + δ] is decided in one of two ways:
//!
//! - f(x₀) is exactly 0, f is continuous on the closed side and differentiable inside it,
//!   and f′ is never 0 there: by Rolle x₀ is the only root (`sqrt(x) = x·cos(x)` at 0,
//!   `asin(x) = πx/2` at 1);
//! - x₀ = 0 and f has `ln x` in products that go to 0 with x (x^p·ln^m x, p > 0, which
//!   keeps between 0 and its value at δ): bounds on each term keep f off 0 (`x·ln(x) =
//!   −1/5`).

use std::cmp::Ordering;

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::enclose::{self, Inside};
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, simplify};
use crate::cas::solve::unguarded;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, children, free_vars};
use crate::lang::number::Number;

/// The most edges looked at.
const MAX_EDGES: usize = 8;

/// The largest degree of a g, and the largest power of x or ln x in a term.
const MAX_DEGREE: usize = 4;

/// The sizes of neighbourhood tried: δ = 2^-j.
const SIZES: [i32; 6] = [1, 3, 5, 8, 12, 20];

/// What is proven of the neighbourhood of an edge, [x₀ − δ, x₀ + δ].
pub(super) struct Beside {
    pub delta: Rational,
    /// Whether x₀ is a root; no other point of the neighbourhood is.
    pub root: bool,
}

/// The precision of the bounds by an edge.
fn precision() -> Precision {
    Precision::new(128)
}

/// The points that may be an edge of where `f` has a value, at most `MAX_EDGES`.
pub(super) fn edges(f: &Expr, var: &str) -> Vec<Rational> {
    let mut found = Vec::new();
    if !is_strict(f) {
        return found;
    }
    for g in bounded_below(f) {
        let Some(factors) = polynomial(&g, var).and_then(|p| p.factor()) else { continue };
        for (factor, _) in &factors.factors {
            let [b, a] = factor.coeffs() else { continue };
            let Some(at) = b.checked_div(a).map(|q| -&q) else { continue };
            if found.len() < MAX_EDGES && !found.contains(&at) {
                found.push(at);
            }
        }
    }
    found
}

/// Whether `f` has a value only where every part of it has one, so a part without one says
/// f has none: numbers, operations and one-argument calls (not a piecewise, or `min`).
fn is_strict(f: &Expr) -> bool {
    match f {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
        Expr::Neg(_) | Expr::Bin(..) | Expr::Call(..) => children(f).into_iter().all(is_strict),
        Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    }
}

/// Every g that must be 0 or more for `f` to have a value. A loop, not a recursion.
fn bounded_below(f: &Expr) -> Vec<Expr> {
    let mut found = Vec::new();
    let mut stack = vec![f];
    while let Some(e) = stack.pop() {
        if let Expr::Call(Func::Sqrt | Func::Ln | Func::Log, u) = e {
            found.push((**u).clone());
        } else if let Expr::Call(Func::Asin | Func::Acos, u) = e {
            found.push(Expr::bin(BinOp::Sub, Expr::int(1), (**u).clone()));
            found.push(Expr::bin(BinOp::Add, Expr::int(1), (**u).clone()));
        } else if let Expr::Bin(BinOp::Pow, a, b) = e
            && fraction_exponent(b)
        {
            found.push((**a).clone());
        }
        stack.extend(children(e));
    }
    found
}

/// Whether `b` is a number that isn't whole: u^b then needs u ≥ 0.
fn fraction_exponent(b: &Expr) -> bool {
    Canon::of(b).and_then(|c| c.exact_number()).is_some_and(|q| q.to_integer().is_none())
}

fn polynomial(e: &Expr, var: &str) -> Option<Poly> {
    let multiplied_out = Canon::of(e)?.expanded_on_top().ok()?;
    let p = Poly::of(&multiplied_out, &Canon::of(&Expr::var(var))?)?;
    (p.degree()? <= MAX_DEGREE).then_some(p)
}

/// num/den around the edge `at`, when f has a value on one side of it only and that side
/// is decided, within `room` on that side. `slope` is num′.
pub(super) fn beside(
    num: &Expr,
    den: Option<&Expr>,
    slope: &Expr,
    var: &str,
    at: &Rational,
    (below, above): (&Rational, &Rational),
) -> Option<Beside> {
    for j in SIZES {
        let size = Rational::integer(2).pow(-j)?;
        // no further than the box goes on the side that has values
        let within =
            |room: &Rational| if room.signum() > 0 { size.clone().min(room.clone()) } else { size.clone() };
        let delta = within(below).min(within(above));
        let edge = Edge { var, at, delta: &delta };
        // the sides f has a value on: none of the g is negative all over them
        let has_value = |side: i128| -> Option<bool> {
            let range = edge.side(side)?;
            Some(!bounded_below(num).iter().any(|g| edge.falls(g, &range, side)))
        };
        let side = match (has_value(-1)?, has_value(1)?) {
            (true, false) => -1,
            (false, true) => 1,
            (true, true) | (false, false) => return None,
        };
        let room = if side > 0 { above } else { below };
        if room.signum() <= 0 {
            return None;
        }
        let range = edge.side(side)?;
        if let Some(den) = den {
            // not 0 on the side: all over it, or but at x₀ (the x under 1/x)
            if edge.sign(den, &range).is_none() && edge.leaves_zero(den, &range, side).is_none() {
                continue;
            }
        }
        if edge.smooth(num, &range, side)
            // a denominator that is 0 at x₀ leaves f without a value there
            && den.is_none_or(|den| edge.sign(den, &range).is_some())
            && is_zero_at(num, var, at)
            && enclose::zeros_inside(slope, precision(), var, &range) == Ok(Inside::NonZero)
        {
            return Some(Beside { delta, root: true });
        }
        if at.is_zero() && side > 0 && edge.log_bounds(num).is_some_and(|v| v.sign().is_some()) {
            return Some(Beside { delta, root: false });
        }
    }
    None
}

/// Whether num is exactly 0 at `q`, every condition on the way holding.
fn is_zero_at(num: &Expr, var: &str, q: &Rational) -> bool {
    let Ok(there) = substitute(num, var, &Expr::Num(Number::Exact(q.clone()))) else { return false };
    let (value, conditions) = unguarded(simplify(&at_the_ends(&there)).expr);
    conditions.iter().all(|c: &Condition| decided(c) == Some(true))
        && Canon::of(&value).and_then(|c| c.exact_number()).is_some_and(|v| v.is_zero())
}

/// `e` with asin and acos at ±1 written out (Canon keeps them as calls): the edges of
/// their domains. Only what a smooth function is made of is looked into.
fn at_the_ends(e: &Expr) -> Expr {
    let pi_over = |d: i64| Expr::bin(BinOp::Div, Expr::Const(Constant::Pi), Expr::int(d));
    match e {
        Expr::Neg(a) => Expr::negate(at_the_ends(a)),
        Expr::Bin(op, a, b) => Expr::bin(*op, at_the_ends(a), at_the_ends(b)),
        Expr::Call(f, u) => {
            let u = at_the_ends(u);
            let at = Canon::of(&u).and_then(|c| c.exact_number());
            let is = |k: i128| at.as_ref() == Some(&Rational::integer(k));
            match f {
                Func::Asin if is(1) => pi_over(2),
                Func::Asin if is(-1) => Expr::negate(pi_over(2)),
                Func::Acos if is(1) => Expr::int(0),
                Func::Acos if is(-1) => Expr::Const(Constant::Pi),
                other => Expr::call(*other, u),
            }
        }
        other => other.clone(),
    }
}

/// The neighbourhood of one edge at one size.
struct Edge<'a> {
    var: &'a str,
    at: &'a Rational,
    delta: &'a Rational,
}

impl Edge<'_> {
    /// [x₀, x₀ + δ] for `side` 1, [x₀ − δ, x₀] for −1.
    fn side(&self, side: i128) -> Option<Interval> {
        let end = self.at.checked_add(&self.delta.checked_mul(&Rational::integer(side))?)?;
        Interval::new(self.at.clone().min(end.clone()), self.at.clone().max(end))
    }

    /// The sign of `e` all over `range`.
    fn sign(&self, e: &Expr, range: &Interval) -> Option<Ordering> {
        enclose::over(e, precision(), self.var, range).ok()?.sign()
    }

    /// Whether the polynomial g is 0 at x₀ and moves off it one way all over the side:
    /// `Greater` when up (g > 0 beside x₀), `Less` when down.
    fn leaves_zero(&self, g: &Expr, range: &Interval, side: i128) -> Option<Ordering> {
        let p = polynomial(g, self.var)?;
        if !p.eval(self.at)?.is_zero() {
            return None;
        }
        let slope = p.derivative()?;
        let mut over = Interval::point(Rational::ZERO);
        for c in slope.coeffs().iter().rev() {
            let precision = precision();
            over = precision.add(&precision.mul(&over, range)?, &Interval::point(c.clone()))?;
        }
        let way = over.sign()?;
        Some(if side > 0 { way } else { way.reverse() })
    }

    /// Whether g is below 0 all over the side but x₀, so f has no value there.
    fn falls(&self, g: &Expr, range: &Interval, side: i128) -> bool {
        self.leaves_zero(g, range, side) == Some(Ordering::Less)
    }

    /// Whether g is above 0 all over the side, but for x₀ itself.
    fn positive(&self, g: &Expr, range: &Interval, side: i128) -> bool {
        self.sign(g, range) == Some(Ordering::Greater)
            || self.leaves_zero(g, range, side) == Some(Ordering::Greater)
    }

    /// Whether `e` is continuous on the side, x₀ with it, and differentiable there but
    /// perhaps at x₀.
    fn smooth(&self, e: &Expr, range: &Interval, side: i128) -> bool {
        let all = || children(e).into_iter().all(|c| self.smooth(c, range, side));
        // a power or a root of u: u ≥ 0, and 0 only at x₀
        let rooted = |u: &Expr| self.smooth(u, range, side) && self.positive(u, range, side);
        match e {
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
            Expr::Neg(_) | Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, ..) => all(),
            Expr::Bin(BinOp::Div, _, b) => all() && self.sign(b, range).is_some(),
            Expr::Bin(BinOp::Pow, a, b) => match Canon::of(b).and_then(|c| c.exact_number()) {
                Some(q) if q.to_integer().is_some() => {
                    self.smooth(a, range, side) && (q.signum() >= 0 || self.sign(a, range).is_some())
                }
                Some(q) if q.signum() > 0 => rooted(a),
                Some(_) | None => all() && self.sign(a, range) == Some(Ordering::Greater),
            },
            Expr::Call(f, u) => match f {
                Func::Sqrt => rooted(u),
                Func::Ln | Func::Log => all() && self.sign(u, range) == Some(Ordering::Greater),
                Func::Asin | Func::Acos => [BinOp::Sub, BinOp::Add]
                    .into_iter()
                    .all(|op| rooted(&Expr::bin(op, Expr::int(1), (**u).clone()))),
                // continuous everywhere; a corner only where u is 0, which may be x₀
                Func::Abs | Func::Cbrt => {
                    all() && (self.sign(u, range).is_some() || self.leaves_zero(u, range, side).is_some())
                }
                Func::Exp
                | Func::Sin
                | Func::Cos
                | Func::Atan
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh
                | Func::Asinh => all(),
                // defined all over the side is continuous there
                Func::Tan | Func::Cot | Func::Sec | Func::Csc => {
                    all() && enclose::over(e, precision(), self.var, range).is_ok()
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

    /// Bounds on `e` over (0, δ], a sum of terms: a term with ln x in it must have a power
    /// of x that outweighs it.
    fn log_bounds(&self, e: &Expr) -> Option<Interval> {
        let p = precision();
        match e {
            Expr::Neg(a) => Some(self.log_bounds(a)?.neg()),
            Expr::Bin(BinOp::Add, a, b) => p.add(&self.log_bounds(a)?, &self.log_bounds(b)?),
            Expr::Bin(BinOp::Sub, a, b) => p.sub(&self.log_bounds(a)?, &self.log_bounds(b)?),
            Expr::Bin(BinOp::Div, a, b) if !free_vars(b).contains(self.var) => {
                let under = enclose::over(b, p, self.var, &Interval::point(Rational::ZERO)).ok()?;
                p.div(&self.log_bounds(a)?, &under)
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Bin(BinOp::Mul | BinOp::Div | BinOp::Pow, ..)
            | Expr::Call(..)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => self.term_bounds(e),
        }
    }

    /// Bounds on one product over (0, δ].
    fn term_bounds(&self, e: &Expr) -> Option<Interval> {
        let p = precision();
        let closed = Interval::new(Rational::ZERO, self.delta.clone())?;
        let mut rest = Interval::point(Rational::ONE);
        // the power of x, in halves, and of ln x
        let (mut halves, mut logs) = (0i64, 0i64);
        let mut factors = vec![e];
        while let Some(f) = factors.pop() {
            if let Expr::Bin(BinOp::Mul, a, b) = f {
                factors.push(a);
                factors.push(b);
                continue;
            }
            let (base, k) = match f {
                Expr::Bin(BinOp::Pow, a, b) => {
                    let k = Canon::of(b).and_then(|c| c.exact_number()).and_then(|q| q.to_integer());
                    match k.and_then(|k| k.to_i64()) {
                        Some(k) if (1..=MAX_DEGREE as i64).contains(&k) => (&**a, k),
                        Some(_) | None => (f, 1),
                    }
                }
                other => (other, 1),
            };
            let is_x = |e: &Expr| matches!(e, Expr::Var(v) if v.as_str() == self.var);
            if is_x(base) {
                halves = halves.checked_add(2 * k)?;
            } else if let Expr::Call(Func::Sqrt, u) = base
                && is_x(u)
            {
                halves = halves.checked_add(k)?;
            } else if let Expr::Call(Func::Ln | Func::Log, u) = base
                && is_x(u)
            {
                logs = logs.checked_add(k)?;
            } else {
                // a sum in the product (a common denominator's) is bounded term by term
                let sum = matches!(f, Expr::Neg(_) | Expr::Bin(BinOp::Add | BinOp::Sub, ..));
                let bounds =
                    if sum { self.log_bounds(f)? } else { enclose::over(f, p, self.var, &closed).ok()? };
                rest = p.mul(&rest, &bounds)?;
            }
        }
        if logs == 0 && halves == 0 {
            return Some(rest);
        }
        if logs == 0 {
            let root = p.sqrt(&closed)?;
            return p.mul(&rest, &p.pow(&root, halves)?);
        }
        // x^a·|ln x|^m rises on (0, e^(−m/a)]: with δ = 2^-j, j·ln 2 > m/a when j > 2m/a
        let log = p.ln(&Interval::point(self.delta.clone()))?;
        let needed = Rational::new((-4 * logs).into(), halves.into())?;
        if halves <= 0 || *log.hi() >= needed {
            return None;
        }
        let at_delta = enclose::over(
            &Expr::bin(
                BinOp::Mul,
                Expr::bin(BinOp::Pow, Expr::call(Func::Sqrt, Expr::var(self.var)), Expr::int(halves)),
                Expr::bin(BinOp::Pow, Expr::call(Func::Ln, Expr::var(self.var)), Expr::int(logs)),
            ),
            p,
            self.var,
            &Interval::point(self.delta.clone()),
        )
        .ok()?;
        p.mul(&rest, &at_delta.hull(&Interval::point(Rational::ZERO)))
    }
}
