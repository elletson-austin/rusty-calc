//! Steps 9e and 9f: a matrix drawn (docs/design/vectors-matrices.md, decision 5): `plot` under
//! its definition is the moved grid, `morph s` the grid at (1 − t)I + tA, `eigen` its
//! eigenvector lines.

use document::actions::{Subplot, add_subplot, insert_line, slide, subplot_choices};
use document::reading::{Item, Line, LineReading, read};
use document::{Document, MatrixView, ObjectId, PlotKind};

fn readings(texts: &[&str]) -> Vec<LineReading> {
    let lines: Vec<Line> = texts
        .iter()
        .map(|t| {
            let trimmed = t.trim_start_matches(' ');
            Line::new(((t.len() - trimmed.len()) / 4) as u8, trimmed, [1.0, 0.0, 0.0])
        })
        .collect();
    read(&lines).lines().to_vec()
}

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let out = insert_line(&doc, usize::MAX, ((text.len() - trimmed.len()) / 4) as u8, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn plot_of(r: &LineReading) -> &document::Plot {
    match &r.item {
        Item::Plot(plot) => plot,
        other => panic!("not a plot: {other:?}"),
    }
}

fn error_of(r: &LineReading) -> &str {
    match &r.item {
        Item::Error(message) => message,
        other => panic!("not an error: {other:?}"),
    }
}

#[test]
fn plot_under_a_matrix_is_its_moved_grid() {
    let r = readings(&["A = [[2, 1], [1, 3]]", "    plot"]);
    let plot = plot_of(&r[1]);
    assert_eq!(plot.kind(), PlotKind::Grid);
    let draw = plot.matrix_of().expect("a matrix's drawing");
    assert_eq!(draw.moved_by(), Some([[2.0, 1.0], [1.0, 3.0]]));
    assert_eq!(draw.view, MatrixView::Grid);
}

#[test]
fn morph_moves_the_grid_from_the_identity_to_the_matrix() {
    let r = readings(&["A = [[2, 1], [1, 3]]", "s = 0.5", "    morph s"]);
    // the morph line is under t = 0.5's row, not A's: a formula row is needed
    assert!(matches!(&r[2].item, Item::Error(_)), "{:?}", r[2].item);
    let r = readings(&["s = 0.5", "A = [[2, 1], [1, 3]]", "    morph s"]);
    let draw = plot_of(&r[2]).matrix_of().expect("a matrix's drawing").clone();
    // (1 − t)I + tA at t = 1/2
    assert_eq!(draw.moved_by(), Some([[1.5, 0.5], [0.5, 2.0]]));
    assert!(matches!(&draw.view, MatrixView::Morph { slider, t } if slider == "s" && *t == 0.5));
    // q is a constant that isn't there
    let r = readings(&["A = [[2, 1], [1, 3]]", "    morph q"]);
    assert!(error_of(&r[1]).contains("q isn't a constant"), "{}", error_of(&r[1]));
}

#[test]
fn a_morph_follows_its_slider_and_a_matrix_with_sliders_follows_its_sliders() {
    let (d, ids) = doc(&["s = 0.25", "a = 2", "A = [[a, 0], [0, 1]]", "    morph s"]);
    let moved = |d: &Document| d.plot(ids[3]).and_then(|p| p.matrix_of().and_then(|m| m.moved_by())).unwrap();
    assert_eq!(moved(&d), [[1.25, 0.0], [0.0, 1.0]]);
    let d = slide(&d, ids[0], 1.0).doc;
    assert_eq!(moved(&d), [[2.0, 0.0], [0.0, 1.0]]);
    let d = slide(&d, ids[1], 4.0).doc;
    assert_eq!(moved(&d), [[4.0, 0.0], [0.0, 1.0]]);
}

#[test]
fn a_singular_matrix_is_a_collapsed_grid_and_draws() {
    let r = readings(&["A = [[1, 2], [2, 4]]", "    plot", "Z = [[0, 0], [0, 0]]", "    plot"]);
    assert_eq!(plot_of(&r[1]).kind(), PlotKind::Grid);
    assert_eq!(plot_of(&r[3]).kind(), PlotKind::Grid);
}

#[test]
fn a_matrix_that_is_not_2x2_says_what_it_is() {
    let r = readings(&[
        "B = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]",
        "    plot",
        "C = [[1, 2, 3], [4, 5, 6]]",
        "    plot",
    ]);
    let big = plot_of(&r[1]).matrix_of().expect("a 3×3 matrix's line is a plot with a note");
    assert!(big.note.as_deref().is_some_and(|n| n.contains("3D")), "{:?}", big.note);
    assert!(!big.is_plane() && big.moved_by().is_none());
    assert!(error_of(&r[3]).contains("2×3"), "{}", error_of(&r[3]));
}

#[test]
fn eigen_lines_are_the_real_eigenvector_directions() {
    let r = readings(&["A = [[2, 1], [1, 2]]", "    eigen"]);
    let draw = plot_of(&r[1]).matrix_of().expect("a matrix's drawing").clone();
    assert_eq!(plot_of(&r[1]).kind(), PlotKind::Eigen);
    let MatrixView::Eigen { lines } = &draw.view else { panic!("{:?}", draw.view) };
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0].value, lines[0].directions.clone()), (1.0, vec![vec![1.0, -1.0]]));
    assert_eq!((lines[1].value, lines[1].directions.clone()), (3.0, vec![vec![1.0, 1.0]]));
    assert!(draw.note.is_none());
}

