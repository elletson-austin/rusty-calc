//! Guards with no variables decided by intervals with rational ends (docs/design/cas/
//! c3-integration.md, "Intervals as built"; organization.md, "O2 discussion": the CAS has no
//! floats). `Canon::exact_sign` knows the sign of an exact number and of terms like 2π;
//! what it can't tell (π − 3 > 0, sin(1) ≠ 0) is enclosed here: an expression is worked
//! out as an `Interval` (`exact::interval`), at a few growing precisions, and has a sign
//! when 0 isn't inside. 0 inside at every precision is "can't tell" (`None`), and the guard
//! is kept, as it always was. Nothing here says "equal": an interval can't prove a value is 0.
//!
//! The same evaluation, with one variable standing for an interval, tells whether a piece a
//! function must have defined holds all over [a, b] (`holds_between`), for the exact
//! definite integral (C3, decision 5).

mod inside;
mod settled;
mod tape;

use std::cmp::Ordering;

use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::poly::Poly;
use crate::cas::real_roots::has_root_between;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Func2, Rel, children};
use crate::lang::number::Number;

pub(crate) use inside::{Inside, zeros_inside};
pub(crate) use tape::{Clip, Slot, Tape, Value};

/// The precisions (significant bits of an interval's ends) tried in turn: a guard that 0 is
/// still inside at the last is "can't tell". Four, so the work is bounded; the first is cheap and
/// decides most (a third the time of starting at 64: organization.md, "Property test times").
const LEVELS: [u64; 4] = [32, 64, 128, 256];

/// The most expensive nodes (a series each: sin, exp, ln, π, a real power, …) in one expression
/// that is enclosed; one with more is "can't tell": an admission cutoff, not a precision knob
/// (`series` counts nodes, not Taylor terms). A flat sum of calls is cheap regardless of count
/// (each independent, no compounding); what actually costs seconds is a deep *nesting* of the
/// same costly node (ln(1 + ln(1 + …)), repeated non-integer powers), since each wrap needs the
/// one inside it to finer precision, compounding. At 16, measured the worst found shape
/// (ln(1 + ln(1 + … 1)) 16 deep, the deepest the guard ever is before the sign is decided,
/// i.e. never, so every one of `LEVELS` runs) costs under 80 ms (debug); it only passes 1 s
/// past about 50. 6 (round 20) predated the interval speedup of round 21 (organization.md,
/// "Guards enclosed by intervals"), which made every level about 5-6× cheaper; this is 16
/// measured against today's cost, not that one's (docs/design/cas/c3-integration.md,
/// "MAX_SERIES as built", round 27).
pub(crate) const MAX_SERIES: usize = 16;

/// The variable that stands for an interval, if any: (name, its range).
type Env<'a> = Option<(&'a str, &'a Interval)>;

/// Why an expression has no interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fail {
    /// At no precision: a variable, or a function with no enclosure. The finer levels aren't
    /// tried.
    Never,
    /// Proven to have no value anywhere in the intervals: an argument wholly outside a
    /// function's domain (ln of an interval that's nowhere over 0; every enclosure holds the
    /// true value, so a finer one isn't over 0 either). The finer levels aren't tried. What
    /// `cas/certify.rs` discards a box by, so it is only said when it is true of every point:
    /// an argument that touches the domain (asin at 1, 0^(1/2)) isn't this.
    Undefined,
    /// A finer precision might do it: a divisor or an argument too close to the edge to tell,
    /// a size or work limit.
    Maybe,
}

/// `found`, or a failure a finer precision might mend.
fn maybe(found: Option<Interval>) -> Result<Interval, Fail> {
    found.ok_or(Fail::Maybe)
}

/// `e` at the coarsest of `LEVELS` where `decided` gets an answer from its interval.
fn at_some_level<T>(e: &Expr, decided: impl Fn(Interval) -> Option<T>) -> Option<T> {
    for bits in LEVELS {
        match value(e, Precision::new(bits), None) {
            Ok(v) => {
                if let Some(answer) = decided(v) {
                    return Some(answer);
                }
            }
            Err(Fail::Never | Fail::Undefined) => return None,
            Err(Fail::Maybe) => {}
        }
    }
    None
}

