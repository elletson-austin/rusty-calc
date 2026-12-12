//! M6a: colour by height. `colormap` on a surface's plot line (`plot colormap` indented,
//! `plot z = … colormap` as a row) colours it by height; anything but a surface refuses it.

use document::actions::insert_line;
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

fn kind(doc: &Document, id: ObjectId) -> PlotKind {
    doc.plot(id).unwrap_or_else(|| panic!("{:?}", doc.reading_of(id))).kind()
}

fn error_of(doc: &Document, id: ObjectId) -> String {
    match &doc.reading_of(id).unwrap().item {
        Item::Error(message) => message.clone(),
        other => panic!("not an error: {other:?}"),
    }
}

#[test]
fn an_indented_plot_colormap_colours_its_surface() {
    let (d, ids) = doc(&["z = x^2 - y^2", "    plot colormap", "z = x*y", "    plot"]);
    assert_eq!(kind(&d, ids[1]), PlotKind::Surface { colormap: true });
    assert_eq!(kind(&d, ids[3]), PlotKind::Surface { colormap: false }, "off by default");
}

#[test]
fn a_row_can_say_colormap_too() {
    let out = commands::run(&Document::default(), "plot z = x*y colormap");
    assert_eq!(out.messages[0].level, Level::Info, "{:?}", out.messages);
    let (id, plot) = out.doc.plots().next().unwrap();
    assert_eq!(plot.kind(), PlotKind::Surface { colormap: true });
    assert_eq!(out.doc.line(id).unwrap().text, "plot z = x*y colormap");
    // with a colour after it, as a file writes it
    let out = commands::run(&Document::default(), "plot z = x*y colormap color #ff8800");
    assert_eq!(out.doc.plots().next().unwrap().1.kind(), PlotKind::Surface { colormap: true });
}

#[test]
fn only_a_surface_has_a_colormap() {
    let (d, ids) = doc(&["y = x^2", "    plot colormap", "(cos(t), sin(t))", "    plot colormap"]);
    assert_eq!(
        error_of(&d, ids[1]),
        "plot colormap draws a function ℝ² → ℝ or a surface ℝ² → ℝ³; line 1 is ℝ → ℝ. It draws as: plot, tangent at a"
    );
    assert_eq!(
        error_of(&d, ids[3]),
        "plot colormap draws a function ℝ² → ℝ or a surface ℝ² → ℝ³; line 3 is ℝ → ℝ². It draws as: plot"
    );
    let out = commands::run(&Document::default(), "plot y = x^2 colormap");
    assert_eq!(out.messages[0].level, Level::Error);
    assert!(out.doc.entries().is_empty());
}

#[test]
fn colormap_cant_be_a_name() {
    assert_eq!(commands::run(&Document::default(), "colormap = 2").messages[0].level, Level::Error);
}

#[test]
fn a_colormapped_surface_follows_its_row() {
    let (d, ids) = doc(&["z = x*y", "    plot colormap"]);
    let d = document::actions::set_line_text(&d, ids[0], "z = x + y").doc;
    let plot = d.plot(ids[1]).unwrap();
    assert_eq!((plot.text(), plot.kind()), ("z = x + y", PlotKind::Surface { colormap: true }));
}
