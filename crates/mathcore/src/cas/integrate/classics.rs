//! Integrals to ±inf with no elementary antiderivative (or none found) and a textbook value
//! (docs/design/cas/c3-integration.md, "Dirichlet and Fresnel" and "More classics"), each
//! by a rule whose conditions are all checked. a, b, p and s are numbers, their signs
//! decided (a letter's isn't): a ≠ 0, b ≠ 0, p > 0, s > 0. From 0 to inf:
//!
//! ```text
//! Dirichlet   ∫ sin(at)/t           = sign(a)·π/2           Gradshteyn & Ryzhik 3.721.1
//!             ∫ sin²(at)/t²         = |a|·π/2               G&R 3.821.9
//! Fresnel     ∫ sin(at²)            = sign(a)·√(π/(8|a|))   G&R 3.691.1
//!             ∫ cos(at²)            = √(π/(8|a|))
//! Laplace     ∫ cos(at)/(t² + b²)   = π·e^(−|ab|)/(2|b|)    G&R 3.723.2
//!             ∫ t·sin(at)/(t² + b²) = sign(a)·π·e^(−|ab|)/2 G&R 3.723.4
//! Gauss       ∫ e^(−pt²)·cos(bt)    = √(π/p)·e^(−b²/(4p))/2 G&R 3.896.4
//! Euler       ∫ t^(s−1)·e^(−pt)     = Γ(s)/p^s              G&R 3.381.4
//! ```
//!
//! Each of the first seven is even, so the integral from −inf to 0 is the same and over the
//! whole line twice it. Their odd partners (sin(at)/(t² + b²), t·cos(at)/(t² + b²),
//! e^(−pt²)·sin(bt)) converge on each half, so over the whole line they are 0; on one half
//! they have no such value. Over the whole line only, with a linear term (G&R 3.693),
//!
//! ```text
//! ∫ e^(i(at² + bt + c)) = √(π/|a|)·e^(i(sign(a)·π/4 + c − b²/(4a)))
//! ```
//!
//! A sum of such terms is the sum of their values, each converging.

use std::cmp::Ordering;

use super::definite::conditions_of;
use super::{add, depends_on, div, mul, power_of, rational, var};
use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::enclose;
use crate::cas::simplify::simplify;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, free_vars, infinite_bound, size};
use crate::lang::number::Number;

/// The largest integrand matched against the rules, in nodes, and the most terms of it.
const MAX_SIZE: usize = 100;
const MAX_TERMS: usize = 8;

/// The highest whole power of t read, either way.
const MAX_POWER: i64 = 100;

/// ∫ f dt from lo to hi by one of the rules that don't wait for an antiderivative: all but
/// Euler's; `None` when f, its bounds or a sign isn't as a rule needs.
pub(super) fn classic(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let (from, to) = bounds(lo, hi)?;
    let whole = from + to == 0;
    let halves = Rational::integer(i128::from(to - from));
    // over the whole line: once, in the bounds' order
    let once = Rational::integer(i128::from((to - from) / 2));
    let mut total = Expr::int(0);
    for (c, shape) in terms(f, t, false)? {
        let found = match rule(&shape, t)? {
            Value::Even(half) => mul(rational(halves.clone()), half),
            // the two halves cancel
            Value::Odd if whole => Expr::int(0),
            Value::Whole(value) if whole => mul(rational(once.clone()), value),
            Value::Odd | Value::Whole(_) => return None,
        };
        total = add(total, mul(c, found));
    }
    let value = simplify(&total).to_expr();
    (!free_vars(&value).is_empty() || enclose::is_defined(&value)).then_some(value)
}

/// Euler's integral Γ(s)/p^s, from 0 to inf: asked for only where no antiderivative is found
/// (t²·e^(−t) has one, and its own answer, 2).
pub(super) fn euler(f: &Expr, t: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let (from, to) = bounds(lo, hi)?;
    if !matches!((from, to), (0, 1) | (1, 0)) {
        return None;
    }
    let mut total = Expr::int(0);
    for (c, shape) in terms(f, t, true)? {
        let (None, None, Some(exponent)) = (&shape.wave, &shape.under, &shape.exponent) else {
            return None;
        };
        let (-1, p) = coefficient(exponent, t, 1)? else { return None };
        let s = shape.power.checked_add(&Rational::ONE)?;
        if s.signum() <= 0 {
            return None;
        }
        let gamma = Expr::call(Func::Gamma, rational(s.clone()));
        let under = Expr::bin(BinOp::Pow, p, rational(s));
        total = add(total, mul(c, div(gamma, under)));
    }
    Some(simplify(&mul(rational(Rational::integer(i128::from(to - from))), total)).to_expr())
}

/// Where the bounds are, as −1 (−inf), 0 or 1 (inf), and they differ; `None` for any other.
fn bounds(lo: &Expr, hi: &Expr) -> Option<(i64, i64)> {
    let zero = |e: &Expr| matches!(e, Expr::Num(n) if n.is_int(0));
    let at = |e: &Expr| infinite_bound(e).or_else(|| zero(e).then_some(0));
    let (from, to) = (at(lo)?, at(hi)?);
    (from != to).then_some((from, to))
}

