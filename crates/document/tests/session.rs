//! Undo, redo and the message log (Python roadmap Step 1g).

use std::path::{Path, PathBuf};

use document::actions::{add_plot, edit_plot, new_document};
use document::reading::Line;
use document::{Document, Level, MAX_HISTORY, MAX_LOG, Session, load_script, rgb, to_script};

fn texts(session: &Session) -> Vec<String> {
    session.doc().plots().map(|(_, p)| p.text().to_string()).collect()
}

#[test]
fn apply_keeps_the_new_document_and_logs_messages() {
    let mut session = Session::new();
    let id = session.apply(|doc| add_plot(doc, "x^2", None));
    assert!(id.is_some());
    assert_eq!(texts(&session), ["x^2"]);
    assert_eq!(session.log()[0].text, "Plotted x^2 (curve)");
}

#[test]
fn undo_and_redo_round_trip() {
    let mut session = Session::new();
    let id = session.apply(|doc| add_plot(doc, "x", None)).unwrap();
    session.apply(|doc| edit_plot(doc, id, "2x"));
    session.undo();
    assert_eq!(texts(&session), ["x"]);
    session.undo();
    assert!(texts(&session).is_empty());
    session.redo();
    session.redo();
    assert_eq!(texts(&session), ["2x"]);
}

#[test]
fn undo_and_redo_commands() {
    let mut session = Session::new();
    session.run_command("x");
    session.run_command("view xy");
    session.run_command("undo");
    assert!(!session.doc().view().is_2d()); // the view is in the document, so it's undoable
    session.run_command("UNDO");
    assert!(texts(&session).is_empty());
    session.run_command("redo");
    assert_eq!(texts(&session), ["x"]);
}

#[test]
fn a_new_action_clears_redo() {
    let mut session = Session::new();
    session.run_command("x");
    session.undo();
    session.run_command("x^2");
    assert!(!session.can_redo());
    session.redo();
    assert_eq!(session.log().last().unwrap().text, "Nothing to redo.");
}

#[test]
fn nothing_to_undo() {
    let mut session = Session::new();
    session.undo();
    let last = session.log().last().unwrap();
    assert_eq!((last.level, last.text.as_str()), (Level::Info, "Nothing to undo."));
}

#[test]
fn actions_that_change_nothing_make_no_undo_step() {
    let mut session = Session::new();
    session.run_command("show diff(x^2, x)");
    session.run_command("y = (");
    session.run_command("view 3d"); // already in 3D
    assert!(!session.can_undo());
}

#[test]
fn history_is_capped() {
    let mut session = Session::new();
    for i in 0..MAX_HISTORY + 10 {
        session.run_command(&format!("y = {i}"));
    }
    let mut undos = 0;
    while session.can_undo() {
        session.undo();
        undos += 1;
    }
    assert_eq!(undos, MAX_HISTORY);
    assert_eq!(texts(&session).len(), 10); // the oldest 10 additions can't be undone
}

#[test]
fn ids_are_never_reused() {
    let line = || Line::new(0, "lorenz", rgb(0, 0, 0));
    let (doc, a) = Document::default().push_line(line());
    let doc = doc.remove_line(a).unwrap();
    let (_, b) = doc.push_line(line());
    assert_ne!(a, b);
    let (cleared, _) = Document::default().push_line(line());
    let (_, c) = cleared.cleared().push_line(line());
    assert_ne!(c, a);
}

// ---- scenes: which file each undo step belongs to -------------------------------------

fn open(session: &mut Session, path: &str, text: &str) {
    session.start_scene(Some(PathBuf::from(path)), |doc| load_script(doc, text));
}

#[test]
fn a_new_session_has_no_file_and_nothing_unsaved() {
    let mut session = Session::new();
    assert_eq!(session.file(), None);
    assert!(!session.has_unsaved_changes());
    session.run_command("x^2");
    assert!(session.has_unsaved_changes());
    session.undo();
    assert!(!session.has_unsaved_changes()); // back to what was "saved": nothing
}

