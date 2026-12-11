//! M6d-2: a drawing line can end with Desmos-style restrictions, `plot {0 <= x <= 2}`, and
//! the plot carries them.

use document::actions::{edit_plot, insert_line, set_contour_interval, slide};
use document::reading::Item;
use document::{Document, Level, ObjectId, PlotKind, commands};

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

fn error_of(doc: &Document, id: ObjectId) -> String {
    match &doc.reading_of(id).unwrap().item {
        Item::Error(message) => message.clone(),
        other => panic!("not an error: {other:?}"),
    }
}

/// Whether plot `id` is drawn at `point` (its inputs, then its output).
fn inside(doc: &Document, id: ObjectId, point: &[f64]) -> bool {
    let plot = doc.plot(id).unwrap_or_else(|| panic!("{:?}", doc.reading_of(id)));
    let vars = plot.restriction_vars().unwrap();
    plot.restriction().compile(&vars).unwrap().contains(point)
}

#[test]
fn an_indented_line_takes_a_restriction() {
    let (d, ids) = doc(&["y = x^2", "    plot {0 <= x <= 2}", "    plot"]);
    let plot = d.plot(ids[1]).unwrap();
    assert_eq!(plot.restriction().text(), "{0 <= x <= 2}");
    assert_eq!(plot.kind(), PlotKind::Curve);
    assert!(inside(&d, ids[1], &[1.0, 1.0]) && !inside(&d, ids[1], &[3.0, 9.0]));
    assert!(d.plot(ids[2]).unwrap().restriction().is_empty(), "the other drawing isn't restricted");
}

#[test]
fn every_way_of_drawing_a_function_takes_one() {
    let (d, ids) = doc(&[
        "z = x*y",
        "    plot {x^2 + y^2 <= 1}{x >= 0}",
        "    contour every 5 {y >= 0}",
        "    gradient normed {x > 0}",
        "    hessdet {y < 1}",
        "    plot colormap {z >= 0}",
        "plot z = x - y {0 <= x <= 1}",
    ]);
    assert!(inside(&d, ids[1], &[0.5, 0.5, 0.25]) && !inside(&d, ids[1], &[-0.5, 0.5, 0.0]));
    assert_eq!(d.plot(ids[2]).unwrap().kind(), PlotKind::Contour { interval: Some(5.0), bold: None });
    assert!(!inside(&d, ids[2], &[1.0, -1.0, -1.0]));
    assert_eq!(d.plot(ids[3]).unwrap().kind(), PlotKind::Arrows { normed: true });
    assert!(inside(&d, ids[4], &[3.0, 0.0, 0.0]) && !inside(&d, ids[4], &[3.0, 2.0, 6.0]));
    // the output can be used: z = xy above the floor
    assert!(inside(&d, ids[5], &[2.0, 3.0, 6.0]) && !inside(&d, ids[5], &[2.0, -3.0, -6.0]));
    assert!(inside(&d, ids[6], &[0.5, 9.0, -8.5]));
}

#[test]
fn only_drawings_of_functions_can_be_restricted() {
    let (d, ids) = doc(&[
        "z = x*y {x > 0}",
        "a = 2 {x > 0}",
        "z = x^2 + y^2",
        "    tangent at (1, 2) {x > 0}",
        "(cos(t), sin(t))",
        "    plot {x > 0}",
        "z = x*y",
        "    plot {q > 0}",
        "    plot {x = 1}",
    ]);
    // on a formula or a definition, braces are the formula's own conditions (C2c′): a
    // function with a domain, and a constant that uses x
    assert!(matches!(&d.reading_of(ids[0]).unwrap().item, Item::Function(f) if f == "z = x*y {x > 0}"));
    assert_eq!(error_of(&d, ids[1]), "a constant can't use variables (x); a function can: a(x) = ...");
    // a tangent is a function like any (R3d3): its guards are a restriction
    assert!(inside(&d, ids[3], &[1.0, 2.0, 5.0]) && !inside(&d, ids[3], &[-1.0, 2.0, 1.0]));
    assert_eq!(
        error_of(&d, ids[5]),
        "a parametric curve has its t range (for t from a to b); it can't be restricted"
    );
    assert_eq!(error_of(&d, ids[7]), "the restriction uses q, which this plot doesn't have");
    assert_eq!(
        error_of(&d, ids[8]),
        "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}, or rules out points: {x ≠ 0}"
    );
}

