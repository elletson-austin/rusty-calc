//! Step 9d: matrices in the document (docs/design/vectors-matrices.md): a name holds one,
//! `show` prints it in nested rows, the display column writes it in brackets, a row of one
//! draws nothing.

use document::actions::insert_line;
use document::display::{Display, Worked, Written};
use document::reading::{Item, Line, LineReading, read};
use document::vector_rows::{is_drawable_row, show};
use document::{Document, ObjectId};

fn readings(texts: &[&str]) -> Vec<LineReading> {
    let lines: Vec<Line> = texts.iter().map(|t| Line::new(0, *t, [1.0, 0.0, 0.0])).collect();
    read(&lines).lines().to_vec()
}

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let out = insert_line(&doc, usize::MAX, 0, text);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn shown(texts: &[&str], row: usize) -> document::display::Shown {
    let (d, ids) = doc(texts);
    match d.display_of(ids[row]) {
        Some(Display::Shown(shown)) => shown.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_definition_holds_a_matrix_in_either_form() {
    let r = readings(&["A = [[1, 2], [3, 4]]", "B = [1, 0; 2, 5]", "C = A*B", "d = det(C)", "k = A[1, 2]"]);
    for (i, item) in r.iter().enumerate() {
        assert!(matches!(item.item, Item::Definition(_)), "line {}: {:?}", i + 1, item.item);
    }
}

#[test]
fn a_bad_matrix_is_an_error_on_its_line_and_its_users() {
    let r = readings(&[
        "A = [[1, 2], [3]]",
        "B = A*A",
        "C = [[1, 2], [3, 4]]",
        "D = C*[[1, 2, 3]]",
        "S = [1, 2, 3]",
    ]);
    assert!(matches!(&r[0].item, Item::Error(m) if m.contains("same length")), "{:?}", r[0].item);
    assert!(matches!(&r[1].item, Item::Error(m) if m.contains("error")), "{:?}", r[1].item);
    assert!(
        matches!(&r[3].item, Item::Error(m) if m == "a product needs C's columns to be the matrix's rows; C is ℝ^(2×2), the matrix is ℝ^(1×3)"),
        "{:?}",
        r[3].item
    );
    assert!(matches!(&r[4].item, Item::Error(m) if m.contains("[[1, 2, 3]]")), "{:?}", r[4].item);
}

#[test]
fn a_bare_row_of_a_matrix_draws_nothing_and_has_no_plus_but_its_definition_has_one() {
    let r = readings(&["A = [[1, 2], [3, 4]]", "A*A", "inverse(A)", "[1, 2; 3, 4]"]);
    for item in &r[1..] {
        assert!(matches!(item.item, Item::Function(_)), "{:?}", item.item);
    }
    let (d, ids) = doc(&["A = [[1, 2], [3, 4]]", "A*A"]);
    // (9e: a matrix definition draws, with plot, morph s and eigen; bare rows of one still do not)
    assert!(is_drawable_row(&d, ids[0]), "a matrix definition has a +: plot, morph s, eigen");
}

/// Step 9f: `eigen(A)` is an answer: `show` prints it, a row of it is read (draws nothing), and
/// its display shows the result.
#[test]
fn eigen_of_a_matrix_is_shown_and_displayed() {
    let (d, ids) =
        doc(&["A = [[2, 1], [1, 2]]", "eigen(A)", "R = [[0, -1], [1, 0]]", "eigen(R)", "eigen(5)"]);
    let value = show(&d, "eigen(A)").value;
    assert_eq!(value.as_deref(), Some("λ = 1: vector(1, -1); λ = 3: vector(1, 1)"));
    let complex = show(&d, "eigen(R)").value.expect("complex eigenvalues are said");
    assert!(complex.starts_with("no real eigenvalues; in ℂ:"), "{complex}");
    for row in [1, 3] {
        match d.reading_of(ids[row]).map(|r| &r.item) {
            Some(Item::Error(message)) => panic!("{message}"),
            other => assert!(other.is_some()),
        }
        match d.display_of(ids[row]) {
            Some(Display::Shown(shown)) => {
                assert!(matches!(shown.result, Some(Worked::Eigen(_))), "{shown:?}")
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(show(&d, "eigen(5)").value.is_none(), "eigen of a number is an error");
}

#[test]
fn show_prints_a_matrix_in_nested_rows_and_its_conditions() {
    let (d, _) = doc(&["A = [[1, 2], [3, 4]]", "v = vector(1, 1)", "P = (1, 2)"]);
    assert_eq!(show(&d, "A*A").value.as_deref(), Some("[[7, 10], [15, 22]]"));
    assert_eq!(show(&d, "[1, 2; 3, 4]").value.as_deref(), Some("[[1, 2], [3, 4]]"));
    assert_eq!(show(&d, "inverse(A)").value.as_deref(), Some("[[-2, 1], [1.5, -0.5]]"));
    assert_eq!(show(&d, "det(A)").value.as_deref(), Some("-2"));
    assert_eq!(show(&d, "A[2, 1]").value.as_deref(), Some("3"));
    assert_eq!(show(&d, "A*v").value.as_deref(), Some("vector(3, 7)"));
    assert_eq!(show(&d, "A*P").value.as_deref(), Some("(5, 11)"));
    assert_eq!(
        show(&d, "inverse([[a, b], [c, d]])").value.as_deref(),
        Some("[[d/(a*d - b*c), -b/(a*d - b*c)], [-c/(a*d - b*c), a/(a*d - b*c)]] {a*d - b*c ≠ 0}")
    );
    let bad = show(&d, "A*[[1, 2, 3]]");
    assert!(bad.value.is_none());
}

#[test]
fn the_display_writes_a_matrix_in_brackets_and_works_out_what_is_computed() {
    let written = shown(&["A = [[1, 2], [3, 4]]"], 0);
    assert!(
        matches!(&written.written[1], Written::Formula(mathcore::Syntax::Matrix(rows)) if rows.len() == 2)
    );
    assert_eq!(written.result, None);

    let product = shown(&["A = [[1, 2], [3, 4]]", "B = A*A"], 1);
    assert!(
        matches!(&product.result, Some(Worked::Matrix(m)) if m.to_string() == "[[7, 10], [15, 22]]"),
        "{:?}",
        product.result
    );

    let bare = shown(&["A = [[1, 2], [3, 4]]", "transpose(A)"], 1);
    assert!(matches!(&bare.result, Some(Worked::Matrix(_))), "{:?}", bare.result);

    let number = shown(&["A = [[1, 2], [3, 4]]", "d = det(A)"], 1);
    assert!(matches!(&number.result, Some(Worked::Formula(_))), "{:?}", number.result);
}

#[test]
fn a_matrix_to_a_power_is_a_matrix_in_a_definition_and_in_the_display() {
    let power = shown(&["A = [[1, 2], [3, 4]]", "B = A^2"], 1);
    assert!(
        matches!(&power.result, Some(Worked::Matrix(m)) if m.to_string() == "[[7, 10], [15, 22]]"),
        "{:?}",
        power.result
    );
    let inverse = shown(&["A = [[1, 2], [3, 4]]", "A^-1"], 1);
    assert!(matches!(&inverse.result, Some(Worked::Matrix(_))), "{:?}", inverse.result);
    let r = readings(&["A = [[1, 2], [3, 4]]", "C = A^n"]);
    assert!(matches!(&r[1].item, Item::Error(m) if m.contains("whole number")), "{:?}", r[1].item);
}

#[test]
fn a_jacobian_is_shown_and_displayed_as_a_matrix() {
    let (d, _) = doc(&["F(x, y) = (x^2*y, x + sin(y))", "J = jacobian(F)"]);
    assert_eq!(show(&d, "jacobian(F)").value.as_deref(), Some("[[2*x*y, x^2], [1, cos(y)]]"));
    assert_eq!(show(&d, "J").value.as_deref(), Some("[[2*x*y, x^2], [1, cos(y)]]"));
    assert_eq!(show(&d, "det(J)").value.as_deref(), Some("-x^2 + 2*x*y*cos(y)"));
    assert_eq!(show(&d, "jacobian(x*y, x, y)").value.as_deref(), Some("[[y, x]]"));
    // the display column row of `jacobian(F)` needs "jacobian" in display.rs's OPERATIONS
    let bad = show(&d, "jacobian(x*z, x, y)");
    assert!(bad.value.is_none());
}

/// Front V §5.1: an `eigen` that can't tell says why, as an answer, not as a ⚠ error.
#[test]
fn an_eigen_that_cant_tell_shows_its_reason_as_an_answer() {
    const WHY: &str = "can't tell: solve needs exact numbers (numeric roots are for later)";
    let (d, ids) = doc(&["A = [[approx(0.5), 1], [0, 1]]", "eigen(A)"]);
    assert_eq!(show(&d, "eigen(A)").value.as_deref(), Some(WHY));
    match d.display_of(ids[1]) {
        Some(Display::Shown(shown)) => {
            assert!(shown.written.is_empty(), "the reason stands alone: {shown:?}");
            assert!(
                matches!(&shown.result, Some(Worked::Unanswered(why)) if why.to_string() == WHY),
                "{shown:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}
