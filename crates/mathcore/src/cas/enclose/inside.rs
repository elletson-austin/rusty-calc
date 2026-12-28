//! What a function does on the *part* of a range where it has a value (docs/design/
//! confidence.md §5, "V1 at a domain's edge"): √x over [−1, 4] is [0, 2], and ln x over it
//! is everything up to ln 4. `value` (the parent) can say nothing there, since it also
//! promises the function has a value all over the range; nothing here promises that, so
//! all it can prove is that there is no zero. `cas/certify.rs` discards boxes by it.
//!
//! An end may be infinite (ln near 0), so these bounds are a type of their own, and
//! `Interval`, which everything else does arithmetic with, stays finite.
//!
//! A product with an infinite end is the hull of the real products: 0·∞ is 0, since each
//! factor is a finite number.

use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, Func, Func2, children};
use crate::lang::number::Number;

use super::{Fail, call, value};

/// The most whole numbers an exponent may run through over a negative base before nothing
/// is said of the power there.
const MAX_WHOLE: u32 = 4;

/// An end of `Reach`; the order is the order of the variants.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    /// −∞
    Below,
    At(Rational),
    /// +∞
    Above,
}

impl End {
    const ZERO: End = End::At(Rational::ZERO);

    fn neg(self) -> End {
        match self {
            End::Below => End::Above,
            End::At(q) => End::At(-&q),
            End::Above => End::Below,
        }
    }
}

/// Every value taken is from `lo` to `hi`. Never empty: a function with no value at all is
/// `Fail::Undefined`.
#[derive(Debug, Clone)]
struct Reach {
    lo: End,
    hi: End,
}

impl Reach {
    const ALL: Reach = Reach { lo: End::Below, hi: End::Above };

    fn of(x: &Interval) -> Reach {
        Reach { lo: End::At(x.lo().clone()), hi: End::At(x.hi().clone()) }
    }

    fn point(q: Rational) -> Reach {
        Reach { lo: End::At(q.clone()), hi: End::At(q) }
    }

    fn finite(&self) -> Option<Interval> {
        if let (End::At(lo), End::At(hi)) = (&self.lo, &self.hi) {
            Interval::new(lo.clone(), hi.clone())
        } else {
            None
        }
    }

    fn neg(self) -> Reach {
        Reach { lo: self.hi.neg(), hi: self.lo.neg() }
    }

    fn abs(self) -> Reach {
        if self.lo >= End::ZERO {
            self
        } else if self.hi <= End::ZERO {
            self.neg()
        } else {
            Reach { lo: End::ZERO, hi: self.lo.neg().max(self.hi) }
        }
    }

    fn hull(self, other: Reach) -> Reach {
        Reach { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }
}

/// What is proven of the zeros of a function on a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inside {
    /// It has no value anywhere on the range.
    Nowhere,
    /// Wherever on the range it has a value, that value isn't 0.
    NonZero,
    /// It may be 0 somewhere (or the bounds are too wide to say).
    MayVanish,
}

/// Where `e`, with `t` on `range`, may be 0. `Err` for a function with no bounds here.
pub(crate) fn zeros_inside(e: &Expr, p: Precision, t: &str, range: &Interval) -> Result<Inside, Fail> {
    // ln t and √t anywhere in e: e has no value for t < 0, so nothing is read there
    let clipped;
    let mut range = range;
    if starts_at_zero(e, t) && range.lo().signum() < 0 {
        match Interval::new(Rational::ZERO, range.hi().clone()) {
            Some(part) => clipped = part,
            None => return Ok(Inside::Nowhere),
        }
        range = &clipped;
    }
    match reach(e, &At { p, t, x: range }) {
        Ok(r) if r.lo > End::ZERO || r.hi < End::ZERO => Ok(Inside::NonZero),
        Ok(_) | Err(Fail::Maybe) => Ok(Inside::MayVanish),
        Err(Fail::Undefined) => Ok(Inside::Nowhere),
        Err(Fail::Never) => Err(Fail::Never),
    }
}

/// Whether `e` takes a logarithm or square root of `t` itself.
fn starts_at_zero(e: &Expr, t: &str) -> bool {
    if let Expr::Call(Func::Ln | Func::Log | Func::Sqrt, u) = e
        && matches!(&**u, Expr::Var(v) if v.as_str() == t)
    {
        return true;
    }
    children(e).into_iter().any(|child| starts_at_zero(child, t))
}

