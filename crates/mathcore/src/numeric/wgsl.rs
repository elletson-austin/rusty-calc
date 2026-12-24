//! A system's rates as WGSL text (Step 5e1, docs/design/odes.md, decision 6), for the GPU
//! to step particles with. Text only: no GPU types here, and mathcore stays pure.
//!
//! ```text
//! x' = y, y' = -x
//!
//! fn rates(t: f32, s: vec3<f32>) -> vec3<f32> {
//!     let v0 = -s.x;
//!     return vec3<f32>(s.y, v0, 0.0f);
//! }
//! ```
//!
//! It writes the compiled tree (`compile.rs`'s `Node`: `diff` worked out, definitions
//! inlined, variables as slots), one `let` per node. Slot 0 is the independent variable
//! (`t`, whatever its name), then the state (`s.x`, `s.y`, `s.z`); a state of fewer than 3
//! numbers is padded with zeros. After them come the defined constants, if the rates were
//! read with constants as names (G4, docs/design/gpu-compute.md): constant i is
//! `rc_constants[i]`, an `array<f32>` the app's template declares and binds, so a slider's
//! new value is a write to a buffer, not a new text to compile. Every text starts with the
//! helpers below, so with that declaration it is a whole WGSL module the app pastes its
//! stepping template after.
//!
//! **Where the GPU differs from the evaluator.** It computes in f32. WGSL leaves log(−1),
//! sqrt(−1), asin(2) and pow of a negative base undefined, and a compiler may assume NaN
//! never happens; so those go through helpers answering NaN outside their domain, and NaN
//! and infinity are tested on the bits, which no compiler folds away. A NaN or infinite
//! literal is refused by WGSL, so those come from helpers that read a variable.

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Func, Func2, Rel};
use crate::numeric::compile::{Check, Compiled, Node};
use std::fmt::Write;

/// The most `let`s one text has: past this, the rates are too long for a shader.
pub const MAX_WGSL_NODES: usize = 10_000;

/// The helpers every text starts with. `rc_` for The Calcutorium, so they don't collide
/// with the app's template.
const HELPERS: &str = "\
fn rc_nan() -> f32 { var bits = 0x7fc00000u; return bitcast<f32>(bits); }
fn rc_inf() -> f32 { var bits = 0x7f800000u; return bitcast<f32>(bits); }
fn rc_isnan(x: f32) -> bool { return (bitcast<u32>(x) & 0x7fffffffu) > 0x7f800000u; }
fn rc_finite(x: f32) -> bool { return (bitcast<u32>(x) & 0x7f800000u) != 0x7f800000u; }
fn rc_ordered(a: f32, b: f32) -> bool { return !rc_isnan(a) && !rc_isnan(b); }
fn rc_log(x: f32) -> f32 {
    if (x < 0.0f) { return rc_nan(); }
    if (x == 0.0f) { return -rc_inf(); }
    return log(x);
}
fn rc_sqrt(x: f32) -> f32 { if (x < 0.0f) { return rc_nan(); } return sqrt(x); }
fn rc_asin(x: f32) -> f32 { if (abs(x) > 1.0f) { return rc_nan(); } return asin(x); }
fn rc_acos(x: f32) -> f32 { if (abs(x) > 1.0f) { return rc_nan(); } return acos(x); }
fn rc_acosh(x: f32) -> f32 { if (x < 1.0f) { return rc_nan(); } return acosh(x); }
fn rc_atanh(x: f32) -> f32 {
    if (abs(x) > 1.0f) { return rc_nan(); }
    if (abs(x) == 1.0f) { return sign(x) * rc_inf(); }
    return atanh(x);
}
fn rc_cbrt(x: f32) -> f32 {
    if (x == 0.0f || !rc_finite(x)) { return x; }
    return sign(x) * exp2(log2(abs(x)) / 3.0f);
}
fn rc_min(a: f32, b: f32) -> f32 { if (!rc_ordered(a, b)) { return rc_nan(); } return min(a, b); }
fn rc_max(a: f32, b: f32) -> f32 { if (!rc_ordered(a, b)) { return rc_nan(); } return max(a, b); }
fn rc_pow(a: f32, b: f32) -> f32 {
    if (b == 0.0f) { return 1.0f; }
    if (!rc_ordered(a, b)) { return rc_nan(); }
    let m = abs(a);
    var r: f32;
    if (m == 0.0f) { r = select(rc_inf(), 0.0f, b > 0.0f); } else { r = exp2(b * log2(m)); }
    if (a < 0.0f) {
        if (b != floor(b)) { return rc_nan(); }
        if (b * 0.5f != floor(b * 0.5f)) { r = -r; }
    }
    return r;
}