#[test]
fn opening_sets_the_file_and_saving_clears_unsaved_changes() {
    let mut session = Session::new();
    open(&mut session, "hw3.calc", "x^2\n");
    assert_eq!(session.file(), Some(Path::new("hw3.calc")));
    assert!(!session.has_unsaved_changes());
    session.run_command("x^3");
    assert!(session.has_unsaved_changes());
    session.mark_saved(PathBuf::from("hw3.calc"));
    assert!(!session.has_unsaved_changes());
}

#[test]
fn undoing_an_open_goes_back_to_the_previous_file() {
    // the bug this prevents: open hw3, undo, Ctrl+S wrote the old scene into hw3
    let mut session = Session::new();
    open(&mut session, "hw2.calc", "plot y = x\n");
    session.run_command("x^2");
    open(&mut session, "hw3.calc", "plot z = x*y\n");
    session.undo();
    assert_eq!(texts(&session), ["y = x", "x^2"]);
    assert_eq!(session.file(), Some(Path::new("hw2.calc")));
    assert!(session.has_unsaved_changes()); // x^2 was never saved to hw2
    session.redo();
    assert_eq!(texts(&session), ["z = x*y"]);
    assert_eq!(session.file(), Some(Path::new("hw3.calc")));
    assert!(!session.has_unsaved_changes());
}

#[test]
fn undoing_new_goes_back_to_the_file() {
    let mut session = Session::new();
    open(&mut session, "hw3.calc", "x^2\n");
    session.start_scene(None, new_document);
    assert_eq!(session.file(), None);
    session.undo();
    assert_eq!(session.file(), Some(Path::new("hw3.calc")));
    assert!(!session.has_unsaved_changes());
}

#[test]
fn save_as_names_the_file_for_the_whole_scene() {
    let mut session = Session::new();
    session.run_command("x^2");
    session.run_command("x^3");
    session.mark_saved(PathBuf::from("a.calc"));
    session.undo(); // still the same scene, so still a.calc, now with a change
    assert_eq!(session.file(), Some(Path::new("a.calc")));
    assert!(session.has_unsaved_changes());
}

#[test]
fn two_untitled_scenes_dont_share_a_file() {
    let mut session = Session::new();
    session.run_command("x^2"); // untitled scene A
    session.start_scene(None, new_document); // untitled scene B
    session.run_command("y = 3");
    session.mark_saved(PathBuf::from("b.calc"));
    session.undo();
    session.undo(); // back in scene A: still untitled, so Ctrl+S asks where
    assert_eq!(texts(&session), ["x^2"]);
    assert_eq!(session.file(), None);
}

#[test]
fn opening_a_file_identical_to_the_screen_makes_no_undo_step() {
    let mut session = Session::new();
    open(&mut session, "empty.calc", &to_script(&Document::default()));
    assert!(!session.can_undo());
    assert_eq!(session.file(), Some(Path::new("empty.calc")));
}

// ---- gestures: a slider drag is one undo step ----

fn slide_through(session: &mut Session, gesture: document::Gesture, values: &[f64]) {
    let (id, _) = session.doc().definition_named("a").expect("a is defined");
    for value in values {
        session.apply_in(gesture, |doc| document::actions::slide(doc, id, *value));
    }
}

fn a(session: &Session) -> String {
    session.doc().definition_named("a").unwrap().1.to_string()
}

#[test]
fn a_drag_is_one_undo_step_with_one_message() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let logged = session.log().len();
    let drag = session.begin_gesture();
    slide_through(&mut session, drag, &[2.5, 3.0, 3.5, 4.0]);
    assert_eq!(a(&session), "a = 4");
    let new: Vec<&str> = session.log()[logged..].iter().map(|m| m.text.as_str()).collect();
    assert_eq!(new, ["a = 4"], "each step's message replaces the last");
    session.undo();
    assert_eq!(a(&session), "a = 2", "one undo goes back to before the drag");
    session.redo();
    assert_eq!(a(&session), "a = 4");
}

