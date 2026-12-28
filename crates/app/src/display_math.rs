//! A row's `document::Shown` as math (pure): its sides joined by `=`, then the result.
//!
//! ```text
//! written [a, 2]                    a = 2
//! written [y, taylor(…)] + result   y = T₃[eˣ](0) = 1 + x + x²/2 + x³/6
//! ```

use document::display::{EquilibriaList, Shown, Worked, Written};
use document::{Cell, PointList};
use mathcore::{Eigen, Eigenvalues, Expr, Syntax};
use typeset::{AtomKind, Math, from_expr, from_syntax};

use crate::solved_math::decimal_math;

/// The whole line, capped (`Math::TooBig` past the caps; layout then says so).
pub fn math_of(shown: &Shown) -> Math {
    let mut parts: Vec<Math> = Vec::new();
    let push = |parts: &mut Vec<Math>, math: Math| {
        if !parts.is_empty() {
            parts.push(Math::atom(AtomKind::Relation, "="));
        }
        parts.push(math);
    };
    for side in &shown.written {
        push(&mut parts, written(side, shown));
    }
    if let Some(result) = &shown.result {
        // a numeric integral's value follows `≈`, not `=`
        if matches!(result, Worked::Approximate(_) | Worked::Rounded(_)) {
            parts.push(Math::atom(AtomKind::Relation, "≈"));
            parts.push(worked(result, shown));
        } else {
            push(&mut parts, worked(result, shown));
        }
    }
    Math::row(parts).capped()
}

/// `math` cut into pieces that a long line may be broken between (display.md, "wrapping"):
/// at the top level of its row (nested rows flattened, nothing inside a fraction, fence or
/// script), before a binary `+`, `−`, `=` or other relation, and after a comma or semicolon.
/// A prefix minus is a symbol, so it never starts a line. Anything else is one piece; the
/// pieces joined are `math` again.
#[must_use]
pub fn pieces_of(math: &Math) -> Vec<Math> {
    let mut flat = Vec::new();
    flatten(math, &mut flat);
    let mut pieces: Vec<Vec<Math>> = Vec::new();
    let mut after_break = false;
    for part in flat {
        let breaks_before = matches!(
            &part,
            Math::Atom(atom) if matches!(atom.kind, AtomKind::Operator | AtomKind::Relation)
                && matches!(atom.text.as_str(), "+" | "\u{2212}" | "-" | "=" | "\u{2248}" | "<" | ">" | "\u{2264}" | "\u{2265}" | "\u{2260}")
                || atom.kind == AtomKind::Upright && atom.text.starts_with("or ")
        );
        let breaks_after = matches!(
            &part,
            Math::Atom(atom) if matches!(atom.kind, AtomKind::Punct | AtomKind::Upright)
                && atom.text.trim_end().ends_with([',', ';', ':'])
        );
        if pieces.is_empty() || breaks_before || after_break {
            pieces.push(Vec::new());
        }
        if let Some(last) = pieces.last_mut() {
            last.push(part);
        }
        after_break = breaks_after;
    }
    pieces.into_iter().filter(|p| !p.is_empty()).map(Math::row).collect()
}

fn flatten(math: &Math, out: &mut Vec<Math>) {
    match math {
        Math::Row(parts) => parts.iter().for_each(|p| flatten(p, out)),
        // words are one atom: cut into phrases, so a sentence can break between them
        Math::Atom(atom) if atom.kind == AtomKind::Upright => {
            out.extend(phrases(&atom.text).map(|p| Math::atom(AtomKind::Upright, p)));
        }
        other => out.push(other.clone()),
    }
}

/// `text` cut after a comma, semicolon or colon and before the word "or";
/// the parts joined are `text`.
fn phrases(text: &str) -> impl Iterator<Item = &str> {
    let mut cuts = vec![0];
    for (at, _) in text.match_indices(' ') {
        let (before, after) = (&text[..at], &text[at + 1..]);
        if before.ends_with([',', ';', ':']) || after.starts_with("or ") {
            cuts.push(at + 1);
        }
    }
    cuts.push(text.len());
    cuts.into_iter().collect::<Vec<_>>().windows(2).map(|w| &text[w[0]..w[1]]).collect::<Vec<_>>().into_iter()
}