/// The sign of `e`, a real number with no variables, when an interval around it excludes
/// 0; `None` when it has variables, isn't a real number we can enclose, or is too close to 0
/// to tell. Never `Equal`.
#[must_use]
pub(crate) fn sign(e: &Expr) -> Option<Ordering> {
    if series(e) > MAX_SERIES {
        return None;
    }
    at_some_level(e, |v| v.sign())
}

/// Whether `e` (no variables) can be worked out as a real number: nothing in it divides by
/// something that may be 0, takes the log or root of something that may be negative, …
#[must_use]
pub(crate) fn is_defined(e: &Expr) -> bool {
    series(e) <= MAX_SERIES && at_some_level(e, |_| Some(())).is_some()
}

/// Whether `e` (no variables) is proven to have no real value (`Fail::Undefined`): ln of a
/// number that's nowhere over 0, asin of one beyond 1. `false` where that isn't decided.
#[must_use]
pub(crate) fn has_no_value(e: &Expr) -> bool {
    if series(e) > MAX_SERIES {
        return false;
    }
    for bits in LEVELS {
        match value(e, Precision::new(bits), None) {
            Ok(_) | Err(Fail::Never) => return false,
            Err(Fail::Undefined) => return true,
            Err(Fail::Maybe) => {}
        }
    }
    false
}

/// Whether every condition holds at every point of the range of `t` from `lo` to `hi`
/// (bounds with no variables, in either order): each of its sides enclosed with `t` as that
/// whole range. A condition that only touches (x ≥ 0 over [0, 1]) is allowed where it's
/// not strict; a `≠ 0` or a `>` needs the interval to keep off 0. Where the interval can't
/// tell (x² − x + 1 over [−1, 1] is [0, 3] to it, each x on its own), a strict condition on
/// a rational function of t is decided by Sturm's theorem (`holds_by_roots`).
#[must_use]
pub(crate) fn holds_between(conditions: &[Condition], t: &str, lo: &Expr, hi: &Expr) -> bool {
    conditions.iter().all(|c| {
        let costly = c.exprs().into_iter().chain([lo, hi]).any(|e| series(e) > MAX_SERIES);
        !costly && (holds_at_some_level(c, t, lo, hi) || holds_by_roots(c, t, lo, hi))
    })
}

/// `holds_on` at one of `LEVELS`. After the second, the finer ones are tried only where they
/// could differ (`settled`): most conditions that fail are wrong by a wide margin, and the
/// two finest levels cost most of the time.
fn holds_at_some_level(c: &Condition, t: &str, lo: &Expr, hi: &Expr) -> bool {
    let holds = |bits: &u64| {
        let p = Precision::new(*bits);
        range_of(lo, hi, p).is_some_and(|range| holds_on(c, p, Some((t, &range))))
    };
    let (first, finer) = LEVELS.split_at(2);
    first.iter().any(holds) || !settled::settled(c, t, lo, hi) && finer.iter().any(holds)
}

/// The interval of `e` with the variable `t` standing for all of `range`: every value `e`
/// takes there is in it. `Ok` also says `e` has a value at every point of `range` (a
/// divisor, a logarithm's argument, … kept inside its domain).
pub(crate) fn over(e: &Expr, p: Precision, t: &str, range: &Interval) -> Result<Interval, Fail> {
    value(e, p, Some((t, range)))
}

/// The hull of the two bounds' intervals.
fn range_of(lo: &Expr, hi: &Expr, p: Precision) -> Option<Interval> {
    Some(value(lo, p, None).ok()?.hull(&value(hi, p, None).ok()?))
}

