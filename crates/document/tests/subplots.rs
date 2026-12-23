//! E4: subplots from the editor. A formula row's "+" lists the ways it can be drawn
//! (`subplot_choices`), and picking one adds it as an indented line at the end of the row's
//! block (`add_subplot`).

use document::actions::{Subplot, add_subplot, insert_line, subplot_choices};
use document::reading::Item;
use document::{Document, ObjectId};

/// A document made of these lines (4 leading spaces = indented), and their ids.
fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let indent = ((text.len() - trimmed.len()) / 4) as u8;
        let out = insert_line(&doc, usize::MAX, indent, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn texts(doc: &Document) -> Vec<String> {
    doc.entries().iter().map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text)).collect()
}

use Subplot::{Contour, Critical, Extrema, Gradient, Hessdet, Plot, Tangent};

#[test]
fn a_surface_can_be_drawn_every_way() {
    let (d, ids) = doc(&["z = x^2 + y^2"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Plot, Contour, Gradient, Tangent, Hessdet, Critical, Extrema]);
}

#[test]
fn a_curve_can_be_plotted_or_have_a_tangent() {
    let (d, ids) = doc(&["y = x^2"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Plot, Tangent]);
}

#[test]
fn a_parametric_curve_or_a_point_can_only_be_plotted() {
    let (d, ids) = doc(&["(cos(t), sin(t))", "(1, 2)"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Plot]);
    // a point typed as coordinates: its plain plot is its dot (draggable), and it can be an arrow (R3c)
    assert_eq!(subplot_choices(&d, ids[1]), [Plot, Subplot::Arrow]);
}

#[test]
fn a_way_already_there_isnt_offered_again() {
    // a plot under the row, and a shorthand row that plots itself
    let (d, ids) = doc(&["z = x*y", "    plot", "plot z = x - y"]);
    assert_eq!(subplot_choices(&d, ids[0]), [Contour, Gradient, Tangent, Hessdet, Critical, Extrema]);
    assert_eq!(subplot_choices(&d, ids[2]), [Contour, Gradient, Tangent, Hessdet, Critical, Extrema]);
}

#[test]
fn only_formula_rows_have_choices() {
    let (d, ids) =
        doc(&["a = 2", "f(x, y) = x*y", "# a note", "", "z = q*x", "lorenz", "z = x*y", "    contour"]);
    for (i, id) in ids.iter().enumerate() {
        if i != 6 {
            assert_eq!(subplot_choices(&d, *id), [], "line {}", i + 1);
        }
    }
    assert!(!subplot_choices(&d, ids[6]).is_empty());
}

#[test]
fn a_subplot_goes_at_the_end_of_the_rows_block() {
    let (d, ids) = doc(&["z = x*y", "    plot", "    # a note", "    contour 5", "y = x"]);
    let out = add_subplot(&d, ids[0], Gradient, [document::DEFAULT_RANGE; 3]);
    assert!(out.messages.is_empty(), "quiet, like the editor's other line actions");
    assert_eq!(
        texts(&out.doc),
        ["z = x*y", "    plot", "    # a note", "    contour 5", "    gradient", "y = x"]
    );
    let new = out.value.expect("added");
    assert!(matches!(out.doc.reading_of(new).unwrap().item, Item::Plot(_)));
    assert_eq!(out.doc.row_of(new), Some(ids[0]));
}

#[test]
fn a_subplot_of_a_row_with_no_block_goes_right_under_it() {
    let (d, ids) = doc(&["z = x*y", "y = x"]);
    let out = add_subplot(&d, ids[0], Plot, [document::DEFAULT_RANGE; 3]);
    assert_eq!(texts(&out.doc), ["z = x*y", "    plot", "y = x"]);
}

#[test]
fn a_tangent_starts_at_the_origin() {
    let (d, ids) = doc(&["z = x^2 + y^2", "y = x^3"]);
    let plane = add_subplot(&d, ids[0], Tangent, [document::DEFAULT_RANGE; 3]).doc;
    // a plane's line gets guards around its point (R3d3, decision 4); a line's none
    assert_eq!(texts(&plane)[1], "    tangent at (0, 0) {-4 <= x <= 4}{-4 <= y <= 4}");
    let line = add_subplot(&d, ids[1], Tangent, [document::DEFAULT_RANGE; 3]).doc;
    assert_eq!(texts(&line)[2], "    tangent at 0");
}

