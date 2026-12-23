//! What each row shows in the display column (front U, docs/design/display.md): the line as
//! written, its result, the vector names, and the rows that show nothing or an error.

use document::display::{Display, Shown, Worked, Written};
use document::reading::Line;
use document::{Document, ObjectId};
use mathcore::{BinOp, Expr, Number, Syntax};

/// A document from texts (4 leading spaces is one indent level), and each line's id.
fn doc_of(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    let mut doc = Document::default();
    let mut ids = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        let trimmed = text.trim_start_matches(' ');
        let indent = ((text.len() - trimmed.len()) / 4) as u8;
        let (next, id) = doc.insert_line(i, Line::new(indent, trimmed, [1.0, 0.0, 0.0]));
        doc = next;
        ids.push(id);
    }
    (doc, ids)
}

fn display(texts: &[&str], row: usize) -> Display {
    let (doc, ids) = doc_of(texts);
    doc.display_of(ids[row]).expect("every line has a display").clone()
}

fn shown(texts: &[&str], row: usize) -> Shown {
    match display(texts, row) {
        Display::Shown(shown) => shown,
        other => panic!("row {row} of {texts:?} is {other:?}, not shown"),
    }
}

fn name(written: &Written) -> &str {
    match written {
        Written::Formula(Syntax::Name { name, .. }) => name,
        other => panic!("not a name: {other:?}"),
    }
}

#[test]
fn blank_lines_and_comments_show_nothing() {
    assert_eq!(display(&["", "# a note"], 0), Display::Nothing);
    assert_eq!(display(&["", "# a note"], 1), Display::Nothing);
}

#[test]
fn a_constant_shows_its_name_and_its_body() {
    let shown = shown(&["a = 2"], 0);
    assert_eq!(shown.written.len(), 2);
    assert_eq!(name(&shown.written[0]), "a");
    assert!(matches!(shown.written[1], Written::Formula(Syntax::Num(_))));
    assert_eq!(shown.result, None);
    assert!(shown.vectors.is_empty());
}

#[test]
fn a_function_shows_its_call_and_its_body() {
    let shown = shown(&["f(x, y) = x^2 + y"], 0);
    let Written::Formula(Syntax::UserCall { name, args, .. }) = &shown.written[0] else {
        panic!("{:?}", shown.written[0])
    };
    assert_eq!((name.as_str(), args.len()), ("f", 2));
    assert!(matches!(shown.written[1], Written::Formula(Syntax::Bin(BinOp::Add, ..))));
}

#[test]
fn a_formula_row_shows_each_side_of_its_equals_signs() {
    assert_eq!(shown(&["z = x^2 + y^2"], 0).written.len(), 2);
    assert_eq!(shown(&["x^2 + y"], 0).written.len(), 1);
    // a comparison in braces is not a side
    assert_eq!(shown(&["plot y = x^2 {x <= 3}"], 0).written.len(), 2);
}

#[test]
fn a_drawing_row_shows_its_formula_not_the_word_plot() {
    let shown = shown(&["plot y = sin(x)"], 0);
    assert_eq!(shown.written.len(), 2);
    assert_eq!(name(&shown.written[0]), "y");
}

#[test]
fn a_drawing_row_with_a_restriction_shows_it() {
    let shown = shown(&["plot y = x^2 {x > 0}"], 0);
    assert!(matches!(&shown.written[1], Written::Formula(Syntax::Guarded(..))), "{:?}", shown.written);
}

#[test]
fn an_indented_line_shows_nothing_because_its_row_shows_the_formula() {
    let texts = ["z = x^2 + y^2", "    plot", "    contour 5"];
    assert!(matches!(display(&texts, 0), Display::Shown(_)));
    assert_eq!(display(&texts, 1), Display::Nothing);
    assert_eq!(display(&texts, 2), Display::Nothing);
}

#[test]
fn an_operation_shows_what_it_worked_out_to() {
    let shown = shown(&["y = taylor(e^x, x, 0, 3)"], 0);
    assert_eq!(shown.written.len(), 2);
    assert!(matches!(shown.result, Some(Worked::Formula(_))), "{:?}", shown.result);
    // a plain line has no result
    assert_eq!(self::shown(&["y = x^2 + 1"], 0).result, None);
}