/// The variable, its range and the working size.
struct At<'a> {
    p: Precision,
    t: &'a str,
    x: &'a Interval,
}

/// Bounds on `e` where it has a value. It only dispatches: the recursion's frames stay
/// small (derivatives.md, "derivative's stack").
fn reach(e: &Expr, at: &At) -> Result<Reach, Fail> {
    match e {
        Expr::Num(Number::Exact(q)) => Ok(Reach::point(q.clone())),
        Expr::Const(Constant::Pi | Constant::E) => constant(e, at.p),
        Expr::Var(v) if v.as_str() == at.t => Ok(Reach::of(at.x)),
        Expr::Neg(a) => reach(a, at).map(Reach::neg),
        Expr::Bin(BinOp::Pow, a, b) => power(a, b, at),
        Expr::Bin(op, a, b) => binary(*op, a, b, at),
        Expr::Call(f, a) => of_call(*f, reach(a, at)?, at.p),
        Expr::Call2(f, a, b) => of_call2(*f, a, b, at),
        Expr::Num(Number::Approx(_))
        | Expr::Const(Constant::I | Constant::Inf)
        | Expr::Var(_)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Err(Fail::Never),
    }
}

#[inline(never)]
fn constant(e: &Expr, p: Precision) -> Result<Reach, Fail> {
    value(e, p, None).map(|v| Reach::of(&v))
}

#[inline(never)]
fn binary(op: BinOp, a: &Expr, b: &Expr, at: &At) -> Result<Reach, Fail> {
    let (a, b) = (reach(a, at)?, reach(b, at)?);
    match op {
        BinOp::Add => Ok(add(&a, &b, at.p)),
        BinOp::Sub => Ok(add(&a, &b.neg(), at.p)),
        BinOp::Mul => Ok(mul(&a, &b, at.p)),
        BinOp::Div => Ok(mul(&a, &recip(b, at.p)?, at.p)),
        BinOp::Pow => unreachable!("a power has its own function"),
    }
}

#[inline(never)]
fn of_call2(f: Func2, a: &Expr, b: &Expr, at: &At) -> Result<Reach, Fail> {
    let (a, b) = (reach(a, at)?, reach(b, at)?);
    match f {
        Func2::Min => Ok(Reach { lo: a.lo.min(b.lo), hi: a.hi.min(b.hi) }),
        Func2::Max => Ok(Reach { lo: a.lo.max(b.lo), hi: a.hi.max(b.hi) }),
        Func2::Polygamma | Func2::Beta | Func2::BesselJ => Err(Fail::Never),
    }
}

fn add(a: &Reach, b: &Reach, p: Precision) -> Reach {
    let sum = |x: &Rational, y: &Rational| p.add(&Interval::point(x.clone()), &Interval::point(y.clone()));
    let lo = if let (End::At(x), End::At(y)) = (&a.lo, &b.lo) {
        sum(x, y).map_or(End::Below, |s| End::At(s.lo().clone()))
    } else {
        End::Below
    };
    let hi = if let (End::At(x), End::At(y)) = (&a.hi, &b.hi) {
        sum(x, y).map_or(End::Above, |s| End::At(s.hi().clone()))
    } else {
        End::Above
    };
    Reach { lo, hi }
}

/// The product of two ends, rounded down and up.
fn product(x: &End, y: &End, p: Precision) -> Reach {
    if *x == End::ZERO || *y == End::ZERO {
        Reach::point(Rational::ZERO)
    } else if let (End::At(x), End::At(y)) = (x, y) {
        let found = p.mul(&Interval::point(x.clone()), &Interval::point(y.clone()));
        found.map_or(Reach::ALL, |v| Reach::of(&v))
    } else if (*x > End::ZERO) == (*y > End::ZERO) {
        Reach { lo: End::Above, hi: End::Above }
    } else {
        Reach { lo: End::Below, hi: End::Below }
    }
}

