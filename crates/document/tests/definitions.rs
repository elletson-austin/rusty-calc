//! Definitions in the document (Python roadmap Step 4c): typing them, plots that use them,
//! changing and removing them, and refusing changes that would break something.

use document::actions::{self, RESERVED_NAMES};
use document::commands::{self, HELP};
use document::{Document, Level, Outcome, Plot, Session};
use mathcore::Number;

fn run(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let outcome = commands::run(&doc, line);
        let errors = errors(&outcome);
        assert!(errors.is_empty(), "{line}: {errors:?}");
        outcome.doc
    })
}

fn errors<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.clone()).collect()
}

fn texts<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().map(|m| m.text.clone()).collect()
}

/// The only plot's value at `args`.
fn value(doc: &Document, args: &[f64]) -> f64 {
    let plots: Vec<&Plot> = doc.plots().map(|(_, p)| p).collect();
    let [plot] = plots[..] else { panic!("one plot, not {}", plots.len()) };
    plot.equation().expect("an equation plot").eval(args)
}

/// Run `line` and expect it to be refused, leaving the document as it was.
fn refused(doc: &Document, line: &str) -> String {
    let outcome = commands::run(doc, line);
    assert_eq!(&outcome.doc, doc, "{line} changed the document");
    let errors = errors(&outcome);
    assert_eq!(errors.len(), 1, "{line}: {:?}", texts(&outcome));
    errors[0].clone()
}

#[test]
fn typing_a_definition_defines_it() {
    let outcome = commands::run(&Document::default(), "a = 2");
    assert_eq!(texts(&outcome), ["Defined a = 2"]);
    assert_eq!(outcome.doc.resolved().value("a"), Some(Number::int(2)));
    assert_eq!(outcome.doc.plots().count(), 0, "a definition draws nothing");
    let function = commands::run(&outcome.doc, "f(x)=x^2 + a");
    assert_eq!(texts(&function), ["Defined f(x) = x^2 + a"]);
}

#[test]
fn plots_use_definitions_and_follow_their_changes() {
    let doc = run(&["a = 2", "y = a*x"]);
    assert_eq!(value(&doc, &[3.0]), 6.0);
    let changed = commands::run(&doc, "a = 5");
    assert_eq!(texts(&changed), ["Changed a = 2 → a = 5"]);
    assert_eq!(value(&changed.doc, &[3.0]), 15.0);
    assert_eq!(changed.doc.plots().next().unwrap().1.text(), "y = a*x", "the text stays as typed");
}

#[test]
fn a_function_draws_only_when_plotted() {
    let doc = run(&["f(x) = x^2 + 1", "y = f(x)"]);
    assert_eq!(value(&doc, &[2.0]), 5.0);
}

/// A function's parameters can have any names: the call says which axis goes in for each.
/// `f(a, b) = a - b` plotted on different axes, and every plot follows a change to `f`.
#[test]
fn a_function_is_plotted_along_whatever_axes_the_call_gives() {
    use mathcore::Axis::{X, Y, Z};
    // each evaluated at (5, 2): its first input is 5, its second 2
    let at = [5.0, 2.0];
    let cases: [(&str, mathcore::Axis, [mathcore::Axis; 2], f64); 4] = [
        ("z = f(x, y)", Z, [X, Y], 3.0),  // a = x, b = y
        ("z = f(y, x)", Z, [X, Y], -3.0), // a = y, b = x
        ("y = f(x, z)", Y, [X, Z], 3.0),  // a = x, b = z
        ("x = f(z, y)", X, [Y, Z], -3.0), // a = z, b = y (inputs in y, z order)
    ];
    for (line, output, inputs, expected) in cases {
        let doc = run(&["f(a, b) = a - b", line]);
        let plots: Vec<&Plot> = doc.plots().map(|(_, p)| p).collect();
        let eq = plots[0].equation().expect("an equation plot");
        assert_eq!((eq.output, eq.inputs.as_slice()), (output, inputs.as_slice()), "{line}");
        assert_eq!(eq.eval(&at), expected, "{line}");
        // change f: the plot follows (a + b is the same either way round)
        let changed = run(&["f(a, b) = a - b", line, "f(a, b) = a + b"]);
        assert_eq!(value(&changed, &at), 7.0, "{line} after changing f");
    }
}

