//! The complex evaluator's side of `Scalar` (docs/design/complex.md): the functions on their
//! principal branches, powers, and what a guard says of a value that isn't real.
//!
//! **A real input gives the real evaluator's answer**, bit for bit, wherever that one has an
//! answer: each operation on real operands is tried as real arithmetic first, and only where
//! that has none (`sqrt(-4)`, `ln(-1)`, `asin(2)`) does the complex function take over. On a
//! branch cut a real argument is taken from above (im = +0): arg(−1) is π.

use std::f64::consts::FRAC_PI_2;

use crate::lang::expr::{BinOp, Func, Func2};
use crate::numeric::complex::Complex;
use crate::numeric::scalar::{self, Scalar};

/// Past this |Im z|, tan z is ±i to the last bit (and cosh 2·Im z would soon overflow).
const TAN_FLAT: f64 = 25.0;

/// The largest whole exponent multiplied out; a larger one goes through ln and exp.
const WHOLE_POWER: f64 = 9_007_199_254_740_992.0; // 2^53

fn real(x: f64) -> Complex {
    Complex { re: x, im: 0.0 }
}

fn nothing() -> Complex {
    Complex { re: f64::NAN, im: f64::NAN }
}

fn times_i(z: Complex) -> Complex {
    Complex { re: -z.im, im: z.re }
}

/// A part that's −0 as +0, so a branch cut is met from one side only.
fn upper(z: Complex) -> Complex {
    Complex { re: z.re, im: if z.im == 0.0 { 0.0 } else { z.im } }
}

/// a/b, by Smith's method (b's parts aren't squared, so they can't overflow).
fn divide(a: Complex, b: Complex) -> Complex {
    if b.im == 0.0 {
        let part = |x: f64| if x == 0.0 { 0.0 } else { x / b.re };
        Complex { re: a.re / b.re, im: part(a.im) }
    } else if b.re.abs() >= b.im.abs() {
        let r = b.im / b.re;
        let d = b.re + b.im * r;
        Complex { re: (a.re + a.im * r) / d, im: (a.im - a.re * r) / d }
    } else {
        let r = b.re / b.im;
        let d = b.re * r + b.im;
        Complex { re: (a.re * r + a.im) / d, im: (a.im * r - a.re) / d }
    }
}

fn reciprocal(z: Complex) -> Complex {
    divide(real(1.0), z)
}

fn exp(z: Complex) -> Complex {
    let m = z.re.exp();
    if z.im == 0.0 {
        real(m)
    } else {
        Complex { re: m * z.im.cos(), im: m * z.im.sin() }
    }
}

/// The principal logarithm: ln|z| + i·arg z, arg in (−π, π].
fn ln(z: Complex) -> Complex {
    upper(z).ln()
}

/// The principal square root: the one with Re ≥ 0 (on the cut, Im ≥ 0).
fn sqrt(z: Complex) -> Complex {
    let z = upper(z);
    if z.re == 0.0 && z.im == 0.0 {
        return real(0.0);
    }
    // the larger part from the modulus, the other from re·im = z.im/2, so nothing cancels
    let large = ((z.abs() + z.re.abs()) / 2.0).sqrt();
    let small = z.im / (2.0 * large);
    if z.re >= 0.0 {
        Complex { re: large, im: small }
    } else {
        Complex { re: small.abs(), im: large.copysign(z.im) }
    }
}

fn sin(z: Complex) -> Complex {
    Complex { re: z.re.sin() * z.im.cosh(), im: z.re.cos() * z.im.sinh() }
}

fn cos(z: Complex) -> Complex {
    Complex { re: z.re.cos() * z.im.cosh(), im: -z.re.sin() * z.im.sinh() }
}

fn tan(z: Complex) -> Complex {
    if z.im.abs() > TAN_FLAT {
        return Complex { re: 0.0, im: 1f64.copysign(z.im) };
    }
    let (a, b) = (2.0 * z.re, 2.0 * z.im);
    let d = a.cos() + b.cosh();
    Complex { re: a.sin() / d, im: b.sinh() / d }
}

fn sinh(z: Complex) -> Complex {
    -times_i(sin(times_i(z)))
}

fn cosh(z: Complex) -> Complex {
    cos(times_i(z))
}

fn tanh(z: Complex) -> Complex {
    -times_i(tan(times_i(z)))
}

/// ln(z + √(z² + 1)), with z turned into the half plane where the two don't cancel.
fn asinh(z: Complex) -> Complex {
    if z.re < 0.0 || (z.re == 0.0 && z.im < 0.0) {
        return -asinh(-z);
    }
    // past 10^150, z² overflows, and the root is z itself
    if z.abs() > 1e150 {
        return ln(z) + real(std::f64::consts::LN_2);
    }
    ln(z + sqrt(z * z + real(1.0)))
}

fn asin(z: Complex) -> Complex {
    -times_i(asinh(times_i(z)))
}

fn acos(z: Complex) -> Complex {
    real(FRAC_PI_2) - asin(z)
}

