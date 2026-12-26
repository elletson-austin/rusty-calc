//! What the two WGSL writers share (`wgsl.rs` for rates, `complex.rs` for maps): the real
//! helpers, the body being written, one `let` per node, and f32 literals.

use crate::lang::error::{MathError, Result};
use std::fmt::Write;

/// The most `let`s one text has: past this, the rates are too long for a shader.
pub const MAX_WGSL_NODES: usize = 10_000;

/// The helpers every text starts with. `rc_` for The Calcutorium, so they don't collide
/// with the app's template.
pub(super) const HELPERS: &str = "\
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

/// The function's body so far, how many `let`s it has, and what each input slot is.
pub(super) struct Writer {
    pub(super) body: String,
    lets: usize,
    pub(super) slots: Vec<String>,
    /// What the text is of, for the error when it grows too long: "these rates are".
    pub(super) subject: &'static str,
}

impl Writer {
    /// A writer whose slots are `inputs`, then `constants` reads of `rc_constants`.
    pub(super) fn new(inputs: impl Iterator<Item = String>, constants: usize) -> Writer {
        let constants = (0..constants).map(|i| format!("rc_constants[{i}]"));
        let slots = inputs.chain(constants).collect();
        Writer { body: String::new(), lets: 0, slots, subject: "these rates are" }
    }

    /// A new `let` holding `value`; its name.
    pub(super) fn bind(&mut self, value: &str) -> Result<String> {
        if self.lets >= MAX_WGSL_NODES {
            return Err(MathError::new(format!(
                "{} too long to run on the GPU (more than {MAX_WGSL_NODES} steps)",
                self.subject
            )));
        }
        let name = format!("v{}", self.lets);
        self.lets += 1;
        let _ = writeln!(self.body, "    let {name} = {value};");
        Ok(name)
    }
}

/// An f32 literal (`0.25f`, `(-2.0f)`), or a helper's value where f32 has no literal for it.
pub(super) fn literal(value: f64) -> String {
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