";

/// `fn rates(t: f32, s: vec3<f32>) -> vec3<f32>`, after the helpers. The rates' inputs are
/// (t, the state, then `constants` constants), the constants read as `rc_constants[i]`.
/// Refused: a function the GPU doesn't have (gamma, erf, besselJ, …), an integral, or rates
/// longer than `MAX_WGSL_NODES`.
pub(crate) fn wgsl_rates(rates: &[Compiled], constants: usize) -> Result<String> {
    assert!((1..=3).contains(&rates.len()), "a system has 1 to 3 state variables, not {}", rates.len());
    let state = ["s.x", "s.y", "s.z"][..rates.len()].iter().map(|s| s.to_string());
    let mut w = Writer::new(std::iter::once("t".to_string()).chain(state), constants);
    let mut outputs = Vec::with_capacity(3);
    for rate in rates {
        outputs.push(w.node(rate.root())?);
    }
    Ok(w.module(outputs))
}

/// One equation y′ = f(x, y) as a flow in the plane (Step 5e3): each particle is (x, y),
/// moving by (1, f), so x is the particle's own (`s.x`), not the shared time. Its rates
/// have inputs (x, y, then `constants` constants).
pub(crate) fn wgsl_slope_rates(rates: &[Compiled], constants: usize) -> Result<String> {
    assert_eq!(rates.len(), 1, "one equation has one rate");
    let mut w = Writer::new(["s.x".to_string(), "s.y".to_string()].into_iter(), constants);
    let slope = w.node(rates[0].root())?;
    Ok(w.module(vec!["1.0f".to_string(), slope]))
}

/// The function's body so far, how many `let`s it has, and what each input slot is.
struct Writer {
    body: String,
    lets: usize,
    slots: Vec<String>,
}

impl Writer {
    /// A writer whose slots are `inputs`, then `constants` reads of `rc_constants`.
    fn new(inputs: impl Iterator<Item = String>, constants: usize) -> Writer {
        let constants = (0..constants).map(|i| format!("rc_constants[{i}]"));
        Writer { body: String::new(), lets: 0, slots: inputs.chain(constants).collect() }
    }
}

impl Writer {
    /// The whole text: the helpers, then `rates` returning `outputs`, padded with zeros.
    fn module(self, mut outputs: Vec<String>) -> String {
        outputs.resize(3, "0.0f".to_string());
        let mut text = String::from(HELPERS);
        text.push_str("fn rates(t: f32, s: vec3<f32>) -> vec3<f32> {\n");
        text.push_str(&self.body);
        let _ = writeln!(text, "    return vec3<f32>({});\n}}", outputs.join(", "));
        text
    }

    /// A new `let` holding `value`; its name.
    fn bind(&mut self, value: &str) -> Result<String> {
        if self.lets >= MAX_WGSL_NODES {
            return Err(MathError::new(format!(
                "these rates are too long to run on the GPU (more than {MAX_WGSL_NODES} steps)"
            )));
        }
        let name = format!("v{}", self.lets);
        self.lets += 1;
        let _ = writeln!(self.body, "    let {name} = {value};");
        Ok(name)
    }

