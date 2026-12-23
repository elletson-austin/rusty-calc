//! R3c, styles by type (docs/design/r3-typed-results.md; values.md, decision 12): one
//! check of a line's style against the type of what it draws, a plain `plot` as the type's
//! default, decision 9's message, and `plot` and `show` for any value.

use document::actions::{Subplot, insert_line, subplot_choices};
use document::reading::{Item, Line, LineReading, read};
use document::{Document, ObjectId, PlotKind, commands};

fn readings(texts: &[&str]) -> Vec<LineReading> {
    let lines: Vec<Line> = texts
        .iter()
        .map(|t| {
            let trimmed = t.trim_start_matches(' ');
            Line::new(((t.len() - trimmed.len()) / 4) as u8, trimmed, [1.0, 0.0, 0.0])
        })
        .collect();
    read(&lines).lines().to_vec()
}

fn kind(r: &[LineReading], i: usize) -> PlotKind {
    match &r[i].item {
        Item::Plot(plot) => plot.kind(),
        other => panic!("line {} is {other:?}, not a plot", i + 1),
    }
}

fn error(r: &[LineReading], i: usize) -> String {
    match &r[i].item {
        Item::Error(message) => message.clone(),
        other => panic!("line {} is {other:?}, not an error", i + 1),
    }
}

fn run(doc: &Document, lines: &[&str]) -> Document {
    lines.iter().fold(doc.clone(), |doc, line| commands::run(&doc, line).doc)
}

fn last_message(doc: &Document, command: &str) -> String {
    commands::run(doc, command).messages.last().map(|m| m.text.clone()).unwrap_or_default()
}

#[test]
fn a_style_that_doesnt_fit_names_both_types_and_what_does() {
    // decision 9's form, for a named value and for a formula row
    let r = readings(&["f(x, y) = x*y", "g = grad(f)", "    contour", "y = sin(x)", "    from (1, 0)"]);
    assert_eq!(
        error(&r, 2),
        "contour draws a function ℝ² → ℝ; g is ℝ² → ℝ² (line 2). It draws as: arrows, from (a, b), slopes, particles, equilibria"
    );
    assert_eq!(
        error(&r, 4),
        "from draws a field ℝⁿ → ℝⁿ or a system; line 4 is ℝ → ℝ. It draws as: plot, tangent at a"
    );
}

#[test]
fn a_plain_plot_is_the_types_default() {
    let r = readings(&[
        "F(x, y) = (-y, x)",
        "    plot",
        "x' = y, y' = -x",
        "    plot",
        "P = (1, 2)",
        "    plot",
        "A = [[0, -1], [1, 0]]",
        "    plot",
    ]);
    assert_eq!(kind(&r, 1), PlotKind::Arrows { normed: false });
    assert_eq!(kind(&r, 3), PlotKind::Arrows { normed: false });
    assert_eq!(kind(&r, 5), PlotKind::Point);
    assert_eq!(kind(&r, 7), PlotKind::Grid);
}

#[test]
fn one_equation_keeps_time_apart_so_it_isnt_a_graph() {
    // y' = -y is ℝ × ℝ → ℝ: drawn from a point, never as the graph ℝ → ℝ
    let r = readings(&["y' = -y", "    from (0, 1)", "    tangent at 1"]);
    assert_eq!(r[0].ty.as_ref().map(ToString::to_string).as_deref(), Some("ℝ × ℝ → ℝ"));
    assert_eq!(kind(&r, 1), PlotKind::Solution);
    assert!(error(&r, 2).starts_with("tangent draws a function ℝ → ℝ or ℝ² → ℝ; line 1 is ℝ × ℝ → ℝ."));
}

#[test]
fn a_point_written_out_is_drawn_and_only_a_named_one_dragged() {
    let r = readings(&["P = (1, 2)", "v = vector(1, 1)", "P + v", "    dot", "(3, 4)", "    plot"]);
    assert_eq!(kind(&r, 3), PlotKind::Point);
    let Item::Plot(sum) = &r[3].item else { unreachable!("a plot") };
    assert_eq!(sum.dot_position(), Some([2.0, 3.0, 0.0]));
    assert_eq!(sum.position(), None, "P + v isn't a definition to rewrite");
    // coordinates typed on a row stay draggable, as before
    let Item::Plot(typed) = &r[5].item else { unreachable!("a plot") };
    assert_eq!(typed.position(), Some([3.0, 4.0, 0.0]));
}

#[test]
fn plot_draws_any_value_in_its_default_style() {
    let doc = run(
        &Document::default(),
        &["f(x, y) = x*y", "g = grad(f)", "P = (1, 2)", "v = vector(1, 1)", "A = [[2, 0], [0, 1]]"],
    );
    assert_eq!(last_message(&doc, "plot g"), "Plotted g (arrows)");
    assert_eq!(last_message(&doc, "plot P + v"), "Plotted P + v (point)");
    assert_eq!(last_message(&doc, "plot A"), "Plotted A (grid)");
    assert_eq!(last_message(&doc, "plot f"), "Plotted z = f(x, y) (surface)");
}

#[test]
fn show_writes_a_field_operation_out() {
    let doc = run(&Document::default(), &["F(x, y, z) = (y, z, x)", "f(x, y) = x^2*y"]);
    assert_eq!(last_message(&doc, "show curl(F)"), "curl(F) = vector(-1, -1, -1)");
    assert_eq!(last_message(&doc, "show grad(f)"), "grad(f) = vector(2*x*y, x^2)");
}

#[test]
fn the_plus_menu_offers_a_default_once() {
    let doc = ["F(x, y) = (-y, x)", "x' = y, y' = -x"]
        .iter()
        .fold(Document::default(), |doc, text| insert_line(&doc, usize::MAX, 0, text).doc);
    let ids: Vec<ObjectId> = doc.entries().iter().map(|e| e.id).collect();
    // `plot` would draw the arrows again
    // `plot` would draw the arrows again; a field takes a system's lines (R3e), and its equilibria
    let field_ways =
        [Subplot::From, Subplot::Arrows, Subplot::Slopes, Subplot::Particles, Subplot::Equilibria];
    assert_eq!(subplot_choices(&doc, ids[0]), field_ways);
    assert!(!subplot_choices(&doc, ids[1]).contains(&Subplot::Plot));
}

#[test]
fn a_system_in_space_draws_its_arrows() {
    // the user's line, as typed: three equations in x, y, z, in any order
    let r =
        readings(&["y' = y-xy/z,x'=2z/x,z'=z-x^-1/2", "    arrows", "    arrows density 5", "    slopes"]);
    assert_eq!(kind(&r, 1), PlotKind::Arrows { normed: false });
    assert_eq!(kind(&r, 2), PlotKind::Arrows { normed: false });
    assert_eq!(error(&r, 3), "arrows draw a system of 2 or 3 variables, slopes one of 2; this has 3");
    // with time on the right there's no one field to draw
    let r = readings(&["x' = y, y' = z, z' = t", "    arrows"]);
    assert!(error(&r, 1).contains("uses t"), "{}", error(&r, 1));
}

/// The plane's curl is a scalar, and `show` writes it as it does `div`'s.
#[test]
fn show_writes_the_plane_curl_as_a_number() {
    let doc = run(&Document::default(), &["F(x, y) = (-y, x^2)", "f(x, y) = x*y"]);
    assert_eq!(last_message(&doc, "show curl(F)"), "curl(F) = 2*x + 1");
    assert_eq!(last_message(&doc, "show div(F)"), "div(F) = 0");
    // an operand it can't be taken of is still said
    assert!(last_message(&doc, "show curl(f)").starts_with("curl needs"));
}