/// A call's arguments don't have to be bare axes: a constant, a number or more math works,
/// and the plot's shape comes from the axes left in it. Everything it uses is followed.
#[test]
fn a_function_called_with_constants_and_numbers_plots_by_the_axes_left() {
    use mathcore::Axis::{X, Y, Z};
    // b is a constant, so z = f(x, b)*y has inputs x and y: a surface
    let doc = run(&["f(a, c) = a - c", "b = 1", "z = f(x, b)*y"]);
    let plots: Vec<&Plot> = doc.plots().map(|(_, p)| p).collect();
    assert_eq!(plots[0].kind(), document::PlotKind::Surface { colormap: false });
    let eq = plots[0].equation().unwrap();
    assert_eq!((eq.output, eq.inputs.as_slice()), (Z, [X, Y].as_slice()));
    assert_eq!(value(&doc, &[5.0, 2.0]), (5.0 - 1.0) * 2.0);
    // the surface follows b's slider and f's text
    let slid = run(&["f(a, c) = a - c", "b = 1", "z = f(x, b)*y", "b = 3"]);
    assert_eq!(value(&slid, &[5.0, 2.0]), (5.0 - 3.0) * 2.0);
    let changed = run(&["f(a, c) = a - c", "b = 1", "z = f(x, b)*y", "f(a, c) = a + c"]);
    assert_eq!(value(&changed, &[5.0, 2.0]), (5.0 + 1.0) * 2.0);

    // a number for one argument: a curve (render's meshes test draws it in the xy view)
    let doc = run(&["f(a, c) = a - c", "y = f(x, 2)", "view xy"]);
    let plots: Vec<&Plot> = doc.plots().map(|(_, p)| p).collect();
    assert_eq!(plots[0].kind(), document::PlotKind::Curve);
    let eq = plots[0].equation().unwrap();
    assert_eq!((eq.output, eq.inputs.as_slice()), (Y, [X].as_slice()));
    assert_eq!(value(&doc, &[5.0]), 3.0);
}

#[test]
fn show_works_through_definitions() {
    // Python roadmap Step 4's done-when check
    let doc = run(&["f(x, y) = x^2*y"]);
    let outcome = actions::show(&doc, "diff(f(x, y), x)");
    assert_eq!(texts(&outcome), ["diff(f(x, y), x) = 2*x*y"]);
    let doc = run(&["a = 3"]);
    assert_eq!(texts(&actions::show(&doc, "a^2")), ["a^2 = 9"]);
}

#[test]
fn redefining_with_the_same_text_changes_nothing() {
    let doc = run(&["a = 2"]);
    let outcome = commands::run(&doc, "a = 2");
    assert_eq!(outcome.doc, doc);
    assert!(outcome.messages.is_empty());
}

#[test]
fn removing_a_definition_something_uses_is_refused_naming_the_users() {
    let doc = run(&["a = 2", "y = a*x", "contour z = a*x*y"]);
    assert_eq!(refused(&doc, "remove a"), "Can't remove a: used by y = a*x, contour z = a*x*y");
    let doc = run(&["a = 2", "b = 3*a", "c = a + 1"]);
    assert_eq!(refused(&doc, "remove a"), "Can't remove a: used by b, c");
}

#[test]
fn removing_an_unused_definition() {
    let doc = run(&["a = 2", "b = 3"]);
    let outcome = commands::run(&doc, "remove a");
    assert_eq!(texts(&outcome), ["Removed a = 2"]);
    assert!(outcome.doc.definition_named("a").is_none());
    assert!(outcome.doc.definition_named("b").is_some());
}

#[test]
fn a_change_that_would_break_a_plot_is_refused() {
    // a contour needs 2 inputs: f(x) = 1 would leave contour z = f(x)*y with one
    let doc = run(&["f(x) = x", "contour z = f(x)*y"]);
    let message = refused(&doc, "f(x) = 1");
    assert!(message.starts_with("Can't change f: contour z = f(x)*y would stop working ("), "{message}");
    // a renamed function no longer exists for the plot
    let doc = run(&["g(x) = x^2", "y = g(x)"]);
    let (id, _) = doc.definition_named("g").unwrap();
    let outcome = actions::edit_definition(&doc, id, "h(x) = x^2");
    assert_eq!(outcome.doc, doc);
    assert!(errors(&outcome)[0].starts_with("Can't change g: y = g(x) would stop working"));
}

#[test]
fn cycles_and_bad_bodies_are_refused() {
    let doc = run(&["a = 1", "b = 2*a"]);
    assert_eq!(refused(&doc, "a = b + 1"), "Can't change a: Circular definition: a → b → a");
    assert!(
        refused(&doc, "c = x + 1").starts_with("Can't define c: In c: a constant can't use variables (x)")
    );
    assert!(
        refused(&doc, "c = q + 1").starts_with("Can't define c: In c: a constant can't use variables (q)")
    );
}