/// A piece too wide for a line of its own cut into its words (a long sentence, or the
/// terms of a polynomial written out in words): each word with the space after it.
#[must_use]
pub fn words_of(piece: &Math) -> Vec<Math> {
    let mut parts = Vec::new();
    flatten(piece, &mut parts);
    parts
        .into_iter()
        .flat_map(|part| match part {
            Math::Atom(atom) if atom.kind == AtomKind::Upright => {
                atom.text.split_inclusive(' ').map(|word| Math::atom(AtomKind::Upright, word)).collect()
            }
            other => vec![other],
        })
        .collect()
}

/// The words a plot's label starts with when it isn't a plain graph (`contour z = x*y`).
const LABEL_WORDS: [&str; 10] =
    ["contour", "gradient", "tangent", "hessdet", "critical", "extrema", "arrow", "grid", "morph", "eigen"];

/// What a label has after its formula, upright: a field's words (`F arrows normed`, `x' = y,
/// y' = -x slopes`), a tangent's point (`tangent y = x^2 at 2`: `at` isn't a·t), a
/// solution's start (`y' = x - y from (0, 3)`).
const TRAILING_WORDS: [&str; 8] =
    [" arrows", " slopes", " particles", " equilibria", " eigenvectors", " separatrices", " at ", " from "];

/// A legend row's label as math: the kind's word upright, then the formula as the display
/// column would write it (read against `doc`'s definitions). What doesn't read stays text.
pub fn label_math(doc: &document::Document, label: &str) -> Math {
    let (word, formula) = match label.split_once(' ') {
        Some((word, rest)) if LABEL_WORDS.contains(&word) => (Some(word), rest),
        Some(_) | None => (None, label),
    };
    // a field's words come after it (`g arrows normed`): upright, not read as a product
    let tail = TRAILING_WORDS.iter().find_map(|w| formula.find(w).map(|at| formula.split_at(at)));
    let math = match tail {
        Some((formula, words)) => {
            Math::row(vec![math_of(&doc.display_of_text(formula)), Math::atom(AtomKind::Upright, words)])
        }
        None => math_of(&doc.display_of_text(formula)),
    };
    match word {
        Some(word) => Math::row(vec![Math::atom(AtomKind::Upright, &format!("{word} ")), math]).capped(),
        None => math,
    }
}

fn written(side: &Written, shown: &Shown) -> Math {
    match side {
        Written::Formula(syntax) => from_syntax(syntax, &shown.vectors),
        Written::Tuple(parts) => Math::tuple(parts.iter().map(|p| from_syntax(p, &shown.vectors)).collect()),
        Written::Column(parts) => {
            Math::column(parts.iter().map(|p| from_syntax(p, &shown.vectors)).collect())
        }
        Written::Text(text) => Math::atom(AtomKind::Upright, text),
        // x ↦ cos x (maps.md): the name is the row's, so no arrow over it
        Written::Map { var, rule } => Math::row(vec![
            from_syntax(&Syntax::Name { name: var.clone(), pos: 0 }, &Default::default()),
            Math::atom(AtomKind::Relation, "↦"),
            written(rule, shown),
        ]),
    }
}

fn worked(result: &Worked, shown: &Shown) -> Math {
    match result {
        Worked::Formula(expr) | Worked::Approximate(expr) => from_expr(expr, &shown.vectors),
        Worked::Rounded(inner) => worked(inner, shown),
        Worked::Solved(answer) => crate::solved_math::solved_math(answer, &shown.vectors),
        Worked::Tuple(parts) => Math::tuple(parts.iter().map(|p| from_expr(p, &shown.vectors)).collect()),
        Worked::Column(parts) => Math::column(parts.iter().map(|p| from_expr(p, &shown.vectors)).collect()),
        Worked::Unanswered(refusal) => Math::atom(AtomKind::Upright, &refusal.to_string()),
        Worked::Eigen(found) => eigen_math(found, shown),
        Worked::Points(list) => joined(points_rows(list, shown)),
        Worked::Equilibria(listed) => joined(equilibria_rows(listed, shown)),
        Worked::Matrix(matrix) => {
            let rows = matrix
                .rows()
                .iter()
                .map(|row| row.iter().map(|e| from_expr(e, &shown.vectors)).collect())
                .collect();
            let grid = Math::Grid(rows);
            if matrix.conditions().is_empty() {
                return grid;
            }
            // the conditions the entries hold under, as text after the grid
            let conditions: Vec<String> = matrix.conditions().iter().map(ToString::to_string).collect();
            Math::row(vec![grid, Math::atom(AtomKind::Upright, &format!(" {}", conditions.join(" ")))])
        }
    }
}