#[test]
fn a_tangent_starts_at_one_where_the_origin_doesnt_work() {
    let (d, ids) = doc(&["z = ln(x) + ln(y)", "y = ln(x)"]);
    assert!(subplot_choices(&d, ids[0]).contains(&Tangent));
    assert_eq!(
        texts(&add_subplot(&d, ids[0], Tangent, [document::DEFAULT_RANGE; 3]).doc)[1],
        "    tangent at (1, 1) {-3 <= x <= 5}{-3 <= y <= 5}"
    );
    assert_eq!(
        texts(&add_subplot(&d, ids[1], Tangent, [document::DEFAULT_RANGE; 3]).doc)[2],
        "    tangent at 1"
    );
}

#[test]
fn a_way_that_doesnt_fit_changes_nothing() {
    let (d, ids) = doc(&["y = x^2", "a = 2"]);
    let out = add_subplot(&d, ids[0], Contour, [document::DEFAULT_RANGE; 3]);
    assert_eq!(out.value, None);
    assert_eq!(out.doc, d);
    assert_eq!(add_subplot(&d, ids[1], Plot, [document::DEFAULT_RANGE; 3]).value, None);
}

#[test]
fn a_subplot_follows_its_rows_formula() {
    let (d, ids) = doc(&["a = 2", "z = a*x*y"]);
    let out = add_subplot(&d, ids[1], Contour, [document::DEFAULT_RANGE; 3]);
    let new = out.value.unwrap();
    assert_eq!(out.doc.plot(new).unwrap().text(), "z = a*x*y");
}

#[test]
fn a_differential_equation_is_drawn_from_a_point_or_as_its_field() {
    // Step 5c: a system in the plane offers its solution and its field, and nothing else
    let (d, ids) =
        doc(&["x' = y, y' = -x", "y' = x - y", "y'' = -y", "x' = y, y' = -x + t", "x' = y, y' = z, z' = -x"]);
    use Subplot::{Arrows, Equilibria, From, Particles, Slopes};
    assert_eq!(subplot_choices(&d, ids[0]), [From, Arrows, Slopes, Particles, Equilibria]);
    assert_eq!(subplot_choices(&d, ids[1]), [From, Arrows, Slopes, Particles]);
    // a second-order equation's field is in its phase plane (5d)
    assert_eq!(subplot_choices(&d, ids[2]), [From, Arrows, Slopes, Particles, Equilibria]);
    assert_eq!(
        texts(&add_subplot(&d, ids[2], Particles, [document::DEFAULT_RANGE; 3]).doc)[3],
        "    particles phase"
    );
    assert_eq!(
        texts(&add_subplot(&d, ids[2], Arrows, [document::DEFAULT_RANGE; 3]).doc)[3],
        "    arrows phase"
    );
    // a system that uses t has no one field: only solutions and particles (5e3); one of
    // three variables x, y, z is a field in space, drawn by arrows (R3c)
    assert_eq!(subplot_choices(&d, ids[3]), [From, Particles]);
    assert_eq!(subplot_choices(&d, ids[4]), [From, Arrows, Particles, Equilibria]);
    let out = add_subplot(&d, ids[2], From, [document::DEFAULT_RANGE; 3]);
    // the range written in the system's own time (R3e, decision 7)
    assert_eq!(texts(&out.doc)[3], "    from (0, 1, 0) for t from 0 to 10", "y(0) = 1, y'(0) = 0");
    assert_eq!(
        texts(&add_subplot(&d, ids[1], From, [document::DEFAULT_RANGE; 3]).doc)[2],
        "    from (0, 1) for x from 0 to 10"
    );
    let out = add_subplot(&d, ids[1], Slopes, [document::DEFAULT_RANGE; 3]);
    assert_eq!(texts(&out.doc)[2], "    slopes");
    assert!(matches!(out.doc.reading_of(out.value.unwrap()).unwrap().item, Item::Plot(_)));
}