#[test]
fn an_operation_in_a_constants_definition_shows_its_result() {
    let shown = shown(&["a = integrate(x^2, x, 0, 3)"], 0);
    assert!(matches!(shown.result, Some(Worked::Formula(_))), "{:?}", shown.result);
}

#[test]
fn a_vector_field_is_a_vector_and_shows_its_components() {
    // a column since Step 9c (the user, 2026-12-04); round 8 showed a tuple
    let texts = ["F(x, y, z) = (x, y, z)", "G(x, y, z) = curl(F)", "H(x, y, z) = grad(x*y*z)"];
    let f = shown(&texts, 0);
    assert!(matches!(&f.written[1], Written::Column(parts) if parts.len() == 3));
    assert_eq!(f.result, None);
    assert!(f.vectors.contains("F") && f.vectors.contains("G") && f.vectors.contains("H"));

    let g = shown(&texts, 1);
    assert!(matches!(&g.result, Some(Worked::Column(parts)) if parts.len() == 3), "{:?}", g.result);
    let h = shown(&texts, 2);
    assert!(matches!(&h.result, Some(Worked::Column(parts)) if parts.len() == 3), "{:?}", h.result);
}

#[test]
fn field_operations_read_with_the_fields_name_as_an_operand() {
    // `div(F)` and `nabla f` can't be read as typed: F is a function
    let texts = ["F(x, y, z) = (x, y, z)", "f(x, y, z) = x*y*z", "div(F)", "g(x, y, z) = nabla f"];
    let div = shown(&texts, 2);
    let Written::Formula(Syntax::Call { name, .. }) = &div.written[0] else { panic!("{:?}", div.written) };
    assert_eq!(name, "div");
    let nabla = shown(&texts, 3);
    let Written::Formula(Syntax::Call { name, .. }) = &nabla.written[1] else {
        panic!("{:?}", nabla.written)
    };
    assert_eq!(name, "grad");
}

#[test]
fn bars_around_a_vector_field_are_its_norm_and_around_a_number_stay_bars() {
    let texts = ["F(x, y, z) = (x, y, z)", "n(x, y, z) = |F|", "m(x) = |x|"];
    let norm = shown(&texts, 1);
    let Written::Formula(Syntax::Call { name, .. }) = &norm.written[1] else { panic!("{:?}", norm.written) };
    assert_eq!(name, "norm");
    let bars = shown(&texts, 2);
    assert!(matches!(&bars.written[1], Written::Formula(Syntax::Abs(_))), "{:?}", bars.written);
}

#[test]
fn a_point_is_a_tuple() {
    let shown = shown(&["(cos(t), sin(t))"], 0);
    assert!(matches!(&shown.written[0], Written::Tuple(parts) if parts.len() == 2));
}

#[test]
fn a_primed_name_in_a_system_is_a_name() {
    let shown = shown(&["y' = x - y"], 0);
    assert_eq!(name(&shown.written[0]), "y'");
}

#[test]
fn an_error_row_carries_its_message_and_a_blank_one_none() {
    let texts = ["z = f(x, q)", "z = 1 +"];
    for row in 0..2 {
        match display(&texts, row) {
            Display::Error(message) => assert!(!message.is_empty()),
            other => panic!("row {row}: {other:?}"),
        }
    }
}

#[test]
fn displays_follow_the_text_after_an_edit() {
    let (doc, ids) = doc_of(&["a = 2"]);
    let edited = doc.with_line_text(ids[0], "a = 3 + 4").expect("the line exists");
    assert_ne!(doc.display_of(ids[0]), edited.display_of(ids[0]));
}

#[test]
fn a_long_formula_still_gets_a_display() {
    // bounded: the reader refuses what is too long or too deep, and the row shows its error
    let deep = format!("{}1{}", "(".repeat(2000), ")".repeat(2000));
    assert!(matches!(display(&[&deep], 0), Display::Error(_) | Display::Shown(_)));
}

