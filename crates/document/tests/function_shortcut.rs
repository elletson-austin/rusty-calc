//! `plot f` / `contour f` (editor.md, decided 2026-12-03): the row `z = f(x, y)`, as typed.

use document::commands;
use document::{Document, Level, Outcome, PlotKind};

fn run(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let outcome = commands::run(&doc, line);
        assert!(errors(&outcome).is_empty(), "{line}: {:?}", errors(&outcome));
        outcome.doc
    })
}

fn errors<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.clone()).collect()
}

fn first_text(doc: &Document) -> String {
    doc.plots().next().expect("a plot").1.text().to_string()
}

#[test]
fn plot_and_contour_take_a_function_by_name() {
    let doc = run(&["f(x, y) = x^2 + y^2", "plot f"]);
    assert_eq!(doc.plots().count(), 1);
    assert_eq!(first_text(&doc), "z = f(x, y)");
    let doc = run(&["f(x, y) = x^2 + y^2", "contour f"]);
    assert!(doc.plots().any(|(_, p)| matches!(p.kind(), PlotKind::Contour { .. })));
    // parameters in another order: the same row as typing it
    let named = run(&["g(y, x) = x - 2y", "plot g"]);
    let typed = run(&["g(y, x) = x - 2y", "plot z = g(y, x)"]);
    assert_eq!(first_text(&named), first_text(&typed));
    // one input is a curve
    assert_eq!(run(&["h(x) = x^2", "plot h"]).plots().count(), 1);
}

#[test]
fn plot_by_name_refuses_what_would_read_differently() {
    for (definition, line, word) in [
        ("f(x, y) = x", "plot f", "ignores y"),
        ("f(a, b) = a - b", "plot f", "must be axes"),
        ("f(x, y, z) = x + y + z", "contour f", "at most 2"),
    ] {
        let doc = run(&[definition]);
        let out = commands::run(&doc, line);
        assert!(errors(&out).iter().any(|e| e.contains(word)), "{line}: {:?}", out.messages);
        assert_eq!(out.doc.plots().count(), 0);
    }
    // a name that isn't a function is read as it always was
    let doc = run(&["a = 2"]);
    assert_eq!(commands::run(&doc, "plot a").doc.plots().count(), 1);
}
