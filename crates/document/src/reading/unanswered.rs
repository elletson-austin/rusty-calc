//! A line that fails: an error, or an integral with no answer, which is an answer of its
//! own (docs/design/verdict.md).

use mathcore::{Definitions, integral_refusal};

use super::{Item, Shape};

impl Item {
    /// Why the line can't be used (drawn, or read by an action): its error, or the words of
    /// its integral's refusal. `None` for a line that works.
    #[must_use]
    pub(crate) fn failure(&self) -> Option<String> {
        match self {
            Item::Error(message) => Some(message.clone()),
            Item::Unanswered(refusal) => Some(refusal.to_string()),
            Item::Blank
            | Item::Comment
            | Item::Definition(_)
            | Item::Function(_)
            | Item::Solve { .. }
            | Item::Plot(_) => None,
        }
    }
}

/// A formula or definition whose error is an integral's refusal answers with it instead.
pub(super) fn unanswered(shape: &Shape, item: Item, defs: &Definitions) -> Item {
    let Item::Error(message) = &item else { return item };
    let refusal = match shape {
        Shape::Function(formula) => integral_refusal(formula, &[], defs, message),
        Shape::Definition(d) => integral_refusal(d.body(), d.params(), defs, message),
        Shape::Blank
        | Shape::Comment
        | Shape::Row { .. }
        | Shape::Solve(_)
        | Shape::Space(_)
        | Shape::Indented { .. }
        | Shape::Error(_) => None,
    };
    refusal.map_or(item, Item::Unanswered)
}
