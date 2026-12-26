//! `critical(f)` and `extrema(f, g = c)` as editor rows in x, y and z: the answer in the
//! display column, the points to draw, and what a row that can't be one says.

use document::display::{Display, Worked};
use document::reading::{Item, Line};
use document::{Document, ObjectId, PlotKind, PointList, load_script, to_script};
use mathcore::Verdict;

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

/// The numeric searches follow what the views show (`Session::see`, and `range`), and the
/// answer says the range.
#[test]
fn numeric_searches_follow_the_view() {
    let mut session = document::Session::new();
    for line in ["solve(cos(x) = x/10, x)", "x' = y, y' = cos(x) - x/10", "    equilibria"] {
        let indent = u8::from(line.starts_with(' '));
        session.apply(|doc| {
            let line = Line::new(indent, line.trim(), [1.0, 0.0, 0.0]);
            let (doc, _) = doc.push_line(line);
            document::Outcome { doc, messages: Vec::new(), value: () }
        });
    }
    let answers = |doc: &Document| {
        doc.entries().iter().map(|e| format!("{:?}", doc.display_of(e.id))).collect::<Vec<_>>()
    };
    let before = answers(session.doc());
    assert!(before[0].contains("lo: -10.0, hi: 10.0"), "{}", before[0]);
    assert!(before[2].contains("range: [(-10.0, 10.0), (-10.0, 10.0)]"), "{}", before[2]);
    let unsaved = session.has_unsaved_changes();

    let shown = [(0.0, 2.0), (-1.0, 1.0), (-10.0, 10.0)];
    assert!(session.see(shown));
    let seen = answers(session.doc());
    assert!(seen[0].contains("lo: 0.0, hi: 2.0"), "{}", seen[0]);
    assert!(seen[2].contains("range: [(0.0, 2.0), (-1.0, 1.0)]"), "{}", seen[2]);
    assert!(!session.see(shown), "the same view again changes nothing");
    assert_eq!(session.has_unsaved_changes(), unsaved);
    // the command bar searches it too
    session.run_command("solve(cos(x) = x/10, x)");
    let said = &session.log().last().unwrap().text;
    assert!(said.contains("all the roots in 0 ≤ x ≤ 2, approximate"), "{said}");

    // a `range` typed forgets what was seen: it's the new range that's searched
    session.run_command("view xy");
    session.run_command("range x -3 3");
    let ranged = answers(session.doc());
    assert!(ranged[0].contains("lo: -3.0, hi: 3.0"), "{}", ranged[0]);
    // undo steps over views, never over what was seen
    session.undo();
    assert!(answers(session.doc())[0].contains("lo: -10.0"), "{}", answers(session.doc())[0]);
}

/// An exact answer is over everything, whatever the view.
#[test]
fn an_exact_answer_does_not_follow_the_view() {
    let (doc, ids) = build(&["solve(x^2 = 400, x)", "critical(x^2 + y^2 + z^2)"]);
    let seen = doc.seeing([(0.0, 1.0); 3]);
    for id in ids {
        assert_eq!(seen.display_of(id), doc.display_of(id));
    }
}

/// Extrema along a curve are "can't tell" with that as the reason, not a list of points.
#[test]
fn extrema_along_a_curve_are_said_not_listed() {
    let out = document::commands::run(&Document::default(), "extrema(x^2 + y^2, x^2 + y^2 = 1)");
    let said: Vec<&str> = out.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(
        said,
        ["can't tell: the extrema form a curve: z ≈ 1 all along it, on x^2 + y^2 = 1 in \
          -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate"]
    );
    // in space, the equator beside the two poles
    let (doc, ids) = build(&["extrema(x^2 + y^2 + 0*z, x^2 + y^2 + z^2 = 1)"]);
    let found = list(&doc, ids[0]);
    assert_eq!(found.rows.len(), 3, "{:?}", found.lines());
    assert_eq!(found.lines()[2], "can't tell: some extrema form a curve or a surface: f ≈ 1 all along it");
    let dots = doc.plot(ids[0]).unwrap().space_of().unwrap().dots([(-10.0, 10.0); 3]);
    assert_eq!(dots.dots.len(), 2, "{dots:?}");
    assert!(dots.note.unwrap().starts_with("can't tell"));
}

/// A `solve` row that can't tell answers with its reason: it's no error line.
#[test]
fn a_solve_row_that_cant_tell_answers_with_why() {
    let (doc, ids) = build(&["solve(x*y = 1, x + y = 3, x, y)"]);
    let Some(Display::Shown(shown)) = doc.display_of(ids[0]) else { panic!("no display") };
    let Some(Worked::Solved(answer)) = &shown.result else { panic!("{:?}", shown.result) };
    let Verdict::CantTell(why) = &**answer else { panic!("{answer:?}") };
    assert!(why.to_string().contains("can't"), "{why}");
}

