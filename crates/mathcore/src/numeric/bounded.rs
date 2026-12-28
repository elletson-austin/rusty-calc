//! Values that carry a bound on their error, so that a numeric integral's error reaches
//! the whole expression it is in (analysis.md, "Numeric integrals that know their error").
//! `Bounded` is a third kind of value for `compile.rs`'s one evaluator: arithmetic adds up
//! the errors to first order, and `∫` is `adaptive.rs`'s rule in place of the 64-node one.
//! Over the reals or the complex numbers.
//!
//! The errors are estimates, not proofs, so what comes out is `Verdict::approximate`.

use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::cas::calculus::{expand_calculus, substitute};
use crate::cas::integrate::fades;
use crate::exact::Rational;
use crate::lang::cause::{Cause, IntegralStop};
use crate::lang::error::Result;
use crate::lang::expr::{Expr, Func, Func2, children};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;
use crate::numeric::adaptive::{self, Failure, Fineness, Sample, breakpoints, ordered};
use crate::numeric::alternating;
use crate::numeric::compile::{
    Compiled, Evaluate, Node, compile, compile_complex, eval_node, infinity_as_written, integral_within,
    work_per_sample,
};
use crate::numeric::complex::Complex;
use crate::numeric::scalar::Scalar;

/// The most work one value may take, in node evaluations (a sample counts its integrand's
/// nodes; an integral inside counts its own samples).
pub(crate) const BUDGET: f64 = 30_000_000.0;

/// The same for a value that is worked out again on every change: a constant's, which a
/// slider inside it moves, and a row's in the display column.
pub(crate) const CONSTANT_BUDGET: f64 = 1_000_000.0;

/// The least work a slow tail is tried with (`slow_tail`): for a constant the rule itself
/// may have used up all there was before finding that it doesn't settle.
const TAIL_WORK: f64 = 500_000.0;

/// What is left after a slow tail that was tried with more than was left: no work, and no
/// second time.
const SPENT: f64 = -1e300;

/// The relative error of the special functions (special.rs: 1e-13).
const SPECIAL: f64 = 2e-13;

/// A constant that is only known to within `error` of `value` (definitions/set/uncertain.rs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Known {
    pub(crate) value: Complex,
    pub(crate) error: f64,
}

impl Known {
    pub(crate) fn real(value: f64, error: f64) -> Known {
        Known { value: Complex::new(value, 0.0), error }
    }
}

/// `f`, compiled with slot 0 left to the evaluator and then one input per entry of `inputs`
/// (at least one), at those values with their errors, within a constant's work
/// (numeric/measured.rs). `written` holds the expressions `f` came from.
pub(crate) fn at_inputs(f: &Compiled, written: &[Expr], inputs: &[Known]) -> Verdict<Estimate> {
    let inputs: Vec<(String, Known)> = inputs.iter().map(|&known| (String::new(), known)).collect();
    run::<f64>(f.root(), written, f.slot_count, &inputs, CONSTANT_BUDGET)
        .expect("with an input that has a value there is an estimate")
}

/// A numeric value with the estimate of its error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub value: Complex,
    /// How far the true value may be, as a distance in the plane.
    pub error: f64,
}

/// The value of a closed expression that has a numeric integral in it, with its error:
/// `None` when it has none, and is worked out as any other number. `complex` as for
/// `compile_complex`. Its errors are `compile`'s.
pub fn estimate(expr: &Expr, complex: bool) -> Result<Option<Verdict<Estimate>>> {
    estimate_within(expr, complex, &[], BUDGET)
}

/// `estimate` with a constant's work limit (definitions/set/uncertain.rs): quick enough to be
/// worked out again as a slider moves, or as a line is typed.
pub fn estimate_constant(expr: &Expr, complex: bool) -> Result<Option<Verdict<Estimate>>> {
    estimate_within(expr, complex, &[], CONSTANT_BUDGET)
}