#[test]
fn complex_eigenvalues_and_a_whole_plane_of_eigenvectors_are_said_on_the_line() {
    let r = readings(&["R = [[0, -1], [1, 0]]", "    eigen", "S = [[2, 0], [0, 2]]", "    eigen"]);
    let rotation = plot_of(&r[1]).matrix_of().expect("a matrix's drawing");
    let MatrixView::Eigen { lines } = &rotation.view else { panic!("{:?}", rotation.view) };
    assert!(lines.is_empty());
    assert!(
        rotation.note.as_deref().is_some_and(|n| n.contains("complex eigenvalues")),
        "{:?}",
        rotation.note
    );
    let scale = plot_of(&r[3]).matrix_of().expect("a matrix's drawing");
    assert!(scale.note.as_deref().is_some_and(|n| n.contains("every direction")), "{:?}", scale.note);
}

#[test]
fn morph_and_eigen_draw_only_a_matrix() {
    let r = readings(&["P = (2, 1)", "    eigen", "    morph s", "f(x) = x", "    eigen", "    dot"]);
    assert!(error_of(&r[1]).starts_with("eigen draws a square matrix, ℝ^(2×2) or ℝ^(3×3); P is ℝ² (line 1)"));
    assert!(error_of(&r[2]).starts_with("morph draws a square matrix"), "{}", error_of(&r[2]));
    assert!(matches!(&r[4].item, Item::Error(_)), "{:?}", r[4].item);
    // and a matrix is not a point
    let r = readings(&["A = [[1, 0], [0, 1]]", "    dot", "    arrow", "    contour"]);
    for line in &r[1..] {
        assert!(
            error_of(line).contains("A is ℝ^(2×2) (line 1). It draws as: plot, morph s, eigen"),
            "{}",
            error_of(line)
        );
    }
}