/// `eigen(A)`: `λ = 1: (1, -1)ᵀ as a column; λ = 3: …`, then the complex ones, unsolved factors
/// and conditions as text after.
fn eigen_math(found: &Eigen, shown: &Shown) -> Math {
    let text = |s: &str| Math::atom(AtomKind::Upright, s);
    // `λ = …`, with its decimal after a long one
    let lambda = |value: &Expr| {
        let relation = |sign: &str| Math::atom(AtomKind::Relation, sign);
        let mut parts =
            vec![Math::atom(AtomKind::Ident, "λ"), relation("="), from_expr(value, &shown.vectors)];
        if let Some(decimal) = found.decimal_of(value) {
            parts.push(Math::row(vec![relation("≈"), decimal_math(decimal)]));
        }
        parts
    };
    let mut parts: Vec<Math> = Vec::new();
    let separate = |parts: &mut Vec<Math>| {
        if !parts.is_empty() {
            parts.push(text("; "));
        }
    };
    for pair in &found.pairs {
        separate(&mut parts);
        parts.extend(lambda(&pair.value));
        parts.push(text(": "));
        for (i, vector) in pair.vectors.iter().enumerate() {
            if i > 0 {
                parts.push(text(", "));
            }
            parts.push(Math::column(vector.iter().map(|e| from_expr(e, &shown.vectors)).collect()));
        }
    }
    if !found.non_real.is_empty() {
        separate(&mut parts);
        parts.push(text(if found.pairs.is_empty() {
            "no real eigenvalues; in ℂ: "
        } else {
            "in ℂ also: "
        }));
        for (i, value) in found.non_real.iter().enumerate() {
            if i > 0 {
                parts.push(text(", "));
            }
            parts.extend(lambda(value));
        }
    }
    if found.unlisted_non_real && !found.pairs.is_empty() {
        separate(&mut parts);
        parts.push(text(mathcore::UNLISTED_NON_REAL));
    }
    if !found.unsolved.is_empty() {
        separate(&mut parts);
        parts.push(text("not solved exactly: "));
        for (i, factor) in found.unsolved.iter().enumerate() {
            if i > 0 {
                parts.push(text(", "));
            }
            parts.push(from_expr(factor, &shown.vectors));
            parts.push(text(" = 0"));
        }
    }
    for condition in &found.conditions {
        parts.push(text(&format!(" {condition}")));
    }
    Math::row(parts)
}

/// The rows of a result that is a list, each on lines of its own in the display column: an
/// `equilibria` line's points (equilibria.md, decision 5) and a `critical(…)` or
/// `extrema(…)` row's. `None` for anything else.
#[must_use]
pub fn list_rows(shown: &Shown) -> Option<Vec<Math>> {
    let rows = match &shown.result {
        Some(Worked::Equilibria(listed)) if shown.written.is_empty() => equilibria_rows(listed, shown),
        Some(Worked::Points(list)) if shown.written.is_empty() => points_rows(list, shown),
        Some(_) | None => return None,
    };
    Some(rows.into_iter().map(Math::capped).collect())
}

/// A list as one row (`math_of`): its rows, separated by semicolons.
fn joined(rows: Vec<Math>) -> Math {
    let mut parts = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            parts.push(Math::atom(AtomKind::Upright, "; "));
        }
        parts.push(row);
    }
    Math::row(parts)
}

/// A point list's header, then a row per point.
fn points_rows(list: &PointList, shown: &Shown) -> Vec<Math> {
    let mut rows = vec![Math::atom(AtomKind::Upright, &list.header)];
    rows.extend(list.rows.iter().map(|row| Math::row(row.iter().map(|c| cell_math(c, shown)).collect())));
    rows
}