#[test]
fn names_commands_use_cant_be_defined() {
    for name in ["every", "color", "auto", "slider", "lorenz", "contour"] {
        let outcome = actions::define(&Document::default(), &format!("{name} = 2"));
        assert_eq!(errors(&outcome), [format!("'{name}' is a command word, so it can't be defined.")]);
    }
    assert!(errors(&actions::define(&Document::default(), "x = 2"))[0].contains("is a variable"));
    assert!(errors(&actions::define(&Document::default(), "sin = 2"))[0].contains("built-in"));
}

#[test]
fn every_command_in_help_is_a_reserved_name() {
    // each help line starts with its command word; it must never be a definition's name
    let commands: Vec<&str> = HELP
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.trim_start().split(|c: char| !c.is_ascii_alphabetic()).next())
        // "<equation> ..." starts with no word; "a = 2, f(x) = ..." is the definition example
        .filter(|word| !word.is_empty() && *word != "a")
        .collect();
    assert!(commands.len() > 10, "{commands:?}");
    for word in commands {
        assert!(RESERVED_NAMES.contains(&word), "'{word}' is a command but could be defined");
    }
    for kind in document::PlotKind::NAMES {
        assert!(RESERVED_NAMES.contains(&kind), "'{kind}' is a kind of plot but could be defined");
    }
}

#[test]
fn renaming_onto_another_definition_is_refused() {
    let doc = run(&["a = 1", "b = 2"]);
    let (id, _) = doc.definition_named("b").unwrap();
    let outcome = actions::edit_definition(&doc, id, "a = 2");
    assert_eq!(errors(&outcome), ["a is already defined."]);
}

#[test]
fn clear_and_new_remove_definitions() {
    let doc = run(&["a = 2", "y = a*x"]);
    let cleared = commands::run(&doc, "clear").doc;
    assert!(cleared.definitions().is_empty());
    assert!(cleared.resolved().is_empty());
    // plots typed after a clear can't use the old definitions
    assert!(!errors(&commands::run(&cleared, "y = a*x")).is_empty());
}

#[test]
fn ids_are_shared_with_objects_and_never_reused() {
    let doc = run(&["a = 2", "y = x", "b = 3"]);
    let mut ids: Vec<_> = doc.definitions().iter().map(|e| e.id).collect();
    ids.extend(doc.plots().map(|(id, _)| id));
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
}

#[test]
fn undo_restores_a_definition_and_the_plots_that_use_it() {
    let mut session = Session::default();
    for line in ["a = 2", "y = a*x", "a = 7"] {
        session.run_command(line);
    }
    assert_eq!(value(session.doc(), &[1.0]), 7.0);
    session.run_command("undo");
    assert_eq!(value(session.doc(), &[1.0]), 2.0);
    assert_eq!(session.doc().resolved().value("a"), Some(Number::int(2)));
}

#[test]
fn removing_a_plot_by_text_still_works_when_names_are_defined() {
    let doc = run(&["a = 2", "y = a*x"]);
    let outcome = commands::run(&doc, "remove y = a*x");
    assert_eq!(outcome.doc.plots().count(), 0, "{:?}", texts(&outcome));
}

// ---- sliders (Python roadmap Step 4d) ----

fn slider_of(doc: &Document, name: &str) -> Option<document::Slider> {
    let (id, _) = doc.definition_named(name)?;
    doc.definitions().iter().find(|e| e.id == id)?.slider()
}

#[test]
fn a_constant_set_to_a_number_has_a_default_slider() {
    let doc = run(&["a = 2", "b = 25", "k = 2*pi", "f(x) = x"]);
    let a = slider_of(&doc, "a").unwrap();
    assert_eq!((a.lo(), a.hi(), a.step()), (-10.0, 10.0, 0.2));
    let b = slider_of(&doc, "b").unwrap();
    assert_eq!((b.lo(), b.hi()), (-10.0, 25.0), "widened to include the value");
    assert_eq!(slider_of(&doc, "k"), None, "an expression has no slider");
    assert_eq!(slider_of(&doc, "f"), None, "a function has no slider");
}

#[test]
fn the_slider_command_sets_the_range() {
    let doc = run(&["a = 2"]);
    let outcome = commands::run(&doc, "slider a 0 5 step 0.1");
    assert_eq!(texts(&outcome), ["Slider a: 0 to 5, step 0.1"]);
    let a = slider_of(&outcome.doc, "a").unwrap();
    assert_eq!((a.lo(), a.hi(), a.step()), (0.0, 5.0, 0.1));
    let a = slider_of(&commands::run(&doc, "slider a 0 5").doc, "a").unwrap();
    assert_eq!(a.step(), 0.05, "100 steps by default");
}