fn atanh(z: Complex) -> Complex {
    let (up, down) = (ln(real(1.0) + z), ln(real(1.0) - z));
    (up - down) * real(0.5)
}

fn atan(z: Complex) -> Complex {
    -times_i(atanh(times_i(z)))
}

fn acosh(z: Complex) -> Complex {
    ln(z + sqrt(z + real(1.0)) * sqrt(z - real(1.0)))
}

/// z^k by repeated squaring (a negative k divides once).
fn whole_power(z: Complex, k: i64) -> Complex {
    let mut base = z;
    let mut n = k.unsigned_abs();
    let mut result = real(1.0);
    while n > 0 {
        if n & 1 == 1 {
            result = result * base;
        }
        n >>= 1;
        if n > 0 {
            base = base * base;
        }
    }
    if k < 0 { reciprocal(result) } else { result }
}

/// a^b on the principal branch, exp(b·ln a), with whole powers multiplied out.
fn power(a: Complex, b: Complex) -> Complex {
    let (a, b) = (upper(a), upper(b));
    if b.im == 0.0 && b.re == b.re.trunc() && b.re.abs() <= WHOLE_POWER {
        return whole_power(a, b.re as i64);
    }
    if a.re == 0.0 && a.im == 0.0 {
        return if b.re > 0.0 { real(0.0) } else { nothing() };
    }
    exp(b * ln(a))
}

/// `func` at a z where the real function has no answer.
fn elsewhere(func: Func, z: Complex) -> Complex {
    match func {
        Func::Sin => sin(z),
        Func::Cos => cos(z),
        Func::Tan => tan(z),
        Func::Asin => asin(z),
        Func::Acos => acos(z),
        Func::Atan => atan(z),
        Func::Sinh => sinh(z),
        Func::Cosh => cosh(z),
        Func::Tanh => tanh(z),
        Func::Asinh => asinh(z),
        Func::Acosh => acosh(z),
        Func::Atanh => atanh(z),
        Func::Sec => reciprocal(cos(z)),
        Func::Csc => reciprocal(sin(z)),
        Func::Cot => reciprocal(tan(z)),
        Func::Asec => acos(reciprocal(z)),
        Func::Acsc => asin(reciprocal(z)),
        Func::Acot => real(FRAC_PI_2) - atan(z),
        Func::Sech => reciprocal(cosh(z)),
        Func::Csch => reciprocal(sinh(z)),
        Func::Coth => reciprocal(tanh(z)),
        Func::Asech => acosh(reciprocal(z)),
        Func::Acsch => asinh(reciprocal(z)),
        Func::Acoth => atanh(reciprocal(z)),
        Func::Exp => exp(z),
        Func::Log | Func::Ln => ln(z),
        Func::Sqrt => sqrt(z),
        // the principal cube root; a real number's is the real one, above
        Func::Cbrt => power(z, real(1.0 / 3.0)),
        Func::Abs => real(z.abs()),
        // of real numbers only
        Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => nothing(),
    }
}

impl Scalar for Complex {
    const ROOT_SUMS_OF_REALS_ONLY: bool = true;

    fn constant(x: f64) -> Complex {
        real(x)
    }

    fn undefined() -> Complex {
        nothing()
    }

    fn imaginary() -> Complex {
        Complex { re: 0.0, im: 1.0 }
    }

    fn value(self) -> f64 {
        if self.im == 0.0 { self.re } else { f64::NAN }
    }

    fn is_nonzero(self) -> bool {
        self.is_defined() && (self.re != 0.0 || self.im != 0.0)
    }

    fn is_defined(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    fn real_bound(self) -> Complex {
        if self.im == 0.0 { self } else { nothing() }
    }

    fn pow(self, exponent: Complex) -> Complex {
        if self.im == 0.0 && exponent.im == 0.0 {
            let v = self.re.powf(exponent.re);
            if !v.is_nan() {
                return real(v);
            }
        }
        power(self, exponent)
    }

    fn binary(op: BinOp, a: Complex, b: Complex) -> Complex {
        if op == BinOp::Pow {
            return a.pow(b);
        }
        if a.im == 0.0 && b.im == 0.0 {
            // real arithmetic: ∞·0 in a part that isn't there can't spoil the other
            let v = f64::binary(op, a.re, b.re);
            if !v.is_nan() {
                return real(v);
            }
        }
        match op {
            BinOp::Add => a + b,
            BinOp::Sub => a - b,
            BinOp::Mul => a * b,
            BinOp::Div => divide(a, b),
            BinOp::Pow => unreachable!("powers are above"),
        }
    }

    fn apply(func: Func, u: Complex) -> Complex {
        if u.im == 0.0 {
            let v = scalar::apply(func, u.re);
            if !v.is_nan() {
                return real(v);
            }
        }
        if u.re.is_nan() || u.im.is_nan() {
            return nothing();
        }
        elsewhere(func, upper(u))
    }

    /// Only of real numbers (`eval_node` has answered NaN for any other).
    fn apply2(func: Func2, a: Complex, b: Complex) -> Complex {
        real(scalar::apply2(func, a.value(), b.value()))
    }
}