#[test]
fn two_drags_are_two_undo_steps() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let first = session.begin_gesture();
    slide_through(&mut session, first, &[3.0, 4.0]);
    let second = session.begin_gesture();
    slide_through(&mut session, second, &[5.0, 6.0]);
    session.undo();
    assert_eq!(a(&session), "a = 4");
    session.undo();
    assert_eq!(a(&session), "a = 2");
}

#[test]
fn anything_else_ends_a_drag() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let drag = session.begin_gesture();
    slide_through(&mut session, drag, &[3.0]);
    session.run_command("y = a*x");
    slide_through(&mut session, drag, &[4.0]); // same gesture, but something came between
    session.undo();
    assert_eq!(a(&session), "a = 3");
    assert_eq!(session.doc().plots().count(), 1, "the plot stays: it was its own step");
}

#[test]
fn dragging_back_to_the_start_leaves_nothing_to_undo() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let steps = session.can_undo();
    let drag = session.begin_gesture();
    slide_through(&mut session, drag, &[3.0, 2.0]);
    session.undo();
    assert_eq!(session.doc().definitions().len(), 0, "the undo went past the drag to the definition");
    assert!(steps);
}

#[test]
fn a_drag_that_starts_with_no_change_still_gets_its_step() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let drag = session.begin_gesture();
    slide_through(&mut session, drag, &[2.0, 3.0]); // the first step changes nothing
    session.undo();
    assert_eq!(a(&session), "a = 2");
}

fn new_messages(session: &Session, from: usize) -> Vec<&str> {
    session.log()[from..].iter().map(|m| m.text.as_str()).collect()
}

#[test]
fn a_drag_step_that_changed_nothing_still_has_its_message_replaced() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let logged = session.log().len();
    let drag = session.begin_gesture();
    slide_through(&mut session, drag, &[f64::NAN, 3.0]); // an error, then a change
    assert_eq!(new_messages(&session, logged), ["a = 3"], "the error was this drag's last step");
}

#[test]
fn a_new_drag_keeps_the_last_drags_messages() {
    let mut session = Session::new();
    session.run_command("a = 2");
    let logged = session.log().len();
    let first = session.begin_gesture();
    slide_through(&mut session, first, &[f64::NAN]);
    let second = session.begin_gesture();
    slide_through(&mut session, second, &[3.0]);
    let new = new_messages(&session, logged);
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(new[1], "a = 3");
}

#[test]
fn redo_is_offered_only_after_an_undo() {
    let mut session = Session::new();
    assert!(!session.can_redo());
    session.run_command("x^2");
    assert!(!session.can_redo());
    session.undo();
    assert!(session.can_redo());
    session.redo();
    assert!(!session.can_redo());
}

#[test]
fn errors_and_info_are_logged_with_their_level() {
    let mut session = Session::new();
    session.error("can't read hw3.calc");
    session.info("hello");
    let last: Vec<(Level, &str)> = session.log().iter().map(|m| (m.level, m.text.as_str())).collect();
    assert_eq!(last, [(Level::Error, "can't read hw3.calc"), (Level::Info, "hello")]);
}

#[test]
fn the_log_is_capped() {
    let mut session = Session::new();
    for i in 0..MAX_LOG + 5 {
        session.info(&format!("{i}"));
    }
    session.error("last");
    session.run_command("x^2");
    assert_eq!(session.log().len(), MAX_LOG);
    assert_eq!(session.log().last().unwrap().text, "Plotted x^2 (curve)");
    let drag = session.begin_gesture();
    session.run_command("a = 2");
    slide_through(&mut session, drag, &[3.0]);
    assert_eq!(session.log().len(), MAX_LOG);
    session.start_scene(None, new_document);
    assert!(session.log().len() <= MAX_LOG);
}
