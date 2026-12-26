//! A map's rule as WGSL text over complex numbers (docs/design/maps.md, "Drawing it"), for
//! the GPU to run at every point of a grid. Text only, like the rates (`wgsl.rs`).
//!
//! ```text
//! z -> z^2 + c {abs(z) <= 2}, c the grid
//!
//! fn rc_map(z: vec2<f32>, p: vec2<f32>) -> vec2<f32> {
//!     let v0 = rc_cmul(z, z);
//!     let v1 = v0 + p;
//!     return v1;
//! }
//! fn rc_goes_on(z: vec2<f32>, p: vec2<f32>) -> bool { … }
//! ```
//!
//! A value is a `vec2<f32>` (re, im). Slot 0 is z, slot 1 the grid's point p, and constant i
//! is `rc_constants[i]`, an `array<vec2<f32>>` the app's template declares.
//!
//! **What the values mean.** Branches are principal, the argument in (−π, π]: a zero
//! imaginary part is the upper side of a cut, whichever its sign. A real argument inside a
//! function's real domain goes to the real helper, so a real map agrees with a real plot.
//! `floor`, `ceil`, `sign`, `min`, `max` and comparisons need real values (imaginary part
//! exactly 0): otherwise NaN, and false. An undefined value is NaN on the bits.

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, Func, Func2, Rel};
use crate::numeric::compile::{Check, Node, compile};
use crate::numeric::wgsl::writer::{HELPERS, Writer, literal};
use std::fmt::Write;

const COMPLEX_HELPERS: &str = include_str!("helpers.wgsl");

/// The text of one map: the helpers, `rc_map(z, p)` (the next value) and `rc_goes_on(z, p)`
/// (whether every condition holds at z). `z` and `point` name the map's variable and the
/// grid's points; `constants` name the rest, in the order of `rc_constants`.
///
/// Refused: a function or operation the GPU doesn't have, a name that is none of these, and
/// a map past `MAX_WGSL_NODES` (`writer.rs`).
pub fn wgsl_map(
    map: &Expr,
    goes_on: &[Condition],
    z: &str,
    point: &str,
    constants: &[&str],
) -> Result<String> {
    assert!(z != point, "the map's variable and the grid's points have different names, not {z}");
    let mut inputs = vec![z, point];
    inputs.extend_from_slice(constants);

    let slots = ["z".to_string(), "p".to_string()];
    let mut w = Writer::new(slots.into_iter(), constants.len());
    w.subject = "this map is";

    let compiled = compile(map, &inputs)?;
    let next = w.complex(compiled.root())?;
    let map_body = std::mem::take(&mut w.body);

    let mut tests = Vec::new();
    if !goes_on.is_empty() {
        // the conditions, compiled as the guard of a value nobody reads
        let guarded = compile(&Expr::guarded(Expr::int(0), goes_on.to_vec()), &inputs)?;
        let Node::Guarded(_, checks) = guarded.root() else {
            unreachable!("a guarded value compiles to a guarded node");
        };
        for check in checks {
            tests.push(w.complex_check(check)?);
        }
    }
    let holds = if tests.is_empty() { "true".to_string() } else { tests.join(" && ") };

    let mut text = String::from(HELPERS);
    text.push_str(COMPLEX_HELPERS);
    let _ = writeln!(
        text,
        "fn rc_map(z: vec2<f32>, p: vec2<f32>) -> vec2<f32> {{\n{map_body}    return {next};\n}}"
    );
    let _ = writeln!(
        text,
        "fn rc_goes_on(z: vec2<f32>, p: vec2<f32>) -> bool {{\n{}    return {holds};\n}}",
        w.body
    );
    Ok(text)
}

impl Writer {
    /// The node as a complex operand: a literal, an input, or the `let` holding it.
    fn complex(&mut self, node: &Node) -> Result<String> {
        // the constant i, once the evaluator has it, is one arm here:
        // `Ok("vec2<f32>(0.0f, 1.0f)".to_string())`
        match node {
            Node::Const(value) => Ok(format!("vec2<f32>({}, 0.0f)", literal(*value))),
            Node::Slot(i) => match self.slots.get(*i) {
                Some(name) => Ok(name.clone()),
                None => unreachable!("a map has at most {} inputs, not slot {i}", self.slots.len()),
            },
            Node::Neg(a) => {
                let a = self.complex(a)?;
                self.bind(&format!("-{a}"))
            }
            Node::Bin(BinOp::Pow, a, b) => self.complex_power(a, b),
            Node::Bin(op, a, b) => {
                let (a, b) = (self.complex(a)?, self.complex(b)?);
                let value = match op {
                    BinOp::Add => format!("{a} + {b}"),
                    BinOp::Sub => format!("{a} - {b}"),
                    BinOp::Mul => format!("rc_cmul({a}, {b})"),
                    BinOp::Div => format!("rc_cdiv({a}, {b})"),
                    BinOp::Pow => unreachable!("powers are written by complex_power()"),
                };
                self.bind(&value)
            }
            Node::Call(func, a) => {
                let name = complex_call(*func)?;
                let a = self.complex(a)?;
                self.bind(&format!("{name}({a})"))
            }
            Node::Call2(func, a, b) => {
                let name = match func {
                    Func2::Min => "rc_cmin",
                    Func2::Max => "rc_cmax",
                    Func2::Polygamma | Func2::Beta | Func2::BesselJ => return Err(not_in_maps(func.name())),
                };
                let (a, b) = (self.complex(a)?, self.complex(b)?);
                self.bind(&format!("{name}({a}, {b})"))
            }
            Node::Integrate { .. } => Err(not_in_maps("integrate")),
            Node::RootSum(_) => Err(not_in_maps("rootsum")),
            Node::Sum { kind, .. } => Err(not_in_maps(kind.name())),
            Node::Piecewise { pieces, otherwise } => self.complex_piecewise(pieces, otherwise.as_deref()),
            Node::Guarded(value, checks) => {
                let value = self.complex(value)?;
                let mut tests = Vec::with_capacity(checks.len());
                for check in checks {
                    tests.push(self.complex_check(check)?);
                }
                self.bind(&format!("select(rc_cnan(), {value}, {})", tests.join(" && ")))
            }
        }
    }

