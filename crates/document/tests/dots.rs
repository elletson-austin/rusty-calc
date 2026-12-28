//! `dots` under a solve row (docs/design/display.md, "Dots under a solve row").

use std::f64::consts::PI;

use document::reading::Item;
use document::{Document, Plot, actions, load_script};

fn load(file: &str) -> Document {
    load_script(&Document::default(), file).doc
}

/// The item of the last line.
fn last(doc: &Document) -> Item {
    let id = doc.entries().last().unwrap().id;
    doc.reading_of(id).unwrap().item.clone()
}

fn plot(doc: &Document) -> Plot {
    match last(doc) {
        Item::Plot(plot) => *plot,
        other => panic!("not a plot: {other:?}"),
    }
}

/// The dots and note of `solve(<call>)`'s `dots` line, over `x`.
fn dots(call: &str, x: (f64, f64)) -> (Vec<[f64; 2]>, Option<String>) {
    let dots = plot(&load(&format!("solve({call})\n    dots\n"))).dots_over(x).unwrap();
    (dots.at, dots.note)
}

fn near(found: &[[f64; 2]], want: &[[f64; 2]]) {
    assert_eq!(found.len(), want.len(), "{found:?} {want:?}");
    let close = |a: f64, b: f64| (a - b).abs() < 1e-8;
    assert!(
        found.iter().zip(want).all(|(f, w)| close(f[0], w[0]) && close(f[1], w[1])),
        "{found:?} {want:?}"
    );
}

const LETTERS: &str = "roots with letters in them aren't drawn";
const INTERVALS: &str = "intervals of solutions aren't drawn";
const UNLISTED: &str = "some roots aren't drawn: this family can't be listed over the view";
const CUT: &str = "only the first 100 roots are drawn";
const NONE: &str = "no roots to draw here";

#[test]
fn a_dot_at_each_root_at_the_right_sides_height() {
    let r = 2f64.sqrt();
    let (at, note) = dots("x^2 = 2, x", (-10.0, 10.0));
    near(&at, &[[-r, 2.0], [r, 2.0]]);
    assert_eq!(note, None);
    // on the x axis for f(x) = 0, and with no `=` at all
    near(&dots("x^2 - 4 = 0, x", (-10.0, 10.0)).0, &[[-2.0, 0.0], [2.0, 0.0]]);
    near(&dots("x - 1, x", (-10.0, 10.0)).0, &[[1.0, 0.0]]);
    // the left side's where the right has no value
    near(&dots("x = 1/(x - 1) + x - 1/(x - 1), x", (-10.0, 10.0)).0, &[]);
    let doc = load("f(x) = x^2\nsolve(f(x) = x + 2, x)\n    dots\n");
    near(&plot(&doc).dots_over((-10.0, 10.0)).unwrap().at, &[[-1.0, 1.0], [2.0, 4.0]]);
}

#[test]
fn a_familys_members_in_the_range() {
    let (at, note) = dots("sin(x) = 0, x", (-4.0, 4.0));
    near(&at, &[[-PI, 0.0], [0.0, 0.0], [PI, 0.0]]);
    assert_eq!(note, None);
    // two families and a listed root, left to right
    let (at, _) = dots("ln(x)*cos(x) = 0, x", (-2.0, 5.0));
    near(&at, &[[1.0, 0.0], [PI / 2.0, 0.0], [1.5 * PI, 0.0]]);
    // past 100, the first from the left
    let (at, note) = dots("sin(x) = 0, x", (-1000.0, 1000.0));
    assert_eq!((at.len(), note.as_deref()), (100, Some(CUT)));
    assert!((at[0][0] + 318.0 * PI).abs() < 1e-9);
}

#[test]
fn a_family_that_isnt_linear_is_listed_by_solving_over_the_range() {
    let (at, note) = dots("sin(x^2) = 0, x", (-4.0, 4.0));
    assert_eq!((at.len(), note), (11, None), "{at:?}");
    assert!(at.iter().all(|p| (p[0] * p[0]).sin().abs() < 1e-9 && p[1] == 0.0));
    let (at, note) = dots("sin(ln(x)) = 0, x", (1.0, 30.0));
    near(&at, &[[1.0, 0.0], [PI.exp(), 0.0]]);
    assert_eq!(note, None);
    // infinitely many near 0
    let (at, note) = dots("sin(1/x) = 0, x", (-10.0, 10.0));
    assert_eq!((at, note.as_deref()), (Vec::new(), Some(UNLISTED)));
}

