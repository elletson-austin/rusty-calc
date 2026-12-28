//! The math commands: show and solve.

use mathcore::{
    Cause, Complex, Definitions, Estimate, IntegralStop, Number, Verdict, compile_complex, estimate,
    exact_complex, supported_digits,
};

use crate::held::{held_expr, held_formula};

use super::*;

// ---- math ---------------------------------------------------------------------------

/// Work out the calculus in an expression. The value is the result text.
///
/// `show diff(x^2*y, x)` → `2*x*y`
/// `show integrate(t^2, t, 0, 3)` → `9`  (no variables left, so it's evaluated)
///
/// A value worked out with a numeric integral is marked `≈` and has only the digits its
/// estimated error supports, or is "can't tell" with why (analysis.md).
#[must_use]
pub fn show(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let result = crate::display::worked_out(text, doc.resolved()).and_then(|(expr, simplified)| {
        // a constant with an error of its own: from the reading that names it
        let complex = mentions(&expr, Constant::I) || mentions(&simplified.expr, Constant::I);
        if let Some(held) = held_expr(text, doc.resolved(), &simplified.expr)? {
            return held_text(doc.resolved(), &held, complex);
        }
        // a formula over such a constant: its coefficients to their own digits
        let form = crate::display::asks_for_a_form(text);
        if let Some(found) = held_formula(text, doc.resolved(), &simplified.expr, form, 10)? {
            return Ok(match found {
                Ok(formula) => format!("≈ {formula}"),
                Err(why) => format!("{CANT_TELL}: {}", why.cause),
            });
        }
        let closed = free_vars(&simplified.expr).is_empty() && !matches!(simplified.expr, Expr::Num(_));
        // an exact complex number is shown as it is, a + b·i
        let exact =
            || exact_complex(&simplified.expr).is_some_and(|parts| parts.iter().all(Number::is_exact));
        if !closed || exact() {
            // with its guards: `show diff(x^2/x)` → `1 {x ≠ 0}`
            return Ok(simplified.to_string());
        }
        // a value: from the expression as worked out, which is undefined wherever a guard
        // would fail
        if let Some(found) = estimate(&expr, complex)? {
            Ok(estimated_text(found))
        } else if complex {
            Ok(complex_text(compile_complex(&expr, &[])?.eval(&[])))
        } else {
            Ok(format_g(compile(&expr, &[])?.eval(&[]), 10))
        }
    });
    match result {
        Err(e) => fail(doc, e.to_string()),
        Ok(result) => {
            let relation = if result.starts_with('≈') {
                " "
            } else if result.starts_with(CANT_TELL) {
                ": "
            } else {
                " = "
            };
            let message = format!("{}{relation}{result}", text.trim());
            done(doc.clone(), Some(result), message)
        }
    }
}

const CANT_TELL: &str = "can't tell";

/// The value of an expression from the held reading, as `show` prints it: with its constants'
/// errors carried into it.
pub(crate) fn held_text(defs: &Definitions, held: &Expr, complex: bool) -> mathcore::Result<String> {
    // a number that is exact whatever the constants are (`a - a`)
    if matches!(held, Expr::Num(_)) {
        return Ok(held.to_string());
    }
    let found = defs.estimate(held, complex)?.expect("a held value uses an uncertain constant");
    Ok(estimated_text(found))
}

/// A value with a numeric integral in it, as `show` prints it: `≈ 0.8862269255`, or
/// `can't tell: …`.
fn estimated_text(found: Verdict<Estimate>) -> String {
    let why = match found {
        Verdict::Found(found) => match supported(found.value, 10) {
            Some(Supported::Number(value)) => return value,
            Some(Supported::Digits(re, im)) => return format!("≈ {}", complex_parts(&re, &im)),
            None => Cause::NumericIntegral(IntegralStop::NoDigits).to_string(),
        },
        Verdict::None(proof) => return proof.to_string(),
        Verdict::CantTell(why) => why.cause.to_string(),
    };
    format!("{CANT_TELL}: {why}")
}

/// What an estimate's error leaves of it.
pub(crate) enum Supported {
    /// A value that isn't a number: what it always was (`nan`, `inf`), with no mark.
    Number(String),
    /// The real and imaginary parts, each with the digits known.
    Digits(String, String),
}

/// The digits of an estimate that its error supports, at most `most`; `None` when there are
/// none.
pub(crate) fn supported(estimate: Estimate, most: usize) -> Option<Supported> {
    let Estimate { value, error } = estimate;
    if !(value.re.is_finite() && value.im.is_finite()) {
        return (error == 0.0).then(|| Supported::Number(complex_text(value)));
    }
    // a part that is exactly 0 beside one that isn't, and the imaginary part of a real value,
    // were never anything else
    let re = if value.re == 0.0 && value.im != 0.0 {
        Some("0".to_string())
    } else {
        digits_within(value.re, error, most)
    };
    let im = if value.im == 0.0 { Some("0".to_string()) } else { digits_within(value.im, error, most) };
    Some(Supported::Digits(re?, im?))
}

/// `x`, known to within `error`, to the most digits (at most `most`) that both ends of the
/// range round to; `0` when it is that within 1e-9; `None` when not even one is known. Where
/// they stop short of the units it says so: `1.2e+02`, not `120`.
fn digits_within(x: f64, error: f64, most: usize) -> Option<String> {
    supported_digits(x, error, most).map(|(value, digits)| format_g(value, digits))
}

/// An approximate complex value as `show` prints one: `-1`, `2.5*i`, `1 - 0.5*i`.
fn complex_text(z: Complex) -> String {
    if z.re.is_nan() {
        return format_g(z.re, 10);
    }
    let z = z.without_rounding();
    complex_parts(&format_g(z.re, 10), &format_g(z.im, 10))
}

/// Two parts, each already written as a number, as one complex number.
fn complex_parts(re: &str, im: &str) -> String {
    if im == "0" || im == "-0" {
        return re.to_string();
    }
    let (negative, size) = match im.strip_prefix('-') {
        Some(size) => (true, size),
        None => (false, im),
    };
    let size = match size {
        "1" => "i".to_string(),
        size => format!("{size}*i"),
    };
    match (re == "0" || re == "-0", negative) {
        (true, false) => size,
        (true, true) => format!("-{size}"),
        (false, false) => format!("{re} + {size}"),
        (false, true) => format!("{re} - {size}"),
    }
}

/// Solve an equation exactly (C4): `text` is the whole call, `solve(x^2 = 2, x)`. The
/// value is the answer as printed, `x = -sqrt(2) or x = sqrt(2)`; nothing in the document
/// changes (C4 decision 2: a printed answer).
#[must_use]
pub fn solve(doc: &Document, text: &str) -> Outcome<Option<String>> {
    match solve_in(text, doc.resolved(), Some(doc.window().view[0])) {
        Err(e) => fail(doc, e.to_string()),
        Ok(solutions) => {
            let answer = solutions.to_string();
            let message = format!("{}: {answer}", text.trim());
            done(doc.clone(), Some(answer), message)
        }
    }
}