#[test]
fn derivatives_are_taken_in_the_result_as_show_takes_them() {
    // parsing keeps diff as d/dx until compiled; the column showed d/dx x^2 = d/dx x^2
    let result = |texts: &[&str], row: usize| match shown(texts, row).result {
        Some(Worked::Formula(e)) => e.to_string(),
        other => panic!("{texts:?}: {other:?}"),
    };
    assert_eq!(result(&["diff(x^2, x)"], 0), "2*x");
    assert_eq!(result(&["y = diff(x^3, x)"], 0), "3*x^2");
    // a function's definition, worked out with its own parameters
    assert_eq!(result(&["f(x) = diff(x^2, x)"], 0), "2*x");
    assert_eq!(result(&["g(t) = diff(sin(t)*t, t)"], 0), "t*cos(t) + sin(t)");
    // what cancelled stays as a guard; a form asked for is kept
    assert_eq!(result(&["diff(x^2/x, x)"], 0), "1 {x ≠ 0}");
    assert_eq!(result(&["factor(x^2 - 1)"], 0), "(x - 1)*(x + 1)");
    // no result for a function that works nothing out
    assert_eq!(shown(&["f(x) = x^2"], 0).result, None);
}

#[test]
fn an_operation_in_any_variable_shows_its_answer() {
    // a bare row is checked by drawing it, and plots use x, y, z: diff(sin(t)*t, t) was an
    // error before its derivative was worked out
    let result = |texts: &[&str], row: usize| match shown(texts, row).result {
        Some(Worked::Formula(e)) => e.to_string(),
        other => panic!("{texts:?}: {other:?}"),
    };
    assert_eq!(result(&["diff(sin(t)*t, t)"], 0), "t*cos(t) + sin(t)");
    assert_eq!(result(&["diff(sin(t)*t,t)"], 0), "t*cos(t) + sin(t)");
    assert_eq!(result(&["expand((u + 1)^2)"], 0), "u^2 + 2*u + 1");
    // what works nothing out is still checked as a plot
    assert!(matches!(display(&["sin(q)"], 0), Display::Error(m) if m.contains("plots use x, y, z")));
    // and a plot under an answer in t says why it can't be drawn
    assert!(
        matches!(display(&["diff(sin(t)*t, t)", "    plot"], 1), Display::Error(m) if m.contains("plots use x, y, z"))
    );
}

/// What a solve row found, if it found something (O9a).
fn solved(result: Option<Worked>) -> Option<mathcore::Solved> {
    if let Some(Worked::Solved(answer)) = result { answer.into_found() } else { None }
}

#[test]
fn a_solve_row_shows_its_answer_and_draws_nothing() {
    let shown = shown(&["solve(sin(x) = 1/2, x)"], 0);
    assert!(shown.written.is_empty());
    let Some(mathcore::Solved::Equation(solutions)) = solved(shown.result.clone()) else {
        panic!("not an exact answer: {:?}", shown.result)
    };
    assert_eq!(solutions.unknown, "x");
    assert_eq!(solutions.families.len(), 2);
    let (doc, ids) = doc_of(&["solve(sin(x) = 1/2, x)"]);
    assert!(doc.plot(ids[0]).is_none());
}

#[test]
fn a_solve_row_sees_the_definitions_and_other_unknowns() {
    let Some(mathcore::Solved::Equation(s)) =
        solved(shown(&["f(x) = x^2 - 4", "solve(f(x) = 0, x)"], 1).result)
    else {
        panic!("f was not seen")
    };
    assert_eq!(s.roots.len(), 2);
    let Some(mathcore::Solved::Equation(s)) = solved(shown(&["solve(t^2 = 4, t)"], 0).result) else {
        panic!("t")
    };
    assert_eq!((s.unknown.as_str(), s.roots.len()), ("t", 2));
    assert!(matches!(
        solved(shown(&["solve(x + y = 3, x - y = 1, x, y)"], 0).result),
        Some(mathcore::Solved::System(_))
    ));
}

