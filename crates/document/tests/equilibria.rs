//! Equilibria in the document (docs/design/equilibria.md): the `equilibria(F)` command, the
//! `equilibria` line under a system, and what it lists in the display column.

use document::actions::{Subplot, add_subplot, insert_line, set_line_text, subplot_choices};
use document::display::{Display, EquilibriaList, Worked};
use document::reading::Item;
use document::{Document, Level, ObjectId, PlotKind, Session};
use mathcore::{ExactEquilibria, Verdict};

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
fn a_named_field_works_and_the_search_says_all_when_proven() {
    let s = run(&["F(u, v) = (v, -u - v + cos(u)/2 - u/3)"]);
    let lines = printed(&s, "equilibria(F)");
    // no exact method for cos(u)/2 = 4u/3: the view's range, approximate
    assert!(
        lines[0].starts_with("all the equilibria in -10 ≤ u ≤ 10, -10 ≤ v ≤ 10, approximate"),
        "{lines:?}"
    );
    assert!(lines[1].starts_with("(u, v) ≈ ("), "{lines:?}");
    assert!(lines[1].contains("λ ≈"), "{lines:?}");
    // no equilibria at all is proven by the exact method
    assert_eq!(printed(&Session::default(), "equilibria(x' = 1, y' = x)"), ["no equilibria, exact"]);
}

#[test]
fn what_is_not_a_system_of_two_or_three_is_refused_without_changing_anything() {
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
    let Some(Worked::Equilibria(EquilibriaList::Exact { names, found, .. })) = &shown.result else {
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
        ("y' = y", "two or three variables"),
        ("x' = y, y' = -x + t", "uses t"),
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
fn the_row_offers_it_for_a_system_in_the_plane_or_space_and_plus_writes_the_line() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (0, "x' = y, y' = z, z' = -x"), (0, "z = x*y")]);
    assert!(subplot_choices(&doc, ids[0]).contains(&Subplot::Equilibria));
    assert!(subplot_choices(&doc, ids[1]).contains(&Subplot::Equilibria));
    assert!(!subplot_choices(&doc, ids[2]).contains(&Subplot::Equilibria));
    let out = add_subplot(&doc, ids[0], Subplot::Equilibria, [(-10.0, 10.0); 3]);
    let id = out.value.expect("written");
    assert_eq!(out.doc.line(id).unwrap().text, "equilibria");
    assert_eq!(out.doc.line(id).unwrap().indent, 1);
}

#[test]
fn eigenvectors_go_under_an_equilibria_line_indented_twice() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria"), (2, "eigenvectors"), (1, "arrows")]);
    let plot = doc.plot(ids[2]).expect("it draws");
    assert_eq!(plot.kind(), PlotKind::Eigenvectors);
    assert_eq!(plot.label(), format!("{DUFFING} eigenvectors"));
    assert!(doc.reading_of(ids[2]).unwrap().warning.is_none());
    assert_eq!(doc.plot(ids[3]).map(document::Plot::kind), Some(PlotKind::Arrows { normed: false }));
    // anywhere else, it says where it goes
    for (lines, why) in [
        (&[(0, DUFFING), (1, "eigenvectors")][..], "goes under an equilibria line, indented once more"),
        (&[(0, DUFFING), (1, "arrows"), (2, "eigenvectors")][..], "line 2 isn't one"),
        (&[(0, DUFFING), (2, "eigenvectors")][..], "goes under an equilibria line, indented once more"),
        (&[(0, "z = x*y"), (1, "equilibria"), (2, "eigenvectors")][..], "line 2 has an error"),
        (
            &[(0, DUFFING), (1, "equilibria"), (2, "arrows")][..],
            "a line indented twice adds to the equilibria line",
        ),
    ] {
        let (doc, ids) = doc_of(lines);
        let last = *ids.last().unwrap();
        match &doc.reading_of(last).unwrap().item {
            Item::Error(message) => assert!(message.contains(why), "{lines:?}: {message}"),
            other => panic!("{lines:?}: {other:?}"),
        }
    }
}

#[test]
fn plus_writes_eigenvectors_under_the_equilibria_line_once() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria"), (1, "arrows")]);
    assert!(subplot_choices(&doc, ids[0]).contains(&Subplot::Eigenvectors));
    let out = add_subplot(&doc, ids[0], Subplot::Eigenvectors, [(-10.0, 10.0); 3]);
    let id = out.value.expect("written");
    let lines: Vec<(u8, String)> =
        out.doc.entries().iter().map(|e| (e.line.indent, e.line.text.clone())).collect();
    assert_eq!(lines[2], (2, "eigenvectors".to_string()), "right under equilibria: {lines:?}");
    assert_eq!(out.doc.plot(id).map(document::Plot::kind), Some(PlotKind::Eigenvectors));
    assert!(!subplot_choices(&out.doc, ids[0]).contains(&Subplot::Eigenvectors), "once");
    // no equilibria line, no eigenvectors
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "arrows")]);
    assert!(!subplot_choices(&doc, ids[0]).contains(&Subplot::Eigenvectors));
    // removing the equilibria line takes its eigenvectors with it, not the arrows
    let removed = document::actions::remove_line(&out.doc, ids[1]).doc;
    let left: Vec<String> = removed.entries().iter().map(|e| e.line.text.clone()).collect();
    assert_eq!(left, [DUFFING, "arrows"]);
}

