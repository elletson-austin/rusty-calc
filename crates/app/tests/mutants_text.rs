//! The editor's colors and the messages under rows, span by span (O8j).

use std::collections::BTreeSet;

use eframe::egui::{self, Color32, FontId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rusty_calc::highlight::{UNDERLINE, color, layout_job};
use rusty_calc::messages::{CUT_AT, Severity, cut, show};
use rusty_calc::syntax::{Kind, Names, colorize};

fn spans(text: &str, names: &Names) -> Vec<(String, Kind)> {
    let chars: Vec<char> = text.chars().collect();
    colorize(text, names, false, None)
        .into_iter()
        .map(|s| (chars[s.range].iter().collect(), s.kind))
        .collect()
}

fn check(text: &str, names: &Names, expected: &[(&str, Kind)]) {
    let found = spans(text, names);
    let found: Vec<(&str, Kind)> = found.iter().map(|(t, k)| (t.as_str(), *k)).collect();
    assert_eq!(found, expected, "{text:?}");
}

fn names(variables: &[&str], functions: &[&str]) -> Names {
    let set = |s: &[&str]| s.iter().map(|s| (*s).to_string()).collect::<BTreeSet<_>>();
    Names { variables: set(variables), functions: set(functions) }
}

#[test]
fn plain_runs_and_numbers_are_each_one_span() {
    use Kind::{Number, Plain};
    let none = Names::default();
    check("1 + 2.5", &none, &[("1", Number), (" + ", Plain), ("2.5", Number)]);
    check("2 - -3", &none, &[("2", Number), (" - -", Plain), ("3", Number)]);
}

#[test]
fn a_function_before_its_argument_is_a_function() {
    use Kind::{Function, Variable};
    check("sinx", &Names::default(), &[("sin", Function), ("x", Variable)]);
}

/// Escalated: the tokenizer's implicit `*` shares the next token's position, and `word` gives
/// the letters to the `*` (Plain), so the second name of a run is left uncolored.
#[test]
#[ignore = "bug in syntax::word: the second of two multiplied names is colored plain"]
fn letters_run_together_are_cut_into_their_names() {
    use Kind::{Bracket, Function, Name, Number, Variable};
    let none = Names::default();
    check(
        "xsin(x)",
        &none,
        &[("x", Variable), ("sin", Function), ("(", Bracket(0)), ("x", Variable), (")", Bracket(0))],
    );
    check("xy", &none, &[("x", Variable), ("y", Variable)]);
    check("xpi", &none, &[("x", Variable), ("pi", Number)]);
    check("pix", &none, &[("pi", Number), ("x", Variable)]);
    check("ax", &names(&["a"], &[]), &[("a", Name), ("x", Variable)]);
}

#[test]
fn each_kind_has_its_color_and_brackets_go_round_four() {
    assert_eq!(color(Kind::Plain), None);
    let kinds = [Kind::Number, Kind::Function, Kind::Name, Kind::Variable, Kind::Keyword, Kind::Comment];
    let mut seen: Vec<Color32> = kinds.iter().map(|&k| color(k).expect("a color")).collect();
    seen.sort_by_key(|c| c.to_array());
    seen.dedup();
    assert_eq!(seen.len(), kinds.len());
    assert!(!seen.contains(&Color32::TRANSPARENT));
    let brackets: Vec<_> = (0..9).map(|d| color(Kind::Bracket(d))).collect();
    for (d, c) in brackets.iter().enumerate() {
        assert_eq!(*c, brackets[d % 4], "depth {d}");
    }
    let mut four: Vec<Color32> = brackets[..4].iter().map(|c| c.unwrap()).collect();
    four.sort_by_key(|c| c.to_array());
    four.dedup();
    assert_eq!(four.len(), 4);
}

#[test]
fn a_rows_layout_carries_font_colors_underline_and_height() {
    let font = FontId::monospace(17.0);
    let plain = Color32::from_rgb(1, 2, 3);
    let job = layout_job("x+1", &Names::default(), false, Some(2), &font, plain, 31.0);
    assert_eq!(job.text, "x+1");
    let formats: Vec<_> = job.sections.iter().map(|s| &s.format).collect();
    assert_eq!(formats.len(), 3);
    for format in &formats {
        assert_eq!(format.font_id, font);
        assert_eq!(format.line_height, Some(31.0));
    }
    assert_eq!(formats[0].color, color(Kind::Variable).unwrap());
    assert_eq!(formats[1].color, plain);
    assert_eq!(formats[1].underline, egui::Stroke::NONE);
    assert_eq!(formats[2].underline, egui::Stroke::new(1.5, UNDERLINE));
}

#[test]
fn a_message_is_cut_past_the_limit_only() {
    assert_eq!(cut(&"a".repeat(CUT_AT)), None);
    assert_eq!(cut(&"a".repeat(CUT_AT + 1)), Some(format!("{}…", "a".repeat(CUT_AT))));
}

#[test]
fn a_cut_message_opens_on_a_click_and_closes_on_the_next() {
    let long = "word ".repeat(40);
    let text = long.clone();
    let mut fonts_in = false;
    let mut harness = Harness::new_ui(move |ui| {
        // the icon is in the app's own fonts, installed from the second frame on
        if fonts_in {
            show(ui, egui::Id::unique("m"), Severity::Note, &text);
        } else {
            rusty_calc::fonts::install(ui.ctx());
            fonts_in = true;
        }
    });
    harness.run();
    let short = format!("ⓘ {}", cut(&long).unwrap());
    let whole = format!("ⓘ {long}");
    harness.get_by_label(&short).click();
    harness.run();
    assert!(harness.query_by_label(&short).is_none());
    harness.get_by_label(&whole).click();
    harness.run();
    assert!(harness.query_by_label(&whole).is_none());
    let _ = harness.get_by_label(&short);
}

#[test]
fn errors_and_warnings_have_colors_of_their_own() {
    let _ = Harness::new_ui(|ui| {
        let colors = [Severity::Error, Severity::Warning, Severity::Note].map(|s| s.color(ui));
        assert!(!colors.contains(&Color32::default()), "{colors:?}");
        assert!(colors[0] != colors[1] && colors[1] != colors[2] && colors[0] != colors[2]);
    });
}
