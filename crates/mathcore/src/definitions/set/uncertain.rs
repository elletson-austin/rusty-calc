//! A constant's value, and its error where it has one (analysis.md, "A constant defined by
//! an integral").
//!
//! A constant defined by a numeric integral, or from such a constant, is known only to within
//! an error, and so is a point's coordinate or a matrix's entry. The definitions keep each
//! one's value and error by name (`Definitions::uncertain`), and a second reading of the same
//! definitions in which those names stay names (`Definitions::holding`). What is printed is
//! worked out from that reading, with the errors (`Definitions::estimate`); plots and exact
//! work read the values, as for any constant.

use std::collections::BTreeSet;

use crate::cas::calculus::expand_calculus;
use crate::cas::simplify::simplify;
use crate::definitions::parse::Resolution;
use crate::definitions::set::{Definitions, Resolved};
use crate::lang::cause::{Cause, IntegralStop};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, children, free_vars, mentions};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;
use crate::numeric::bounded::{self, Estimate, Known};
use crate::numeric::compile::{compile, compile_complex};
use crate::numeric::complex::Complex;
use crate::work_out::parse_with;

/// A number worked out: its parts, and the estimate of its error where it isn't the plain
/// arithmetic of exact or rounded numbers.
pub(crate) struct Valued {
    pub(crate) re: Number,
    pub(crate) im: Number,
    pub(crate) error: Option<f64>,
    /// A numeric integral is in it, so the parts are the adaptive rule's.
    pub(crate) integrates: bool,
}

impl Valued {
    fn value(&self) -> Complex {
        Complex::new(self.re.to_f64(), self.im.to_f64())
    }

    pub(crate) fn is_finite(&self) -> bool {
        let z = self.value();
        z.re.is_finite() && z.im.is_finite()
    }

    /// The error to keep: none for a value that is exact.
    pub(crate) fn known(&self) -> Option<Known> {
        let error = self.error.filter(|error| *error > 0.0)?;
        Some(Known { value: self.value(), error })
    }

    pub(crate) fn written(&self) -> Expr {
        if self.im.to_f64() == 0.0 { Expr::Num(self.re.clone()) } else { complex_expr(&self.re, &self.im) }
    }
}

/// A constant from its worked-out body: real, or complex when `i` is left in it. Exact when its
/// arithmetic is (`a = 1/3`, `a = 0.1 + 0.2`, `c = -0.8 + 0.156i`), otherwise the approximate
/// value (`a = sqrt(2)`, `(1 + i)^0.5`). A complex one whose imaginary part comes out 0 is real
/// (`|3 + 4i|`, `e^(i*pi)`). A body that doesn't work out to a finite number is an error.
///
/// For a coordinate of a point built here, without its error: `Definitions::add`.
pub(crate) fn constant(body: &Expr, text: &str) -> Result<Resolved> {
    let found = Definitions::default().valued(body, || Ok(None))?;
    finished(found, text).map(|resolution| resolution.value)
}

/// `found` as a constant, its error beside it.
pub(crate) fn finished(found: Valued, text: &str) -> Result<Resolution> {
    if !found.is_finite() {
        let z = found.value();
        let shown = if found.im.to_f64() == 0.0 { z.re.to_string() } else { format!("{} + {}i", z.re, z.im) };
        return Err(MathError::new(format!("{text} isn't a number (it works out to {shown})")));
    }
    let known = found.known().map(|known| (String::new(), known)).into_iter().collect();
    let value = if found.im.to_f64() == 0.0 {
        Resolved::Constant(found.re)
    } else {
        Resolved::ComplexConstant { re: found.re, im: found.im }
    };
    Ok(Resolution { value, known })
}