/// `estimate` of an expression in `known`, names each with its value and error: with any of
/// them it has an answer, integral or not.
pub(crate) fn estimate_within(
    expr: &Expr,
    complex: bool,
    known: &[(String, Known)],
    budget: f64,
) -> Result<Option<Verdict<Estimate>>> {
    // one input that nothing names: slot 0, where the work left and the first stop are kept
    let mut inputs = vec![""];
    inputs.extend(known.iter().map(|(name, _)| name.as_str()));
    Ok(if complex || known.iter().any(|(_, known)| known.value.im != 0.0) {
        let compiled = compile_complex(expr, &inputs)?;
        run::<Complex>(compiled.root(), std::slice::from_ref(expr), compiled.slot_count(), known, budget)
    } else {
        let compiled = compile(expr, &inputs)?;
        run::<f64>(compiled.root(), std::slice::from_ref(expr), compiled.slot_count, known, budget)
    })
}

fn run<V: Plain>(
    root: &Node,
    written: &[Expr],
    slot_count: usize,
    known: &[(String, Known)],
    budget: f64,
) -> Option<Verdict<Estimate>>
where
    for<'a> Bounded<'a, V>: Evaluate,
{
    if known.is_empty() && !integral_within(root) {
        return None;
    }
    let mut slots = vec![Bounded::<V>::constant(0.0); slot_count];
    slots[0] = Bounded::constant(budget);
    slots[0].error = 0.0; // how many integrals are around the one being worked out
    slots[0].written = written;
    for (slot, (_, known)) in slots[1..].iter_mut().zip(known) {
        *slot = Bounded::new(V::of(known.value), known.error);
    }
    let result = eval_node(root, &mut slots);
    let value = result.value.complex();
    Some(match slots[0].stop {
        Some(stop) => cant_tell(stop),
        None if result.error.is_finite() => Verdict::approximate(Estimate { value, error: result.error }),
        None => cant_tell(IntegralStop::NoDigits),
    })
}

fn cant_tell(stop: IntegralStop) -> Verdict<Estimate> {
    Verdict::CantTell(Cause::NumericIntegral(stop).into())
}

/// The plain values errors are added to: `f64` and `Complex`.
pub(super) trait Plain: Scalar {
    fn complex(self) -> Complex;
    fn of(z: Complex) -> Self;
}

impl Plain for f64 {
    fn complex(self) -> Complex {
        Complex::new(self, 0.0)
    }

    fn of(z: Complex) -> f64 {
        z.re
    }
}

impl Plain for Complex {
    fn complex(self) -> Complex {
        self
    }

    fn of(z: Complex) -> Complex {
        z
    }
}

fn size<V: Plain>(v: V) -> f64 {
    v.complex().abs()
}

fn infinite<V: Plain>(v: V) -> bool {
    let z = v.complex();
    z.re.is_infinite() || z.im.is_infinite()
}

fn finite<V: Plain>(v: V) -> bool {
    let z = v.complex();
    z.re.is_finite() && z.im.is_finite()
}

/// `scale · error`, 0 for no error however large the scale.
fn times(scale: f64, error: f64) -> f64 {
    if error == 0.0 { 0.0 } else { scale * error }
}

/// A value and a bound on its distance from the true one. `stop` is only used in slot 0.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bounded<'a, V> {
    value: V,
    error: f64,
    stop: Option<IntegralStop>,
    /// The expressions that were compiled, for the proof a slow tail needs: slot 0's only.
    written: &'a [Expr],
}

