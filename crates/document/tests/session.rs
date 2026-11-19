//! Undo, redo and the message log (Python roadmap Step 1g).

use document::actions::{add_plot, edit_plot};
use document::{Document, Level, MAX_HISTORY, SceneObject, Session};

fn texts(session: &Session) -> Vec<String> {
    session.doc().plots().map(|(_, p)| p.text().to_string()).collect()
}

#[test]
fn apply_keeps_the_new_document_and_logs_messages() {
    let mut session = Session::new();
    let id = session.apply(|doc| add_plot(doc, "x^2"));
    assert!(id.is_some());
    assert_eq!(texts(&session), ["x^2"]);
    assert_eq!(session.log()[0].text, "Plotted x^2 (curve)");
}

#[test]
fn undo_and_redo_round_trip() {
    let mut session = Session::new();
    let id = session.apply(|doc| add_plot(doc, "x")).unwrap();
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
