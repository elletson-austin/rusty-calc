//! M5: the second derivative test, `hessdet`: the command, the indented line under a
//! formula row, and the row's "+" offering it.

use document::actions::{
    Subplot, add_subplot, insert_line, set_contour_interval, set_line_text, slide, subplot_choices,
};
use document::reading::Item;
use document::{Document, Level, ObjectId, Outcome, PlotKind, commands};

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

fn messages<T>(outcome: &Outcome<T>) -> Vec<(Level, String)> {
    outcome.messages.iter().map(|m| (m.level, m.text.clone())).collect()
}

fn error_of(doc: &Document, id: ObjectId) -> String {
    match &doc.reading_of(id).unwrap().item {
        Item::Error(message) => message.clone(),
        other => panic!("not an error: {other:?}"),
    }
}

/// D of plot `id` at (u, v).
fn d_at(doc: &Document, id: ObjectId, u: f64, v: f64) -> f64 {
    doc.plot(id).unwrap().hessdet_of().unwrap().d.eval(&[u, v])
}

#[test]
fn the_command_adds_a_shorthand_row() {
    let out = commands::run(&Document::default(), "hessdet z = x^3 - 3x*y^2");
    assert_eq!(messages(&out), [(Level::Info, "Plotted z = x^3 - 3x*y^2 (hessdet)".to_string())]);
    assert_eq!(texts(&out.doc), ["hessdet z = x^3 - 3x*y^2"]);
    let (id, plot) = out.doc.plots().next().unwrap();
    // D drawn as a contour (R3d): a bare hessdet bolds nothing
    assert_eq!(plot.kind(), PlotKind::Contour { interval: None, bold: None });
    assert_eq!(plot.name(), "hessdet");
    assert_eq!(plot.label(), "hessdet z = x^3 - 3x*y^2");
    assert_eq!(d_at(&out.doc, id, 1.0, 2.0), -180.0);
    // with an interval, and typed again: the interval changes, no second plot
    let again = commands::run(&out.doc, "hessdet z = x^3 - 3x*y^2 every 50");
    assert_eq!(texts(&again.doc), ["hessdet z = x^3 - 3x*y^2 every 50"]);
}

#[test]
fn the_command_refuses_a_curve() {
    let out = commands::run(&Document::default(), "hessdet y = x^2");
    assert_eq!(
        messages(&out),
        [(
            Level::Error,
            "Can't plot 'y = x^2': hessdet needs a function ℝ² → ℝ; 'y = x^2' is ℝ → ℝ".to_string()
        )]
    );
    assert!(out.doc.entries().is_empty());
}

#[test]
fn an_indented_hessdet_follows_its_row_and_its_sliders() {
    let (d, ids) = doc(&["a = 1", "z = a*x^2 - y^2", "    hessdet"]);
    assert_eq!(d_at(&d, ids[2], 0.0, 0.0), -4.0);
    // a slider moves it: D = (2a)(-2) = -4a
    let d = slide(&d, ids[0], 3.0).doc;
    assert_eq!(d_at(&d, ids[2], 0.0, 0.0), -12.0);
    // and so does editing the row
    let d = set_line_text(&d, ids[1], "z = x^2 + y^2").doc;
    assert_eq!(d_at(&d, ids[2], 5.0, 5.0), 4.0);
    assert_eq!(d.plot(ids[2]).unwrap().label(), "hessdet z = x^2 + y^2");
}

#[test]
fn an_indented_hessdet_needs_a_surface_row() {
    let (d, ids) = doc(&["y = x^2", "    hessdet", "(cos(t), sin(t))", "    hessdet"]);
    assert_eq!(
        error_of(&d, ids[1]),
        "hessdet draws a function ℝ² → ℝ; line 1 is ℝ → ℝ. It draws as: plot, tangent at a"
    );
    assert_eq!(error_of(&d, ids[3]), "hessdet draws a function ℝ² → ℝ; line 3 is ℝ → ℝ². It draws as: plot");
}

