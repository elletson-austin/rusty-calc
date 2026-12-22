//! Shaped inputs in the editor (R3g, docs/design/r3-typed-results.md): a function giving a
//! matrix draws nothing (evaluated only, with its caption); a function of a matrix takes its
//! size from the call; a named surface draws like a list in u and v.

use document::actions::{Subplot, insert_line, subplot_choices};
use document::display::type_caption;
use document::reading::Item;
use document::vector_rows::show;
use document::{Document, ObjectId, PlotKind};

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let out = insert_line(&doc, usize::MAX, ((text.len() - trimmed.len()) / 4) as u8, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn captions(doc: &Document, ids: &[ObjectId]) -> Vec<Option<String>> {
    ids.iter().map(|id| type_caption(doc, *id)).collect()
}

#[test]
fn a_function_giving_a_matrix_draws_nothing_and_is_evaluated() {
    // the user's example (2026-12-11), and one in another variable
    let (d, ids) = doc(&[
        "R(theta) = [[cos(theta), -sin(theta)], [sin(theta), cos(theta)]]",
        "Q(s) = [[s, 0], [0, 1]]",
        "v = vector(1, 0)",
        "R(pi/2)*v",
        "w = Q(3)*v",
    ]);
    let expected =
        [Some("R : ℝ → ℝ^(2×2)"), Some("Q : ℝ → ℝ^(2×2)"), Some("v ∈ ℝ²"), Some("ℝ²"), Some("w ∈ ℝ²")];
    assert_eq!(captions(&d, &ids), expected.map(|c| c.map(str::to_string)));
    // no style: "+" offers none, and nothing is drawn of it
    assert_eq!(subplot_choices(&d, ids[0]), []);
    assert_eq!(subplot_choices(&d, ids[1]), []);
    assert_eq!(d.plots().count(), 0);
    assert_eq!(show(&d, "R(pi/2)*v").value.as_deref(), Some("vector(0, 1)"));
    assert_eq!(show(&d, "w").value.as_deref(), Some("vector(3, 0)"));
    // drawn by a line under it, it says what it draws
    let (d, ids) = doc(&["R(theta) = [[cos(theta), -sin(theta)], [sin(theta), cos(theta)]]", "    plot"]);
    let Item::Error(message) = &d.reading_of(ids[1]).unwrap().item else { panic!("an error") };
    assert!(message.contains("R is ℝ → ℝ^(2×2) (line 1): nothing draws it"), "{message}");
}

#[test]
fn a_function_of_a_matrix_takes_its_shape_from_the_call() {
    let (d, ids) = doc(&["f(A) = det(A)", "f([[1, 2], [3, 4]])", "B = [[2, 0], [0, 5]]", "f(B)"]);
    let expected = [Some("f : ℝ^(n×n) → ℝ"), Some("ℝ"), Some("B ∈ ℝ^(2×2)"), Some("ℝ")];
    assert_eq!(captions(&d, &ids), expected.map(|c| c.map(str::to_string)));
    assert_eq!(show(&d, "f([[1, 2], [3, 4]])").value.as_deref(), Some("-2"));
    assert_eq!(show(&d, "f(B)").value.as_deref(), Some("10"));
    let (d, ids) = doc(&["f(A) = det(A)", "f([[1, 2, 3]])"]);
    let Item::Error(message) = &d.reading_of(ids[1]).unwrap().item else { panic!("an error") };
    assert!(message.contains("needs a square matrix ℝ^(n×n) for A"), "{message}");
}

#[test]
fn a_named_surface_draws_as_its_list_in_u_and_v() {
    let (d, ids) = doc(&[
        "S(a, b) = (cos(a)*sin(b), sin(a)*sin(b), cos(b))",
        "    plot colormap",
        "P = S(0, pi/2)",
        "S for u from 0 to pi",
        "    plot",
    ]);
    let expected = [Some("S : ℝ² → ℝ³"), None, Some("P ∈ ℝ³"), Some("ℝ² → ℝ³"), None];
    assert_eq!(captions(&d, &ids), expected.map(|c| c.map(str::to_string)));
    let surfaces: Vec<_> =
        d.plots().map(|(_, plot)| (plot.kind(), plot.parametric_surface_of().is_some())).collect();
    assert_eq!(
        surfaces,
        [(PlotKind::Surface { colormap: true }, true), (PlotKind::Surface { colormap: false }, true)]
    );
    assert_eq!(show(&d, "P").value.as_deref(), Some("(1, 0, 0)"));
    // its "+" offers the surface's styles only, and the line it writes draws
    let (bare, ids) = doc(&["S(u, v) = (u, v, u*v)"]);
    assert_eq!(subplot_choices(&bare, ids[0]), [Subplot::Plot]);
    let (d, ids) = doc(&["S(u, v) = (u, v, u*v)", "    arrows"]);
    let Item::Error(message) = &d.reading_of(ids[1]).unwrap().item else { panic!("an error") };
    assert!(message.contains("S is ℝ² → ℝ³ (line 1). It draws as: plot, plot colormap"), "{message}");
}

#[test]
fn a_function_of_a_matrix_giving_a_matrix_is_typed_and_shown() {
    let (d, ids) = doc(&[
        "g(A) = transpose(A)*A",
        "g([[1, 2], [3, 4]])",
        "B = g([[1, 1], [0, 1]])",
        "det(g([[1, 2], [3, 4]]))",
    ]);
    let expected = [Some("g : ℝ^(n×n) → ℝ^(n×n)"), Some("ℝ^(2×2)"), Some("B ∈ ℝ^(2×2)"), Some("ℝ")];
    assert_eq!(captions(&d, &ids), expected.map(|c| c.map(str::to_string)));
    for id in &ids {
        assert!(!matches!(d.reading_of(*id).unwrap().item, Item::Error(_)), "{:?}", d.reading_of(*id));
    }
    assert_eq!(show(&d, "det(B)").value.as_deref(), Some("1"));
}

#[test]
fn an_ordinary_function_at_a_matrix_is_worked_out_as_one() {
    let (d, ids) = doc(&["g(A) = A*A", "g([[1, 2], [3, 4]])", "h(A) = sin(A)", "h([[1, 2], [3, 4]])"]);
    let expected = [Some("g : ℝ → ℝ"), Some("ℝ^(2×2)"), Some("h : ℝ → ℝ"), None];
    assert_eq!(captions(&d, &ids), expected.map(|c| c.map(str::to_string)));
    assert!(!matches!(d.reading_of(ids[1]).unwrap().item, Item::Error(_)), "{:?}", d.reading_of(ids[1]));
    let Item::Error(message) = &d.reading_of(ids[3]).unwrap().item else { panic!("an error") };
    assert!(message.contains("In h(…)"), "{message}");
    assert_eq!(show(&d, "det(g([[1, 2], [3, 4]]))").value.as_deref(), Some("4"));
}
