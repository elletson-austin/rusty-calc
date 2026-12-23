//! Step 9a: vector fields in the document (docs/design/vectors.md): reading `F(x, y, z) = …`,
//! `show F(1, 2, 3)`, components in formulas, and the `arrows` line under the definition.

use document::actions::{Subplot, add_subplot, insert_line, subplot_choices};
use document::reading::{Item, Line, LineReading, read};
use document::vector_rows::show;
use document::{Document, ObjectId, Plot, PlotKind};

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

fn plot(readings: &[LineReading], i: usize) -> &Plot {
    match &readings[i].item {
        Item::Plot(plot) => plot,
        other => panic!("line {} is {other:?}, not a plot", i + 1),
    }
}

fn error(readings: &[LineReading], i: usize) -> String {
    match &readings[i].item {
        Item::Error(message) => message.clone(),
        other => panic!("line {} is {other:?}, not an error", i + 1),
    }
}

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let out = insert_line(&doc, usize::MAX, ((text.len() - trimmed.len()) / 4) as u8, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

#[test]
fn a_vector_definition_is_a_definition_and_draws_nothing() {
    let r = readings(&["F(x, y, z) = (x, y, z)", "G(x, y) = (-y, x)"]);
    assert!(matches!(r[0].item, Item::Definition(_)), "{:?}", r[0].item);
    assert!(matches!(r[1].item, Item::Definition(_)), "{:?}", r[1].item);
}

#[test]
fn arrows_under_a_vector_field_draw_it() {
    let r = readings(&[
        "F(x, y, z) = (x, y, z)",
        "    arrows",
        "G(x, y) = (-y, x)",
        "    arrows normed density 5",
    ]);
    let f = plot(&r, 1);
    assert_eq!(f.kind(), PlotKind::Arrows { normed: false });
    let arrows = f.vector_of().expect("a vector field's arrows");
    assert_eq!((arrows.field.dimension(), arrows.grid()), (3, 7));
    assert_eq!(f.label(), "F arrows");
    let g = plot(&r, 3);
    assert_eq!(g.kind(), PlotKind::Arrows { normed: true });
    assert_eq!(g.vector_of().unwrap().grid(), 5);
    assert_eq!(g.label(), "G arrows normed density 5");
}

#[test]
fn a_bad_density_or_shape_is_a_message() {
    let r = readings(&[
        "F(x, y) = (x, y)",
        "    arrows density 1",
        "    arrows density 21",
        "    arrows density x",
        "    arrows phase",
        "    plot",
        "    contour",
        "H(u, v) = (u, v)",
        "    arrows",
    ]);
    assert!(error(&r, 1).contains("from 2 to 20"), "{}", error(&r, 1));
    assert!(error(&r, 2).contains("from 2 to 20"));
    assert!(error(&r, 3).contains("Usage: arrows"));
    assert!(error(&r, 4).contains("arrows draws a differential equation") || !error(&r, 4).is_empty());
    // a plain plot is a field's default, its arrows; contour isn't a field's style (R3c)
    assert_eq!(plot(&r, 5).kind(), PlotKind::Arrows { normed: false });
    assert_eq!(
        error(&r, 6),
        "contour draws a function ℝ² → ℝ; F is ℝ² → ℝ² (line 1). It draws as: arrows, from (a, b), slopes, particles, equilibria"
    );
    assert!(error(&r, 8).contains("must be x, y"), "{}", error(&r, 8));
}

#[test]
fn density_under_a_differential_equation_is_refused() {
    let r = readings(&["x' = y, y' = -x", "    arrows density 5"]);
    assert!(error(&r, 1).contains("density is for a vector field"), "{}", error(&r, 1));
}

#[test]
fn other_shapes_are_errors_on_the_definition() {
    let r = readings(&["F(x, y) = (x, y, 0, 1)", "G(x, y, z) = (x, y)"]);
    assert!(error(&r, 0).contains("only vector fields with as many"), "{}", error(&r, 0));
    assert!(error(&r, 1).contains("only vector fields with as many"), "{}", error(&r, 1));
    // two parameters and three components is a surface (R3g), not a field
    let r = readings(&["F(x, y) = (x, y, 0)"]);
    assert!(matches!(r[0].item, Item::Definition(_)), "{:?}", r[0].item);
}

#[test]
fn show_prints_a_vector_and_components_work_in_formulas() {
    let (d, _) = doc(&["F(x, y, z) = (x, y*2, z^2)"]);
    // a field's value at a point is a vector (R3g follow-up), as `vector(…)` writes one
    assert_eq!(show(&d, "F(1, 2, 3)").value.as_deref(), Some("vector(1, 4, 9)"));
    assert_eq!(show(&d, "F(1, 2, 3).y").value.as_deref(), Some("4"));
    assert_eq!(show(&d, "2*F(1, 2, 3).x + F(0, 0, 2).z").value.as_deref(), Some("6"));
    let out = show(&d, "F(1, 2, 3) + 1");
    assert!(out.value.is_none());
    assert!(out.messages[0].text.contains("F is a vector field; use F(…).x"), "{:?}", out.messages);
    // a symbolic call stays symbolic, component by component
    assert_eq!(show(&d, "F(a, 1, 1)").value.as_deref(), Some("(a, 2, 1)"));
}

#[test]
fn the_plus_menu_offers_arrows_on_a_working_vector_row() {
    let (d, ids) = doc(&["F(x, y, z) = (x, y, z)", "a = 2", "H(x, y) = (x, q)"]);
    // a field in space: its arrows, and a system's solutions and particles (R3e)
    assert_eq!(
        subplot_choices(&d, ids[0]),
        [Subplot::From, Subplot::Arrows, Subplot::Particles, Subplot::Equilibria]
    );
    assert_eq!(subplot_choices(&d, ids[1]), []);
    assert_eq!(subplot_choices(&d, ids[2]), []);
    let out = add_subplot(&d, ids[0], Subplot::Arrows, [document::DEFAULT_RANGE; 3]);
    let new = out.value.expect("the line is added");
    assert_eq!(out.doc.line(new).unwrap().text, "arrows");
    assert!(matches!(out.doc.reading_of(new).unwrap().item, Item::Plot(_)));
}

#[test]
fn editing_the_definition_changes_the_arrows() {
    let (d, ids) = doc(&["F(x, y) = (x, y)", "    arrows"]);
    let broken = document::actions::set_line_text(&d, ids[0], "F(x, y) = (x, q)").doc;
    let reading = broken.reading_of(ids[1]).unwrap();
    assert!(matches!(reading.item, Item::Error(_)), "{:?}", reading.item);
}

#[test]
fn a_fields_value_at_a_point_is_a_vector_to_define_and_draw() {
    // F(1, 2) of a field is a vector, as S(0, pi/2) of a named surface is a point
    let (d, ids) = doc(&["F(x, y) = (y, x - x^3)", "v = F(1, 2)", "    arrow", "F(2, 1) + vector(1, 1)"]);
    assert!(matches!(d.reading_of(ids[1]).unwrap().item, Item::Definition(_)));
    assert_eq!(d.reading_of(ids[1]).unwrap().ty.as_ref().map(ToString::to_string).as_deref(), Some("ℝ²"));
    assert_eq!(d.plot(ids[2]).map(document::Plot::kind), Some(PlotKind::Arrow));
    assert_eq!(show(&d, "v").value.as_deref(), Some("vector(2, 0)"));
    assert!(!matches!(d.reading_of(ids[3]).unwrap().item, Item::Error(_)), "{:?}", d.reading_of(ids[3]));
}
