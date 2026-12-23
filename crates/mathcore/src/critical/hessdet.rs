//! The second derivative test: the Hessian determinant D = f_aa·f_bb − f_ab² of a surface.
//!
//! ```text
//! hessian_det(f, a, b)        the operation (calculus.rs): an expression
//! hessdet(f, x, y)            the function: written out while parsing
//! hessdet z = f(x, y)         the plot (parse_hessdet_with): the surface, D over the
//!                             surface's two inputs, and f_aa for the verdict
//! ```
//!
//! At a critical point (∇f = 0), D < 0 means a saddle, D > 0 a minimum (f_aa > 0) or a
//! maximum (f_aa < 0), and D = 0 says nothing. Away from critical points, D's sign says
//! what a critical point *would* be there: the plot shows those regions.

use crate::cas::calculus::{diff, hessian_det};
use crate::cas::simplify::simplify;
use crate::definitions::set::Definitions;
use crate::lang::error::Result;
use crate::lang::verdict::{CantTell, Verdict};
use crate::numeric::compile::{Compiled, compile};
use crate::plot::equation::{Equation, equation_over, parse_equation_with};
use crate::types::rules::{TypeRule, result_type};

/// A surface and its Hessian determinant, for the `hessdet <surface>` plot.
#[derive(Debug, Clone, PartialEq)]
pub struct Hessdet {
    /// What the user typed after `hessdet`: `z = x^3 - 3x*y^2`.
    pub text: String,
    /// The surface, z = f(x, y) (or over any two axes).
    pub surface: Equation,
    /// D, over the surface's two inputs, with the surface's output axis. Its `expr` keeps
    /// every hole (see `simplify_keeping_holes`), so it isn't always the tidiest text.
    pub d: Equation,
    /// D simplified, with its guards: the text to show (`-36*x^2 - 36*y^2`).
    pub d_shown: String,
    /// ∂²f/∂a², a the first input: tells a minimum from a maximum where D > 0.
    f_aa: Compiled,
}

/// What the second derivative test says a critical point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extremum {
    /// D < 0.
    Saddle,
    /// D > 0 and f_aa > 0.
    Min,
    /// D > 0 and f_aa < 0.
    Max,
}

/// The test's answer at a point (O9a): an extremum, or can't tell where D = 0 (or D > 0 with
/// f_aa = 0, which can't happen for real numbers but can in floating point): the test says
/// nothing there, and no higher-order test is built.
#[must_use]
pub fn test_fails() -> Verdict<Extremum> {
    Verdict::CantTell(CantTell::outside_scope("the second derivative test fails: D = 0"))
}

/// How the plot's readout says the test's answer: `min if critical`, `test fails`.
#[must_use]
pub fn if_critical(verdict: &Verdict<Extremum>) -> &'static str {
    match verdict.found() {
        Some(Extremum::Saddle) => "saddle if critical",
        Some(Extremum::Min) => "min if critical",
        Some(Extremum::Max) => "max if critical",
        None => "test fails",
    }
}

impl Hessdet {
    /// The test's answer at `inputs` (one per input of the surface), approximate (in floating
    /// point), or `None` where D or f_aa isn't a number.
    #[must_use]
    pub fn verdict(&self, inputs: &[f64]) -> Option<Verdict<Extremum>> {
        let (d, faa) = (self.d.eval(inputs), self.f_aa.eval(inputs));
        if !(d.is_finite() && faa.is_finite()) {
            return None;
        }
        let found = if d < 0.0 {
            Extremum::Saddle
        } else if d == 0.0 || faa == 0.0 {
            return Some(test_fails());
        } else if faa > 0.0 {
            Extremum::Min
        } else {
            Extremum::Max
        };
        Some(Verdict::approximate(found))
    }
}
/// Reads `hessdet <surface>`'s surface, against `defs`: D in the surface's two inputs.
pub fn parse_hessdet_with(text: &str, defs: &Definitions) -> Result<Hessdet> {
    let text = text.trim();
    let surface = parse_equation_with(text, defs)?;
    result_type(TypeRule::Hessdet, &[surface.argument()])?;
    let [a, b] = surface.inputs[..] else {
        unreachable!("the table checked hessdet's surface: ℝ² → ℝ")
    };
    let d_expr = hessian_det(&surface.expr, a.name(), b.name())?;
    let d_shown = simplify(&d_expr).to_string();
    let d = equation_over(format!("{} = {d_shown}", surface.output), surface.output, vec![a, b], d_expr)?;
    let names = [a.name(), b.name()];
    let f_aa = compile(&diff(&diff(&surface.expr, a.name())?, a.name())?, &names)?;
    Ok(Hessdet { text: text.to_string(), surface, d, d_shown, f_aa })
}