#[test]
fn bad_slider_commands_are_refused() {
    let doc = run(&["a = 2", "k = 2*pi"]);
    assert_eq!(refused(&doc, "slider b 0 1"), "Nothing is named b. Define it first: b = 1");
    assert!(refused(&doc, "slider k 0 1").starts_with("Only a constant set to a number has a slider"));
    assert_eq!(refused(&doc, "slider a 5 0"), "The minimum must be less than the maximum.");
    assert!(refused(&doc, "slider a 0 1 step 2").starts_with("The step must be"));
    assert!(refused(&doc, "slider a 0 1 step 0").starts_with("The step must be"));
    assert!(refused(&doc, "slider a 0 inf").starts_with("A slider's range must be finite"));
}

#[test]
fn sliding_sets_the_constant_and_moves_the_plots() {
    // Python roadmap Step 4's done-when check (the document half; the drag is in the app tests)
    let doc = run(&["a = 2", "y = a*x"]);
    let (id, _) = doc.definition_named("a").unwrap();
    let outcome = actions::slide(&doc, id, 0.1 + 0.2);
    assert_eq!(texts(&outcome), ["a = 0.3"], "tidied: not 0.30000000000000004");
    assert_eq!(outcome.doc.definition(id).unwrap().to_string(), "a = 0.3");
    assert_eq!(value(&outcome.doc, &[10.0]), 3.0);
    assert!(!errors(&actions::slide(&doc, id, f64::NAN)).is_empty());
    let unchanged = actions::slide(&doc, id, 2.0);
    assert!(unchanged.messages.is_empty() && unchanged.doc == doc);
}

#[test]
fn a_slider_range_stays_while_the_constant_is_a_number() {
    let doc = run(&["a = 2", "slider a 0 5"]);
    let renumbered = commands::run(&doc, "a = 3").doc;
    assert_eq!(slider_of(&renumbered, "a").unwrap().hi(), 5.0);
    // an expression has no slider; back to a number, it starts from the default again
    let expression = commands::run(&renumbered, "a = 2*pi").doc;
    assert_eq!(slider_of(&expression, "a"), None);
    let back = commands::run(&expression, "a = 1").doc;
    assert_eq!(slider_of(&back, "a").unwrap().hi(), 10.0);
}

/// A formula row and a `solve` row count as lines that work, like plots: a change that
/// would break one is refused, naming it.
#[test]
fn a_change_that_would_break_a_formula_row_or_a_solve_is_refused() {
    use document::reading::{Item, Line};
    let doc = run(&["f(x) = x"]);
    for row in ["z = f(x)*y", "solve(f(x) = 1, x)"] {
        let (with_row, id) = doc.push_line(Line::new(0, row, document::rgb(0, 0, 0)));
        let item = &with_row.reading_of(id).unwrap().item;
        assert!(matches!(item, Item::Function(_) | Item::Solve { .. }), "{row}: {item:?}");
        let message = refused(&with_row, "f(x, y) = x");
        assert!(message.starts_with(&format!("Can't change f: {row} would stop working")), "{message}");
    }
}

/// A slider goes as far as a range may reach, ±1e30, and no further.
#[test]
fn a_slider_stops_at_the_farthest_coordinate() {
    let doc = run(&["a = 2"]);
    let (id, _) = doc.definition_named("a").unwrap();
    let reach = "a must be a number within ±1e+30.";
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 2e30, -2e30] {
        assert_eq!(errors(&actions::slide(&doc, id, value)), [reach], "{value}");
    }
    assert_eq!(texts(&actions::slide(&doc, id, 1e30)), ["a = 1e30"]);
    assert_eq!(texts(&actions::slide(&doc, id, -1e30)), ["a = -1e30"]);
}

/// Setting a slider to the range another constant's slider has still sets it.
#[test]
fn a_slider_range_is_set_whatever_the_other_sliders_are() {
    let doc = run(&["a = 2", "b = 2", "slider b 0 5"]);
    let outcome = commands::run(&doc, "slider a 0 5");
    assert_eq!(texts(&outcome), ["Slider a: 0 to 5, step 0.05"]);
    // the same range again: nothing to do
    let again = commands::run(&outcome.doc, "slider a 0 5");
    assert!(again.messages.is_empty() && again.doc == outcome.doc);
}
