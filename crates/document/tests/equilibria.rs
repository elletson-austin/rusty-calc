//! Equilibria in the document (docs/design/equilibria.md): the `equilibria(F)` command, the
//! `equilibria` line under a system, and what it lists in the display column.

use document::actions::{Subplot, add_subplot, insert_line, subplot_choices};
use document::display::{Display, EquilibriaList, Worked};
use document::reading::Item;
use document::{Document, Level, ObjectId, PlotKind, Session};

fn run(lines: &[&str]) -> Session {
    let mut session = Session::default();
    for line in lines {
        session.run_command(line);
    }
    session
}

/// The info messages a command printed, in order.
fn printed(session: &Session, command: &str) -> Vec<String> {
    let mut session = session.clone();
    let before = session.log().len();
    session.run_command(command);
    session.log()[before..].iter().filter(|m| m.level == Level::Info).map(|m| m.text.clone()).collect()
}

/// A document of `(indent, text)` lines, and their ids.
fn doc_of(lines: &[(u8, &str)]) -> (Document, Vec<ObjectId>) {
    let mut doc = Document::default();
    let mut ids = Vec::new();
    for (indent, text) in lines {
        let out = insert_line(&doc, usize::MAX, *indent, text);
        ids.push(out.value);
        doc = out.doc;
    }
    (doc, ids)
}

const DUFFING: &str = "x' = y, y' = x - x^3 - 0.2y";

#[test]
fn equilibria_prints_a_line_per_point_with_its_type_and_eigenvalues() {
    let lines = printed(&Session::default(), &format!("equilibria({DUFFING})"));
    assert_eq!(lines[0], "equilibria, exact (isolation):");
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(lines[1].starts_with("(x, y) = (-1, 0): stable spiral; λ = "), "{lines:?}");
    assert!(lines[2].starts_with("(x, y) = (0, 0): saddle; λ = "), "{lines:?}");
    assert!(lines[3].starts_with("(x, y) = (1, 0): stable spiral; λ = "), "{lines:?}");
    // a center says it can't tell, and why
    let center = printed(&Session::default(), "equilibria(x' = y, y' = -x)");
    assert_eq!(center[0], "equilibria, exact (isolation):");
    assert!(
        center[1]
            .starts_with("(x, y) = (0, 0): linear center: can't tell (the eigenvalues are purely imaginary")
    );
}

#[test]
fn a_named_field_works_and_the_search_says_found() {
    let s = run(&["F(u, v) = (v, -u - v + cos(u)/2 - u/3)"]);
    let lines = printed(&s, "equilibria(F)");
    // no exact method for cos(u)/2 = 4u/3: the view's range, approximate
    assert!(lines[0].starts_with("equilibria found in -10 ≤ u ≤ 10, -10 ≤ v ≤ 10, approximate"), "{lines:?}");
    assert!(lines[1].starts_with("(u, v) ≈ ("), "{lines:?}");
    assert!(lines[1].contains("λ ≈"), "{lines:?}");
    // no equilibria at all is proven by the exact method
    assert_eq!(printed(&Session::default(), "equilibria(x' = 1, y' = x)"), ["no equilibria, exact"]);
}

#[test]
fn what_is_not_a_planar_system_is_refused_without_changing_anything() {
    let mut s = Session::default();
    for bad in
        ["equilibria(y' = y)", "equilibria(x' = y, y' = -x + t)", "equilibria()", "equilibria(z = x*y)"]
    {
        let before = s.doc().clone();
        s.run_command(bad);
        assert_eq!(s.doc(), &before);
        assert_eq!(s.log().last().map(|m| m.level), Some(Level::Error), "{bad}");
    }
}

#[test]
fn the_equilibria_line_goes_under_a_system_and_lists_them() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "arrows"), (1, "equilibria")]);
    let plot = doc.plot(ids[2]).expect("the line draws");
    assert_eq!(plot.kind(), PlotKind::Equilibria);
    assert!(doc.reading_of(ids[2]).unwrap().warning.is_none());
    // the display column lists them (decision 5)
    let Some(Display::Shown(shown)) = doc.display_of(ids[2]) else { panic!("{:?}", doc.display_of(ids[2])) };
    let Some(Worked::Equilibria(EquilibriaList::Exact { names, found })) = &shown.result else {
        panic!("{shown:?}")
    };
    assert_eq!(names, &["x".to_string(), "y".to_string()]);
    assert_eq!(found.points.len(), 3);
    // under a field, in other names
    let (doc, ids) = doc_of(&[(0, "G(p, q) = (q, -sin(p))"), (1, "equilibria")]);
    assert!(matches!(doc.reading_of(ids[1]).unwrap().item, Item::Plot(_)));
}

#[test]
fn the_line_is_refused_under_what_it_does_not_draw() {
    for (row, why) in [
        ("z = x*y", "equilibria draws a field"),
        ("y' = y", "two variables"),
        ("x' = y, y' = -x + t", "uses t"),
        ("x' = y, y' = z, z' = -x", "two variables"),
    ] {
        let (doc, ids) = doc_of(&[(0, row), (1, "equilibria")]);
        match &doc.reading_of(ids[1]).unwrap().item {
            Item::Error(message) => assert!(message.contains(why), "{row}: {message}"),
            other => panic!("{row}: {other:?}"),
        }
    }
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria now")]);
    assert!(
        matches!(&doc.reading_of(ids[1]).unwrap().item, Item::Error(m) if m.starts_with("Usage: equilibria"))
    );
}

#[test]
fn the_row_offers_it_for_a_planar_system_and_plus_writes_the_line() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (0, "x' = y, y' = z, z' = -x"), (0, "z = x*y")]);
    assert!(subplot_choices(&doc, ids[0]).contains(&Subplot::Equilibria));
    assert!(!subplot_choices(&doc, ids[1]).contains(&Subplot::Equilibria));
    assert!(!subplot_choices(&doc, ids[2]).contains(&Subplot::Equilibria));
    let out = add_subplot(&doc, ids[0], Subplot::Equilibria, [(-10.0, 10.0); 3]);
    let id = out.value.expect("written");
    assert_eq!(out.doc.line(id).unwrap().text, "equilibria");
    assert_eq!(out.doc.line(id).unwrap().indent, 1);
}