impl<'a, V: Plain> Bounded<'a, V> {
    fn new(value: V, error: f64) -> Bounded<'a, V> {
        Bounded { value, error, stop: None, written: &[] }
    }

    /// The result of one operation: the errors carried through it, and its own rounding.
    /// Where it has no finite value and an input wasn't known exactly, nothing is known.
    fn rounded(value: V, carried: f64) -> Bounded<'a, V> {
        let error = if finite(value) {
            carried + 2.0 * f64::EPSILON * size(value)
        } else if carried == 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
        Bounded::new(value, if error.is_nan() { f64::INFINITY } else { error })
    }

    /// A sum's or a product's. Neither makes a pole, so one too large to hold, from parts
    /// whose errors are bounded, is an overflow: certainly huge, nothing uncertain about it.
    fn joined(value: V, a: Bounded<'a, V>, b: Bounded<'a, V>, carried: f64) -> Bounded<'a, V> {
        if infinite(value) && a.error.is_finite() && b.error.is_finite() {
            Bounded::new(value, 0.0)
        } else {
            Bounded::rounded(value, carried)
        }
    }

    /// How far `f` moves when `self` moves by its error. 0 for an overflow: `at` infinite,
    /// and still infinite wherever it moves to (a pole is finite beside itself).
    fn spread(self, at: V, f: impl Fn(V) -> V) -> f64 {
        if self.error == 0.0 {
            return 0.0;
        }
        let z = self.value.complex();
        // no less than an ulp, or the move is lost
        let step = self.error.max(2.0 * f64::EPSILON * z.abs()).max(f64::MIN_POSITIVE);
        // a real number stays real: its error is along the line
        let ways: &[(f64, f64)] = if z.im == 0.0 {
            &[(1.0, 0.0), (-1.0, 0.0), (0.5, 0.0), (-0.5, 0.0)]
        } else {
            &[(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        };
        let (mut most, mut any, mut overflow) = (0.0_f64, false, infinite(at));
        for (re, im) in ways {
            let moved = f(V::of(Complex::new(z.re + re * step, z.im + im * step)));
            overflow &= infinite(moved);
            // a move off the domain says nothing
            if finite(moved) {
                any = true;
                most = most.max((moved.complex() - at.complex()).abs());
            }
        }
        if overflow {
            0.0
        } else if any {
            most
        } else {
            f64::INFINITY
        }
    }
}

impl<'a, V: Plain> Add for Bounded<'a, V> {
    type Output = Bounded<'a, V>;
    fn add(self, other: Bounded<'a, V>) -> Bounded<'a, V> {
        Bounded::joined(self.value + other.value, self, other, self.error + other.error)
    }
}

impl<'a, V: Plain> Sub for Bounded<'a, V> {
    type Output = Bounded<'a, V>;
    fn sub(self, other: Bounded<'a, V>) -> Bounded<'a, V> {
        Bounded::joined(self.value - other.value, self, other, self.error + other.error)
    }
}

impl<'a, V: Plain> Mul for Bounded<'a, V> {
    type Output = Bounded<'a, V>;
    fn mul(self, other: Bounded<'a, V>) -> Bounded<'a, V> {
        let carried = times(size(self.value), other.error)
            + times(size(other.value), self.error)
            + times(self.error, other.error);
        Bounded::joined(self.value * other.value, self, other, carried)
    }
}

impl<'a, V: Plain> Div for Bounded<'a, V> {
    type Output = Bounded<'a, V>;
    fn div(self, other: Bounded<'a, V>) -> Bounded<'a, V> {
        let value = self.value / other.value;
        let below = size(other.value);
        let carried = if other.error == 0.0 && infinite(other.value) {
            // an overflow is past the largest number held, so the quotient is below this
            (size(self.value) + self.error) / f64::MAX
        } else if other.error == 0.0 {
            if self.error == 0.0 { 0.0 } else { self.error / below }
        } else if below > other.error {
            (self.error + times(size(value), other.error)) / (below - other.error)
        } else {
            f64::INFINITY // the divisor may be 0
        };
        Bounded::rounded(value, carried)
    }
}

impl<'a, V: Plain> Neg for Bounded<'a, V> {
    type Output = Bounded<'a, V>;
    fn neg(self) -> Bounded<'a, V> {
        Bounded::new(-self.value, self.error)
    }
}

impl<'a, V: Plain> Scalar for Bounded<'a, V> {
    const ROOT_SUMS_OF_REALS_ONLY: bool = V::ROOT_SUMS_OF_REALS_ONLY;

    fn constant(x: f64) -> Bounded<'a, V> {
        // a whole number is itself; π or 1/3 is rounded
        let error = if x.is_finite() && x != x.trunc() { f64::EPSILON * x.abs() } else { 0.0 };
        Bounded::new(V::constant(x), error)
    }

    fn undefined() -> Bounded<'a, V> {
        Bounded::new(V::undefined(), 0.0)
    }

    fn imaginary() -> Bounded<'a, V> {
        Bounded::new(V::imaginary(), 0.0)
    }

    fn value(self) -> f64 {
        self.value.value()
    }

    fn is_nonzero(self) -> bool {
        self.value.is_nonzero()
    }

    fn is_defined(self) -> bool {
        self.value.is_defined()
    }

    fn real_bound(self) -> Bounded<'a, V> {
        Bounded::new(self.value.real_bound(), self.error)
    }

    fn pow(self, exponent: Bounded<'a, V>) -> Bounded<'a, V> {
        let (u, k) = (self.value, exponent.value);
        let value = u.pow(k);
        let carried = self.spread(value, |u| u.pow(k)) + exponent.spread(value, |k| u.pow(k));
        Bounded::rounded(value, carried)
    }

    fn apply(func: Func, u: Bounded<'a, V>) -> Bounded<'a, V> {
        let value = V::apply(func, u.value);
        let own = match func {
            Func::Gamma | Func::Factorial | Func::Erf | Func::Erfc => SPECIAL * size(value),
            Func::Lgamma | Func::Digamma => SPECIAL * size(value).max(1.0),
            Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Asinh
            | Func::Acosh
            | Func::Atanh
            | Func::Sec
            | Func::Csc
            | Func::Cot
            | Func::Asec
            | Func::Acsc
            | Func::Acot
            | Func::Sech
            | Func::Csch
            | Func::Coth
            | Func::Asech
            | Func::Acsch
            | Func::Acoth
            | Func::Exp
            | Func::Log
            | Func::Ln
            | Func::Sqrt
            | Func::Cbrt
            | Func::Abs
            | Func::Floor
            | Func::Ceil
            | Func::Sign => 0.0,
        };
        Bounded::rounded(value, u.spread(value, |u| V::apply(func, u)) + own)
    }

    fn apply2(func: Func2, a: Bounded<'a, V>, b: Bounded<'a, V>) -> Bounded<'a, V> {
        let value = V::apply2(func, a.value, b.value);
        let own = match func {
            Func2::Min | Func2::Max => 0.0,
            Func2::Polygamma | Func2::Beta | Func2::BesselJ => SPECIAL * size(value) + 1e-16,
        };
        let carried = a.spread(value, |a| V::apply2(func, a, b.value))
            + b.spread(value, |b| V::apply2(func, a.value, b));
        Bounded::rounded(value, carried + own)
    }
}

impl<'a, V: Plain> Evaluate for Bounded<'a, V> {
    fn integrate(
        f: &Node,
        slot: usize,
        lo: &Node,
        hi: &Node,
        slots: &mut [Bounded<'a, V>],
    ) -> Bounded<'a, V> {
        let from = eval_node(lo, slots).real_bound();
        let to = eval_node(hi, slots).real_bound();
        if !(infinity_as_written(lo, from.value()) && infinity_as_written(hi, to.value())) {
            return Bounded::undefined();
        }
        integral(f, slot, [from, to], slots)
    }

    fn compared(self, limit: f64, slots: &mut [Bounded<'a, V>]) {
        // rounding alone (2 + 1 = 3) is not doubt; an integral's error is
        let rounding = 8.0 * f64::EPSILON * size(self.value).max(1.0);
        if self.error > rounding && (self.value.value() - limit).abs() <= self.error {
            note(slots, IntegralStop::Undecided);
        }
    }

    fn root_sum(value: f64) -> Bounded<'a, V> {
        // its roots and logarithms are worked out in plain numbers
        Bounded::new(V::constant(value), 1e-12 * value.abs())
    }
}

/// The first stop is the answer's.
fn note<'a, V: Plain>(slots: &mut [Bounded<'a, V>], stop: IntegralStop) {
    slots[0].stop = slots[0].stop.or(Some(stop));
}

