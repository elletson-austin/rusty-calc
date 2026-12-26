//! Complex constants in the document (docs/design/complex.md, 8c and 8f): their rows, their
//! two sliders, and `show`.

use document::actions::{self, SliderPart};
use document::commands::run_command;
use document::display::type_caption;
use document::reading::Item;
use document::{Document, load_script, to_script};

/// The document after `commands`, typed one by one.
fn build(commands: &[&str]) -> Document {
    commands.iter().fold(Document::default(), |doc, command| run(&doc, command).0)
}

/// `command` run on `doc`: the new document and the messages.
fn run(doc: &Document, command: &str) -> (Document, String) {
    let command = document::commands::parse(command).unwrap_or_else(|e| panic!("{command}: {e:?}"));
    let outcome = run_command(doc, command);
    let messages: Vec<String> = outcome.messages.iter().map(|m| m.text.clone()).collect();
    (outcome.doc, messages.join("\n"))
}

/// The constant `name`'s line, and the message of the line that isn't working, if one isn't.
fn line(doc: &Document, name: &str) -> String {
    doc.definition_named(name).unwrap().1.to_string()
}

fn errors(doc: &Document) -> Vec<String> {
    doc.entries()
        .iter()
        .filter_map(|e| match &doc.reading_of(e.id)?.item {
            Item::Error(message) => Some(format!("{}: {message}", e.line.text)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_complex_constant_has_a_type_and_two_sliders() {
    let doc = build(&["c = -0.8 + 0.156i"]);
    let entry = &doc.definitions()[0];
    assert_eq!(type_caption(&doc, entry.id).unwrap(), "c ∈ ℂ");
    assert!(entry.slider().is_none());
    let [(re, a), (im, b)] = entry.complex_slider().unwrap();
    assert_eq!((a, b), (-0.8, 0.156));
    assert_eq!([re.lo(), re.hi(), im.lo(), im.hi()], [-10.0, 10.0, -10.0, 10.0]);
    // a real one has one
    let real = build(&["c = 2"]);
    assert!(real.definitions()[0].slider().is_some() && real.definitions()[0].complex_slider().is_none());
    // and a worked-out one none
    let worked = build(&["c = e^(i*pi/3)"]);
    assert!(worked.definitions()[0].complex_slider().is_none());
}

#[test]
fn a_slider_changes_its_own_part() {
    let doc = build(&["c = -0.8 + 0.156i"]);
    let id = doc.definitions()[0].id;
    let im = actions::slide_part(&doc, id, SliderPart::Im, -0.1 - 0.2).doc;
    assert_eq!(line(&im, "c"), "c = -0.8 - 0.3i");
    let re = actions::slide_part(&im, id, SliderPart::Re, 1.5).doc;
    assert_eq!(line(&re, "c"), "c = 1.5 - 0.3i");
    // through 0 it keeps both sliders, and is real there
    let zero = actions::slide_part(&re, id, SliderPart::Im, 0.0).doc;
    assert_eq!(line(&zero, "c"), "c = 1.5 + 0i");
    assert!(zero.definitions()[0].complex_slider().is_some());
    assert_eq!(type_caption(&zero, id).unwrap(), "c ∈ ℝ");
    // the untouched part keeps every digit
    let fine = build(&["c = 0.1234567890123456789 + 1i"]);
    let id = fine.definitions()[0].id;
    let moved = actions::slide_part(&fine, id, SliderPart::Im, 2.0).doc;
    assert_eq!(line(&moved, "c"), "c = 0.1234567890123456789 + 2i");
}

#[test]
fn only_the_line_that_needs_a_real_number_says_so() {
    let doc = build(&["c = 1 + 0i", "plot y = c*x", "plot y = |3 + 4i|*x", "d = c + 1"]);
    assert_eq!(errors(&doc), Vec::<String>::new());
    // making c complex under a plot is allowed, by a slider or by typing
    let id = doc.definitions()[0].id;
    let slid = actions::slide_part(&doc, id, SliderPart::Im, 1.0).doc;
    assert_eq!(line(&slid, "c"), "c = 1 + 1i");
    let [error] = &errors(&slid)[..] else { panic!("one line: {:?}", errors(&slid)) };
    assert!(error.contains("y = c*x: ") && error.contains("needs a real number"), "{error}");
    let (typed, _) = run(&build(&["c = 2", "plot y = c*x"]), "c = 2i");
    assert_eq!(line(&typed, "c"), "c = 2i");
    assert_eq!(errors(&typed).len(), 1);
    // and editing it back to a real number makes it one slider again
    let (real, _) = run(&typed, "c = 3");
    assert!(real.definitions()[0].slider().is_some() && errors(&real).is_empty());
}

#[test]
fn a_slider_command_fits_the_constant() {
    let doc = build(&["c = -0.8 + 0.156i", "a = 1"]);
    let (set, message) = run(&doc, "slider c -2 2 -1 1");
    assert_eq!(message, "Slider c: Re -2 to 2, step 0.04; Im -1 to 1, step 0.02");
    let [(re, _), (im, _)] = set.definitions()[0].complex_slider().unwrap();
    assert_eq!([re.lo(), re.hi(), im.lo(), im.hi()], [-2.0, 2.0, -1.0, 1.0]);
    let (stepped, _) = run(&doc, "slider c -2 2 -1 1 step 0.5 0.25");
    let [(re, _), (im, _)] = stepped.definitions()[0].complex_slider().unwrap();
    assert_eq!([re.step(), im.step()], [0.5, 0.25]);
    let refused = |command: &str| run(&doc, command).1;
    assert!(refused("slider c 0 1").contains("c is complex"), "{}", refused("slider c 0 1"));
    assert!(refused("slider a 0 1 0 1").contains("a is real"));
    assert!(refused("slider c 1 0 0 1").contains("less than"));
    // a range goes with its kind: rewritten as a real number, c has a fresh slider
    let (real, _) = run(&set, "c = 1");
    assert_eq!(real.definitions()[0].slider().unwrap().lo(), -10.0);
    // saved and opened
    let text = to_script(&set);
    assert!(text.contains("slider c -2 2 -1 1 step 0.04 0.02\n"), "{text}");
    assert!(load_script(&Document::default(), &text).doc.same_content(&set));
}

#[test]
fn show_answers_in_complex_numbers() {
    let doc = build(&["c = -0.8 + 0.156i"]);
    let show = |text: &str| actions::show(&doc, text).value.unwrap_or_else(|| panic!("show {text}"));
    assert_eq!(show("(1 + i)^2"), "2*i");
    assert_eq!(show("e^(i*pi)"), "-1");
    assert_eq!(show("e^(i*pi/2)"), "i");
    assert_eq!(show("|3 + 4i|"), "5");
    assert_eq!(show("c^2"), "0.615664 - 156*i/625");
    assert_eq!(show("e^(i)"), "0.5403023059 + 0.8414709848*i");
    assert_eq!(show("-sqrt(-1 + 0i)"), "-i");
    assert_eq!(show("abs(c)"), "0.8150680953");
    assert_eq!(show("floor(i)"), "nan");
    // a division by zero isn't rounded away
    assert_eq!(show("1/(c - c)"), "inf");
    assert_eq!(show("sqrt(2)"), "1.414213562");
}