    /// The node as an operand: a literal, an input, or the `let` holding it.
    fn node(&mut self, node: &Node) -> Result<String> {
        match node {
            Node::Const(value) => Ok(literal(*value)),
            Node::Slot(i) => match self.slots.get(*i) {
                Some(name) => Ok((*name).to_string()),
                None => unreachable!("rates have at most {} inputs, not slot {i}", self.slots.len()),
            },
            Node::Neg(a) => {
                let a = self.node(a)?;
                self.bind(&format!("-{a}"))
            }
            Node::Bin(BinOp::Pow, a, b) => self.power(a, b),
            Node::Bin(op, a, b) => {
                let (a, b) = (self.node(a)?, self.node(b)?);
                let symbol = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div => "/",
                    BinOp::Pow => unreachable!("powers are written by power()"),
                };
                self.bind(&format!("{a} {symbol} {b}"))
            }
            Node::Call(func, a) => {
                let call = call(*func)?;
                let a = self.node(a)?;
                self.bind(&call.replace('#', &a))
            }
            Node::Call2(func, a, b) => {
                let name = match func {
                    Func2::Min => "rc_min",
                    Func2::Max => "rc_max",
                    Func2::Polygamma | Func2::Beta | Func2::BesselJ => return Err(not_on_gpu(func.name())),
                };
                let (a, b) = (self.node(a)?, self.node(b)?);
                self.bind(&format!("{name}({a}, {b})"))
            }
            Node::Integrate { .. } => Err(not_on_gpu("integrate")),
            Node::RootSum(_) => Err(not_on_gpu("rootsum")),
            Node::Sum { kind, .. } => Err(not_on_gpu(kind.name())),
            Node::Piecewise { pieces, otherwise } => self.piecewise(pieces, otherwise.as_deref()),
            Node::Guarded(value, checks) => {
                let value = self.node(value)?;
                let mut tests = Vec::with_capacity(checks.len());
                for check in checks {
                    tests.push(self.check(check)?);
                }
                self.bind(&format!("select(rc_nan(), {value}, {})", tests.join(" && ")))
            }
        }
    }

    /// A chain of selects, the first piece whose test passes winning: every value is worked
    /// out (the GPU doesn't branch cheaply), NaN where nothing holds and there's no otherwise.
    fn piecewise(&mut self, pieces: &[(Check, Node)], otherwise: Option<&Node>) -> Result<String> {
        let mut chosen = Vec::with_capacity(pieces.len());
        for (check, value) in pieces {
            let test = self.check(check)?;
            chosen.push((test, self.node(value)?));
        }
        let mut result = match otherwise {
            Some(value) => self.node(value)?,
            None => "rc_nan()".to_string(),
        };
        for (test, value) in chosen.into_iter().rev() {
            result = self.bind(&format!("select({result}, {value}, {test})"))?;
        }
        Ok(result)
    }

    /// a^b. A whole exponent from −4 to 4 multiplies (exact, and fine below 0, where the
    /// GPU's pow is undefined); any other goes through `rc_pow`.
    fn power(&mut self, a: &Node, b: &Node) -> Result<String> {
        let whole = match b {
            Node::Const(k) if k.fract() == 0.0 && k.abs() <= 4.0 => Some(*k as i32),
            Node::Const(_)
            | Node::Slot(_)
            | Node::Neg(_)
            | Node::Bin(..)
            | Node::Call(..)
            | Node::Call2(..)
            | Node::Integrate { .. }
            | Node::RootSum(_)
            | Node::Sum { .. }
            | Node::Piecewise { .. }
            | Node::Guarded(..) => None,
        };
        let a = self.node(a)?;
        match whole {
            Some(0) => Ok("1.0f".to_string()), // like powf: x⁰ = 1 for every x
            Some(1) => Ok(a),
            Some(k) => {
                let product = vec![a.as_str(); k.unsigned_abs() as usize].join(" * ");
                if k > 0 { self.bind(&product) } else { self.bind(&format!("1.0f / ({product})")) }
            }
            None => {
                let b = self.node(b)?;
                self.bind(&format!("rc_pow({a}, {b})"))
            }
        }
    }

    /// A condition as a WGSL boolean (NaN fails every one, as in the evaluator).
    fn check(&mut self, check: &Check) -> Result<String> {
        match check {
            Check::NonZero(e) => {
                let e = self.node(e)?;
                Ok(format!("(rc_finite({e}) && {e} != 0.0f)"))
            }
            Check::Defined(e) => {
                let e = self.node(e)?;
                Ok(format!("rc_finite({e})"))
            }
            Check::Integer(e) => {
                let e = self.node(e)?;
                Ok(format!("(rc_finite({e}) && floor({e}) == {e})"))
            }
            Check::NotInteger(e) => {
                let e = self.node(e)?;
                Ok(format!("(rc_finite({e}) && floor({e}) != {e})"))
            }
            Check::Compare(sides, ops) => {
                let mut values = Vec::with_capacity(sides.len());
                for side in sides {
                    values.push(self.node(side)?);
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
                        format!("(rc_ordered({a}, {b}) && {a} {symbol} {b})", a = pair[0], b = pair[1])
                    })
                    .collect();
                Ok(tests.join(" && "))
            }
        }
    }
}