/// A `≠ 0`, `>` or `<` whose sides are rational functions of `t` with exact coefficients:
/// no root (of numerator or denominator) from `lo` to `hi` means one sign all along, which
/// is then read at `lo`. Over the hull of the bounds' intervals at the finest precision, so
/// a bound that isn't a fraction (π) can only make it "can't tell" for a root very near it.
/// `false` for anything else.
fn holds_by_roots(condition: &Condition, t: &str, lo: &Expr, hi: &Expr) -> bool {
    let Some(&bits) = LEVELS.last() else { return false };
    let p = Precision::new(bits);
    let Some(range) = range_of(lo, hi, p) else { return false };
    match condition {
        Condition::NonZero(e) => keeps_off_zero(e, t, &range),
        // whether a range of t misses ℤ everywhere isn't a question about its roots
        Condition::NotInteger(_) => false,
        Condition::Compare { sides, ops } => sides.windows(2).zip(ops).all(|(pair, op)| {
            let (greater, less) = match op {
                Rel::Greater => (&pair[0], &pair[1]),
                Rel::Less => (&pair[1], &pair[0]),
                Rel::GreaterEq | Rel::LessEq => return false,
            };
            // |g| > 0 is g ≠ 0 (what ln(abs(g)) needs)
            if let Expr::Call(Func::Abs, g) = greater
                && matches!(less, Expr::Num(n) if n.is_int(0))
            {
                return keeps_off_zero(g, t, &range);
            }
            let difference = Expr::bin(BinOp::Sub, greater.clone(), less.clone());
            let at = Interval::point(range.lo().clone());
            keeps_off_zero(&difference, t, &range)
                && value(&difference, p, Some((t, &at)))
                    .ok()
                    .and_then(|v| v.sign())
                    .is_some_and(Ordering::is_gt)
        }),
        Condition::Defined(_) | Condition::Integer(_) => false,
    }
}

/// Whether `e` is a rational function of `t` with neither a root nor a pole in `range`.
fn keeps_off_zero(e: &Expr, t: &str, range: &Interval) -> bool {
    let no_root = |part: Canon| {
        let x = Canon::of(&Expr::var(t));
        part.to_expr()
            .and_then(|part| Poly::of(&Canon::of(&part)?, &x?))
            .and_then(|poly| has_root_between(&poly, range.lo(), range.hi()))
            == Some(false)
    };
    Canon::of(e).and_then(|c| over_one_denominator(&c)).is_some_and(|(num, den)| no_root(num) && no_root(den))
}

fn holds_on(condition: &Condition, p: Precision, env: Env) -> bool {
    match condition {
        Condition::NonZero(e) => value(e, p, env).is_ok_and(|v| v.sign().is_some()),
        Condition::Defined(e) => value(e, p, env).is_ok(),
        // not a whole number: true when the whole enclosure sits between two of them
        Condition::NotInteger(e) => value(e, p, env).is_ok_and(|v| v.holds_no_whole_number()),
        Condition::Compare { sides, ops } => sides.windows(2).zip(ops).all(|(pair, op)| {
            let (Ok(a), Ok(b)) = (value(&pair[0], p, env), value(&pair[1], p, env)) else {
                return false;
            };
            let Some(difference) = p.sub(&a, &b) else { return false };
            let (lo, hi) = (difference.lo().signum(), difference.hi().signum());
            match op {
                Rel::Greater => lo > 0,
                Rel::GreaterEq => lo >= 0,
                Rel::Less => hi < 0,
                Rel::LessEq => hi <= 0,
            }
        }),
        // whole numbers aren't enclosed
        Condition::Integer(_) => false,
    }
}

/// What `name` stands for in `env`.
fn named(env: Env, name: &str) -> Result<Interval, Fail> {
    env.filter(|(n, _)| *n == name).map(|(_, range)| range.clone()).ok_or(Fail::Never)
}

/// An interval around the real value of `e`, or why there is none (a variable not in `env`, a
/// function we have no enclosure for, a division that may be by 0, …: `Fail`).
fn value(e: &Expr, p: Precision, env: Env) -> Result<Interval, Fail> {
    match e {
        Expr::Num(Number::Exact(q)) => Ok(Interval::point(q.clone())),
        Expr::Num(Number::Approx(_)) => Err(Fail::Never),
        Expr::Const(Constant::Pi) => maybe(p.pi()),
        Expr::Const(Constant::E) => maybe(p.exp(&Interval::point(Rational::ONE))),
        // i stands for a real number only where `decimals.rs` splits a + b*i; no variable has
        // its name
        Expr::Const(Constant::I) => named(env, Constant::I.name()),
        Expr::Var(v) => named(env, v.as_str()),
        Expr::Neg(a) => Ok(value(a, p, env)?.neg()),
        Expr::Bin(op, a, b) => binary(*op, a, b, p, env),
        Expr::Call(f, a) => match tangent_of_atan(e) {
            Some(u) => value(u, p, env),
            None => call(*f, &value(a, p, env)?, p),
        },
        Expr::Call2(f, a, b) => call2(*f, &value(a, p, env)?, &value(b, p, env)?),
        Expr::Const(Constant::Inf)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Err(Fail::Never),
    }
}