/// A piece of a range in the rule's own variable x: t = x, or with an infinite end x in
/// (0, 1], infinity at x = 0, where floating point is finest.
#[derive(Debug, Clone, Copy)]
enum Range {
    Finite,
    /// [a, ∞): t = a + (1 − x)/x.
    Above(f64),
    /// (−∞, b]: t = b − (1 − x)/x.
    Below(f64),
}

/// The pieces of [lo, hi], lo < hi. An infinite end starts 1 past the finite one (past ±1 on
/// the whole line), so that what is singular at the finite end is met in t itself, where
/// floating point is fine enough.
fn pieces(lo: f64, hi: f64) -> Vec<(Range, f64, f64)> {
    let finite = |a: f64, b: f64| (Range::Finite, a, b);
    let above = |a: f64| (Range::Above(a), 0.0, 1.0);
    let below = |b: f64| (Range::Below(b), 0.0, 1.0);
    match (lo.is_finite(), hi.is_finite()) {
        (true, true) => vec![finite(lo, hi)],
        (true, false) => vec![finite(lo, lo + 1.0), above(lo + 1.0)],
        (false, true) => vec![below(hi - 1.0), finite(hi - 1.0, hi)],
        (false, false) => vec![below(-1.0), finite(-1.0, 1.0), above(1.0)],
    }
}

