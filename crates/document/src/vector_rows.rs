//! Vector fields in the document (Step 9a, docs/design/vectors.md): `show F(1, 2, 3)`, and
//! which rows can be drawn with `arrows`. Pure, like every action.

use mathcore::{
    Constant, Definitions, Expr, Matrix, Refusal, Shaped, Tag, Verdict, eigen_call, field_operation,
    mentions, parse_matrix, parse_shaped, vector_call, vector_operation_value,
};

use crate::actions::{self, Outcome};
use crate::document::{Document, ObjectId};
use crate::held::held_part;
use crate::plot::one_equation;
use crate::reading::Item;

/// `show`, and a whole call of a vector field is shown as its vector: `show F(1, 2, 3)` →
/// `(1, 2, 3)`, each component worked out by `show` itself (`F(1, 2, 3).x`, …), so each is
/// simplified as `show` does. Anything else is `show`'s.
#[must_use]
pub fn show(doc: &Document, text: &str) -> Outcome<Option<String>> {
    // a point or a vector (Step 9c): `show P + v` → `(3, 3)`, `show 2*ihat + jhat` → `vector(2, 1)`
    match parse_shaped(text, doc.resolved()) {
        Ok(Some(shaped)) => return show_shaped(doc, text, &shaped),
        Ok(None) => {}
        // not a value (or not one that works out): `show` says what is wrong with it
        Err(_) => {}
    }
    // a matrix (Step 9d): `show A*B` → `[[5, 10], [11, 20]]`
    if let Ok(Some(matrix)) = parse_matrix(text, doc.resolved()) {
        return show_matrix(doc, text, &matrix);
    }
    // eigenvalues and eigenvectors (Step 9f): `show eigen(A)` → `λ = 1: vector(1, -1); λ = 3: …`
    match eigen_call(text, doc.resolved()) {
        Ok(Some(found)) => {
            let value = match found {
                Verdict::Found(found) => found.value.to_string(),
                Verdict::None(proof) => Refusal::None(proof.to_string()).to_string(),
                Verdict::CantTell(why) => Refusal::CantTell(why).to_string(),
            };
            return actions::done(doc.clone(), Some(value.clone()), format!("{} = {value}", text.trim()));
        }
        Ok(None) => {}
        Err(e) => return actions::fail(doc, e.to_string()),
    }
    // a field operation (R3c): `show curl(F)` → `vector(-1, -1, -1)`, its components worked out
    if let Some(field) = field_operation(text, doc.resolved()) {
        let held = doc.resolved().holding().and_then(|held| field_operation(text, held));
        let held = held.and_then(Result::ok).map(|(_, parts)| parts);
        return match field {
            Ok((_, parts)) => {
                let held = |index: usize| held.as_ref().and_then(|held| held.get(index));
                let parts = parts.iter().enumerate().map(|(index, part)| (part, held(index)));
                show_parts(doc, text, parts, "vector")
            }
            // the plane's curl is a scalar: `show curl(F)` is `show`'s, as `show div(F)` is
            Err(e) => {
                let scalar = actions::show(doc, text);
                if scalar.value.is_some() { scalar } else { actions::fail(doc, e.to_string()) }
            }
        };
    }
    let Some((name, count)) = vector_call(text, doc.resolved()) else { return actions::show(doc, text) };
    let call = text.trim();
    let arguments = call[name.len()..].trim_start();
    let mut values = Vec::with_capacity(count);
    for axis in ["x", "y", "z"].into_iter().take(count) {
        let shown = actions::show(doc, &format!("{name}{arguments}.{axis}"));
        match shown.value {
            Some(value) => values.push(value),
            None => return shown,
        }
    }
    let vector = format!("({})", values.join(", "));
    actions::done(doc.clone(), Some(vector.clone()), format!("{call} = {vector}"))
}

/// A point as `(3, 3)` and a vector as `vector(3, 3)`, each coordinate worked out by `show`.
fn show_shaped(doc: &Document, text: &str, shaped: &Shaped) -> Outcome<Option<String>> {
    let word = match shaped.tag() {
        Tag::Point => "",
        Tag::Vector => "vector",
    };
    let held = doc.resolved().holding().map(|held| parse_shaped(text, held)).transpose();
    let held = match held {
        Ok(held) => held.flatten(),
        Err(e) => return actions::fail(doc, e.to_string()),
    };
    let held = |index: usize| held.as_ref().and_then(|held| held.parts().get(index));
    let parts = shaped.parts().iter().enumerate().map(|(index, part)| (part, held(index)));
    show_parts(doc, text, parts, word)
}

/// One coordinate or entry as `show` prints it: from `held`, the same one as the held reading
/// has it, when a constant's error is to be carried into it.
fn show_part(doc: &Document, part: &Expr, held: Option<&Expr>) -> Outcome<Option<String>> {
    let Some(held) = held_part(part, held, doc.resolved()) else {
        return actions::show(doc, &part.to_string());
    };
    match actions::held_text(doc.resolved(), held, mentions(part, Constant::I)) {
        Ok(value) => actions::done(doc.clone(), Some(value), String::new()),
        Err(e) => actions::fail(doc, e.to_string()),
    }
}

