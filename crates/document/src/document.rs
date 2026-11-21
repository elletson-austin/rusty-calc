//! The document: everything the user has made, as one immutable value.
//!
//! Every method takes `&self` and returns a new `Document`, so an old document is never
//! changed. That's what makes undo simple: keep the old ones.

use crate::plot::{LorenzAttractor, Plot};
use crate::view::ViewState;

/// Names one object in a document. Ids are never reused, even after a remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u64);

#[derive(Debug, Clone, PartialEq)]
pub enum SceneObject {
    Plot(Plot),
    Lorenz(LorenzAttractor),
}

/// An object and its id. The id lives beside the object, not inside it: a `Plot`
/// describes math, and the id is the document's bookkeeping.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: ObjectId,
    pub object: SceneObject,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// In display order.
    entries: Vec<Entry>,
    view: ViewState,
    next_id: u64,
}

impl Default for Document {
    fn default() -> Self {
        Document { entries: Vec::new(), view: ViewState::default(), next_id: 1 }
    }
}

impl Document {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn view(&self) -> &ViewState {
        &self.view
    }

    pub fn get(&self, id: ObjectId) -> Option<&SceneObject> {
        self.entries.iter().find(|e| e.id == id).map(|e| &e.object)
    }

    pub fn plot(&self, id: ObjectId) -> Option<&Plot> {
        match self.get(id)? {
            SceneObject::Plot(plot) => Some(plot),
            SceneObject::Lorenz(_) => None,
        }
    }

    /// Every plot with its id, in display order.
    pub fn plots(&self) -> impl Iterator<Item = (ObjectId, &Plot)> {
        self.entries.iter().filter_map(|e| match &e.object {
            SceneObject::Plot(plot) => Some((e.id, plot)),
            SceneObject::Lorenz(_) => None,
        })
    }

    pub fn lorenz(&self) -> Option<(ObjectId, &LorenzAttractor)> {
        self.entries.iter().find_map(|e| match &e.object {
            SceneObject::Lorenz(sim) => Some((e.id, sim)),
            SceneObject::Plot(_) => None,
        })
    }

    /// A new document with `object` added at the end, and the new object's id.
    pub fn add(&self, object: SceneObject) -> (Document, ObjectId) {
        let id = ObjectId(self.next_id);
        let mut entries = self.entries.clone();
        entries.push(Entry { id, object });
        (Document { next_id: self.next_id + 1, ..self.with_entries(entries) }, id)
    }

    /// A new document with the object `id` replaced, keeping its id and position.
    /// `None` if there's no such object.
    pub fn replace(&self, id: ObjectId, object: SceneObject) -> Option<Document> {
        let index = self.entries.iter().position(|e| e.id == id)?;
        let mut entries = self.entries.clone();
        entries[index] = Entry { id, object };
        Some(self.with_entries(entries))
    }

    /// A new document without the object `id`. `None` if there's no such object.
    pub fn remove(&self, id: ObjectId) -> Option<Document> {
        let index = self.entries.iter().position(|e| e.id == id)?;
        let mut entries = self.entries.clone();
        entries.remove(index);
        Some(self.with_entries(entries))
    }

    /// The same view, with no objects. Ids still aren't reused afterwards.
    pub fn cleared(&self) -> Document {
        self.with_entries(Vec::new())
    }

    /// No objects and the default view, like a new document, but with this document's id
    /// counter: ids stay unique across `new` and `open` in one session.
    pub fn blank(&self) -> Document {
        Document { next_id: self.next_id, ..Document::default() }
    }

    /// The same objects in the same order and the same view, whatever their ids: what a
    /// file records.
    pub fn same_content(&self, other: &Document) -> bool {
        self.view == other.view
            && self.entries.iter().map(|e| &e.object).eq(other.entries.iter().map(|e| &e.object))
    }

    pub fn with_view(&self, view: ViewState) -> Document {
        Document { view, entries: self.entries.clone(), next_id: self.next_id }
    }

    /// This document's view and id counter, with `entries`.
    fn with_entries(&self, entries: Vec<Entry>) -> Document {
        Document { entries, view: self.view.clone(), next_id: self.next_id }
    }
}