#[test]
fn its_interval_is_set_like_a_contours() {
    let (d, ids) = doc(&["z = x^3 - 3x*y^2", "    hessdet every 5"]);
    assert_eq!(d.plot(ids[1]).unwrap().kind(), PlotKind::Contour { interval: Some(5.0), bold: None });
    let out = set_contour_interval(&d, ids[1], Some(20.0));
    assert_eq!(texts(&out.doc), ["z = x^3 - 3x*y^2", "    hessdet every 20"]);
    assert_eq!(messages(&out), [(Level::Info, "Hessdet of z = x^3 - 3x*y^2: every 20".to_string())]);
    let out = set_contour_interval(&d, ids[1], Some(-1.0));
    assert_eq!(messages(&out), [(Level::Error, "The contour interval must be positive, not -1".to_string())]);
}

#[test]
fn the_plus_offers_it_only_for_surfaces() {
    let (d, ids) = doc(&["z = x*y", "y = x^2", "x = y*z"]);
    assert!(subplot_choices(&d, ids[0]).contains(&Subplot::Hessdet));
    assert!(!subplot_choices(&d, ids[1]).contains(&Subplot::Hessdet));
    assert!(subplot_choices(&d, ids[2]).contains(&Subplot::Hessdet), "over y and z");
    let out = add_subplot(&d, ids[0], Subplot::Hessdet, [document::DEFAULT_RANGE; 3]);
    assert_eq!(texts(&out.doc)[..2], ["z = x*y", "    hessdet bold 0"]);
    assert_eq!(d_at(&out.doc, out.value.unwrap(), 0.0, 0.0), -1.0);
}

#[test]
fn the_function_works_in_any_formula() {
    let (d, ids) = doc(&["z = hessdet(x^2*y^2, x, y)", "    contour"]);
    let plot = d.plot(ids[1]).unwrap();
    assert_eq!(plot.kind(), PlotKind::Contour { interval: None, bold: None });
    // f_xx = 2y², f_yy = 2x², f_xy = 4xy: D = 4x²y² - 16x²y² = -12x²y²
    assert_eq!(plot.equation().unwrap().eval(&[1.0, 2.0]), -48.0);
    let (d, ids) = doc(&["z = hessdet(x*y, x)"]);
    assert!(error_of(&d, ids[0]).starts_with("hessdet() is written hessdet(f, x, y)"));
}

#[test]
fn hessdet_cant_be_a_name() {
    let out = commands::run(&Document::default(), "hessdet = 2");
    assert_eq!(out.messages[0].level, Level::Error);
}

#[test]
fn the_bold_level_is_a_word_on_the_line() {
    // R3d, decision 5: the "+" menu writes `hessdet bold 0`; a bare `hessdet` bolds nothing
    let (d, ids) = doc(&["z = x^3 - 3x*y^2"]);
    let out = add_subplot(&d, ids[0], Subplot::Hessdet, [document::DEFAULT_RANGE; 3]);
    assert_eq!(texts(&out.doc), ["z = x^3 - 3x*y^2", "    hessdet bold 0"]);
    let (_, plot) = out.doc.plots().next().unwrap();
    assert_eq!(plot.kind(), PlotKind::Contour { interval: None, bold: Some(0.0) });
    // any contour can bold a level, written in either order with its interval
    let (d, ids) = doc(&["z = x*y", "    contour bold 1 every 2", "    contour 4"]);
    assert_eq!(d.plot(ids[1]).unwrap().kind(), PlotKind::Contour { interval: Some(2.0), bold: Some(1.0) });
    assert_eq!(d.plot(ids[2]).unwrap().kind(), PlotKind::Contour { interval: Some(4.0), bold: None });
    // the interval set from the app keeps the bold level, and the line says both
    let out = set_contour_interval(&d, ids[1], Some(3.0));
    assert_eq!(texts(&out.doc)[1], "    contour every 3 bold 1");
    // and a bad one says why
    let (d, ids) = doc(&["z = x*y", "    contour bold x"]);
    assert!(
        error_of(&d, ids[1]).contains("'x' isn't a number. Usage: contour <equation> bold 0"),
        "{}",
        error_of(&d, ids[1])
    );
}
