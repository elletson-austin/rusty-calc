//! What the evaluator computes with (O7b): the `Scalar` trait, `f64`'s side of it, and the
//! functions of plain numbers it applies. Split out of `compile.rs` so that `dual.rs`,
//! `complex.rs` and `root_sum.rs` (which `compile` uses, and which are generic over `Scalar`)
//! don't import the evaluator back.

use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::lang::expr::{BinOp, Func, Func2};
use crate::numeric::special;

/// What the evaluator computes with: `f64` for values, `Dual` for a value and a derivative
/// (D1), `Complex` for complex values (docs/design/complex.md). One evaluator, compiled once
/// per type, so the f64 copy is the evaluator as it always was. What differs by type beyond
/// arithmetic is a method here, with the real answer as its default.
pub(crate) trait Scalar:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Neg<Output = Self>
{
    fn constant(x: f64) -> Self;
    /// No value at all: NaN, and with dual numbers no derivative either.
    fn undefined() -> Self;
    /// i. Over the reals there is none (the real compiler refuses it before evaluating).
    fn imaginary() -> Self {
        Self::undefined()
    }
    /// The plain number: what conditions and a sum's bounds are read from. NaN for a value
    /// that isn't real, so ordering it fails.
    fn value(self) -> f64;
    /// Whether it's a finite number other than 0 (a guard's `≠ 0`).
    fn is_nonzero(self) -> bool {
        let v = self.value();
        v.is_finite() && v != 0.0
    }
    /// Whether it's a finite number (a guard's `defined`).
    fn is_defined(self) -> bool {
        self.value().is_finite()
    }
    /// An integral's bound: the integral is along the real line, so a bound must be real.
    fn real_bound(self) -> Self {
        self
    }
    /// `a op b`.
    #[inline]
    fn binary(op: BinOp, a: Self, b: Self) -> Self {
        match op {
            BinOp::Add => a + b,
            BinOp::Sub => a - b,
            BinOp::Mul => a * b,
            BinOp::Div => a / b,
            BinOp::Pow => a.pow(b),
        }
    }
    /// Whether a `rootsum` is read only at real inputs, as a plain number: its logarithms
    /// are chosen to be continuous on the real line (`root_sum.rs`).
    const ROOT_SUMS_OF_REALS_ONLY: bool = false;
    fn pow(self, exponent: Self) -> Self;
    fn apply(func: Func, u: Self) -> Self;
    /// Never called with a NaN value (the evaluator answers NaN first).
    fn apply2(func: Func2, a: Self, b: Self) -> Self;
}

impl Scalar for f64 {
    fn constant(x: f64) -> f64 {
        x
    }

    fn undefined() -> f64 {
        f64::NAN
    }

    fn value(self) -> f64 {
        self
    }

    fn pow(self, exponent: f64) -> f64 {
        self.powf(exponent)
    }

    fn apply(func: Func, u: f64) -> f64 {
        apply(func, u)
    }

    fn apply2(func: Func2, a: f64, b: f64) -> f64 {
        apply2(func, a, b)
    }
}

/// A two-argument function of plain numbers (neither NaN).
pub(crate) fn apply2(func: Func2, a: f64, b: f64) -> f64 {
    match func {
        Func2::Min => a.min(b),
        Func2::Max => a.max(b),
        Func2::Polygamma => special::polygamma(a, b),
        Func2::Beta => special::beta(a, b),
        Func2::BesselJ => special::bessel_j(a, b),
    }
}

/// A one-argument function of a plain number.
pub(crate) fn apply(func: Func, u: f64) -> f64 {
    match func {
        Func::Sin => u.sin(),
        Func::Cos => u.cos(),
        Func::Tan => u.tan(),
        Func::Asin => u.asin(),
        Func::Acos => u.acos(),
        Func::Atan => u.atan(),
        Func::Sinh => u.sinh(),
        Func::Cosh => u.cosh(),
        Func::Tanh => u.tanh(),
        Func::Asinh => u.asinh(),
        Func::Acosh => u.acosh(),
        Func::Atanh => u.atanh(),
        Func::Sec => 1.0 / u.cos(),
        Func::Csc => 1.0 / u.sin(),
        Func::Cot => u.cos() / u.sin(),
        Func::Asec => (1.0 / u).acos(),
        Func::Acsc => (1.0 / u).asin(),
        Func::Acot => std::f64::consts::FRAC_PI_2 - u.atan(),
        Func::Sech => 1.0 / u.cosh(),
        Func::Csch => 1.0 / u.sinh(),
        Func::Coth => 1.0 / u.tanh(),
        Func::Asech => (1.0 / u).acosh(),
        Func::Acsch => (1.0 / u).asinh(),
        Func::Acoth => (1.0 / u).atanh(),
        Func::Exp => u.exp(),
        Func::Log | Func::Ln => u.ln(),
        Func::Sqrt => u.sqrt(),
        Func::Cbrt => u.cbrt(),
        Func::Abs => u.abs(),
        Func::Floor => u.floor(),
        Func::Ceil => u.ceil(),
        // f64::signum(0.0) is 1, but the sign of 0 is 0
        Func::Sign if u == 0.0 || u.is_nan() => u,
        Func::Sign => u.signum(),
        Func::Gamma => special::gamma(u),
        Func::Lgamma => special::lgamma(u),
        Func::Digamma => special::digamma(u),
        Func::Factorial => special::gamma(u + 1.0),
        Func::Erf => special::erf(u),
        Func::Erfc => special::erfc(u),
    }
}