/// C4i: the answer a solve row holds carries its special cases (the app sets them as math).
#[test]
fn a_solve_row_keeps_the_special_cases_of_its_parameters() {
    let Some(mathcore::Solved::Equation(s)) = solved(shown(&["solve(a*x = 1, x)"], 0).result) else {
        panic!("not an equation's answer")
    };
    assert_eq!(s.cases.len(), 1);
    assert_eq!((s.cases[0].parameter.as_str(), s.cases[0].value.to_string()), ("a", "0".to_string()));
    let Some(mathcore::Solved::System(s)) = solved(shown(&["solve(x + y = a, 2x + 2y = 3, x, y)"], 0).result)
    else {
        panic!("not a system's answer")
    };
    let mathcore::SystemSolutions::Cases { main, cases } = s else { panic!("no cases: {s}") };
    assert_eq!(cases.len(), 1);
    assert!(matches!(*main, mathcore::Verdict::None(_)), "{main}");
}

#[test]
fn a_solve_row_searches_the_default_range_or_the_one_it_names() {
    let Some(mathcore::Solved::Numeric(roots)) = solved(shown(&["solve(cos(x) = x, x)"], 0).result) else {
        panic!("not numeric")
    };
    assert_eq!((roots.lo, roots.hi), (-10.0, 10.0));
    let Some(mathcore::Solved::Numeric(roots)) = solved(shown(&["solve(cos(x) = x, x, -5, 5)"], 0).result)
    else {
        panic!("not numeric")
    };
    assert_eq!((roots.lo, roots.hi), (-5.0, 5.0));
}

#[test]
fn a_solve_row_that_fails_is_an_error() {
    assert!(matches!(display(&["solve(x^2 = 2)"], 0), Display::Error(_)));
    assert!(matches!(display(&["solve(sin(x) = 1/2, 3)"], 0), Display::Error(_)));
}

#[test]
fn a_bare_jacobian_row_shows_its_matrix() {
    let texts = ["F(x, y) = (x^2*y, x + sin(y))", "jacobian(F)"];
    let shown = shown(&texts, 1);
    assert!(matches!(shown.result, Some(Worked::Matrix(_))), "{:?}", shown.result);
}

#[test]
fn a_row_whose_value_is_a_constant_shows_it() {
    // `sin(theta)` with `theta = 2` shows its value as `approx` would; an exact number
    // stays exact (`a + 1` = 3, `f(3)` = 9, `b = a + 1` = 3)
    let value = |texts: &[&str]| shown(texts, texts.len() - 1).result;
    let exact = |n: i64| Some(Worked::Formula(Expr::int(n)));
    match value(&["theta = 2", "sin(theta)"]) {
        Some(Worked::Formula(Expr::Num(Number::Approx(v)))) => {
            assert_eq!(v, 0.909297, "six significant digits")
        }
        other => panic!("sin(theta) = {other:?}"),
    }
    // a Greek letter typed as a character is its spelled name, whichever way it is defined
    for texts in [["θ = 2", "sin(θ)"], ["theta = 2", "sin(θ)"], ["θ = 2", "sin(theta)"]] {
        match value(&texts) {
            Some(Worked::Formula(Expr::Num(Number::Approx(v)))) => assert_eq!(v, 0.909297, "{texts:?}"),
            other => panic!("{texts:?} = {other:?}"),
        }
    }
    assert_eq!(value(&["a = 2", "a + 1"]), exact(3));
    assert_eq!(value(&["a = 2", "b = a + 1"]), exact(3));
    assert_eq!(value(&["f(x) = x^2", "f(3)"]), exact(9));
    // nothing for a bare number, a row with a variable, or a value that isn't a real
    assert_eq!(value(&["a = 2"]), None);
    assert_eq!(value(&["a = 2", "2"]), None);
    assert_eq!(value(&["a = 2", "sin(x)"]), None);
    assert_eq!(value(&["a = 2", "sqrt(-1)"]), None);
}

#[test]
fn a_lists_range_is_shown_as_its_guards() {
    // R3f: `for t from 0 to 6*pi` is set as 0 ≤ t ≤ 6π after the list, not as a product
    for (text, vars) in [
        ("(cos(t), sin(t), t/4) for t from 0 to 6*pi", &["t"][..]),
        ("(u, v, u*v) for u from 0 to 1, v from 0 to pi", &["u", "v"][..]),
    ] {
        let written = shown(&[text], 0).written;
        let [Written::Formula(Syntax::Guarded(tuple, conditions))] = &written[..] else {
            panic!("{text}: {written:?}")
        };
        assert!(matches!(**tuple, Syntax::Tuple(_)), "{text}: {tuple:?}");
        assert_eq!(conditions.len(), vars.len(), "{text}: one guard per range");
    }
}