/// A matrix as nested rows, `[[1, 2], [3, 4]]`, each entry worked out by `show`, and the
/// conditions it holds under after it.
fn show_matrix(doc: &Document, text: &str, matrix: &Matrix) -> Outcome<Option<String>> {
    let held = doc.resolved().holding().map(|held| parse_matrix(text, held)).transpose();
    let held = match held {
        Ok(held) => held.flatten(),
        Err(e) => return actions::fail(doc, e.to_string()),
    };
    let mut rows = Vec::with_capacity(matrix.row_count());
    for (r, row) in matrix.rows().iter().enumerate() {
        let mut entries = Vec::with_capacity(row.len());
        for (c, entry) in row.iter().enumerate() {
            let held = held.as_ref().and_then(|held| held.rows().get(r)?.get(c));
            let shown = show_part(doc, entry, held);
            match shown.value {
                Some(value) => entries.push(value),
                None => return shown,
            }
        }
        rows.push(format!("[{}]", entries.join(", ")));
    }
    let conditions: String = matrix.conditions().iter().map(|c| format!(" {c}")).collect();
    let value = format!("[{}]{conditions}", rows.join(", "));
    actions::done(doc.clone(), Some(value.clone()), format!("{} = {value}", text.trim()))
}

/// Whether `text` is a point, a vector or a matrix: a row of it on its own names a value and
/// draws nothing (Steps 9c and 9d).
#[must_use]
pub(crate) fn names_a_value(text: &str, defs: &Definitions) -> bool {
    matches!(parse_shaped(text, defs), Ok(Some(_)))
        || matrix_of(text, defs).is_some()
        || matches!(eigen_call(text, defs), Ok(Some(_)))
}

/// `text` as a matrix, if it is one. Only text that can name one is tried: with a matrix
/// defined, a `[`, or a `jacobian(…)` (which needs no matrix to be defined).
pub(crate) fn matrix_of(text: &str, defs: &Definitions) -> Option<mathcore::Matrix> {
    let may_be = !defs.matrices().is_empty() || text.contains('[') || text.contains("jacobian");
    if !may_be {
        return None;
    }
    parse_matrix(text, defs).ok().flatten()
}

/// Whether row `row` can be drawn another way, so it has a "+": a formula that reads, or the
/// definition of a vector field that works.
#[must_use]
pub fn is_drawable_row(doc: &Document, row: ObjectId) -> bool {
    let formula = match doc.reading_of(row).map(|r| &r.item) {
        // a bare `curl(F)` names a field; nothing to draw it with (Step 9b)
        Some(Item::Function(text)) => vector_operation_value(text, doc.resolved()).is_none(),
        Some(Item::Plot(_)) => true,
        // its `dots`, where it is one equation in x
        Some(Item::Solve { call, answer }) => one_equation(call, answer, doc.resolved()).is_ok(),
        Some(Item::Blank | Item::Comment | Item::Definition(_) | Item::Unanswered(_) | Item::Error(_))
        | None => false,
    };
    formula || is_vector_row(doc, row) || is_shaped_row(doc, row) || is_colored_row(doc, row)
}

/// Whether line `row` is a value at a grid's points that works (`w = c^2 + 1`): drawn with
/// `plot colormap` (maps.md).
fn is_colored_row(doc: &Document, row: ObjectId) -> bool {
    doc.line(row).is_some_and(|line| line.indent == 0)
        && matches!(
            doc.reading_of(row).map(|reading| &reading.item),
            Some(Item::Definition(definition)) if doc.resolved().values_at(definition.name()).is_some()
        )
}

/// Whether line `row` is the definition of a point, vector or matrix that works: a row that
/// can be drawn with `dot` and `arrow [from Q]` (Step 9c), or `plot`, `morph t` and `eigen`
/// (Steps 9e, 9f).
#[must_use]
pub fn is_shaped_row(doc: &Document, row: ObjectId) -> bool {
    doc.line(row).is_some_and(|line| line.indent == 0)
        && matches!(
            doc.reading_of(row).map(|reading| &reading.item),
            Some(Item::Definition(definition)) if doc.resolved().shaped(definition.name()).is_some()
                || doc.resolved().matrix(definition.name()).is_some()
        )
}

/// Whether line `row` is the definition of a vector field that works: a row that can be drawn
/// with `arrows`.
#[must_use]
pub fn is_vector_row(doc: &Document, row: ObjectId) -> bool {
    doc.line(row).is_some_and(|line| line.indent == 0)
        && matches!(
            doc.reading_of(row).map(|reading| &reading.item),
            Some(Item::Definition(definition)) if doc.resolved().vectors().contains_key(definition.name())
        )
}

/// `text = word(…)`: each of `parts` worked out by `show`, written `word(a, b)` (a point's
/// word is empty: `(a, b)`).
fn show_parts<'a>(
    doc: &Document,
    text: &str,
    parts: impl Iterator<Item = (&'a Expr, Option<&'a Expr>)>,
    word: &str,
) -> Outcome<Option<String>> {
    let mut values = Vec::new();
    for (part, held) in parts {
        let shown = show_part(doc, part, held);
        match shown.value {
            Some(value) => values.push(value),
            None => return shown,
        }
    }
    let written = format!("{word}({})", values.join(", "));
    actions::done(doc.clone(), Some(written.clone()), format!("{} = {written}", text.trim()))
}
