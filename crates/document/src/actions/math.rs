//! The math commands: show and solve.

use mathcore::{Complex, Number, compile_complex, exact_complex};

use super::*;

// ---- math ---------------------------------------------------------------------------

/// Work out the calculus in an expression. The value is the result text.
///
/// `show diff(x^2*y, x)` → `2*x*y`
/// `show integrate(t^2, t, 0, 3)` → `9`  (no variables left, so it's evaluated)
#[must_use]
pub fn show(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let result = crate::display::worked_out(text, doc.resolved()).and_then(|(expr, simplified)| {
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
        if mentions(&expr, Constant::I) || mentions(&simplified.expr, Constant::I) {
            Ok(complex_text(compile_complex(&expr, &[])?.eval(&[])))
        } else {
            Ok(format_g(compile(&expr, &[])?.eval(&[]), 10))
        }
    });
    match result {
        Err(e) => fail(doc, e.to_string()),
        Ok(result) => {
            let message = format!("{} = {result}", text.trim());
            done(doc.clone(), Some(result), message)
        }
    }
}

/// An approximate complex value as `show` prints one: `-1`, `2.5*i`, `1 - 0.5*i`.
fn complex_text(z: Complex) -> String {
    if z.re.is_nan() {
        return format_g(z.re, 10);
    }
    let z = z.without_rounding();
    let re = format_g(z.re, 10);
    if z.im == 0.0 {
        return re;
    }
    let size = match format_g(z.im.abs(), 10).as_str() {
        "1" => "i".to_string(),
        size => format!("{size}*i"),
    };
    match (z.re == 0.0, z.im < 0.0) {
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
