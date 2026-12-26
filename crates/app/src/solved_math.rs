//! A `solve(…)` row's answer as math (pure; docs/design/display.md, "solve rows"): the roots
//! as `x = …` joined by "or", a family's whole number after it (`n ∈ ℤ`), the words around
//! them upright. The words and their order come from mathcore (`solved_pieces`,
//! `cas/words.rs`, O9a stage 3); here each piece is only set as math, so the fractions and
//! roots are typeset, not printed as text.
//!
//! ```text
//! solve(sin(x) = 1/2, x)       x = π/6 + 2πn  or  x = 5π/6 + 2πn,  n ∈ ℤ
//! solve(x + y = 3, x - y = 1, x, y)   x = 2,  y = 1
//! ```

use std::collections::BTreeSet;

use mathcore::{Expr, Piece, Solved, Verdict, solved_pieces};
use typeset::{AtomKind, Math, from_expr};

/// The answer, as one row of math. One piece of words (numeric roots, "none", why it can't
/// tell) is set as those words alone.
pub fn solved_math(answer: &Verdict<Solved>, vectors: &BTreeSet<String>) -> Math {
    let pieces = solved_pieces(answer);
    if let [Piece::Words(text)] = pieces.as_slice() {
        return words(text);
    }
    let mut parts = Vec::new();
    for piece in &pieces {
        piece_math(piece, vectors, &mut parts);
    }
    Math::row(parts).capped()
}

/// One piece, as math, onto `parts`.
fn piece_math(piece: &Piece, vectors: &BTreeSet<String>, parts: &mut Vec<Math>) {
    match piece {
        Piece::Words(text) => parts.push(words(text)),
        Piece::Equals(name, value) => parts.push(Math::row(vec![
            from_expr(&Expr::var(name), vectors),
            Math::atom(AtomKind::Relation, "="),
            from_expr(value, vectors),
        ])),
        Piece::About(decimal) => {
            // the minus sign of the math around it, not a hyphen
            let decimal = words(&decimal.replace('-', "−"));
            parts.push(Math::row(vec![Math::atom(AtomKind::Relation, "≈"), decimal]));
        }
        Piece::Value(value) => parts.push(from_expr(value, vectors)),
        Piece::Zero(factor) => parts.extend([
            from_expr(factor, vectors),
            Math::atom(AtomKind::Relation, "="),
            Math::atom(AtomKind::Number, "0"),
        ]),
        // `, n ∈ ℤ`
        Piece::Whole(n) => parts.extend([
            comma(),
            Math::row(vec![from_expr(n, vectors), Math::atom(AtomKind::Relation, "∈"), words("ℤ")]),
        ]),
        Piece::Comma => parts.push(comma()),
        Piece::Space => parts.push(Math::Space),
    }
}

fn words(text: &str) -> Math {
    Math::atom(AtomKind::Upright, text)
}

fn comma() -> Math {
    Math::atom(AtomKind::Punct, ",")
}