/// One term's parts in t: tᵖᵒʷᵉʳ · sin or cos(u)ᵏ / (t² + b²) · eᵍ.
struct Shape {
    power: Rational,
    wave: Option<(Func, Expr, i64)>,
    /// b > 0 for a divisor t² + b².
    under: Option<Expr>,
    exponent: Option<Expr>,
}

/// What a term's integral is.
enum Value {
    /// Even: this from 0 to inf.
    Even(Expr),
    /// Odd, and converging on each half.
    Odd,
    /// Known over the whole line only: this.
    Whole(Expr),
}

/// f as constants times shapes. `None` when a factor is none of a shape's, or f asks more of
/// t than a shape does (a part that simplification cancels may still have no value
/// somewhere): t ≠ 0, a t² + b² ≠ 0, and from 0 to inf alone (`right`) t > 0 or t ≥ 0.
fn terms(f: &Expr, t: &str, right: bool) -> Option<Vec<(Expr, Shape)>> {
    if size(f) > MAX_SIZE {
        return None;
    }
    let zero = |e: &Expr| matches!(e, Expr::Num(n) if n.is_int(0));
    let harmless = |c: &Condition| match c {
        // t, a root of it, or t² + b²
        Condition::NonZero(e) => {
            matches!(e, Expr::Call(Func::Sqrt | Func::Cbrt, u) if **u == var(t))
                || *e == var(t)
                || positive_square(e, t).is_some()
        }
        Condition::Compare { sides, ops } => {
            right
                && matches!(&sides[..], [a, b] if *a == var(t) && zero(b))
                && matches!(&ops[..], [Rel::Greater | Rel::GreaterEq])
        }
        Condition::Defined(_) | Condition::Integer(_) | Condition::NotInteger(_) => false,
    };
    if !conditions_of(f)?.iter().all(harmless) {
        return None;
    }
    let terms = Canon::of(&simplify(f).expr)?.term_views();
    if terms.len() > MAX_TERMS {
        return None;
    }
    terms
        .into_iter()
        .map(|(c, factors)| {
            let mut constant = Expr::Num(c);
            let mut shape = Shape { power: Rational::ZERO, wave: None, under: None, exponent: None };
            for (factor, k) in factors {
                let base = factor.to_expr()?;
                if depends_on(&base, t) {
                    constant = mul(constant, read(&mut shape, &base, k, t)?);
                } else {
                    constant = mul(constant, power_of(base, k));
                }
            }
            Some((constant, shape))
        })
        .collect()
}

/// One factor baseᵏ into the shape; the constant it brings out.
fn read(shape: &mut Shape, base: &Expr, k: i64, t: &str) -> Option<Expr> {
    if k.unsigned_abs() > MAX_POWER.unsigned_abs() {
        return None;
    }
    let times = Rational::integer(i128::from(k));
    let one = Expr::int(1);
    let mut t_to = |r: &Rational| {
        shape.power = shape.power.checked_add(&r.checked_mul(&times)?)?;
        Some(one.clone())
    };
    let part = |n: i128| Rational::new(1, n);
    match base {
        Expr::Var(_) if *base == var(t) => t_to(&Rational::ONE),
        Expr::Call(Func::Sqrt, u) if **u == var(t) => t_to(&part(2)?),
        Expr::Call(Func::Cbrt, u) if **u == var(t) => t_to(&part(3)?),
        Expr::Bin(BinOp::Pow, u, r) if **u == var(t) => {
            let Expr::Num(Number::Exact(r)) = &**r else { return None };
            t_to(r)
        }
        Expr::Bin(BinOp::Pow, e, g) if **e == Expr::Const(Constant::E) => exponential(shape, g, k),
        Expr::Call(Func::Exp, g) => exponential(shape, g, k),
        Expr::Call(wave @ (Func::Sin | Func::Cos), u) => {
            shape.wave.replace((*wave, (**u).clone(), k)).is_none().then_some(one)
        }
        other => {
            let (leading, b) = positive_square(other, t)?;
            if k != -1 || shape.under.replace(b).is_some() {
                return None;
            }
            Some(div(one, leading))
        }
    }
}

/// eᵍᵏ into the shape's one exponential.
fn exponential(shape: &mut Shape, g: &Expr, k: i64) -> Option<Expr> {
    let g = mul(Expr::int(k), g.clone());
    let g = match shape.exponent.take() {
        Some(other) => add(other, g),
        None => g,
    };
    shape.exponent = Some(simplify(&g).expr);
    Some(Expr::int(1))
}

