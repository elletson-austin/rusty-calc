//! Undo, redo and the message log (Python roadmap Step 1g).

use std::path::{Path, PathBuf};

use document::actions::{add_plot, edit_plot, new_document};
use document::{Document, Level, MAX_HISTORY, SceneObject, Session, load_script, to_script};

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
    let (doc, a) = Document::default().add(SceneObject::Lorenz(Default::default()));
    let doc = doc.remove(a).unwrap();
    let (_, b) = doc.add(SceneObject::Lorenz(Default::default()));
    assert_ne!(a, b);
    let (cleared, _) = Document::default().add(SceneObject::Lorenz(Default::default()));
    let (_, c) = cleared.cleared().add(SceneObject::Lorenz(Default::default()));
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
    open(&mut session, "hw2.calc", "y = x\n");
    session.run_command("x^2");
    open(&mut session, "hw3.calc", "z = x*y\n");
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