impl Range {
    fn t(self, x: f64) -> f64 {
        match self {
            Range::Finite => x,
            Range::Above(a) => a + (1.0 - x) / x,
            Range::Below(b) => b - (1.0 - x) / x,
        }
    }

    /// f(t)·|dt/dx|. Divided one x at a time: x² underflows before f(t)/x² overflows.
    fn weighted(self, x: f64, y: f64) -> f64 {
        match self {
            Range::Finite => y,
            Range::Above(_) | Range::Below(_) => {
                if y == 0.0 {
                    0.0
                } else {
                    y / x / x
                }
            }
        }
    }

    /// Where the first pieces end, in x. With an infinite end: equal parts of x, and the x of
    /// every scale of t, from the finite end and from 0.
    fn points(self, lo: f64, hi: f64, fineness: Fineness) -> Vec<f64> {
        // the finite end, as a distance in the direction of infinity
        let a = match self {
            Range::Finite => return breakpoints(lo, hi, fineness),
            Range::Above(a) => a,
            Range::Below(b) => -b,
        };
        let mut distances = vec![-a];
        for scale in fineness.scales() {
            distances.extend([scale, scale - a, -scale - a]);
        }
        let mut points = breakpoints(0.0, 1.0, fineness);
        points.extend(distances.into_iter().filter(|d| *d > 0.0).map(|d| 1.0 / (1.0 + d)));
        ordered(points, 0.0, 1.0)
    }
}