/// An `integrate` with no answer is an answer on its row: none with its proof's words, or
/// can't tell with why. Not a ⚠, and what a line under it needs says there's no value.
#[test]
fn an_integral_with_no_answer_is_said_on_its_row() {
    let file = "integrate(e^(t^2), t)\nintegrate(sin(x)/sqrt(x), x)\n    plot\n\
                g(u) = integrate(e^(u^2), u)\nintegrate(x^2, x)\nintegrate(e^(x^2))\n\
                plot y = integrate(e^(x^2), x)\n";
    let doc = document::load_script(&Document::default(), file).doc;
    let ids: Vec<_> = doc.entries().iter().map(|e| e.id).collect();
    let said = |i: usize| match doc.display_of(ids[i]) {
        Some(Display::Shown(shown)) => match &shown.result {
            Some(Worked::Unanswered(refusal)) => refusal.to_string(),
            other => format!("{other:?}"),
        },
        other => format!("{other:?}"),
    };
    assert_eq!(said(0), "e^t^2 has no elementary antiderivative");
    assert!(said(1).starts_with("can't tell: no antiderivative found for "), "{}", said(1));
    assert!(said(3).ends_with("has no elementary antiderivative"), "{}", said(3));
    assert!(said(5).ends_with("has no elementary antiderivative"), "{}", said(5));
    // a line under it, and a drawing row, are still errors: they ask for a value
    for i in [2, 6] {
        assert!(matches!(doc.display_of(ids[i]), Some(Display::Error(_))), "{i}: {}", said(i));
    }
}

/// A divergent definite integral is said on its row, as a proof is; a convergent one improper
/// at an end is its value; a divisor that is 0 is an error.
#[test]
fn an_improper_integral_is_said_on_its_row() {
    let (doc, ids) =
        build(&["integrate(1/t, t, 0, 1)", "integrate(1/sqrt(t), t, 0, 1)", "integrate(x/0, x)"]);
    match doc.display_of(ids[0]) {
        Some(Display::Shown(shown)) => {
            let Some(Worked::Unanswered(refusal)) = &shown.result else { panic!("{:?}", shown.result) };
            assert_eq!(refusal.to_string(), "the integral diverges");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(doc.display_of(ids[1]), Some(Display::Shown(_))), "{:?}", doc.display_of(ids[1]));
    match doc.display_of(ids[2]) {
        Some(Display::Error(message)) => {
            assert!(message.contains("the integrand divides by zero"), "{message}")
        }
        other => panic!("{other:?}"),
    }
}

/// Roots that fill an interval are "can't tell" with that as the reason, not samples of it.
#[test]
fn roots_along_an_interval_are_said_not_listed() {
    let said = |call: &str| {
        let out = document::commands::run(&Document::default(), call);
        out.messages.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join(" | ")
    };
    assert_eq!(
        said("solve(floor(t) = 2, t)"),
        "solve(floor(t) = 2, t): can't tell: the roots form an interval in -10 ≤ t ≤ 10"
    );
    assert_eq!(
        said("solve((floor(x) - 2)*(x + 5) = 0, x)"),
        "solve((floor(x) - 2)*(x + 5) = 0, x): roots found in -10 ≤ x ≤ 10, approximate: x ≈ -5; can't tell: some roots form an interval"
    );
}

/// A curve of critical points is "can't tell" with that as the reason, not points along it;
/// isolated points beside one are still listed.
#[test]
fn a_curve_of_critical_points_is_said_not_listed() {
    let said = |call: &str| {
        let out = document::commands::run(&Document::default(), call);
        out.messages.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join(" | ")
    };
    for (call, value) in [
        ("critical(z = x^2 + 0y)", "0"),
        ("critical(z = (x - y)^2)", "0"),
        ("critical(z = (y - x^2)^2)", "0"),
        ("critical(z = x^3 + 0y)", "0"),
        ("critical(z = (x*y)^2)", "0"),
    ] {
        let why = format!("can't tell: the critical points form a curve: z ≈ {value} all along it, in ");
        assert!(
            said(call).starts_with(&format!("{call}: {why}")) || said(call).starts_with(&why),
            "{}",
            said(call)
        );
    }
    let ring = said("critical(z = (x^2 + y^2 - 1)^2)");
    assert!(ring.contains("(x, y) ≈ (0, 0), z ≈ 1: max"), "{ring}");
    assert!(ring.ends_with("can't tell: some critical points form a curve: z ≈ 0 all along it"), "{ring}");
    assert_eq!(ring.matches("(x, y)").count(), 1, "{ring}");
    assert!(said("critical(z = 0x + 0y)").contains("the critical points fill a region"));
    // a degenerate point on its own is a point
    for call in ["critical(z = x^4 + y^4)", "critical(z = x^4 + y^2)"] {
        assert!(said(call).ends_with("(x, y) = (0, 0), z = 0: test fails"), "{}", said(call));
    }
}

/// A range proven empty is that range's answer: the row searches again when the view moves.
#[test]
fn a_range_proven_empty_follows_the_view() {
    let (doc, ids) = build(&["solve(x^5 - x - 1 = 0, x)", "solve(x^5 - x - 50000 = 0, x)"]);
    let seen = doc.seeing([(2.0, 3.0); 3]);
    let said = |i: usize| format!("{:?}", seen.display_of(ids[i]));
    assert!(said(0).contains("NoneInRange(\"2 ≤ x ≤ 3\")"), "{}", said(0));
    let moved = seen.seeing([(1.0, 2.0); 3]);
    let after = format!("{:?}", moved.display_of(ids[0]));
    assert!(after.contains("all: true"), "{after}");
}
