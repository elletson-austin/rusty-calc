//! The session: the current document, undo history, the message log, and which file each
//! document belongs to.
//!
//! This is the one place that changes over time ("the imperative shell"). It runs a pure
//! action on the current document, keeps the result, and records the messages:
//!
//! ```text
//! button / command ──▶ session.apply(action) ──▶ action(&doc) → Outcome   (pure)
//!                            ├─ history.push(old doc); doc = outcome.doc
//!                            └─ log.extend(outcome.messages)
//! ```
//!
//! **Scenes and files.** A scene is what one file holds as you edit it: every undo step
//! since you opened the file (or typed `new`, or started the app) belongs to the same
//! scene. Opening a file or `new` starts a new scene; saving names the current scene's
//! file. Each undo step remembers its scene, so undoing past an Open takes you back to
//! the previous scene *and its file*: Ctrl+S can never write one scene into another's file.
//! The session only records file paths; the app does the reading and writing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::actions::{Level, Message, Outcome};
use crate::commands;
use crate::document::Document;
use crate::script::to_script;

/// Undo steps kept; the oldest are dropped first.
pub const MAX_HISTORY: usize = 200;
/// Messages kept in the log; the oldest are dropped first.
pub const MAX_LOG: usize = 1000;

/// One continuous change, like dragging a slider: every step of it is one undo step, and
/// its messages replace each other in the log. Get one from `Session::begin_gesture`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gesture(u64);

/// The gesture the last change belonged to.
#[derive(Debug, Clone, Copy)]
struct Ongoing {
    gesture: Gesture,
    /// Whether the gesture has made an undo step yet.
    stepped: bool,
    /// Messages its last change logged (at the end of the log).
    logged: usize,
}

/// Names a scene (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SceneId(u64);

/// A scene's file, and its script as last saved or opened.
#[derive(Debug, Clone)]
struct Saved {
    file: Option<PathBuf>,
    script: String,
}

#[derive(Debug, Clone)]
pub struct Session {
    doc: Document,
    scene: SceneId,
    /// Older documents with their scenes, most recent last.
    history: Vec<(Document, SceneId)>,
    /// Undone documents with their scenes, most recently undone last.
    future: Vec<(Document, SceneId)>,
    /// Every scene still reachable by undo or redo.
    saved: BTreeMap<SceneId, Saved>,
    next_scene: u64,
    log: Vec<Message>,
    next_gesture: u64,
    /// Set while the latest changes belong to one gesture; anything else ends it.
    ongoing: Option<Ongoing>,
}

impl Default for Session {
    fn default() -> Self {
        let doc = Document::default();
        let saved = BTreeMap::from([(SceneId(0), Saved { file: None, script: to_script(&doc) })]);
        Session {
            doc,
            scene: SceneId(0),
            history: Vec::new(),
            future: Vec::new(),
            saved,
            next_scene: 1,
            log: Vec::new(),
            next_gesture: 0,
            ongoing: None,
        }
    }
}

impl Session {
    #[must_use]
    pub fn new() -> Session {
        Session::default()
    }

    #[must_use]
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Every message so far, oldest first.
    #[must_use]
    pub fn log(&self) -> &[Message] {
        &self.log
    }

    /// The views show `shown` (x, y, z): the rows that search what's shown are answered over
    /// it. Not a change to the document: no undo step, nothing to save. True when some row
    /// now shows something else.
    pub fn see(&mut self, shown: [(f64, f64); 3]) -> bool {
        if self.doc.is_seeing(shown) {
            return false;
        }
        let seen = self.doc.seeing(shown);
        let changed = seen.displays_differ(&self.doc);
        self.doc = seen;
        changed
    }

    /// Run a pure action on the current document, keep its result, log its messages,
    /// and return its value:
    ///
    /// ```
    /// # use document::{Session, actions};
    /// let mut session = Session::new();
    /// let id = session.apply(|doc| actions::add_plot(doc, "y = x^2", None));
    /// assert!(id.is_some());
    /// ```
    ///
    /// An action that leaves the document as it was (`show`, a rejected edit) doesn't
    /// create an undo step.
    pub fn apply<T>(&mut self, action: impl FnOnce(&Document) -> Outcome<T>) -> T {
        let Outcome { doc, messages, value } = action(&self.doc);
        self.ongoing = None;
        self.commit(doc, self.scene);
        self.log.extend(messages);
        self.trim_log();
        value
    }

    /// Like `apply`, but the result starts a new scene, belonging to `file`: for opening a
    /// file (`Some(path)`) and `new` (`None`). One undo step goes back to the old scene.
    pub fn start_scene<T>(
        &mut self,
        file: Option<PathBuf>,
        action: impl FnOnce(&Document) -> Outcome<T>,
    ) -> T {
        self.ongoing = None;
        let Outcome { doc, messages, value } = action(&self.doc);
        let scene = SceneId(self.next_scene);
        self.next_scene += 1;
        self.saved.insert(scene, Saved { file, script: to_script(&doc) });
        self.commit(doc, scene);
        self.log.extend(messages);
        self.trim_log();
        value
    }

    /// A new gesture, for `apply_in`.
    pub fn begin_gesture(&mut self) -> Gesture {
        self.next_gesture += 1;
        Gesture(self.next_gesture)
    }

