//! A row that is one `solve(…)` call (docs/design/display.md, "solve rows"): read apart from
//! `reading.rs`, which holds what each kind of line means. The row draws nothing; its answer
//! shows in the display column. Solved with `solve_in`, as the command bar's `solve` is,
//! against the editor's resolved definitions.

use mathcore::{Definitions, MathError, Solved, Verdict, solve_in, split_tuple};

use crate::DEFAULT_RANGE;
use crate::reading::Item;

/// Whether `text` is, as a whole, one `solve(…)` call (what `Command::Solve` takes).
pub(crate) fn is_solve_call(text: &str) -> bool {
    let text = text.trim();
    text.get(..5).is_some_and(|start| start.eq_ignore_ascii_case("solve"))
        && split_tuple(&text[5..]).is_some_and(|(_, rest)| rest.is_empty())
}

/// The answer of the call `text`, a numeric search with no range written in the call
/// covering `range`. The reading takes `DEFAULT_RANGE` (it does not see the view); the
/// display searches what the view shows (window.rs).
pub(crate) fn answer(
    text: &str,
    resolved: &Definitions,
    range: (f64, f64),
) -> Result<Verdict<Solved>, MathError> {
    let call = format!("solve{}", &text.trim()[5..]);
    solve_in(&call, resolved, Some(range))
}

/// The row's item: the answer, or the message for its ⚠ (`explain` blames a broken
/// definition by its line, as for any row).
pub(crate) fn item(call: &str, resolved: &Definitions, explain: &dyn Fn(MathError, &str) -> String) -> Item {
    match answer(call, resolved, DEFAULT_RANGE) {
        Ok(answer) => Item::Solve { call: call.to_string(), answer: Box::new(answer) },
        Err(e) => Item::Error(explain(e, call)),
    }
}