/// e = c·(t² + b²), c and b² numbers over 0: (c, b).
fn positive_square(e: &Expr, t: &str) -> Option<(Expr, Expr)> {
    let at_zero = simplify(&substitute(e, t, &Expr::int(0)).ok()?).expr;
    let above = Expr::bin(BinOp::Sub, e.clone(), at_zero.clone());
    let leading = simplify(&div(above, power_of(var(t), 2))).expr;
    let positive = |a: &Expr| free_vars(a).is_empty() && sign_of(a) == Some(Ordering::Greater);
    if !positive(&at_zero) || !positive(&leading) {
        return None;
    }
    let square = simplify(&div(at_zero, leading.clone())).expr;
    // √(π²) is π, which simplify leaves as written
    let b = if let Expr::Bin(BinOp::Pow, b, two) = &square
        && matches!(&**two, Expr::Num(n) if n.is_int(2))
        && positive(b)
    {
        (**b).clone()
    } else {
        simplify(&Expr::call(Func::Sqrt, square)).expr
    };
    Some((leading, b))
}

fn rule(shape: &Shape, t: &str) -> Option<Value> {
    let pi = Expr::Const(Constant::Pi);
    let halved = |e: Expr| div(e, Expr::int(2));
    let root = |e: Expr| Expr::call(Func::Sqrt, e);
    let e_to = |g: Expr| Expr::bin(BinOp::Pow, Expr::Const(Constant::E), g);
    let power = |n: i64| shape.power == Rational::integer(i128::from(n));
    let (func, u, k) = shape.wave.as_ref()?;
    let sine = *func == Func::Sin;
    match (&shape.under, &shape.exponent) {
        (None, None) if *k == 1 && power(-1) => {
            // cos(at)/t has no integral at 0
            let (sign, _) = coefficient(u, t, 1).filter(|_| sine)?;
            Some(Value::Even(mul(Expr::int(sign), halved(pi))))
        }
        (None, None) if *k == 2 && sine && power(-2) => {
            let (_, a) = coefficient(u, t, 1)?;
            Some(Value::Even(halved(mul(a, pi))))
        }
        (None, None) if *k == 1 && power(0) => fresnel(u, sine, t),
        (Some(b), None) if *k == 1 && (power(0) || power(1)) => {
            let (sign, a) = coefficient(u, t, 1)?;
            let decay = e_to(Expr::negate(mul(a, b.clone())));
            Some(match (sine, power(1)) {
                (false, false) => Value::Even(halved(div(mul(pi, decay), b.clone()))),
                (true, true) => Value::Even(mul(Expr::int(sign), halved(mul(pi, decay)))),
                (true, false) | (false, true) => Value::Odd,
            })
        }
        (None, Some(g)) if *k == 1 && power(0) => {
            let (-1, p) = coefficient(g, t, 2)? else { return None };
            let (_, b) = coefficient(u, t, 1)?;
            if sine {
                return Some(Value::Odd);
            }
            let decay = e_to(Expr::negate(div(power_of(b, 2), mul(Expr::int(4), p.clone()))));
            Some(Value::Even(halved(mul(root(div(pi, p)), decay))))
        }
        (None | Some(_), None | Some(_)) => None,
    }
}

/// sin or cos of at² from 0 to inf, and of at² + bt + c over the line.
fn fresnel(u: &Expr, sine: bool, t: &str) -> Option<Value> {
    let pi = Expr::Const(Constant::Pi);
    let root = |e: Expr| Expr::call(Func::Sqrt, e);
    if let Some((sign, a)) = coefficient(u, t, 2) {
        let value = root(div(pi, mul(Expr::int(8), a)));
        return Some(Value::Even(if sine { mul(Expr::int(sign), value) } else { value }));
    }
    let at_zero = |e: &Expr| substitute(e, t, &Expr::int(0)).ok().map(|v| simplify(&v).expr);
    let (c, b) = (at_zero(u)?, at_zero(&diff(u, t).ok()?)?);
    let linear = add(mul(b.clone(), var(t)), c.clone());
    let square = Expr::bin(BinOp::Sub, u.clone(), linear);
    let (sign, a) = coefficient(&square, t, 2)?;
    if !free_vars(&b).is_empty() || !free_vars(&c).is_empty() {
        return None;
    }
    let shift = div(power_of(b, 2), mul(Expr::int(4 * sign), a.clone()));
    let phase = add(div(mul(Expr::int(sign), pi.clone()), Expr::int(4)), Expr::bin(BinOp::Sub, c, shift));
    let func = if sine { Func::Sin } else { Func::Cos };
    Some(Value::Whole(mul(root(div(pi, a)), Expr::call(func, phase))))
}

/// The sign of a number; `None` when it isn't decided.
fn sign_of(a: &Expr) -> Option<Ordering> {
    Canon::of(a)?.exact_sign().or_else(|| enclose::sign(a))
}

/// The sign and size of a in u = a·tⁿ, a a number (no letters: its sign must be decided)
/// and not 0.
fn coefficient(u: &Expr, t: &str, n: i64) -> Option<(i64, Expr)> {
    let a = simplify(&div(u.clone(), power_of(var(t), n))).expr;
    if !free_vars(&a).is_empty() {
        return None;
    }
    match sign_of(&a)? {
        Ordering::Greater => Some((1, a)),
        Ordering::Less => Some((-1, simplify(&Expr::negate(a)).expr)),
        Ordering::Equal => None,
    }
}
