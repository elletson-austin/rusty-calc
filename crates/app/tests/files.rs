//! Saving and opening through the app: typed commands, Ctrl+S, the "Save changes?"
//! prompt, and the window title. Files go to Cargo's temporary folder for tests.

mod common;

use std::path::PathBuf;

use common::type_command;
use document::{Level, to_script};
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rusty_calc::CalcApp;
use rusty_calc::app::{CANCEL, DISCARD, Pending, SAVE, TITLE};

fn harness() -> Harness<'static, CalcApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(|ui, app: &mut CalcApp| app.show(ui), CalcApp::default())
}

/// A fresh path in the tests' temporary folder (removed if left from an earlier run).
#[allow(clippy::disallowed_methods)] // tests set up their own files
fn temp_file(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&path);
    path
}

#[allow(clippy::disallowed_methods)]
fn read(path: &PathBuf) -> String {
    std::fs::read_to_string(path).expect("the saved file")
}

#[allow(clippy::disallowed_methods)]
fn write(path: &PathBuf, text: &str) {
    std::fs::write(path, text).expect("writing a test file");
}

fn plot_texts(harness: &Harness<'static, CalcApp>) -> Vec<String> {
    harness.state().session.doc().plots().map(|(_, p)| p.text().to_string()).collect()
}

fn last_message(harness: &Harness<'static, CalcApp>) -> (Level, String) {
    let message = harness.state().session.log().last().expect("a message");
    (message.level, message.text.clone())
}

#[test]
fn save_new_and_open_round_trip() {
    let path = temp_file("round_trip.calc");
    let mut harness = harness();
    for line in ["z = x*y", "contour z = x*y every 2", "y = x color #ff8800", "view xz", "range x -3 4"] {
        type_command(&mut harness, line);
    }
    let script = to_script(harness.state().session.doc());
    type_command(&mut harness, &format!("save {}", path.display()));
    assert_eq!(read(&path), script);
    assert_eq!(last_message(&harness), (Level::Info, format!("Saved {}", path.display())));
    assert_eq!(harness.state().window_title(), format!("round_trip.calc — {TITLE}"));

    type_command(&mut harness, "new");
    assert!(plot_texts(&harness).is_empty());
    assert_eq!(harness.state().session.file(), None);

    type_command(&mut harness, &format!("open {}", path.display()));
    assert_eq!(to_script(harness.state().session.doc()), script);
    assert_eq!(harness.state().session.file(), Some(path.as_path()));
    assert!(!harness.state().session.has_unsaved_changes());
}

#[test]
fn save_adds_the_extension_and_then_saves_to_the_same_file() {
    let path = temp_file("no_extension.calc");
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, &format!("save {}", path.with_extension("").display()));
    assert!(read(&path).contains("plot x^2"));

    type_command(&mut harness, "x^3");
    assert_eq!(harness.state().window_title(), format!("*no_extension.calc — {TITLE}"));
    type_command(&mut harness, "save"); // no path: the current file
    assert!(read(&path).contains("plot x^3"));
    assert_eq!(harness.state().window_title(), format!("no_extension.calc — {TITLE}"));
}

#[test]
fn ctrl_s_saves_to_the_current_file() {
    let path = temp_file("ctrl_s.calc");
    let mut harness = harness();
    type_command(&mut harness, &format!("save {}", path.display()));
    type_command(&mut harness, "x^2"); // focus stays in the command bar: Ctrl+S still works
    harness.key_press_modifiers(Modifiers::COMMAND, Key::S);
    harness.run();
    assert!(read(&path).contains("plot x^2"));
    assert!(!harness.state().session.has_unsaved_changes());
}

#[test]
fn save_without_a_file_needs_a_path() {
    let mut harness = harness();
    type_command(&mut harness, "save");
    assert_eq!(last_message(&harness), (Level::Error, "Usage: save <path>".to_string()));
    type_command(&mut harness, "open");
    assert_eq!(last_message(&harness), (Level::Error, "Usage: open <path>".to_string()));
}

#[test]
fn title_marks_unsaved_changes() {
    let mut harness = harness();
    harness.run();
    assert_eq!(harness.state().window_title(), TITLE);
    type_command(&mut harness, "x^2");
    assert_eq!(harness.state().window_title(), format!("*untitled — {TITLE}"));
    harness.key_press(Key::Escape); // leave the command bar so Ctrl+Z undoes the plot
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(harness.state().window_title(), TITLE); // back to what's saved: nothing
}

#[test]
fn new_with_unsaved_changes_asks_first() {
    // Cancel keeps everything
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, "new");
    assert_eq!(harness.state().pending, Some(Pending::New));
    assert_eq!(plot_texts(&harness), ["x^2"]);
    harness.get_by_label(CANCEL).click();
    harness.run();
    assert_eq!(harness.state().pending, None);
    assert_eq!(plot_texts(&harness), ["x^2"]);

    // Don't Save goes ahead
    type_command(&mut harness, "new");
    harness.get_by_label(DISCARD).click();
    harness.run();
    assert!(plot_texts(&harness).is_empty());
    assert_eq!(harness.state().pending, None);
}

