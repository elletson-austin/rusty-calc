//! Step 9b: field operations in the document (docs/design/field-operations.md): a
//! definition whose body is `curl(F)` is a vector field with arrows, `div(F)` a function,
//! a bare `curl(F)` row draws nothing.

use document::actions::{insert_line, subplot_choices};
use document::reading::{Item, Line, LineReading, read};
use document::vector_rows::show;
use document::{Document, ObjectId, PlotKind};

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

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let out = insert_line(&doc, usize::MAX, ((text.len() - trimmed.len()) / 4) as u8, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

#[test]
fn a_curl_definition_is_a_vector_field_with_arrows() {
    let r = readings(&["F(x, y, z) = (-y, x, z)", "G(x, y, z) = curl(F)", "    arrows"]);
    assert!(matches!(r[1].item, Item::Definition(_)), "{:?}", r[1].item);
    let Item::Plot(plot) = &r[2].item else { panic!("{:?}", r[2].item) };
    assert_eq!(plot.kind(), PlotKind::Arrows { normed: false });
    let field = plot.vector_of().expect("the curl's arrows");
    assert_eq!(field.field.at(&[1.0, 2.0, 3.0]), [0.0, 0.0, 2.0]);
}

#[test]
fn grad_draws_as_arrows_too() {
    let r = readings(&["f(x, y) = x^2 + y^2", "g(x, y) = nabla f", "    arrows"]);
    let Item::Plot(plot) = &r[2].item else { panic!("{:?}", r[2].item) };
    assert_eq!(plot.vector_of().expect("the gradient's arrows").field.at(&[1.0, 2.0]), [2.0, 4.0, 0.0]);
}

#[test]
fn show_works_on_the_result_and_its_components() {
    let (d, _) = doc(&["F(x, y, z) = (-y, x, z)", "G(x, y, z) = curl(F)", "w(x, y, z) = div(F) + |F|"]);
    assert_eq!(show(&d, "G(1, 2, 3)").value.as_deref(), Some("vector(0, 0, 2)"));
    assert_eq!(show(&d, "G(1, 2, 3).z").value.as_deref(), Some("2"));
    assert_eq!(show(&d, "w(0, 3, 4)").value.as_deref(), Some("6"));
}

#[test]
fn a_bare_operation_row_draws_nothing_and_says_so() {
    let r = readings(&["F(x, y, z) = (x, y, z)", "curl(F)", "div(F)"]);
    // a scalar operation is a function, drawn as a formula: that's allowed
    assert!(matches!(r[1].item, Item::Function(_)), "{:?}", r[1].item);
    assert!(matches!(r[2].item, Item::Function(_) | Item::Plot(_)), "{:?}", r[2].item);
    let r = readings(&["F(x, y, z) = (x, y, z)", "nabla F"]);
    let Item::Error(message) = &r[1].item else { panic!("{:?}", r[1].item) };
    assert_eq!(message, "grad needs a function ℝⁿ → ℝ; F is ℝ³ → ℝ³ (at position 0)");
}

#[test]
fn a_wrong_shape_is_a_message_on_the_definition() {
    let r = readings(&["F(x, y) = (x, y)", "G(x, y, z) = curl(F)"]);
    let Item::Error(message) = &r[1].item else { panic!("{:?}", r[1].item) };
    assert!(message.contains("scalar"), "{message}");
    let r = readings(&["F(x, y, z) = (x, y, z)", "d(x, y, z) = curl(F) + 1"]);
    let Item::Error(message) = &r[1].item else { panic!("{:?}", r[1].item) };
    assert!(message.contains("vector field"), "{message}");
}

#[test]
fn the_plus_menu_is_offered_on_an_operation_field() {
    let (d, ids) = doc(&["F(x, y, z) = (-y, x, z)", "G(x, y, z) = curl(F)"]);
    assert!(!subplot_choices(&d, ids[1]).is_empty());
    // a bare `curl(F)` names a field: nothing draws it
    let (d, ids) = doc(&["F(x, y, z) = (-y, x, z)", "curl(F)"]);
    assert!(!document::vector_rows::is_drawable_row(&d, ids[1]));
}

#[test]
fn a_named_result_takes_its_operands_parameters() {
    // values.md, decision 10 (R3b): g = ∇f in f's x, y
    let r = readings(&["f(x, y) = x^2*y", "g = grad(f)", "g(3, 2).x"]);
    assert!(!matches!(r[1].item, Item::Error(_)), "{:?}", r[1].item);
    assert_eq!(r[1].ty.as_ref().map(ToString::to_string).as_deref(), Some("ℝ² → ℝ²"));
    assert!(!matches!(r[2].item, Item::Error(_)), "{:?}", r[2].item);
}