fn binary(op: BinOp, a: &Expr, b: &Expr, p: Precision, env: Env) -> Result<Interval, Fail> {
    if let Some(u) = sine_over_cosine_of_atan(op, a, b) {
        return value(u, p, env);
    }
    arithmetic(op, &value(a, p, env)?, &value(b, p, env)?, p)
}

/// u for tan(atan u), which is u at every real u: read as u, it costs no series and a
/// difference with u is exactly 0, where four precisions of atan and tan would say nothing.
fn tangent_of_atan(e: &Expr) -> Option<&Expr> {
    let Expr::Call(Func::Tan, a) = e else { return None };
    let Expr::Call(Func::Atan, u) = &**a else { return None };
    Some(u)
}

/// u for sin(atan u)/cos(atan u), the same tangent as `simplify` writes it (cos(atan u) > 0).
fn sine_over_cosine_of_atan<'a>(op: BinOp, a: &'a Expr, b: &Expr) -> Option<&'a Expr> {
    let (BinOp::Div, Expr::Call(Func::Sin, s), Expr::Call(Func::Cos, c)) = (op, a, b) else { return None };
    let Expr::Call(Func::Atan, u) = &**s else { return None };
    (s == c).then_some(u)
}

fn arithmetic(op: BinOp, a: &Interval, b: &Interval, p: Precision) -> Result<Interval, Fail> {
    match op {
        BinOp::Add => maybe(p.add(a, b)),
        BinOp::Sub => maybe(p.sub(a, b)),
        BinOp::Mul => maybe(p.mul(a, b)),
        // a divisor that is exactly 0 all over
        BinOp::Div if is_nothing(b) => Err(Fail::Undefined),
        BinOp::Div => maybe(p.div(a, b)),
        BinOp::Pow => power(a, b, p),
    }
}

/// Whether every number in `a` is 0.
fn is_nothing(a: &Interval) -> bool {
    a.lo().is_zero() && a.hi().is_zero()
}

/// aᵇ: a whole b is repeated multiplication (any a); otherwise e^(b·ln a) for a > 0. An a
/// that's nowhere over 0 with a b that's surely not whole ((−1)^tan(−2)) has no value at any
/// precision.
fn power(a: &Interval, b: &Interval, p: Precision) -> Result<Interval, Fail> {
    // 0 to a negative power divides by 0
    if is_nothing(a) && b.hi().signum() < 0 {
        return Err(Fail::Undefined);
    }
    if b.lo() == b.hi()
        && let Some(k) = b.lo().to_integer().and_then(|k| k.to_i64())
    {
        return maybe(p.pow(a, k));
    }
    let Some(log) = p.ln(a) else {
        // (a base that reaches 0 may still have a value there: 0^(1/2))
        let nowhere = a.hi().signum() < 0 && b.holds_no_whole_number();
        return Err(if nowhere { Fail::Undefined } else { Fail::Maybe });
    };
    maybe(p.mul(b, &log).and_then(|product| p.exp(&product)))
}

fn call(f: Func, a: &Interval, p: Precision) -> Result<Interval, Fail> {
    let found = match f {
        Func::Sin => p.sin(a),
        Func::Cos => p.cos(a),
        Func::Tan => p.sin(a).zip(p.cos(a)).and_then(|(s, c)| p.div(&s, &c)),
        Func::Cot => p.cos(a).zip(p.sin(a)).and_then(|(c, s)| p.div(&c, &s)),
        Func::Sec => p.cos(a).and_then(|c| p.recip(&c)),
        Func::Csc => p.sin(a).and_then(|s| p.recip(&s)),
        Func::Exp => p.exp(a),
        Func::Ln | Func::Log => p.ln(a),
        Func::Sqrt => p.sqrt(a),
        Func::Atan => p.atan(a),
        Func::Abs => Some(p.abs(a)),
        Func::Sinh => sinh(a, p),
        Func::Cosh => cosh(a, p),
        Func::Tanh => tanh(a, p),
        Func::Asin | Func::Acos => inverse_sine(f, a, p),
        Func::Cbrt => p.cbrt(a),
        Func::Floor => a.floor(),
        Func::Ceil => a.neg().floor().map(|v| v.neg()),
        Func::Sign => Some(a.signs()),
        Func::Acot
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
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
        | Func::Erfc => return Err(Fail::Never),
    };
    found.ok_or_else(|| if outside_domain(f, a) { Fail::Undefined } else { Fail::Maybe })
}

