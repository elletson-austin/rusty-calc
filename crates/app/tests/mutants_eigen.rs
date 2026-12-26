//! `eigen(A)` as math: what separates its parts (O8j).

use document::Document;
use document::display::Display;
use document::reading::Line;
use rusty_calc::display_math::math_of;
use typeset::Math;

/// The words and symbols of the math in reading order, a column vector as `[a b]`.
fn flat(math: &Math, out: &mut String) {
    match math {
        Math::Row(parts) => parts.iter().for_each(|p| flat(p, out)),
        Math::Atom(a) => out.push_str(&a.text),
        Math::Matrix(rows) | Math::Grid(rows) => {
            out.push('[');
            for cell in rows.iter().flatten() {
                flat(cell, out);
                out.push(' ');
            }
            out.push(']');
        }
        Math::Fenced(_, body) => flat(body, out),
        other => out.push_str(&format!("<{other:?}>")),
    }
}

fn eigen(matrix: &str) -> String {
    let mut doc = Document::default();
    let mut last = None;
    for (i, text) in [format!("A = {matrix}"), "eigen(A)".to_string()].iter().enumerate() {
        let (next, id) = doc.insert_line(i, Line::new(0, text.as_str(), [1.0, 0.0, 0.0]));
        (doc, last) = (next, Some(id));
    }
    match doc.display_of(last.unwrap()) {
        Some(Display::Shown(shown)) => {
            let mut out = String::new();
            flat(&math_of(shown), &mut out);
            out
        }
        other => panic!("{matrix}: {other:?}"),
    }
}

#[test]
fn pairs_vectors_and_complex_values_are_separated() {
    for (matrix, expected) in [
        ("[[2, 0], [0, 3]]", "eigenA=λ=2: [1 0 ]; λ=3: [0 1 ]"),
        ("[[2, 0], [0, 2]]", "eigenA=λ=2: [1 0 ], [0 1 ]"),
        ("[[0, -1], [1, 0]]", "eigenA=no real eigenvalues; in ℂ: λ=−i, λ=i"),
        ("[[1, 0, 0], [0, 0, -1], [0, 1, 0]]", "eigenA=λ=1: [1 0 0 ]; in ℂ also: λ=−i, λ=i"),
    ] {
        assert_eq!(eigen(matrix), expected, "{matrix}");
    }
}

#[test]
fn an_unsolved_factor_stands_alone_without_a_separator() {
    // λ⁵ − λ − 1
    let shown =
        eigen("[[0, 0, 0, 0, 1], [1, 0, 0, 0, 1], [0, 1, 0, 0, 0], [0, 0, 1, 0, 0], [0, 0, 0, 1, 0]]");
    assert!(shown.starts_with("eigenA=not solved exactly: ") && shown.ends_with("−λ−1 = 0"), "{shown}");
}