#[test]
fn a_range_in_the_call_holds_the_dots() {
    near(&dots("sin(x) = 0, x, 0, 4", (-10.0, 10.0)).0, &[[0.0, 0.0], [PI, 0.0]]);
    // too many to list in the row, and still inside the call's range
    let (at, _) = dots("sin(x) = 0, x, 0, 1000", (-10.0, 10.0));
    near(&at, &[[0.0, 0.0], [PI, 0.0], [2.0 * PI, 0.0], [3.0 * PI, 0.0]]);
    // the roots the row lists are drawn wherever they are
    let (at, _) = dots("sin(x) = 0, x, 20, 30", (-10.0, 10.0));
    assert_eq!(at.len(), 3);
}

#[test]
fn a_numeric_search_follows_the_range() {
    let (at, note) = dots("cos(x) = x, x", (-2.0, 2.0));
    assert_eq!((at.len(), note), (1, None));
    assert!((at[0][0] - 0.739085133).abs() < 1e-6 && (at[0][1] - at[0][0]).abs() < 1e-6);
    assert_eq!(dots("cos(x) = x, x", (5.0, 9.0)).1.as_deref(), Some(NONE));
}

#[test]
fn a_search_that_stops_at_its_limit_says_so() {
    let call = "sin(10*x) + x/1000 = 0, x";
    let (at, note) = dots(call, (-15.0, 15.0));
    assert_eq!((at.len(), note.as_deref()), (50, Some("only the first 50 roots are drawn")));
    // fewer than the limit: no note
    let (at, note) = dots(call, (-3.0, 3.0));
    assert!(at.len() < 50 && !at.is_empty(), "{}", at.len());
    assert_eq!(note, None);
}

#[test]
fn what_isnt_drawn_is_said() {
    let note = |call: &str| dots(call, (-10.0, 10.0));
    assert_eq!(note("x^2 = -1, x"), (Vec::new(), Some(NONE.to_string())));
    for call in ["x^2 = a, x", "a*x = a, x", "a*(x - 1) = 0, x", "sin(a*x) = 0, x"] {
        assert_eq!(note(call), (Vec::new(), Some(LETTERS.to_string())), "{call}");
    }
    // a letter in a root's condition is a letter
    assert_eq!(note("(x - 1)*(a^2 + 1) = 0, x"), (Vec::new(), Some(LETTERS.to_string())));
    assert_eq!(note("x = x, x"), (Vec::new(), Some(INTERVALS.to_string())));
}

#[test]
fn the_row_that_cant_be_dotted_says_why() {
    let error = |file: &str| match last(&load(file)) {
        Item::Error(message) => message,
        other => panic!("{file}: {other:?}"),
    };
    let system = "dots draws one equation's roots; line 1 is a system";
    assert_eq!(error("solve(x + y = 3, x - y = 1, x, y)\n    dots\n"), system);
    assert_eq!(error("solve(x + y = 3, x, y)\n    dots\n"), system);
    assert_eq!(error("solve(t^2 = 4, t)\n    dots\n"), "dots draws roots in x; line 1 solves for t");
    let only = "dots draws the roots of a solve row";
    for file in ["y = x^2\n    dots\n", "a = 2\n    dots\n", "solve(x = 1, x)\n    dots x\n"] {
        assert_eq!(error(file), only, "{file}");
    }
    assert_eq!(error("solve(x = 1, x)\n    plot\n"), "line 1 is a solve: it has an answer, nothing to draw");
    assert_eq!(
        error("solve(x = 1, x)\n    dots {x > 0}\n"),
        "dots are a solve row's roots; it can't be restricted"
    );
}

#[test]
fn only_a_solve_rows_plus_offers_dots() {
    let choices = |file: &str| {
        let doc = load(file);
        actions::subplot_choices(&doc, doc.entries()[0].id).iter().map(|w| w.name()).collect::<Vec<_>>()
    };
    assert_eq!(choices("solve(x^2 = 2, x)\n"), ["dots"]);
    assert_eq!(choices("solve(x^2 = 2, x)\n    dots\n"), [""; 0]);
    assert_eq!(choices("solve(t^2 = 2, t)\n"), [""; 0]);
    assert!(!choices("y = x^2\n").contains(&"dots"));
    let doc = load("solve(x^2 = 2, x)\n");
    let added = actions::add_subplot(&doc, doc.entries()[0].id, actions::Subplot::Dots, doc.view().bounds());
    assert_eq!(plot(&added.doc).label(), "solve(x^2 = 2, x)");
    assert_eq!(added.doc.entries()[1].line.text, "dots");
}

/// Whole intervals of solutions have no dots; a root beside one does.
#[test]
fn intervals_of_solutions_are_left_out_with_a_note() {
    let view = (-15.0, 15.0);
    let (at, note) = dots("abs(x) + abs(x - 1) = 1, x", view);
    assert_eq!((at, note.as_deref()), (Vec::new(), Some(INTERVALS)));
    let (at, note) = dots("(abs(x) - x)*(x + 2) = 0, x", view);
    near(&at, &[[-2.0, 0.0]]);
    assert_eq!(note.as_deref(), Some(INTERVALS));
}