#[test]
fn a_constant_in_a_restriction_follows_its_slider() {
    let (d, ids) = doc(&["a = 1", "y = x", "    plot {x <= a}"]);
    assert!(!inside(&d, ids[2], &[2.0, 2.0]));
    let d = slide(&d, ids[0], 3.0).doc;
    assert!(inside(&d, ids[2], &[2.0, 2.0]), "a = 3 now");
}

#[test]
fn rewriting_a_line_keeps_its_restriction() {
    let (d, ids) = doc(&["z = x*y", "    contour every 5 {y >= 0}", "plot z = x - y {x > 0}"]);
    let d = set_contour_interval(&d, ids[1], Some(2.0)).doc;
    assert_eq!(texts(&d)[1], "    contour every 2 {y >= 0}");
    let d = edit_plot(&d, ids[2], "z = x + y").doc;
    assert_eq!(texts(&d)[2], "plot z = x + y {x > 0}");
}

#[test]
fn the_command_bar_takes_a_restriction_too() {
    let out = commands::run(&Document::default(), "plot y = x^2 {0 <= x <= 2}");
    assert_eq!(out.messages[0].text, "Plotted y = x^2 {0 <= x <= 2} (curve)");
    assert_eq!(texts(&out.doc), ["plot y = x^2 {0 <= x <= 2}"]);
    // a bare equation, a contour with its interval, a colour (to the gutter)
    let out = commands::run(&Document::default(), "z = x*y {x > 0}");
    assert_eq!(texts(&out.doc), ["plot z = x*y {x > 0}"]);
    let out = commands::run(&Document::default(), "contour z = x*y every 5 {y >= 0}");
    assert_eq!(texts(&out.doc), ["contour z = x*y every 5 {y >= 0}"]);
    let out = commands::run(&Document::default(), "plot y = x color #ff8800 {x > 0}");
    assert_eq!(texts(&out.doc), ["plot y = x {x > 0}"]);
    assert_eq!(out.doc.entries()[0].line.color, document::rgb(0xff, 0x88, 0x00));
    // refused: nothing added
    let out = commands::run(&Document::default(), "tangent y = x^2 at 1 {x > 0}");
    assert_eq!(texts(&out.doc), ["tangent y = x^2 at 1 {x > 0}"], "a tangent too (R3d3)");
    for bad in ["plot y = x^2 {q > 0}", "a = 2 {x > 0}"] {
        let out = commands::run(&Document::default(), bad);
        assert_eq!(out.messages[0].level, Level::Error, "{bad}");
        assert!(out.doc.entries().is_empty(), "{bad}");
    }
}

/// One language for braces (C2c′): on a drawing line `≠` rules out points without making
/// a region; on a definition the braces are its domain.
#[test]
fn holes_on_drawing_lines_and_domains_on_definitions() {
    let (d, ids) = doc(&["plot y = x {x ≠ 0}", "f(x) = x^2/x {x > 1}", "plot y = f(x)"]);
    let plot = d.plot(ids[0]).unwrap_or_else(|| panic!("{:?}", d.reading_of(ids[0])));
    assert!(!plot.restriction().is_empty() && !plot.restriction().has_region());
    assert!(inside(&d, ids[0], &[1.0, 1.0]) && !inside(&d, ids[0], &[0.0, 0.0]));
    // f carries its domain into the plot that uses it
    let f = d.plot(ids[2]).unwrap_or_else(|| panic!("{:?}", d.reading_of(ids[2])));
    let eq = f.equation().unwrap();
    assert!(eq.eval(&[0.5]).is_nan() && eq.eval(&[2.0]) == 2.0, "{}", eq.expr);
}