fn mul(a: &Reach, b: &Reach, p: Precision) -> Reach {
    if let (Some(a), Some(b)) = (a.finite(), b.finite()) {
        return p.mul(&a, &b).map_or(Reach::ALL, |v| Reach::of(&v));
    }
    product(&a.lo, &b.lo, p)
        .hull(product(&a.lo, &b.hi, p))
        .hull(product(&a.hi, &b.lo, p))
        .hull(product(&a.hi, &b.hi, p))
}

/// 1/a, over the part of `a` that isn't 0.
fn recip(a: Reach, p: Precision) -> Result<Reach, Fail> {
    if a.lo == End::ZERO && a.hi == End::ZERO {
        return Err(Fail::Undefined);
    }
    let of = |q: &Rational| p.recip(&Interval::point(q.clone()));
    if a.lo >= End::ZERO {
        let lo = match &a.hi {
            End::At(h) => of(h).map_or(End::ZERO, |v| End::At(v.lo().clone())),
            End::Below | End::Above => End::ZERO,
        };
        let hi = match &a.lo {
            End::At(l) => of(l).map_or(End::Above, |v| End::At(v.hi().clone())),
            End::Below | End::Above => End::Above,
        };
        Ok(Reach { lo, hi })
    } else if a.hi <= End::ZERO {
        Ok(recip(a.neg(), p)?.neg())
    } else {
        Ok(Reach::ALL)
    }
}

/// An increasing function end by end: `at` bounds its value at a number, `below` and
/// `above` are its limits, taken where an end is infinite or has no bounds.
fn increasing(a: &Reach, at: impl Fn(&Rational) -> Option<Interval>, below: End, above: End) -> Reach {
    let lo = match &a.lo {
        End::At(q) => at(q).map_or_else(|| below.clone(), |v| End::At(v.lo().clone())),
        End::Below | End::Above => below,
    };
    let hi = match &a.hi {
        End::At(q) => at(q).map_or_else(|| above.clone(), |v| End::At(v.hi().clone())),
        End::Below | End::Above => above,
    };
    Reach { lo, hi }
}

/// The part of `a` from `lo` to `hi` (a function's domain).
fn clipped(a: Reach, lo: End, hi: End) -> Result<Reach, Fail> {
    let a = Reach { lo: a.lo.max(lo), hi: a.hi.min(hi) };
    if a.lo <= a.hi { Ok(a) } else { Err(Fail::Undefined) }
}

/// `f` over the part of `a` inside its domain.
#[inline(never)]
fn of_call(f: Func, a: Reach, p: Precision) -> Result<Reach, Fail> {
    let at = |q: &Rational| call(f, &Interval::point(q.clone()), p).ok();
    let whole = |k: i128| End::At(Rational::integer(k));
    // sin, cos, tan and their like: only a finite range is read
    let periodic = |a: &Reach| a.finite().and_then(|x| call(f, &x, p).ok()).map(|v| Reach::of(&v));
    Ok(match f {
        Func::Sin | Func::Cos => periodic(&a).unwrap_or(Reach { lo: whole(-1), hi: whole(1) }),
        Func::Tan | Func::Cot | Func::Sec | Func::Csc => periodic(&a).unwrap_or(Reach::ALL),
        Func::Exp => increasing(&a, at, End::ZERO, End::Above),
        Func::Ln | Func::Log => {
            if a.hi <= End::ZERO {
                return Err(Fail::Undefined);
            }
            increasing(&a, at, End::Below, End::Above)
        }
        Func::Sqrt => increasing(&clipped(a, End::ZERO, End::Above)?, at, End::ZERO, End::Above),
        Func::Cbrt | Func::Sinh | Func::Floor | Func::Ceil => increasing(&a, at, End::Below, End::Above),
        Func::Cosh => increasing(&a.abs(), at, whole(1), End::Above),
        Func::Tanh | Func::Sign => increasing(&a, at, whole(-1), whole(1)),
        Func::Atan => increasing(&a, at, whole(-2), whole(2)),
        Func::Abs => a.abs(),
        Func::Asin => {
            let a = clipped(a, whole(-1), whole(1))?;
            increasing(&a, |q| asin_at(q, p), whole(-2), whole(2))
        }
        // acos is decreasing: acos(−u) is increasing in u
        Func::Acos => {
            let a = clipped(a, whole(-1), whole(1))?.neg();
            increasing(&a, |u| acos_at(&-u, p), End::ZERO, whole(4))
        }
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
    })
}

