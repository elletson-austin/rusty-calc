//! Complex numbers. `Complex<S>` is re + i·im over the evaluator's `Scalar`: the value type
//! of the complex evaluator (`Complex`, two f64s; docs/design/complex.md) and what a
//! `rootsum` is evaluated with, since the roots it sums over are complex (I3c2: over `f64`
//! for values and over `Dual` for derivatives at points). `complex_scalar.rs` has what the
//! complex evaluator does with them: the functions on their principal branches.

use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::numeric::scalar::Scalar;

/// re + i·im.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex<S = f64> {
    pub re: S,
    pub im: S,
}

// its methods are the crate's: the bound is never asked of a user of `Complex`
#[allow(private_bounds)]
impl<S: Scalar> Complex<S> {
    pub(crate) fn new(re: S, im: S) -> Complex<S> {
        Complex { re, im }
    }

    pub(crate) fn real(re: S) -> Complex<S> {
        Complex { re, im: S::constant(0.0) }
    }

    /// A constant complex number, its parts plain numbers.
    pub(crate) fn constant(c: Complex<f64>) -> Complex<S> {
        Complex { re: S::constant(c.re), im: S::constant(c.im) }
    }

    /// self^k for a whole k (a negative k divides), by repeated squaring.
    pub(crate) fn powi(self, k: i64) -> Complex<S> {
        let mut base = if k < 0 { Complex::real(S::constant(1.0)) / self } else { self };
        let mut n = k.unsigned_abs();
        let mut result = Complex::real(S::constant(1.0));
        while n > 0 {
            if n & 1 == 1 {
                result = result * base;
            }
            base = base * base;
            n >>= 1;
        }
        result
    }
}

impl Complex<f64> {
    pub(crate) fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The principal logarithm: ln|z| + i·arg z, arg in (−π, π].
    pub(crate) fn ln(self) -> Complex<f64> {
        Complex { re: self.abs().ln(), im: self.im.atan2(self.re) }
    }
}

/// A part this much smaller than the whole value is rounding, not a part: `e^(i·π)` comes out
/// as −1 + 1.2·10⁻¹⁶i.
const ROUNDING: f64 = 1e-14;

impl Complex {
    /// The value with a part that's only rounding dropped (to 0): for showing it, and for
    /// keeping an approximately real constant real.
    #[must_use]
    pub fn without_rounding(self) -> Complex {
        let size = self.abs();
        // beside an infinite part nothing is small
        let part = |x: f64| if size.is_finite() && x.abs() <= ROUNDING * size { 0.0 } else { x };
        Complex { re: part(self.re), im: part(self.im) }
    }
}

impl<S: Scalar> Add for Complex<S> {
    type Output = Complex<S>;
    fn add(self, other: Complex<S>) -> Complex<S> {
        Complex { re: self.re + other.re, im: self.im + other.im }
    }
}

impl<S: Scalar> Sub for Complex<S> {
    type Output = Complex<S>;
    fn sub(self, other: Complex<S>) -> Complex<S> {
        Complex { re: self.re - other.re, im: self.im - other.im }
    }
}

impl<S: Scalar> Mul for Complex<S> {
    type Output = Complex<S>;
    fn mul(self, other: Complex<S>) -> Complex<S> {
        Complex { re: self.re * other.re - self.im * other.im, im: self.re * other.im + self.im * other.re }
    }
}

impl<S: Scalar> Div for Complex<S> {
    type Output = Complex<S>;
    /// (a + ib)/(c + id) = ((ac + bd) + i(bc − ad))/(c² + d²).
    fn div(self, other: Complex<S>) -> Complex<S> {
        let norm = other.re * other.re + other.im * other.im;
        Complex {
            re: (self.re * other.re + self.im * other.im) / norm,
            im: (self.im * other.re - self.re * other.im) / norm,
        }
    }
}

impl<S: Scalar> Neg for Complex<S> {
    type Output = Complex<S>;
    fn neg(self) -> Complex<S> {
        Complex { re: -self.re, im: -self.im }
    }
}
