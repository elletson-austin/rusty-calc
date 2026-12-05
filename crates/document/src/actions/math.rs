//! The math commands: show and solve.

use super::*;

// ---- math ---------------------------------------------------------------------------

/// Work out the calculus in an expression. The value is the result text.
///
/// `show diff(x^2*y, x)` → `2*x*y`
/// `show integrate(t^2, t, 0, 3)` → `9`  (no variables left, so it's evaluated)
#[must_use]
pub fn show(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let worked_out = parse_with(text, doc.resolved()).and_then(|e| expand_calculus(&e));
    let result = worked_out.and_then(|expr| {
        // a line that asks for a form (`factor(…)`, `expand(…)`) is shown in it, never
        // swapped for a smaller one (C2 decision 12)
        let simplified = if asks_for_a_form(text) { simplify_keeping_form(&expr) } else { simplify(&expr) };
        // a complex number is shown exactly, a + b·i, since nothing evaluates i yet (C4b)
        let complex = mentions(&simplified.expr, Constant::I);
        if free_vars(&simplified.expr).is_empty() && !matches!(simplified.expr, Expr::Num(_)) && !complex {
            // a value: from the expression as worked out, which is undefined wherever a
            // guard would fail
            Ok(format_g(compile(&expr, &[])?.eval(&[]), 10))
        } else {
            // with its guards: `show diff(x^2/x)` → `1 {x ≠ 0}`
            Ok(simplified.to_string())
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

/// Solve an equation exactly (C4): `text` is the whole call, `solve(x^2 = 2, x)`. The
/// value is the answer as printed, `x = -sqrt(2) or x = sqrt(2)`; nothing in the document
/// changes (C4 decision 2: a printed answer).
#[must_use]
pub fn solve(doc: &Document, text: &str) -> Outcome<Option<String>> {
    match solve_in(text, doc.resolved(), Some(doc.view().x_range())) {
        Err(e) => fail(doc, e.to_string()),
        Ok(solutions) => {
            let answer = solutions.to_string();
            let message = format!("{}: {answer}", text.trim());
            done(doc.clone(), Some(answer), message)
        }
    }
}

/// Whether `text` is one call to `factor`, `expand` or `apart`, as a whole: `factor(x^2 - 1)`, but not
/// `factor(x) + 1` or `factor(x)*expand(y)`.
pub(super) fn asks_for_a_form(text: &str) -> bool {
    let text = text.trim();
    let Some(inside) = ["factor(", "expand(", "apart("].iter().find_map(|name| text.strip_prefix(name))
    else {
        return false;
    };
    let mut depth = 1usize; // the parenthesis after the name closes at the very end
    for (i, ch) in inside.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == inside.len();
                }
            }
            _ => {}
        }
    }
    false
}