#[test]
fn only_the_equilibria_line_lists_them() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria"), (2, "eigenvectors")]);
    assert!(matches!(doc.display_of(ids[1]), Some(Display::Shown(_))));
    assert!(matches!(doc.display_of(ids[2]), Some(Display::Nothing)), "{:?}", doc.display_of(ids[2]));
}

#[test]
fn separatrices_go_under_an_equilibria_line_too() {
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria"), (2, "eigenvectors"), (2, "separatrices")]);
    let plot = doc.plot(ids[3]).expect("it draws");
    assert_eq!(plot.kind(), PlotKind::Separatrices);
    assert_eq!(plot.label(), format!("{DUFFING} separatrices"));
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "separatrices")]);
    assert!(
        matches!(&doc.reading_of(ids[1]).unwrap().item, Item::Error(m) if m.contains("indented once more"))
    );
    // "+" writes it after the eigenvectors line, under equilibria
    let (doc, ids) = doc_of(&[(0, DUFFING), (1, "equilibria"), (2, "eigenvectors"), (1, "arrows")]);
    let out = add_subplot(&doc, ids[0], Subplot::Separatrices, [(-10.0, 10.0); 3]);
    let lines: Vec<(u8, String)> =
        out.doc.entries().iter().map(|e| (e.line.indent, e.line.text.clone())).collect();
    assert_eq!(lines[3], (2, "separatrices".to_string()), "{lines:?}");
}

const LORENZ: &str = "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - (8/3)*z";

#[test]
fn a_system_in_space_lists_its_equilibria_and_their_types() {
    let (doc, ids) = doc_of(&[(0, LORENZ), (1, "equilibria"), (2, "eigenvectors"), (2, "separatrices")]);
    for id in &ids[1..] {
        assert!(doc.plot(*id).is_some(), "{:?}", doc.reading_of(*id).unwrap().item);
    }
    // the command solves exactly, over all of space: C± are outside the default box, and
    // their eigenvalues (a cubic's) are numbers
    let session = run(&[]);
    let lines = printed(&session, &format!("equilibria({LORENZ})")).join("\n");
    assert!(lines.starts_with("equilibria, exact (isolation):"), "{lines}");
    assert!(
        lines.contains("(x, y, z) = (0, 0, 0): saddle (1-D unstable); λ = (-11 - sqrt(1201))/2, -8/3"),
        "{lines}"
    );
    assert!(
        lines.contains(
            "(x, y, z) = (6*sqrt(2), 6*sqrt(2), 27): saddle-focus (2-D unstable); λ ≈ -13.8546, 0.0939556 ± 10.1945i"
        ),
        "{lines}"
    );
}

#[test]
fn a_system_in_space_with_no_exact_method_is_searched_in_the_box() {
    let system = "x' = y, y' = z, z' = cos(x) - x - y - z";
    let session = run(&["view 3d", "range x -3 3", "range y -3 3", "range z -3 3"]);
    let lines = printed(&session, &format!("equilibria({system})")).join("\n");
    assert!(
        lines.starts_with("equilibria found in -3 ≤ x ≤ 3, -3 ≤ y ≤ 3, -3 ≤ z ≤ 3, approximate:"),
        "{lines}"
    );
    assert!(lines.contains("(x, y, z) ≈ (0.739085, 0, 0):"), "{lines}");
}

/// A family's members are chosen from the box, so one far out shows its points (sin's
/// zeros go on), and an empty one is empty.
#[test]
fn a_box_far_out_shows_a_familys_members() {
    let (doc, ids) = doc_of(&[(0, "critical(sin(x) + y^2 + z^2)")]);
    let space = doc.plot(ids[0]).expect("a search in space").space_of().expect("in space");
    // π/2 + πn from 1000 to 1010: n = 318, 319, 320
    let dots = space.dots([(1000.0, 1010.0), (-1.0, 1.0), (-1.0, 1.0)]);
    assert_eq!(dots.dots.len(), 3, "{:?}", dots.note);
    assert!(dots.dots.iter().all(|(at, _)| (at[0].cos()).abs() < 1e-9), "{:?}", dots.dots);
    assert_eq!(dots.note, None);
    let dots = space.dots([(1000.0, 1000.5), (-1.0, 1.0), (-1.0, 1.0)]);
    assert_eq!(
        dots.note.as_deref(),
        Some("no critical points in 1000 ≤ x ≤ 1000.5, -1 ≤ y ≤ 1, -1 ≤ z ≤ 1, exact")
    );
}