    /// Like `apply`, as one step of `gesture`: all of a gesture's changes are one undo step
    /// (back to before it began), and each step's messages replace the last step's. Any
    /// other change, undo, redo or message ends the gesture.
    pub fn apply_in<T>(&mut self, gesture: Gesture, action: impl FnOnce(&Document) -> Outcome<T>) -> T {
        let Outcome { doc, messages, value } = action(&self.doc);
        let stepped = match self.ongoing {
            // later steps of a gesture that has its undo step: change the document in place
            Some(ongoing) if ongoing.gesture == gesture && ongoing.stepped => {
                self.log.truncate(self.log.len().saturating_sub(ongoing.logged));
                self.future.clear();
                self.doc = doc;
                let (before, scene) = self.history.last().expect("a gesture that stepped has an undo step");
                if *before == self.doc && *scene == self.scene {
                    self.history.pop(); // dragged back to where it began: nothing to undo
                    false
                } else {
                    true
                }
            }
            Some(ongoing) if ongoing.gesture == gesture => {
                self.log.truncate(self.log.len().saturating_sub(ongoing.logged));
                self.commit(doc, self.scene)
            }
            _ => self.commit(doc, self.scene),
        };
        self.ongoing = Some(Ongoing { gesture, stepped, logged: messages.len() });
        self.log.extend(messages);
        self.trim_log();
        value
    }

    /// Make `doc` (in `scene`) current. If the document changed, the old one becomes an
    /// undo step; if only the scene changed (opening a file identical to what's on screen),
    /// there's nothing to undo. Returns whether it made an undo step.
    fn commit(&mut self, doc: Document, scene: SceneId) -> bool {
        let changed = doc != self.doc;
        if changed {
            let old_doc = std::mem::replace(&mut self.doc, doc);
            self.history.push((old_doc, self.scene));
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
            self.future.clear();
        }
        self.scene = scene;
        self.forget_unreachable_scenes();
        changed
    }

    /// The file the current scene was opened from or last saved to.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.current_saved().file.as_deref()
    }

    /// Whether saving would change the current scene's file: the document's script differs
    /// from the one last saved or opened. (A new scene with nothing in it has none.)
    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        to_script(&self.doc) != self.current_saved().script
    }

    /// The document was just saved to `file`: it becomes the current scene's file (for
    /// all of the scene's undo steps), and there are no unsaved changes.
    pub fn mark_saved(&mut self, file: PathBuf) {
        let script = to_script(&self.doc);
        self.saved.insert(self.scene, Saved { file: Some(file), script });
    }

    fn current_saved(&self) -> &Saved {
        self.saved.get(&self.scene).expect("the current scene is always in `saved`")
    }

    /// Drop the files of scenes no undo or redo step can reach any more (keeps `saved`
    /// as bounded as the history).
    fn forget_unreachable_scenes(&mut self) {
        let reachable: BTreeSet<SceneId> = std::iter::once(self.scene)
            .chain(self.history.iter().chain(&self.future).map(|(_, scene)| *scene))
            .collect();
        self.saved.retain(|scene, _| reachable.contains(scene));
    }

    /// Run one typed line: `undo`, `redo`, or any command from `commands::run`.
    pub fn run_command(&mut self, line: &str) {
        match line.trim().to_lowercase().as_str() {
            "undo" => self.undo(),
            "redo" => self.redo(),
            _ => self.apply(|doc| commands::run(doc, line)),
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        self.ongoing = None;
        match self.history.pop() {
            Some((doc, scene)) => {
                let current =
                    (std::mem::replace(&mut self.doc, doc), std::mem::replace(&mut self.scene, scene));
                self.future.push(current);
            }
            None => self.info("Nothing to undo."),
        }
    }

    pub fn redo(&mut self) {
        self.ongoing = None;
        match self.future.pop() {
            Some((doc, scene)) => {
                let current =
                    (std::mem::replace(&mut self.doc, doc), std::mem::replace(&mut self.scene, scene));
                self.history.push(current);
            }
            None => self.info("Nothing to redo."),
        }
    }

    /// Add an info message to the log without changing the document (the UI uses this to
    /// echo typed commands and to say hello).
    pub fn info(&mut self, text: &str) {
        self.ongoing = None;
        self.log.push(Message { level: Level::Info, text: text.to_string() });
        self.trim_log();
    }

    /// Add an error message to the log without changing the document (the app uses this
    /// when a file can't be read or written).
    pub fn error(&mut self, text: &str) {
        self.ongoing = None;
        self.log.push(Message { level: Level::Error, text: text.to_string() });
        self.trim_log();
    }

    fn trim_log(&mut self) {
        let excess = self.log.len().saturating_sub(MAX_LOG);
        self.log.drain(..excess);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `saved` only keeps scenes an undo or redo step can reach (mutation testing, O8j: no
    /// public method shows it).
    #[test]
    fn unreachable_scenes_are_forgotten() {
        let mut session = Session::new();
        for _ in 0..5 {
            session.start_scene(None, crate::actions::new_document);
            session.run_command("x^2");
        }
        assert_eq!(session.saved.len(), 5, "every scene is still reachable by undo");
        for _ in 0..10 {
            session.undo();
        }
        session.run_command("y = 3"); // clears redo: the later scenes are gone
        assert_eq!(session.saved.len(), 1);
    }
}
