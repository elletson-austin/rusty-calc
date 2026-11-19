//! The session: the current document, undo history, and the message log.
//!
//! This is the one place that changes over time ("the imperative shell"). It runs a pure
//! action on the current document, keeps the result, and records the messages:
//!
//! ```text
//! button / command ──▶ session.apply(action) ──▶ action(&doc) → Outcome   (pure)
//!                            ├─ history.push(old doc); doc = outcome.doc
//!                            └─ log.extend(outcome.messages)
//! ```

use crate::actions::{Level, Message, Outcome};
use crate::commands;
use crate::document::Document;

/// Undo steps kept; the oldest are dropped first.
pub const MAX_HISTORY: usize = 200;
/// Messages kept in the log; the oldest are dropped first.
pub const MAX_LOG: usize = 1000;

#[derive(Debug, Clone, Default)]
pub struct Session {
    doc: Document,
    /// Older documents, most recent last.
    history: Vec<Document>,
    /// Undone documents, most recently undone last.
    future: Vec<Document>,
    log: Vec<Message>,
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Every message so far, oldest first.
    pub fn log(&self) -> &[Message] {
        &self.log
    }

    /// Run a pure action on the current document, keep its result, log its messages,
    /// and return its value:
    ///
    /// ```
    /// # use document::{Session, actions};
    /// let mut session = Session::new();
    /// let id = session.apply(|doc| actions::add_plot(doc, "y = x^2"));
    /// assert!(id.is_some());
    /// ```
    ///
    /// An action that leaves the document as it was (`show`, a rejected edit) doesn't
    /// create an undo step.
    pub fn apply<T>(&mut self, action: impl FnOnce(&Document) -> Outcome<T>) -> T {
        let Outcome { doc, messages, value } = action(&self.doc);
        if doc != self.doc {
            self.history.push(std::mem::replace(&mut self.doc, doc));
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
            self.future.clear();
        }
        self.log.extend(messages);
        self.trim_log();
        value
    }

    /// Run one typed line: `undo`, `redo`, or any command from `commands::run`.
    pub fn run_command(&mut self, line: &str) {
        match line.trim().to_lowercase().as_str() {
            "undo" => self.undo(),
            "redo" => self.redo(),
            _ => self.apply(|doc| commands::run(doc, line)),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        match self.history.pop() {
            Some(previous) => self.future.push(std::mem::replace(&mut self.doc, previous)),
            None => self.info("Nothing to undo."),
        }
    }

    pub fn redo(&mut self) {
        match self.future.pop() {
            Some(next) => self.history.push(std::mem::replace(&mut self.doc, next)),
            None => self.info("Nothing to redo."),
        }
    }

    /// Add an info message to the log without changing the document (the UI uses this to
    /// echo typed commands and to say hello).
    pub fn info(&mut self, text: &str) {
        self.log.push(Message { level: Level::Info, text: text.to_string() });
        self.trim_log();
    }

    fn trim_log(&mut self) {
        let excess = self.log.len().saturating_sub(MAX_LOG);
        self.log.drain(..excess);
    }
}