fn cell_math(cell: &Cell, shown: &Shown) -> Math {
    match cell {
        Cell::Words(text) => Math::atom(AtomKind::Upright, text),
        Cell::Name(name) => Math::atom(AtomKind::Ident, name),
        Cell::Relation(sign) => Math::atom(AtomKind::Relation, &sign.to_string()),
        Cell::Formula(expr) => from_expr(expr, &shown.vectors),
        Cell::Decimal(decimal) => decimal_math(decimal),
        Cell::Tuple(parts) => Math::tuple(parts.iter().map(|c| cell_math(c, shown)).collect()),
        Cell::Family(indices) => Math::atom(AtomKind::Upright, &format!(" {{{} ∈ ℤ}}", indices.join(", "))),
    }
}

/// One row per point, its type and its eigenvalues, `(x, y) = (0, 0): saddle, λ = −1, 1`; a
/// search's list starts with the range it covered and writes `≈`.
fn equilibria_rows(listed: &EquilibriaList, shown: &Shown) -> Vec<Math> {
    let text = |s: &str| Math::atom(AtomKind::Upright, s);
    let names =
        |names: &[String]| Math::tuple(names.iter().map(|n| Math::atom(AtomKind::Ident, n)).collect());
    let lambda = || Math::atom(AtomKind::Ident, "λ");
    match listed {
        EquilibriaList::Exact { names: state, found, about } => {
            if found.points.is_empty() {
                return vec![text("no equilibria (exact)")];
            }
            let mut rows = Vec::with_capacity(found.points.len());
            let approximately = || Math::atom(AtomKind::Relation, "≈");
            for (point, about) in found.points.iter().zip(about) {
                let mut parts = vec![
                    names(state),
                    Math::atom(AtomKind::Relation, "="),
                    Math::tuple(point.at.iter().map(|e| from_expr(e, &shown.vectors)).collect()),
                ];
                if let Some(decimals) = &about.at {
                    let decimals = decimals.iter().map(|d| decimal_math(d)).collect();
                    parts.extend([approximately(), Math::tuple(decimals)]);
                }
                if !point.indices.is_empty() {
                    parts.push(text(&format!(" {{{} ∈ ℤ}}", point.indices.join(", "))));
                }
                for (j, outcome) in point.outcomes.iter().enumerate() {
                    parts.push(text(if j == 0 { ": " } else { "; or " }));
                    parts.push(text(&document::equilibria_rows::kind_words(outcome.kind)));
                    parts.push(text(", "));
                    match &outcome.eigen {
                        Eigenvalues::Exact(values) => {
                            parts.extend([lambda(), Math::atom(AtomKind::Relation, "=")]);
                            for (k, value) in values.iter().enumerate() {
                                if k > 0 {
                                    parts.push(text(", "));
                                }
                                parts.push(from_expr(value, &shown.vectors));
                            }
                            if let Some(Some(decimals)) = about.eigen.get(j) {
                                parts.push(approximately());
                                for (k, decimal) in decimals.iter().enumerate() {
                                    if k > 0 {
                                        parts.push(text(", "));
                                    }
                                    parts.push(decimal_math(decimal));
                                }
                            }
                        }
                        Eigenvalues::Approximate(values) => parts.extend([
                            lambda(),
                            Math::atom(AtomKind::Relation, "≈"),
                            text(&document::equilibria_rows::approximate_eigenvalues(values)),
                        ]),
                    }
                }
                rows.push(Math::row(parts));
            }
            rows
        }
        EquilibriaList::Found { names: state, found, eigenvalues, .. } => {
            let mut rows = vec![text(&document::equilibria_rows::header(listed))];
            for (point, values) in found.points.iter().zip(eigenvalues) {
                let at: Vec<Math> = point
                    .at
                    .iter()
                    .map(|&v| Math::atom(AtomKind::Number, &document::format_g(v, 6)))
                    .collect();
                rows.push(Math::row(vec![
                    names(state),
                    Math::atom(AtomKind::Relation, "≈"),
                    Math::tuple(at),
                    text(&format!(": {}, ", document::equilibria_rows::kind_words(point.kind))),
                    lambda(),
                    Math::atom(AtomKind::Relation, "≈"),
                    text(&document::equilibria_rows::approximate_eigenvalues(values)),
                ]));
            }
            rows
        }
    }
}