/// asin q, also at the ends of its domain, where `call` has no enclosure: ±π/2.
fn asin_at(q: &Rational, p: Precision) -> Option<Interval> {
    if *q == Rational::ONE || *q == -&Rational::ONE {
        let half = Rational::new(q.signum().into(), 2)?;
        return p.mul(&p.pi()?, &Interval::point(half));
    }
    call(Func::Asin, &Interval::point(q.clone()), p).ok()
}

/// acos q, also 0 at 1 and π at −1.
fn acos_at(q: &Rational, p: Precision) -> Option<Interval> {
    if *q == Rational::ONE {
        Some(Interval::point(Rational::ZERO))
    } else if *q == -&Rational::ONE {
        p.pi()
    } else {
        call(Func::Acos, &Interval::point(q.clone()), p).ok()
    }
}

/// a^k for a whole number k.
fn whole_power(a: Reach, k: i64, p: Precision) -> Result<Reach, Fail> {
    if k == 0 {
        return Ok(Reach::point(Rational::ONE));
    }
    let (a, k) = if k < 0 { (recip(a, p)?, k.checked_neg().ok_or(Fail::Maybe)?) } else { (a, k) };
    let (a, least) = if k % 2 == 0 { (a.abs(), End::ZERO) } else { (a, End::Below) };
    Ok(increasing(&a, |q| p.pow(&Interval::point(q.clone()), k), least, End::Above))
}

/// aᵇ where it has a value. A constant whole b is repeated multiplication. Otherwise it is
/// e^(b·ln a) where a > 0, then 0 or 1 where a = 0, then, where a < 0, the powers by the
/// whole numbers b passes (x^x is (−2)^(−2) at −2).
///
/// When a is the variable itself, b is only read where a has that sign, so that x^x stays
/// bounded near 0. That is two readings of b, each on a range of one sign, where the next
/// level splits nothing: the work stays linear in the tower's height.
#[inline(never)]
fn power(a: &Expr, b: &Expr, at: &At) -> Result<Reach, Fail> {
    let base = reach(a, at)?;
    if let Some(k) = whole_constant(b, at.p) {
        return whole_power(base, k, at.p);
    }
    let splits =
        matches!(a, Expr::Var(v) if v.as_str() == at.t) && at.x.lo().signum() < 0 && at.x.hi().signum() > 0;
    let (positive, negative) = if splits {
        let above = Interval::new(Rational::ZERO, at.x.hi().clone()).ok_or(Fail::Maybe)?;
        let below = Interval::new(at.x.lo().clone(), Rational::ZERO).ok_or(Fail::Maybe)?;
        (reach(b, &At { x: &above, ..*at }), reach(b, &At { x: &below, ..*at }))
    } else {
        let exponent = reach(b, at);
        (exponent.clone(), exponent)
    };
    let mut found: Option<Reach> = None;
    let mut join = |part: Reach| {
        found = Some(match found.take() {
            Some(so_far) => so_far.hull(part),
            None => part,
        });
    };
    if base.hi > End::ZERO
        && let Some(exponent) = defined(positive.clone())?
    {
        join(positive_power(&base, &exponent, at.p));
    }
    if base.lo <= End::ZERO && base.hi >= End::ZERO {
        let at_zero = if base.hi > End::ZERO { positive } else { negative.clone() };
        if let Some(exponent) = defined(at_zero)? {
            if exponent.hi > End::ZERO {
                join(Reach::point(Rational::ZERO));
            }
            if exponent.lo <= End::ZERO && exponent.hi >= End::ZERO {
                join(Reach::point(Rational::ONE));
            }
        }
    }
    if base.lo < End::ZERO
        && let Some(exponent) = defined(negative)?
    {
        let base = Reach { lo: base.lo, hi: base.hi.min(End::ZERO) };
        negative_power(&base, &exponent, at.p, &mut join)?;
    }
    found.ok_or(Fail::Undefined)
}

/// b as a whole number, when it has no variable and is exactly one.
fn whole_constant(b: &Expr, p: Precision) -> Option<i64> {
    let b = value(b, p, None).ok()?;
    if b.lo() != b.hi() {
        return None;
    }
    b.lo().to_integer()?.to_i64()
}