/// Whether every number in `a` is outside f's domain (as far as `call` can fail by it).
fn outside_domain(f: Func, a: &Interval) -> bool {
    if matches!(f, Func::Ln | Func::Log) {
        a.hi().signum() <= 0
    } else if f == Func::Sqrt {
        a.hi().signum() < 0
    } else {
        matches!(f, Func::Asin | Func::Acos) && (*a.lo() > Rational::ONE || *a.hi() < -&Rational::ONE)
    }
}

/// eᵃ and e⁻ᵃ.
fn exp_pair(a: &Interval, p: Precision) -> Option<(Interval, Interval)> {
    let up = p.exp(a)?;
    let down = p.recip(&up)?;
    Some((up, down))
}

fn half() -> Option<Interval> {
    Some(Interval::point(Rational::ONE.checked_div(&Rational::integer(2))?))
}

fn sinh(a: &Interval, p: Precision) -> Option<Interval> {
    let (up, down) = exp_pair(a, p)?;
    p.mul(&p.sub(&up, &down)?, &half()?)
}

fn cosh(a: &Interval, p: Precision) -> Option<Interval> {
    let (up, down) = exp_pair(a, p)?;
    p.mul(&p.add(&up, &down)?, &half()?)
}

fn tanh(a: &Interval, p: Precision) -> Option<Interval> {
    let (up, down) = exp_pair(a, p)?;
    p.div(&p.sub(&up, &down)?, &p.add(&up, &down)?)
}

/// asin a = atan(a/√(1 − a²)) and acos a = π/2 − asin a, for −1 < a < 1 strictly.
fn inverse_sine(f: Func, a: &Interval, p: Precision) -> Option<Interval> {
    let one = Interval::point(Rational::ONE);
    let inside = p.sub(&one, &p.pow(a, 2)?)?;
    inside.sign().filter(|s| s.is_gt())?;
    let asin = p.atan(&p.div(a, &p.sqrt(&inside)?)?)?;
    if f == Func::Asin {
        return Some(asin);
    }
    let half_pi = p.mul(&p.pi()?, &Interval::point(Rational::ONE.checked_div(&Rational::integer(2))?))?;
    p.sub(&half_pi, &asin)
}

fn call2(f: Func2, a: &Interval, b: &Interval) -> Result<Interval, Fail> {
    match f {
        Func2::Min => Ok(a.min(b)),
        Func2::Max => Ok(a.max(b)),
        Func2::Polygamma | Func2::Beta | Func2::BesselJ => Err(Fail::Never),
    }
}

/// How many nodes of `e` take a series (`MAX_SERIES`): π, e, a call that isn't `sqrt`,
/// `abs`, `floor`, `ceil`, `sign`, `min` or `max`, and a power that isn't by a whole number. Stops counting past the
/// limit.
pub(crate) fn series(e: &Expr) -> usize {
    let own = match e {
        Expr::Const(Constant::Pi | Constant::E) => 1,
        Expr::Call(Func::Sqrt | Func::Abs | Func::Floor | Func::Ceil | Func::Sign, _) => 0,
        Expr::Call(..) => 1,
        Expr::Bin(BinOp::Pow, _, exponent) => {
            usize::from(!matches!(&**exponent, Expr::Num(Number::Exact(q)) if q.is_integer()))
        }
        Expr::Num(_)
        | Expr::Const(Constant::I | Constant::Inf)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => 0,
    };
    let mut total = own;
    for child in children(e) {
        if total > MAX_SERIES {
            break;
        }
        total += series(child);
    }
    total
}
