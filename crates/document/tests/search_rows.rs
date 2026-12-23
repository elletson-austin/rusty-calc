//! `critical(f)` and `extrema(f, g = c)` as editor rows in x, y and z: the answer in the
//! display column, the points to draw, and what a row that can't be one says.

use document::display::{Display, Worked};
use document::reading::{Item, Line};
use document::{Document, ObjectId, PlotKind, PointList, load_script, to_script};

fn build(lines: &[&str]) -> (Document, Vec<ObjectId>) {
    let lines = lines.iter().map(|t| {
        let indent = u8::from(t.starts_with(' '));
        Line::new(indent, t.trim(), [1.0, 0.0, 0.0])
    });
    Document::default().push_lines(lines.collect())
}

fn list(doc: &Document, id: ObjectId) -> &PointList {
    match doc.display_of(id) {
        Some(Display::Shown(shown)) => match &shown.result {
            Some(Worked::Points(list)) => {
                assert!(shown.written.is_empty(), "the answer alone, as a solve row's");
                list
            }
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

fn error(doc: &Document, id: ObjectId) -> &str {
    match doc.display_of(id) {
        Some(Display::Error(message)) => message,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_critical_row_lists_its_points_and_draws_them() {
    let (doc, ids) = build(&["f(x, y, z) = x^3 - 3x + y^2 + z^2", "critical(f)"]);
    let found = list(&doc, ids[1]);
    assert_eq!(found.header, "critical points, exact (isolation):");
    assert_eq!(
        found.lines(),
        ["(x, y, z) = (-1, 0, 0), f = 2: saddle", "(x, y, z) = (1, 0, 0), f = -2: min"]
    );
    let plot = doc.plot(ids[1]).expect("the row draws");
    assert_eq!((plot.kind(), plot.label().as_str()), (PlotKind::Critical, "critical(f)"));
    let dots = plot.space_of().expect("a search in space").dots([(-10.0, 10.0); 3]);
    assert_eq!(dots.dots, [([-1.0, 0.0, 0.0], "saddle"), ([1.0, 0.0, 0.0], "min")]);
    assert_eq!(dots.note, None);
    // only the points inside the box are drawn
    let dots = plot.space_of().unwrap().dots([(0.0, 10.0), (-1.0, 1.0), (-1.0, 1.0)]);
    assert_eq!(dots.dots, [([1.0, 0.0, 0.0], "min")]);
}

#[test]
fn an_extrema_row_has_its_equals_sign_and_is_no_definition() {
    let (doc, ids) = build(&["extrema(x + y + z, x^2 + y^2 + z^2 = 3)"]);
    let found = list(&doc, ids[0]);
    assert_eq!(found.header, "extrema on x^2 + y^2 + z^2 = 3, exact (isolation):");
    assert_eq!(
        found.lines(),
        ["(x, y, z) = (-1, -1, -1), f = -3, λ = -0.5: min", "(x, y, z) = (1, 1, 1), f = 3, λ = 0.5: max"]
    );
    let dots = doc.plot(ids[0]).unwrap().space_of().unwrap().dots([(-10.0, 10.0); 3]);
    assert_eq!(dots.dots, [([-1.0; 3], "min"), ([1.0; 3], "max")]);
}

#[test]
fn a_search_with_no_exact_answer_says_the_box_it_looked_in() {
    let (doc, ids) = build(&["critical(x^2 + y^2 + z^2 + sin(x + y*z) - x)"]);
    let found = list(&doc, ids[0]);
    assert!(found.header.contains("-10 ≤ z ≤ 10, approximate"), "{}", found.header);
    assert!(found.lines().iter().all(|l| l.starts_with("(x, y, z) ≈ (")), "{:?}", found.lines());
}

#[test]
fn a_row_that_cannot_be_one_says_why() {
    let (doc, ids) = build(&["critical(x^2 + y^2)", "extrema(x + y, x^2 + y^2 = 1)"]);
    for id in ids {
        assert!(error(&doc, id).contains("in x, y and z"), "{}", error(&doc, id));
    }
    // nothing goes under one
    let (doc, ids) = build(&["critical(x^2 + y^2 + z^2)", "    plot"]);
    assert!(error(&doc, ids[1]).contains("draws them itself"));
}

#[test]
fn a_row_keeps_its_color_and_hiding_in_a_file() {
    let (doc, ids) = build(&["critical(x^2 + y^2 + z^2)"]);
    let doc = document::actions::set_hidden(&doc, ids[0], true).doc;
    let script = to_script(&doc);
    assert!(script.contains("critical(x^2 + y^2 + z^2) color #ff0000 hidden"), "{script}");
    let opened = load_script(&Document::default(), &script).doc;
    assert_eq!(to_script(&opened), script);
    assert!(matches!(opened.reading_of(opened.entries()[0].id).unwrap().item, Item::Plot(_)));
}