#[test]
fn the_plus_menu_offers_a_matrix_its_drawings() {
    let (d, ids) = doc(&["A = [[2, 1], [1, 3]]"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Subplot::Plot, Subplot::Morph, Subplot::Eigen]);
    let d = add_subplot(&d, ids[0], Subplot::Plot, [document::DEFAULT_RANGE; 3]).doc;
    assert!(!subplot_choices(&d, ids[0]).contains(&Subplot::Plot));
    let (d, ids) = doc(&["B = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Subplot::Plot, Subplot::Morph, Subplot::Eigen]);
    let _ = ids;
}

#[test]
fn morph_from_the_menu_defines_its_constant_with_a_slider_from_0_to_1() {
    let (d, ids) = doc(&["A = [[2, 1], [1, 3]]"]);
    let out = add_subplot(&d, ids[0], Subplot::Morph, [document::DEFAULT_RANGE; 3]);
    let id = out.value.expect("a morph line");
    let d = out.doc;
    assert_eq!(d.line(id).unwrap().text, "morph s");
    let (_, constant) = d.definition_named("s").expect("t is defined");
    assert_eq!(constant.body(), "0.5");
    let range = d.definitions().into_iter().find(|e| e.definition.name() == "s").and_then(|e| e.slider());
    let slider = range.expect("a constant with a slider");
    assert_eq!((slider.lo(), slider.hi()), (0.0, 1.0));
    assert_eq!(d.plot(id).unwrap().kind(), PlotKind::Morph);
    // a second morph under another matrix names another constant: s is taken
    let (d, ids) = doc(&["A = [[2, 1], [1, 3]]", "B = [[1, 1], [0, 1]]"]);
    let d = add_subplot(&d, ids[0], Subplot::Morph, [document::DEFAULT_RANGE; 3]).doc;
    let out = add_subplot(&d, ids[1], Subplot::Morph, [document::DEFAULT_RANGE; 3]);
    assert_eq!(out.doc.line(out.value.unwrap()).unwrap().text, "morph m");
}

#[test]
fn a_line_that_already_uses_the_name_keeps_it() {
    let (d, ids) = doc(&["f(x) = s*x", "A = [[2, 1], [1, 3]]"]);
    let out = add_subplot(&d, ids[1], Subplot::Morph, [document::DEFAULT_RANGE; 3]);
    assert_eq!(out.doc.line(out.value.unwrap()).unwrap().text, "morph m");
}

/// Only 2×2 and 3×3 are drawn; a 3×3's eigen line waits for the 3D view, saying so.
#[test]
fn matrices_past_3x3_or_below_2x2_are_not_drawn() {
    let r = readings(&[
        "D = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]",
        "    plot",
        "B = [[2, 0, 0], [0, 3, 0], [0, 0, 4]]",
        "    eigen",
    ]);
    assert!(error_of(&r[1]).contains("4×4"), "{}", error_of(&r[1]));
    let big = plot_of(&r[3]).matrix_of().expect("a 3×3 matrix's eigen line is a plot with a note");
    assert_eq!(big.view, MatrixView::Eigen { lines: Vec::new() });
    assert!(big.note.as_deref().is_some_and(|n| n.contains("3×3")), "{:?}", big.note);
}

#[test]
fn the_scale_note_names_the_eigenvalue() {
    let r = readings(&["S = [[2.5, 0], [0, 2.5]]", "    eigen"]);
    let note = plot_of(&r[1]).matrix_of().unwrap().note.clone().unwrap();
    assert_eq!(note, "every direction is an eigenvector of S (λ = 2.5): it only scales the plane");
}

#[test]
fn morph_from_the_menu_writes_its_constant_after_its_line() {
    let (d, ids) = doc(&["A = [[2, 1], [1, 3]]", "    plot", "y = x"]);
    let d = add_subplot(&d, ids[0], Subplot::Morph, [document::DEFAULT_RANGE; 3]).doc;
    let texts: Vec<String> = d
        .entries()
        .iter()
        .map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text))
        .collect();
    assert_eq!(texts, ["A = [[2, 1], [1, 3]]", "    plot", "    morph s", "s = 0.5", "y = x"]);
}

#[test]
fn an_eigen_line_that_cant_tell_says_why_and_draws_nothing() {
    let r = readings(&["A = [[approx(0.5), 1], [0, 1]]", "    eigen"]);
    let draw = plot_of(&r[1]).matrix_of().expect("a matrix's drawing");
    assert_eq!(draw.view, MatrixView::Eigen { lines: Vec::new() });
    assert_eq!(
        draw.note.as_deref(),
        Some("can't tell: solve needs exact numbers (numeric roots are for later)")
    );
}