/// `None` for an exponent with no value anywhere.
fn defined(exponent: Result<Reach, Fail>) -> Result<Option<Reach>, Fail> {
    match exponent {
        Ok(r) => Ok(Some(r)),
        Err(Fail::Undefined) => Ok(None),
        Err(why) => Err(why),
    }
}

/// e^(b·ln a) over the a > 0 of `base`, which has some.
fn positive_power(base: &Reach, exponent: &Reach, p: Precision) -> Reach {
    let ln = |q: &Rational| p.ln(&Interval::point(q.clone()));
    let log = increasing(base, ln, End::Below, End::Above);
    let exp = |q: &Rational| p.exp(&Interval::point(q.clone()));
    increasing(&mul(exponent, &log, p), exp, End::ZERO, End::Above)
}

/// The powers of the a ≤ 0 of `base` by each whole number `exponent` passes.
fn negative_power(
    base: &Reach,
    exponent: &Reach,
    p: Precision,
    join: &mut impl FnMut(Reach),
) -> Result<(), Fail> {
    let Some(range) = exponent.finite() else {
        join(Reach::ALL);
        return Ok(());
    };
    // the first whole number at or above the low end
    let first = (-range.lo()).floor().and_then(|k| k.to_i64()).and_then(i64::checked_neg);
    let (Some(first), Some(last)) = (first, range.hi().floor().and_then(|k| k.to_i64())) else {
        join(Reach::ALL);
        return Ok(());
    };
    if last.saturating_sub(first) >= i64::from(MAX_WHOLE) {
        join(Reach::ALL);
        return Ok(());
    }
    for k in first..=last {
        match whole_power(base.clone(), k, p) {
            Ok(v) => join(v),
            // 0 to a negative power
            Err(Fail::Undefined) => {}
            Err(why) => return Err(why),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ranges' ends, in quarters: each domain's edge is among them.
    const ENDS: [i128; 13] = [-20, -12, -8, -6, -4, -2, 0, 2, 4, 6, 8, 12, 20];

    fn ranges() -> impl Iterator<Item = (Interval, Vec<f64>)> {
        let q = |k: i128| Rational::new(k, 4).expect("4 isn't 0");
        ENDS.iter().flat_map(move |&lo| {
            ENDS.iter().filter(move |&&hi| lo <= hi).map(move |&hi| {
                let range = Interval::new(q(lo), q(hi)).expect("a range runs up");
                let (lo, hi) = (lo as f64 / 4.0, hi as f64 / 4.0);
                // the ends, every quarter (so 0, ±1 and whole numbers), and points by the ends
                let mut xs: Vec<f64> = (0..=64).map(|i| lo + (hi - lo) * f64::from(i) / 64.0).collect();
                xs.extend((-20..=20).map(|k| f64::from(k) / 4.0).filter(|x| (lo..=hi).contains(x)));
                xs.extend([lo + 1e-9, hi - 1e-9, -1e-9, 1e-9].into_iter().filter(|x| (lo..=hi).contains(x)));
                (range, xs)
            })
        })
    }

    fn holds(r: &Reach, v: f64) -> bool {
        let slack = 1e-9 * v.abs().max(1.0);
        let above = match &r.lo {
            End::Below => true,
            End::At(q) => q.to_f64() <= v + slack,
            End::Above => false,
        };
        let below = match &r.hi {
            End::Above => true,
            End::At(q) => q.to_f64() >= v - slack,
            End::Below => false,
        };
        above && below
    }

    /// Every value `f` takes on a range is within its bounds there.
    fn check(name: &str, e: &Expr, f: impl Fn(f64) -> f64) {
        for (range, xs) in ranges() {
            let p = Precision::new(48);
            let found = reach(e, &At { p, t: "x", x: &range });
            for x in xs {
                let v = f(x);
                if !v.is_finite() {
                    continue;
                }
                match &found {
                    Ok(r) => assert!(holds(r, v), "{name} at {x} is {v}, not in {r:?} over {range:?}"),
                    Err(why) => assert_eq!(*why, Fail::Maybe, "{name} at {x} is {v} over {range:?}"),
                }
            }
        }
    }

    #[test]
    fn every_function_stays_in_its_bounds() {
        let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
        let functions: [(Func, &dyn Fn(f64) -> f64); 22] = [
            (Func::Sin, &f64::sin),
            (Func::Cos, &f64::cos),
            (Func::Tan, &f64::tan),
            (Func::Cot, &|v| 1.0 / v.tan()),
            (Func::Sec, &|v| 1.0 / v.cos()),
            (Func::Csc, &|v| 1.0 / v.sin()),
            (Func::Exp, &f64::exp),
            (Func::Ln, &f64::ln),
            (Func::Sqrt, &f64::sqrt),
            (Func::Cbrt, &f64::cbrt),
            (Func::Sinh, &f64::sinh),
            (Func::Cosh, &f64::cosh),
            (Func::Tanh, &f64::tanh),
            (Func::Atan, &f64::atan),
            (Func::Abs, &f64::abs),
            (Func::Asin, &f64::asin),
            (Func::Acos, &f64::acos),
            (Func::Floor, &f64::floor),
            (Func::Ceil, &f64::ceil),
            (Func::Sign, &sign),
            (Func::Log, &f64::ln),
            (Func::Exp, &f64::exp),
        ];
        for (func, f) in functions {
            let e = Expr::Call(func, Box::new(Expr::var("x")));
            check(func.name(), &e, f);
            // and of an argument that is unbounded near 0
            let inverse = Expr::bin(BinOp::Div, Expr::int(1), Expr::var("x"));
            let inverse = Expr::Call(func, Box::new(inverse));
            check(func.name(), &inverse, |x| if x == 0.0 { f64::NAN } else { f(1.0 / x) });
        }
    }

    #[test]
    fn powers_and_arithmetic_stay_in_their_bounds() {
        let x = || Expr::var("x");
        let n = Expr::int;
        let q = |a, b| Expr::bin(BinOp::Div, n(a), n(b));
        let bin = Expr::bin;
        use BinOp::{Add, Div, Mul, Pow, Sub};
        let ln = |u: Expr| Expr::Call(Func::Ln, Box::new(u));
        // f64's powf is the program's power: NaN for a negative base and a fraction
        check("x^x", &bin(Pow, x(), x()), |v| v.powf(v));
        check("x^-x", &bin(Pow, x(), Expr::Neg(Box::new(x()))), |v| v.powf(-v));
        check("x^x^x", &bin(Pow, x(), bin(Pow, x(), x())), |v| v.powf(v.powf(v)));
        check("x^(x-1)", &bin(Pow, x(), bin(Sub, x(), n(1))), |v| v.powf(v - 1.0));
        check("(x-1)^x", &bin(Pow, bin(Sub, x(), n(1)), x()), |v| (v - 1.0).powf(v));
        check("2^x", &bin(Pow, n(2), x()), |v| 2f64.powf(v));
        check("(-2)^x", &bin(Pow, n(-2), x()), |v| (-2f64).powf(v));
        check("0^x", &bin(Pow, n(0), x()), |v| 0f64.powf(v));
        check("x^(1/2)", &bin(Pow, x(), q(1, 2)), |v| v.powf(0.5));
        check("x^(-3/2)", &bin(Pow, x(), q(-3, 2)), |v| v.powf(-1.5));
        check("x^-3", &bin(Pow, x(), n(-3)), |v| v.powi(-3));
        check("x^-2", &bin(Pow, x(), n(-2)), |v| v.powi(-2));
        check("x*ln x", &bin(Mul, x(), ln(x())), |v| v * v.ln());
        check("ln x - 1/x", &bin(Sub, ln(x()), bin(Div, n(1), x())), |v| v.ln() - 1.0 / v);
        check("ln x + 1/(x-1)", &bin(Add, ln(x()), bin(Div, n(1), bin(Sub, x(), n(1)))), |v| {
            v.ln() + 1.0 / (v - 1.0)
        });
        check("ln x * ln(2-x)", &bin(Mul, ln(x()), ln(bin(Sub, n(2), x()))), |v| v.ln() * (2.0 - v).ln());
        check("1/sqrt(x)", &bin(Div, n(1), Expr::Call(Func::Sqrt, Box::new(x()))), |v| 1.0 / v.sqrt());
        let max = Expr::call2(Func2::Max, ln(x()), bin(Div, n(1), x()));
        check("max(ln x, 1/x)", &max, |v| if v > 0.0 { v.ln().max(1.0 / v) } else { f64::NAN });
    }
}