/// A one-argument function as WGSL, with `#` standing for its argument.
fn call(func: Func) -> Result<&'static str> {
    Ok(match func {
        Func::Sin => "sin(#)",
        Func::Cos => "cos(#)",
        Func::Tan => "tan(#)",
        Func::Asin => "rc_asin(#)",
        Func::Acos => "rc_acos(#)",
        Func::Atan => "atan(#)",
        Func::Sinh => "sinh(#)",
        Func::Cosh => "cosh(#)",
        Func::Tanh => "tanh(#)",
        Func::Asinh => "asinh(#)",
        Func::Acosh => "rc_acosh(#)",
        Func::Atanh => "rc_atanh(#)",
        Func::Sec => "1.0f / cos(#)",
        Func::Csc => "1.0f / sin(#)",
        Func::Cot => "cos(#) / sin(#)",
        Func::Asec => "rc_acos(1.0f / #)",
        Func::Acsc => "rc_asin(1.0f / #)",
        Func::Acot => "1.5707964f - atan(#)",
        Func::Sech => "1.0f / cosh(#)",
        Func::Csch => "1.0f / sinh(#)",
        Func::Coth => "1.0f / tanh(#)",
        Func::Asech => "rc_acosh(1.0f / #)",
        Func::Acsch => "asinh(1.0f / #)",
        Func::Acoth => "rc_atanh(1.0f / #)",
        Func::Exp => "exp(#)",
        Func::Log | Func::Ln => "rc_log(#)",
        Func::Sqrt => "rc_sqrt(#)",
        Func::Cbrt => "rc_cbrt(#)",
        Func::Abs => "abs(#)",
        Func::Floor => "floor(#)",
        Func::Ceil => "ceil(#)",
        Func::Sign => "sign(#)",
        Func::Gamma | Func::Lgamma | Func::Digamma | Func::Factorial | Func::Erf | Func::Erfc => {
            return Err(not_on_gpu(func.name()));
        }
    })
}

fn not_on_gpu(name: &str) -> MathError {
    MathError::new(format!(
        "particles can't use {name}: the GPU doesn't have it (curves, arrows and slopes can)"
    ))
}

/// An f32 literal (`0.25f`, `(-2.0f)`), or a helper's value where f32 has no literal for it.
fn literal(value: f64) -> String {
    let single = value as f32;
    if single.is_nan() {
        "rc_nan()".to_string()
    } else if single.is_infinite() {
        if single > 0.0 { "rc_inf()".to_string() } else { "(-rc_inf())".to_string() }
    } else if single.is_sign_negative() {
        format!("({single:?}f)")
    } else {
        format!("{single:?}f")
    }
}