    fn complex_piecewise(&mut self, pieces: &[(Check, Node)], otherwise: Option<&Node>) -> Result<String> {
        let mut chosen = Vec::with_capacity(pieces.len());
        for (check, value) in pieces {
            let test = self.complex_check(check)?;
            chosen.push((test, self.complex(value)?));
        }
        let mut result = match otherwise {
            Some(value) => self.complex(value)?,
            None => "rc_cnan()".to_string(),
        };
        for (test, value) in chosen.into_iter().rev() {
            result = self.bind(&format!("select({result}, {value}, {test})"))?;
        }
        Ok(result)
    }

    /// a^b. A whole exponent from −4 to 4 written as a number multiplies; any other goes to
    /// `rc_cpow`, which multiplies for a whole one too and takes exp and ln otherwise.
    fn complex_power(&mut self, a: &Node, b: &Node) -> Result<String> {
        let whole = if let Node::Const(k) = b
            && k.fract() == 0.0
            && k.abs() <= 4.0
        {
            Some(*k as i32)
        } else {
            None
        };
        let a = self.complex(a)?;
        let Some(k) = whole else {
            let b = self.complex(b)?;
            return self.bind(&format!("rc_cpow({a}, {b})"));
        };
        if k == 0 {
            return Ok("vec2<f32>(1.0f, 0.0f)".to_string()); // x⁰ = 1 for every x
        }
        let mut product = a.clone();
        for _ in 1..k.unsigned_abs() {
            product = self.bind(&format!("rc_cmul({product}, {a})"))?;
        }
        if k < 0 { self.bind(&format!("rc_cinv({product})")) } else { Ok(product) }
    }

    /// A condition as a WGSL boolean.
    fn complex_check(&mut self, check: &Check) -> Result<String> {
        match check {
            Check::NonZero(e) => {
                let e = self.complex(e)?;
                Ok(format!("rc_cnonzero({e})"))
            }
            Check::Defined(e) => {
                let e = self.complex(e)?;
                Ok(format!("rc_cfinite({e})"))
            }
            Check::Integer(e) => {
                let e = self.complex(e)?;
                Ok(format!("rc_cwhole({e})"))
            }
            Check::NotInteger(e) => {
                let e = self.complex(e)?;
                Ok(format!("rc_cnot_whole({e})"))
            }
            Check::Compare(sides, ops) => {
                let mut values = Vec::with_capacity(sides.len());
                for side in sides {
                    values.push(self.complex(side)?);
                }
                let tests: Vec<String> = values
                    .windows(2)
                    .zip(ops)
                    .map(|(pair, op)| {
                        let symbol = match op {
                            Rel::Less => "<",
                            Rel::LessEq => "<=",
                            Rel::Greater => ">",
                            Rel::GreaterEq => ">=",
                        };
                        let (a, b) = (&pair[0], &pair[1]);
                        format!("(rc_creal({a}) && rc_creal({b}) && {a}.x {symbol} {b}.x)")
                    })
                    .collect();
                Ok(tests.join(" && "))
            }
        }
    }
}

/// The helper that is a one-argument function.
fn complex_call(func: Func) -> Result<&'static str> {
    Ok(match func {
        Func::Sin => "rc_csin",
        Func::Cos => "rc_ccos",
        Func::Tan => "rc_ctan",
        Func::Asin => "rc_casin",
        Func::Acos => "rc_cacos",
        Func::Atan => "rc_catan",
        Func::Sinh => "rc_csinh",
        Func::Cosh => "rc_ccosh",
        Func::Tanh => "rc_ctanh",
        Func::Asinh => "rc_casinh",
        Func::Acosh => "rc_cacosh",
        Func::Atanh => "rc_catanh",
        Func::Sec => "rc_csec",
        Func::Csc => "rc_ccsc",
        Func::Cot => "rc_ccot",
        Func::Asec => "rc_casec",
        Func::Acsc => "rc_cacsc",
        Func::Acot => "rc_cacot",
        Func::Sech => "rc_csech",
        Func::Csch => "rc_ccsch",
        Func::Coth => "rc_ccoth",
        Func::Asech => "rc_casech",
        Func::Acsch => "rc_cacsch",
        Func::Acoth => "rc_cacoth",
        Func::Exp => "rc_cexp",
        Func::Log | Func::Ln => "rc_cln",
        Func::Sqrt => "rc_csqrt",
        Func::Cbrt => "rc_ccbrt",
        Func::Abs => "rc_cmodulus",
        Func::Floor => "rc_cfloor",
        Func::Ceil => "rc_cceil",
        Func::Sign => "rc_csign",
        Func::Gamma | Func::Lgamma | Func::Digamma | Func::Factorial | Func::Erf | Func::Erfc => {
            return Err(not_in_maps(func.name()));
        }
    })
}

fn not_in_maps(name: &str) -> MathError {
    MathError::new(format!("the picture can't use {name}: the GPU doesn't have it"))
}