#[test]
fn save_in_the_prompt_saves_then_goes_ahead() {
    let path = temp_file("prompt_save.calc");
    let other = temp_file("prompt_other.calc");
    write(&other, "plot y = x\n");
    let mut harness = harness();
    type_command(&mut harness, &format!("save {}", path.display()));
    type_command(&mut harness, "x^2");
    type_command(&mut harness, &format!("open {}", other.display()));
    assert_eq!(harness.state().pending, Some(Pending::Open(other.clone())));
    harness.get_by_label(SAVE).click();
    harness.run();
    assert!(read(&path).contains("plot x^2")); // saved first
    assert_eq!(plot_texts(&harness), ["y = x"]); // then opened
    assert_eq!(harness.state().session.file(), Some(other.as_path()));
}

#[test]
fn opening_is_one_undo_step() {
    let path = temp_file("undo_open.calc");
    write(&path, "plot y = x\nplot x^2\n# ---- settings ----\nview xy\n");
    let mut harness = harness();
    type_command(&mut harness, "x^3");
    type_command(&mut harness, &format!("save {}", temp_file("undo_open_before.calc").display()));
    type_command(&mut harness, &format!("open {}", path.display()));
    assert_eq!(plot_texts(&harness), ["y = x", "x^2"]);
    type_command(&mut harness, "undo");
    assert_eq!(plot_texts(&harness), ["x^3"]);
}

#[test]
fn bad_lines_are_reported_after_opened() {
    let path = temp_file("bad_lines.calc");
    write(&path, "plot y = (\nplot x^2\n# ---- settings ----\nview nowhere\n");
    let mut harness = harness();
    type_command(&mut harness, &format!("open {}", path.display()));
    let log: Vec<String> = harness.state().session.log().iter().map(|m| m.text.clone()).collect();
    let opened = log.iter().position(|m| m.starts_with("Opened")).expect("an Opened message");
    assert_eq!(log[opened + 1], "line 4: Unknown view 'nowhere'. Use 3d, xy, xz, or yz.", "{log:?}");
    assert_eq!(log[opened + 2], "1 line has an error: 1.", "{log:?}");
    assert_eq!(plot_texts(&harness), ["x^2"], "the bad line is kept, but draws nothing");
}

#[test]
fn missing_and_newer_files_change_nothing() {
    let newer = temp_file("newer.calc");
    write(&newer, "# The Calcutorium, format 99\ny = x\n");
    let mut harness = harness();
    type_command(&mut harness, &format!("save {}", temp_file("unchanged.calc").display()));
    type_command(&mut harness, &format!("open {}", temp_file("missing.calc").display()));
    let (level, text) = last_message(&harness);
    assert_eq!(level, Level::Error);
    assert!(text.ends_with("there's no such file."), "{text}");

    type_command(&mut harness, &format!("open {}", newer.display()));
    assert_eq!(
        last_message(&harness),
        (Level::Error, "This file was saved by a newer version (format 99).".to_string())
    );
    assert!(harness.state().session.file().is_some_and(|f| f.ends_with("unchanged.calc")));
}

#[test]
fn undo_after_open_then_save_writes_the_previous_file_not_the_opened_one() {
    // the hazard: open hw3, Ctrl+Z, Ctrl+S used to write the old scene into hw3
    let first = temp_file("undo_first.calc");
    let opened = temp_file("undo_opened.calc");
    write(&opened, "z = x*y\n");
    let mut harness = harness();
    type_command(&mut harness, "x^2");
    type_command(&mut harness, &format!("save {}", first.display()));
    type_command(&mut harness, &format!("open {}", opened.display()));
    type_command(&mut harness, "undo");
    type_command(&mut harness, "x^3");
    type_command(&mut harness, "save");
    assert_eq!(read(&opened), "z = x*y\n"); // untouched
    assert!(read(&first).contains("plot x^3"));
}

#[test]
fn relative_paths_are_next_to_the_current_file() {
    let first = temp_file("relative_first.calc");
    let second = temp_file("relative_second.calc");
    let mut harness = harness();
    type_command(&mut harness, &format!("save {}", first.display()));
    type_command(&mut harness, "x^2");
    type_command(&mut harness, "save relative_second"); // a bare name: same folder, .calc added
    assert!(read(&second).contains("plot x^2"));
    assert_eq!(harness.state().session.file(), Some(second.as_path()));
}

#[test]
fn a_hand_written_file_keeps_its_comments_and_bad_lines() {
    let path = temp_file("hand_written.calc");
    let text = "# problem 3b\nz = x*y\n    contour every 2 color #5c9efa\nshow diff(x*y, x)\n";
    write(&path, text);
    let mut harness = harness();
    type_command(&mut harness, &format!("open {}", path.display()));
    assert_eq!(last_message(&harness), (Level::Info, "1 line has an error: 4.".to_string()));
    type_command(&mut harness, "save");
    let saved = read(&path);
    assert!(saved.contains(text), "every line is written back as it was:\n{saved}");
}