/// The exact answer kept with a plot (plot/exact.rs) is the one worked out afresh, after
/// edits that change the search and edits that don't, for a line and those under it.
#[test]
fn a_kept_exact_answer_is_the_one_worked_out_afresh() {
    let (mut doc, ids) = doc_of(&[
        (0, "x' = y, y' = x^3 - 3*x + 1"),
        (1, "equilibria"),
        (2, "eigenvectors"),
        (2, "separatrices"),
        (0, "z = x^4 - 6*x^2 + 4*x + y^2"),
        (1, "critical points"),
        (1, "extrema on x^2 + y^2 = 1"),
        (0, "y = 1"),
    ]);
    let kept = |doc: &Document, i: usize| {
        let plot = doc.plot(ids[i]).unwrap_or_else(|| panic!("line {i} draws nothing"));
        (plot.exact_equilibria(), plot.exact_critical(), plot.exact_extrema())
    };
    let same_as_afresh = |doc: &Document| {
        let lines: Vec<(u8, &str)> =
            doc.entries().iter().map(|e| (e.line.indent, e.line.text.as_str())).collect();
        let (again, again_ids) = doc_of(&lines);
        for i in [1, 2, 3, 5, 6] {
            let afresh = again.plot(again_ids[i]).unwrap();
            let afresh = (afresh.exact_equilibria(), afresh.exact_critical(), afresh.exact_extrema());
            assert_eq!(kept(doc, i), afresh, "{}", lines[i].1);
            assert_eq!(doc.display_of(ids[i]), again.display_of(again_ids[i]), "{}", lines[i].1);
        }
    };
    same_as_afresh(&doc);
    let first = kept(&doc, 1);
    let points = |answer: &Option<Verdict<ExactEquilibria>>| match answer {
        Some(Verdict::Found(found)) => found.value.points.len(),
        other => panic!("{other:?}"),
    };
    assert_eq!(points(&first.0), 3);
    // another row typed in; the system changed, and changed back; the surface changed
    for (i, text, count) in [
        (7, "y = 2", 3),
        (0, "x' = y, y' = x^3 + 3*x + 1", 1),
        (0, "x' = y, y' = x^3 - 3*x + 1", 3),
        (4, "z = x^2 - y^2", 3),
    ] {
        doc = set_line_text(&doc, ids[i], text).doc;
        same_as_afresh(&doc);
        assert_eq!(points(&kept(&doc, 1).0), count, "{text}");
    }
    assert_eq!(kept(&doc, 1), first);
}

#[test]
fn long_points_and_eigenvalues_have_decimals_beside_them() {
    let session = run(&[]);
    let lines = printed(&session, "equilibria(x' = y, y' = x^3 - 3*x + 1)");
    assert_eq!(
        lines[1],
        "(x, y) = (2*cos(8*pi/9), 0) ≈ (-1.87939, 0): saddle; λ = -sqrt(12*cos(8*pi/9)^2 - 3), sqrt(12*cos(8*pi/9)^2 - 3) ≈ -2.75613, 2.75613"
    );
    // short points have none, their long eigenvalues do
    let lines = printed(&session, "equilibria(x' = y, y' = x^2 - 2 - y)");
    assert_eq!(
        lines[1..],
        [
            "(x, y) = (-sqrt(2), 0): stable spiral; λ ≈ -0.5 ± 1.60575i",
            "(x, y) = (sqrt(2), 0): saddle; λ = -(sqrt(8*sqrt(2) + 1) + 1)/2, (sqrt(8*sqrt(2) + 1) - 1)/2 ≈ -2.25454, 1.25454",
        ]
    );
    // the line under a system keeps its decimals with its list
    let (doc, ids) = doc_of(&[(0, "x' = y, y' = x^3 - 3*x + 1"), (1, "equilibria")]);
    let Some(Display::Shown(shown)) = doc.display_of(ids[1]) else { panic!("a list") };
    let Some(Worked::Equilibria(EquilibriaList::Exact { about, .. })) = &shown.result else {
        panic!("exact")
    };
    assert_eq!(about[0].at, Some(vec!["-1.87939".to_string(), "0".to_string()]));
}

#[test]
fn an_equilibria_search_says_all_or_none_only_when_it_is_proven() {
    let lines = printed(&Session::default(), "equilibria(x' = y, y' = -sin(x) - y/5 + x/10)");
    assert_eq!(lines.len(), 8, "{lines:?}");
    assert_eq!(lines[0], "all the equilibria in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:");
    let s = run(&["view xy", "range x 2 3"]);
    assert_eq!(
        printed(&s, "equilibria(x' = y - cos(x), y' = x - cos(y))"),
        ["no equilibria in 2 ≤ x ≤ 3, -10 ≤ y ≤ 10"]
    );
    let lines = printed(&Session::default(), "equilibria(x' = y*cos(x*y) + 1/5, y' = x*cos(x*y))");
    assert!(lines[0].contains("(not proven to be all: "), "{lines:?}");
}