/// `[a, b]` when `expr` is a + b·i by arithmetic alone: numbers and `i`, added, multiplied
/// and divided (by a number), as Canon writes a complex number. `None` for anything with a
/// function, a variable or another constant in it.
#[must_use]
pub fn exact_complex(expr: &Expr) -> Option<[Number; 2]> {
    let zero = || Number::int(0);
    let fold = |op, a: &Number, b: &Number| Number::fold(op, a, b);
    match expr {
        Expr::Num(n) => Some([n.clone(), zero()]),
        Expr::Const(Constant::I) => Some([zero(), Number::int(1)]),
        Expr::Neg(a) => {
            let [re, im] = exact_complex(a)?;
            Some([-re, -im])
        }
        Expr::Bin(op, a, b) => {
            let ([a, b], [c, d]) = (exact_complex(a)?, exact_complex(b)?);
            match op {
                BinOp::Add | BinOp::Sub => Some([fold(*op, &a, &c)?, fold(*op, &b, &d)?]),
                BinOp::Mul => {
                    let re = fold(BinOp::Sub, &fold(BinOp::Mul, &a, &c)?, &fold(BinOp::Mul, &b, &d)?)?;
                    let im = fold(BinOp::Add, &fold(BinOp::Mul, &a, &d)?, &fold(BinOp::Mul, &b, &c)?)?;
                    Some([re, im])
                }
                // by a real number only: Canon writes no other quotient
                BinOp::Div if d.to_f64() == 0.0 => {
                    Some([fold(BinOp::Div, &a, &c)?, fold(BinOp::Div, &b, &c)?])
                }
                BinOp::Div | BinOp::Pow => None,
            }
        }
        Expr::Const(Constant::Pi | Constant::E | Constant::Inf)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// re + i·im written out: `-0.8 + 0.156*i`, `2 - i`, `3*i`. Built directly, since it's
/// written at every use of the constant.
pub(crate) fn complex_expr(re: &Number, im: &Number) -> Expr {
    let (negative, size) = (im.is_negative(), if im.is_negative() { -im.clone() } else { im.clone() });
    let i = Expr::Const(Constant::I);
    let imaginary = if size.is_int(1) { i } else { Expr::bin(BinOp::Mul, Expr::Num(size), i) };
    if re.to_f64() == 0.0 {
        return if negative { Expr::negate(imaginary) } else { imaginary };
    }
    let op = if negative { BinOp::Sub } else { BinOp::Add };
    Expr::bin(op, Expr::Num(re.clone()), imaginary)
}

fn has_integral(expr: &Expr) -> bool {
    matches!(expr, Expr::Integrate { .. }) || children(expr).into_iter().any(has_integral)
}

impl Definitions {
    /// The same definitions with each constant that is only known to within an error left as
    /// its name, for working out what is printed (`estimate`): `None` when there is none, and
    /// every value is the plain one.
    #[must_use]
    pub fn holding(&self) -> Option<&Definitions> {
        self.held.as_deref()
    }

    /// Whether `expr`, read by `holding`, uses a constant that is only known to within an
    /// error.
    #[must_use]
    pub fn uses_uncertain(&self, expr: &Expr) -> bool {
        free_vars(expr).iter().any(|name| self.uncertain.contains_key(name.as_str()))
    }

    /// Whether `expr` uses an uncertain constant that isn't real. Held by its name, it can't
    /// be simplified: to the CAS a letter is a real number (`sqrt(e^c)` is e^(c/2) only then).
    #[must_use]
    pub fn uses_complex_uncertain(&self, expr: &Expr) -> bool {
        free_vars(expr).iter().any(|n| self.uncertain.get(n.as_str()).is_some_and(|k| k.value.im != 0.0))
    }

    /// The number a held value is whatever its constants are within their errors, when
    /// arithmetic alone says so (`a - a`, `0*a`). Not looked for around an integral, where
    /// simplifying is the CAS's integration.
    #[must_use]
    pub fn exactly(&self, held: &Expr) -> Option<Number> {
        if has_integral(held) || self.uses_complex_uncertain(held) {
            return None;
        }
        if let Expr::Num(n) = simplify(held).expr { Some(n).filter(Number::is_exact) } else { None }
    }

    /// `bounded::estimate` of an expression that may use uncertain constants by name (as
    /// `holding` reads it), each with its error. `None` also for one with another variable.
    pub fn estimate(&self, expr: &Expr, complex: bool) -> Result<Option<Verdict<Estimate>>> {
        self.estimate_within(expr, complex, bounded::BUDGET)
    }

    /// `estimate` with a constant's work limit (`bounded::estimate_constant`).
    pub fn estimate_constant(&self, expr: &Expr, complex: bool) -> Result<Option<Verdict<Estimate>>> {
        self.estimate_within(expr, complex, bounded::CONSTANT_BUDGET)
    }

    fn estimate_within(&self, expr: &Expr, complex: bool, budget: f64) -> Result<Option<Verdict<Estimate>>> {
        let mut inputs = Vec::new();
        for name in free_vars(expr) {
            let Some(known) = self.uncertain.get(name.as_str()) else { return Ok(None) };
            inputs.push((name.to_string(), *known));
        }
        bounded::estimate_within(expr, complex, &inputs, budget)
    }

    /// `text` (a function's name, an expression, or `z = …`) read with the uncertain
    /// constants left as names, for working out what is printed.
    pub(crate) fn held_reading(&self, text: &str) -> Result<Expr> {
        let held = self.holding().unwrap_or(self);
        let text = text.split_once('=').map_or(text, |(_, right)| right).trim();
        match held.function(text) {
            Some((_, body)) => Ok(body.clone()),
            None => expand_calculus(&parse_with(text, held)?),
        }
    }

    /// Whether a body may use `name` as a variable: a parameter, or (in the held reading) a
    /// constant held by its name.
    pub(crate) fn may_use(&self, name: &str, params: &BTreeSet<String>) -> bool {
        params.contains(name) || self.uncertain.contains_key(name)
    }

    /// The number `body` works out to. With a numeric integral in it, the adaptive rule's
    /// value (`numeric/bounded.rs`), and an integral that can't tell is the error, with its
    /// reason. `held` gives the body as the held reading has it: one that uses an uncertain
    /// constant has that constant's error carried into its own.
    pub(crate) fn valued(&self, body: &Expr, held: impl FnOnce() -> Result<Option<Expr>>) -> Result<Valued> {
        let complex = mentions(body, Constant::I);
        let exact = |re, im| Valued { re, im, error: None, integrates: false };
        let simplified = simplify(body).expr;
        let plain = if complex {
            match exact_complex(&simplified).filter(|parts| parts.iter().all(Number::is_exact)) {
                Some([re, im]) => return Ok(exact(re, im)),
                None => None,
            }
        } else {
            match simplified {
                Expr::Num(n) if n.is_exact() => return Ok(exact(n, Number::int(0))),
                Expr::Num(n) => Some(n),
                Expr::Const(_)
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
                | Expr::Guarded(..) => None,
            }
        };
        // the body as written, which takes each function's principal branch
        let (value, integrates) = match plain {
            Some(n) => ([n, Number::int(0)], false),
            None if complex => {
                let compiled = compile_complex(body, &[])?;
                if compiled.integrates() {
                    ([Number::int(0), Number::int(0)], true)
                } else {
                    let z = compiled.eval(&[]).without_rounding();
                    ([Number::Approx(z.re), Number::Approx(z.im)], false)
                }
            }
            None => {
                let compiled = compile(body, &[])?;
                let x = if compiled.integrates() { 0.0 } else { compiled.eval(&[]) };
                ([Number::Approx(x), Number::int(0)], compiled.integrates())
            }
        };
        let [mut re, mut im] = value;
        let held = held()?.filter(|expr| self.uses_uncertain(expr));
        if let Some(n) = held.as_ref().and_then(|expr| self.exactly(expr)) {
            return Ok(exact(n, Number::int(0)));
        }
        let estimated = match (&held, integrates) {
            (Some(expr), _) => Some(self.accepted(expr, complex)?),
            (None, true) => Some(self.accepted(body, complex)?),
            (None, false) => None,
        };
        let mut error = None;
        if let Some(Estimate { value, error: off }) = estimated {
            error = Some(off);
            if integrates {
                let z = if complex { value.without_rounding() } else { value };
                // what rounding away a part moves it by
                error = Some(off + (z - value).abs());
                re = Number::Approx(z.re);
                if complex {
                    im = Number::Approx(z.im);
                }
            }
        }
        Ok(Valued { re, im, error, integrates })
    }

    /// The value and error of a constant with a numeric integral or an uncertain constant in
    /// it, or why there is none: an error over a twentieth of the value leaves nothing worth
    /// storing. Out of the frames of a constant without one.
    #[inline(never)]
    fn accepted(&self, body: &Expr, complex: bool) -> Result<Estimate> {
        let why = match self.estimate_constant(body, complex)? {
            Some(Verdict::Found(found)) => {
                let Estimate { value, error } = found.value;
                // 0 to within an error that is itself about 0
                if value.abs() <= error && error <= 1e-9 {
                    return Ok(Estimate { value: Complex::new(0.0, 0.0), error });
                }
                // a value that isn't a number is the caller's to report
                if error <= 0.05 * value.abs() || !value.abs().is_finite() {
                    return Ok(found.value);
                }
                Cause::NumericIntegral(IntegralStop::NoDigits).to_string()
            }
            Some(Verdict::CantTell(why)) => why.cause.to_string(),
            Some(Verdict::None(proof)) => proof.to_string(),
            None => unreachable!("the body has an integral or an uncertain constant"),
        };
        Err(MathError::new(format!("can't tell: {why}")))
    }
}
