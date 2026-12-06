//! Actions given the id of a plot that is gone, or of the wrong kind of plot, say so and
//! leave the document as it was (src/actions.rs).

use document::actions::{
    edit_plot, move_point, move_tangent_point, remove_plot, set_contour_interval, set_gradient_normed,
    set_hidden,
};
use document::commands;
use document::{Document, Level, ObjectId, Outcome};

fn run(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| commands::run(&doc, line).doc)
}

fn only_error<T>(outcome: &Outcome<T>) -> String {
    let errors: Vec<&str> =
        outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.as_str()).collect();
    assert_eq!(errors.len(), 1, "{:?}", outcome.messages);
    errors[0].to_string()
}

/// A document with a plot of each of a few kinds, and the id of a plot that was removed.
fn world() -> (Document, ObjectId) {
    let doc = run(&["plot z = x*y", "plot y = x^2"]);
    let gone = doc.plots().next().expect("a plot").0;
    let doc = remove_plot(&doc, gone).doc;
    (doc, gone)
}

#[test]
fn a_removed_plots_id_is_refused_by_every_action() {
    let (doc, gone) = world();
    let said = "That plot no longer exists.";
    let out = move_tangent_point(&doc, gone, &[1.0, 2.0]);
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
    let out = move_point(&doc, gone, [1.0, 2.0, 3.0]);
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
    let out = set_gradient_normed(&doc, gone, true);
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
    assert_eq!(out.value, None);
    let out = set_contour_interval(&doc, gone, Some(2.0));
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
    let out = edit_plot(&doc, gone, "y = x");
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
    let out = set_hidden(&doc, gone, true);
    assert_eq!((only_error(&out), &out.doc), (said.to_string(), &doc));
}

#[test]
fn an_action_for_one_kind_of_plot_refuses_another() {
    let doc = run(&["plot z = x*y", "plot y = x^2"]);
    let ids: Vec<ObjectId> = doc.plots().map(|(id, _)| id).collect();
    let surface = ids[0];
    let out = set_gradient_normed(&doc, surface, true);
    assert_eq!(only_error(&out), "z = x*y is a surface, not a gradient field.");
    assert_eq!(out.doc, doc);
    let out = set_contour_interval(&doc, surface, Some(2.0));
    assert_eq!(only_error(&out), "z = x*y is a surface, not a contour.");
    let out = move_tangent_point(&doc, surface, &[1.0, 2.0]);
    assert_eq!(only_error(&out), "z = x*y isn't a tangent.");
    assert_eq!(out.doc, doc);
}

#[test]
fn a_tangent_wants_as_many_coordinates_as_its_surface_has_inputs() {
    let doc = run(&["tangent z = x*y at (1, 2)"]);
    let (id, _) = doc.plots().next().expect("a plot");
    let out = move_tangent_point(&doc, id, &[1.0]);
    assert_eq!(only_error(&out), "tangent z = x*y at (1, 2) has 2 coordinate(s), not 1.");
    assert_eq!(out.doc, doc);
}