#[cfg(test)]
mod tests {
    use document::Document;
    use document::display::Display;
    use document::reading::Line;

    use super::*;

    fn math(texts: &[&str], row: usize) -> Math {
        let mut doc = Document::default();
        let mut ids = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            let (next, id) = doc.insert_line(i, Line::new(0, *text, [1.0, 0.0, 0.0]));
            doc = next;
            ids.push(id);
        }
        match doc.display_of(ids[row]) {
            Some(Display::Shown(shown)) => math_of(shown),
            other => panic!("{other:?}"),
        }
    }

    fn atoms(math: &Math, out: &mut String) {
        match math {
            Math::Row(parts) => parts.iter().for_each(|p| atoms(p, out)),
            Math::Atom(a) => out.push_str(&a.text),
            Math::Frac(a, b) => {
                out.push('{');
                atoms(a, out);
                out.push_str("}/{");
                atoms(b, out);
                out.push('}');
            }
            Math::Script { base, sup, sub } => {
                atoms(base, out);
                for (mark, part) in [('_', sub), ('^', sup)] {
                    if let Some(part) = part {
                        out.push(mark);
                        atoms(part, out);
                    }
                }
            }
            Math::Fenced(fence, body) => {
                let (open, close) = fence.chars();
                out.push(open);
                atoms(body, out);
                out.push(close);
            }
            Math::Accent(_, body) => atoms(body, out),
            Math::Space
            | Math::Root { .. }
            | Math::BigOp { .. }
            | Math::Cases(_)
            | Math::Matrix(_)
            | Math::Grid(_) => {}
            Math::TooBig => out.push('!'),
        }
    }

    fn flat(math: &Math) -> String {
        let mut out = String::new();
        atoms(math, &mut out);
        out
    }

    #[test]
    fn a_numeric_integrals_value_follows_approximately_equals() {
        let line = math(&["integrate(e^(-t^2), t, 0, 1000)"], 0);
        assert!(flat(&line).ends_with("\u{2248}0.886227"), "{}", flat(&line));
    }

    #[test]
    fn a_long_line_breaks_before_plus_minus_and_equals_and_after_commas() {
        let pieces = pieces_of(&math(&["y = taylor(e^x, x, 0, 3)"], 0));
        let texts: Vec<String> = pieces.iter().map(flat).collect();
        assert!(texts[0] == "y" && texts[1].starts_with('='), "{texts:?}");
        // before each binary + (the result is 1 + x + x²/2 + x³/6): four terms, two relations
        assert!(texts.iter().filter(|t| t.starts_with('+')).count() >= 3, "{texts:?}");
        // the pieces joined are the whole line
        assert_eq!(texts.concat(), flat(&math(&["y = taylor(e^x, x, 0, 3)"], 0)));
        // a prefix minus doesn't start a piece; a comma ends one
        let pieces: Vec<String> =
            pieces_of(&math(&["solve(x + y = 3, x - y = 1, x, y)"], 0)).iter().map(flat).collect();
        assert!(pieces.iter().any(|p| p.ends_with(',')), "{pieces:?}");
        assert_eq!(pieces_of(&Math::atom(AtomKind::Ident, "x")).len(), 1);
    }

    #[test]
    fn a_sentence_breaks_at_its_commas_colons_and_ors_and_at_last_between_words() {
        let words = Math::atom(AtomKind::Upright, "roots found, approximate: x ≈ 1 or x ≈ 2");
        let phrases: Vec<String> = pieces_of(&words).iter().map(flat).collect();
        assert_eq!(phrases, ["roots found, ", "approximate: ", "x ≈ 1 ", "or x ≈ 2"]);
        let singles: Vec<String> = words_of(&pieces_of(&words)[0]).iter().map(flat).collect();
        assert_eq!(singles, ["roots ", "found, "]);
    }

    #[test]
    fn a_definition_reads_name_equals_body() {
        assert_eq!(flat(&math(&["a = 2"], 0)), "a=2");
        assert_eq!(flat(&math(&["f(x) = x^2/4"], 0)), "f(x)={x^2}/{4}");
    }

    #[test]
    fn a_worked_operation_adds_its_result() {
        let flat = flat(&math(&["y = taylor(e^x, x, 0, 3)"], 0));
        assert_eq!(flat.matches('=').count(), 2, "{flat}");
    }

    #[test]
    fn a_solve_row_is_its_answer_typeset() {
        let family = flat(&math(&["solve(sin(x) = 1/2, x)"], 0));
        assert!(family.starts_with("x=") && family.contains("or") && family.contains("n∈ℤ"), "{family}");
        assert!(family.contains('π') && family.contains('/'), "{family}");
        assert_eq!(family.matches("∈ℤ").count(), 1, "{family}");
        assert_eq!(flat(&math(&["solve(t^2 = 4, t)"], 0)), "t=−2ort=2");
        let system = flat(&math(&["solve(x + y = 3, x - y = 1, x, y)"], 0));
        assert_eq!(system, "x=2,y=1");
        assert!(flat(&math(&["solve(x^2 = -1, x)"], 0)).contains("ℂ"));
        assert!(flat(&math(&["solve(cos(x) = x, x)"], 0)).contains("approximate"));
        // a long root and its decimal
        let cubic = flat(&math(&["solve(x^3 - 3x + 1 = 0, x)"], 0));
        assert!(cubic.contains("≈−1.87939orx=") && cubic.ends_with("≈1.53209"), "{cubic}");
    }

    #[test]
    fn a_solve_row_sets_the_special_cases_after_the_answer() {
        // C4i: `; for a = 0: …` after the main answer, for one equation and for a system
        let one = flat(&math(&["solve(a*x^2 + x = 0, x)"], 0));
        assert!(one.starts_with("x=0orx="), "{one}");
        assert!(one.ends_with("; for a=0: x=0"), "{one}");
        let none = flat(&math(&["solve(x + y = a, 2x + 2y = 3, x, y)"], 0));
        assert!(none.starts_with("no solutions; for a=") && none.ends_with("y free"), "{none}");
        let guard = flat(&math(&["solve(a*x + y = 1, x - y = 2, x, y)"], 0));
        assert!(guard.ends_with("; for a=−1: no solutions"), "{guard}");
        // C4j: a case with cases of its own is set in parentheses, none of it dropped
        let nested = flat(&math(&["solve(a*x = b, x)"], 0));
        assert!(nested.ends_with("; for a=0: (no solutions; for b=0: every x)"), "{nested}");
        // C4k: so is a system's
        let system = flat(&math(&["solve(x + y + z = a, x + y + z = b, x + y + z = c, x, y, z)"], 0));
        assert!(system.contains("; for a=b: (no solutions; for b=c: "), "{system}");
    }

    #[test]
    fn a_curl_shows_its_vector_and_its_components() {
        let text = flat(&math(&["F(x, y, z) = (y, -x, 0)", "G(x, y, z) = curl(F)"], 1));
        assert!(text.contains('∇'), "{text}");
        assert_eq!(text.matches('=').count(), 2, "{text}");
    }

    #[test]
    fn a_legend_label_is_its_kinds_word_then_the_formula() {
        let doc = Document::default();
        assert_eq!(flat(&label_math(&doc, "contour z = x^2 + y^2")), "contour z=x^2+y^2");
        assert_eq!(flat(&label_math(&doc, "y = x^2/4")), "y={x^2}/{4}");
        // a tangent's point after its formula, `at` a word, not a·t
        assert_eq!(flat(&label_math(&doc, "tangent y = x^2/4 at 2")), "tangent y={x^2}/{4} at 2");
        // a solution's start is words after the formula, not a product `y·from(0,3)`
        assert_eq!(flat(&label_math(&doc, "y' = x - y from (0, 3)")), "y'=x−y from (0, 3)");
        // what doesn't read stays as it was, and a count row is text
        assert_eq!(flat(&label_math(&doc, "… and 3 more")), "… and 3 more");
    }

    #[test]
    fn a_line_past_the_caps_is_too_big_to_show() {
        let x = mathcore::Syntax::Name { name: "x".to_string(), pos: 0 };
        let shown = Shown {
            written: vec![Written::Tuple(vec![x; 3000])],
            result: None,
            vectors: std::collections::BTreeSet::new(),
        };
        assert_eq!(math_of(&shown), Math::TooBig);
    }
}
