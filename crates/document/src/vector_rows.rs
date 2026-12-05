//! Vector fields in the document (Step 9a, docs/design/vectors.md): `show F(1, 2, 3)`, and
//! which rows can be drawn with `arrows`. Pure, like every action.

use mathcore::{Shaped, Tag, parse_shaped, vector_call, vector_operation_value};

use crate::actions::{self, Outcome};
use crate::document::{Document, ObjectId};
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
    let mut values = Vec::with_capacity(shaped.dimension());
    for part in shaped.parts() {
        let shown = actions::show(doc, &part.to_string());
        match shown.value {
            Some(value) => values.push(value),
            None => return shown,
        }
    }
    let list = values.join(", ");
    let value = match shaped.tag() {
        Tag::Point => format!("({list})"),
        Tag::Vector => format!("vector({list})"),
    };
    actions::done(doc.clone(), Some(value.clone()), format!("{} = {value}", text.trim()))
}

/// Whether row `row` can be drawn another way, so it has a "+": a formula that reads, or the
/// definition of a vector field that works.
#[must_use]
pub fn is_drawable_row(doc: &Document, row: ObjectId) -> bool {
    let formula = match doc.reading_of(row).map(|r| &r.item) {
        // a bare `curl(F)` names a field; nothing to draw it with (Step 9b)
        Some(Item::Function(text)) => vector_operation_value(text, doc.resolved()).is_none(),
        Some(Item::Plot(_)) => true,
        Some(Item::Blank | Item::Comment | Item::Definition(_) | Item::Error(_)) | None => false,
    };
    formula || is_vector_row(doc, row) || is_shaped_row(doc, row)
}

/// Whether line `row` is the definition of a point or vector that works: a row that can be
/// drawn with `dot` and `arrow [from Q]` (Step 9c).
#[must_use]
pub fn is_shaped_row(doc: &Document, row: ObjectId) -> bool {
    doc.line(row).is_some_and(|line| line.indent == 0)
        && matches!(
            doc.reading_of(row).map(|reading| &reading.item),
            Some(Item::Definition(definition)) if doc.resolved().shaped(definition.name()).is_some()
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