/// ∫ from `ends[0]` to `ends[1]` of f by the adaptive rule, the bounds' own errors counted.
/// Out of `eval_node`'s frame.
#[inline(never)]
fn integral<'a, V: Plain>(
    f: &Node,
    slot: usize,
    ends: [Bounded<'a, V>; 2],
    slots: &mut [Bounded<'a, V>],
) -> Bounded<'a, V>
where
    Bounded<'a, V>: Evaluate,
{
    let [from, to] = [ends[0].value(), ends[1].value()];
    if from.is_nan() || to.is_nan() || (from == to && from.is_infinite()) {
        return Bounded::undefined();
    }
    let turned = from > to;
    let [lo, hi] = if turned { [to, from] } else { [from, to] };
    let (mut value, mut error) = (Complex::new(0.0, 0.0), 0.0);
    if lo != hi {
        let mut zeros = None;
        let mut seen = false;
        for (range, a, b) in pieces(lo, hi) {
            if a == b {
                continue;
            }
            match adaptive_over(f, slot, range, [a, b], slots) {
                Ok(found) => {
                    value = value + found.value;
                    error += found.error;
                    seen = true;
                }
                Err(Failure::AllZero) => zeros = Some(Failure::AllZero),
                Err(failure) => {
                    if let Some(found) = slow_tail(f, slot, range, failure, slots) {
                        value = value + found.value;
                        error += found.error;
                        seen = true;
                        continue;
                    }
                    if let Some(stop) = stop_of(failure, range) {
                        note(slots, stop);
                    }
                    return Bounded::undefined();
                }
            }
        }
        // 0 at every point of every piece. Inside another integral that is no failure: an
        // integrand may well be 0 for some value of the outer variable (s·t at t = 0), and
        // if it is for all of them, the outer one says so.
        if !seen && zeros.is_some() && slots[0].error == 0.0 {
            note(slots, IntegralStop::AllZero);
            return Bounded::undefined();
        }
    }
    // an end that is only known so far moves the integral by f there, for that far
    for end in ends {
        if end.error > 0.0 && end.value().is_finite() {
            error += 2.0 * end.error * height_near(f, slot, end, slots);
        }
    }
    let value = if turned { -value } else { value };
    Bounded::new(V::of(value), error)
}

/// The largest |f| at a bound and at the ends of its error.
#[inline(never)]
fn height_near<'a, V: Plain>(f: &Node, slot: usize, end: Bounded<'a, V>, slots: &mut [Bounded<'a, V>]) -> f64
where
    Bounded<'a, V>: Evaluate,
{
    let mut height = None;
    for t in [end.value() - end.error, end.value(), end.value() + end.error] {
        slots[slot] = Bounded::new(V::constant(t), 0.0);
        let y = size(eval_node(f, slots).value);
        if y.is_finite() {
            height = Some(y.max(height.unwrap_or(0.0)));
        }
    }
    height.unwrap_or(f64::INFINITY)
}

#[inline(never)]
fn adaptive_over<'a, V: Plain>(
    f: &Node,
    slot: usize,
    range: Range,
    [lo, hi]: [f64; 2],
    slots: &mut [Bounded<'a, V>],
) -> std::result::Result<adaptive::Integral, Failure>
where
    Bounded<'a, V>: Evaluate,
{
    let around = slots[0].error;
    let fineness = if around > 0.0 {
        Fineness::Coarse
    } else if integral_within(f) {
        Fineness::Medium
    } else {
        Fineness::Fine
    };
    let points = range.points(lo, hi, fineness);
    let work = work_per_sample(f);
    slots[0].error = around + 1.0;
    let mut sample = |x: f64| {
        let y = sample_at(f, slot, range.t(x), work, slots)?;
        let z = y.value;
        Some(Sample {
            value: Complex::new(range.weighted(x, z.re), range.weighted(x, z.im)),
            error: range.weighted(x, y.error),
        })
    };
    let found = adaptive::integrate(&points, &mut sample);
    slots[0].error = around;
    found
}

/// f at t, counted against the work left; `None` when there is none, or an integral inside
/// has stopped.
fn sample_at<'a, V: Plain>(
    f: &Node,
    slot: usize,
    t: f64,
    work: f64,
    slots: &mut [Bounded<'a, V>],
) -> Option<Sample>
where
    Bounded<'a, V>: Evaluate,
{
    if slots[0].stop.is_some() {
        return None;
    }
    let left = slots[0].value.complex().re - work;
    slots[0].value = V::constant(left);
    if left < 0.0 {
        note(slots, IntegralStop::TooCostly);
        return None;
    }
    slots[slot] = Bounded::new(V::constant(t), 0.0);
    let y = eval_node(f, slots);
    if slots[0].stop.is_some() {
        return None;
    }
    Some(Sample { value: y.value.complex(), error: y.error })
}

/// An infinite piece the rule couldn't settle, as an alternating series of lobes
/// (`alternating.rs`), when it is seen to be one: for an integral inside no other. `None`
/// leaves the rule's own failure to be said.
#[inline(never)]
fn slow_tail<'a, V: Plain>(
    f: &Node,
    slot: usize,
    range: Range,
    failure: Failure,
    slots: &mut [Bounded<'a, V>],
) -> Option<adaptive::Integral>
where
    Bounded<'a, V>: Evaluate,
{
    let (start, way) = match range {
        Range::Finite => return None,
        Range::Above(a) => (a, 1.0),
        Range::Below(b) => (b, -1.0),
    };
    let unsettled = match failure {
        Failure::NotSettling(_) | Failure::TooManyPieces => true,
        // out of work, not stopped by an integral inside
        Failure::Stopped => matches!(slots[0].stop, Some(IntegralStop::TooCostly)),
        Failure::Undefined(_) | Failure::AllZero => false,
    };
    let left = slots[0].value.value();
    if !unsettled || slots[0].error > 0.0 || left <= SPENT {
        return None;
    }
    // the lobes' sum is given only for an integral proven to converge
    let below: Vec<f64> = slots[..slot].iter().map(|s| s.value.complex().re).collect();
    if !proven_to_fade(slots[0].written, f, &below, start, way) {
        return None;
    }
    let work = work_per_sample(f);
    let before_tail = slots[0].stop.take();
    slots[0].value = V::constant(left.max(TAIL_WORK));
    slots[0].error = 1.0;
    let mut sample = |u: f64| sample_at(f, slot, start + way * u, work, slots);
    let found = alternating::tail(&mut sample, |sample, zero| {
        adaptive::integrate(&breakpoints(0.0, zero, Fineness::Medium), sample)
    });
    slots[0].error = 0.0;
    if left < TAIL_WORK {
        slots[0].value = V::constant(SPENT);
    }
    // running out of work here is not why there is no value
    slots[0].stop = if found.is_some() { None } else { before_tail };
    found
}

/// Whether the integral whose integrand compiled to `f` is proven to converge out from
/// `start` toward `way`·∞ (`cas/integrate/ends/fades.rs`). The expression is found by
/// compiling each integral that is inside no other. The index of a sum around it is put in
/// at its value, the one in its slot (`below`: the slots before the integral's). An
/// integrand naming anything else, or a constant known only to within an error, doesn't
/// compile, so nothing is proven of it.
#[inline(never)]
fn proven_to_fade(written: &[Expr], f: &Node, below: &[f64], start: f64, way: f64) -> bool {
    // the calculus written out, as compiling does
    let written: Vec<Expr> = written.iter().filter_map(|expr| expand_calculus(expr).ok()).collect();
    let mut found = Vec::new();
    for expr in &written {
        outermost_integrals(expr, &mut Vec::new(), &mut found);
    }
    let Some(from) = Rational::from_f64(start) else { return false };
    let toward = if way > 0.0 { 1 } else { -1 };
    let mut any = false;
    // two that compile alike are one to the rule: each must be proven
    found.into_iter().all(|(integrand, var, indices)| {
        let Some(outside) = below.len().checked_sub(indices.len()) else { return true };
        let mut inputs = vec![""; outside];
        inputs.extend(&indices);
        inputs.push(var);
        let same = compile(integrand, &inputs).is_ok_and(|compiled| compiled.root() == f);
        any |= same;
        !same
            || at_indices(integrand, var, &indices, &below[outside..])
                .is_some_and(|integrand| fades(&integrand, var, &from, toward))
    }) && any
}

/// `integrand` with each index around it at its value. An inner one hides an outer one of
/// the same name, and the variable of integration hides them all.
fn at_indices(integrand: &Expr, var: &str, indices: &[&str], values: &[f64]) -> Option<Expr> {
    let mut put = integrand.clone();
    for (name, &value) in indices.iter().zip(values).rev() {
        if *name != var {
            let value = Expr::Num(Number::Exact(Rational::from_f64(value)?));
            put = substitute(&put, name, &value).ok()?;
        }
    }
    Some(put)
}

/// An integral as (integrand, variable, the indices of the sums around it, outermost first).
type Outermost<'e> = (&'e Expr, &'e str, Vec<&'e str>);

/// Each `integrate()` in `expr` that is inside no other.
fn outermost_integrals<'e>(expr: &'e Expr, indices: &mut Vec<&'e str>, found: &mut Vec<Outermost<'e>>) {
    match expr {
        Expr::Integrate { f, var, lo, hi } => {
            found.push((f, var.as_str(), indices.clone()));
            outermost_integrals(lo, indices, found);
            outermost_integrals(hi, indices, found);
        }
        Expr::Sum { f, var, lo, hi, .. } => {
            outermost_integrals(lo, indices, found);
            outermost_integrals(hi, indices, found);
            indices.push(var.as_str());
            outermost_integrals(f, indices, found);
            indices.pop();
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::RootSum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            for child in children(expr) {
                outermost_integrals(child, indices, found);
            }
        }
    }
}

/// A failure as the answer says it, in the integral's own variable. `None` for a stop that
/// was already noted.
fn stop_of(failure: Failure, range: Range) -> Option<IntegralStop> {
    Some(match failure {
        Failure::Undefined(x) => IntegralStop::Undefined(range.t(x)),
        Failure::NotSettling(x) => IntegralStop::NotSettling(range.t(x)),
        Failure::TooManyPieces => IntegralStop::TooCostly,
        Failure::AllZero => IntegralStop::AllZero,
        Failure::Stopped => return None,
    })
}