#[test]
fn a_typed_row_has_its_type_as_a_caption() {
    // R3h, decision 8: class notation under each typed row; drawing lines show none
    let texts = [
        "a = 2",
        "f(x, y) = x*y",
        "g = grad(f)",
        "    arrows",
        "P = (1, 2)",
        "A = [[1, 2], [3, 4]]",
        "x' = y, y' = -x",
        "y' = t*y",
        "z = x^2 + y^2",
        "# a comment",
        "J = jacobian(g)",
    ];
    let (doc, ids) = doc_of(&texts);
    let captions: Vec<Option<String>> =
        ids.iter().map(|id| document::display::type_caption(&doc, *id)).collect();
    let expected = [
        Some("a ∈ ℝ"),
        Some("f : ℝ² → ℝ"),
        Some("g : ℝ² → ℝ²"),
        None,
        Some("P ∈ ℝ²"),
        Some("A ∈ ℝ^(2×2)"),
        Some("ℝ² → ℝ²"),
        Some("ℝ × ℝ → ℝ"),
        Some("ℝ² → ℝ"),
        None,
        Some("J : ℝ² → ℝ^(2×2)"),
    ];
    assert_eq!(captions, expected.map(|c| c.map(str::to_string)));
    // `types off` hides every one, `types on` brings them back
    let off = document::commands::run(&doc, "types off").doc;
    assert!(ids.iter().all(|id| document::display::type_caption(&off, *id).is_none()));
    let on = document::commands::run(&off, "types on");
    assert_eq!(document::display::type_caption(&on.doc, ids[1]).as_deref(), Some("f : ℝ² → ℝ"));
    assert_eq!(on.messages[0].text, "Each row shows its type.");
}

#[test]
fn a_greek_name_is_its_letter_in_the_caption() {
    // as the display column sets it: `theta = 2` is θ = 2, so θ ∈ ℝ
    let (doc, ids) = doc_of(&["theta = 2", "alpha(x) = x^2"]);
    assert_eq!(document::display::type_caption(&doc, ids[0]).as_deref(), Some("θ ∈ ℝ"));
    assert_eq!(document::display::type_caption(&doc, ids[1]).as_deref(), Some("α : ℝ → ℝ"));
}

#[test]
fn an_indented_line_shows_nothing_beside_it() {
    assert_eq!(display(&["z = x*y", "    plot"], 1), Display::Nothing);
    assert_eq!(display(&["z = x*y", "    contour z = x + y"], 1), Display::Nothing);
}

#[test]
fn a_constant_row_is_captioned_with_its_values_type() {
    // the user (2026-12-12): `sin(theta)` and `f(3)` are numbers, ℝ, not ℝ → ℝ; they
    // still plot as the horizontal line y = c, and "+" offers a graph's styles
    let texts = ["theta = 2", "sin(theta)", "    plot", "f(s) = s^2", "f(3)", "    plot", "y = 3", "sin(x)"];
    let (doc, ids) = doc_of(&texts);
    let captions: Vec<Option<String>> =
        ids.iter().map(|id| document::display::type_caption(&doc, *id)).collect();
    let expected =
        [Some("θ ∈ ℝ"), Some("ℝ"), None, Some("f : ℝ → ℝ"), Some("ℝ"), None, Some("ℝ → ℝ"), Some("ℝ → ℝ")];
    assert_eq!(captions, expected.map(|c| c.map(str::to_string)));
    let curves = doc.plots().filter(|(_, plot)| plot.kind() == document::PlotKind::Curve).count();
    assert_eq!(curves, 2, "each constant's plot, as y = c");
    // and "+" offers it `plot`, as for y = 3 (a graph of a constant)
    let (bare, rows) = doc_of(&["f(s) = s^2", "f(3)", "y = 3"]);
    let choices = document::actions::subplot_choices(&bare, rows[1]);
    assert_eq!(choices, document::actions::subplot_choices(&bare, rows[2]));
    assert_eq!(choices, [document::actions::Subplot::Plot]);
}
