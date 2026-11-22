//! The document: everything the user has made, as one immutable value.
//!
//! Every method takes `&self` and returns a new `Document`, so an old document is never
//! changed. That's what makes undo simple: keep the old ones.

use std::collections::BTreeMap;

use mathcore::{Definition, Definitions, MathError};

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
    /// Hidden objects stay in the document (and the plot list) but aren't drawn, read out,
    /// or dragged. Like the id, it's bookkeeping, not math: editing a plot keeps it.
    pub hidden: bool,
}

/// A definition and its id (ids are shared with objects, so they never collide).
#[derive(Debug, Clone, PartialEq)]
pub struct DefinitionEntry {
    pub id: ObjectId,
    pub definition: Definition,
    /// The slider's range, if set with the `slider` command. Only a constant that's a plain
    /// number has a slider (see `slider`); without a range set, it gets `Slider::around`.
    pub slider_range: Option<Slider>,
}

impl DefinitionEntry {
    /// The slider for this definition: `None` unless it's a constant that's a plain number.
    pub fn slider(&self) -> Option<Slider> {
        let value = self.definition.number()?;
        Some(self.slider_range.unwrap_or_else(|| Slider::around(value)))
    }
}

/// A slider's range and step. Always `lo < hi` and `0 < step ≤ hi - lo`, all finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slider {
    lo: f64,
    hi: f64,
    step: f64,
}

impl Slider {
    /// `step: None` gives 100 steps across the range. The error says what's wrong.
    pub fn new(lo: f64, hi: f64, step: Option<f64>) -> Result<Slider, String> {
        if !(lo.is_finite() && hi.is_finite()) {
            return Err("A slider's range must be finite numbers.".to_string());
        }
        if lo >= hi {
            return Err("The minimum must be less than the maximum.".to_string());
        }
        if !(hi - lo).is_finite() {
            return Err("That range is too wide.".to_string());
        }
        let step = step.unwrap_or((hi - lo) / 100.0);
        if !(step > 0.0 && step.is_finite() && step <= hi - lo) {
            return Err("The step must be more than 0 and at most the width of the range.".to_string());
        }
        Ok(Slider { lo, hi, step })
    }

    /// The default: -10 to 10, widened to include `value`, in 100 steps.
    pub fn around(value: f64) -> Slider {
        let (lo, hi) = (value.min(-10.0), value.max(10.0));
        Slider { lo, hi, step: (hi - lo) / 100.0 }
    }

    pub fn lo(&self) -> f64 {
        self.lo
    }

    pub fn hi(&self) -> f64 {
        self.hi
    }

    pub fn step(&self) -> f64 {
        self.step
    }
}

/// Why a change to the definitions was refused (nothing changed).
#[derive(Debug, Clone, PartialEq)]
pub enum Rejected {
    /// The definitions themselves don't work out (a cycle, a bad body, ...).
    Definitions(MathError),
    /// These plots would stop working: each one's label, and why.
    Plots(Vec<(String, MathError)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// In display order.
    entries: Vec<Entry>,
    /// In the order they were typed.
    definitions: Vec<DefinitionEntry>,
    /// `definitions`, worked out. Always in step with them: only `with_definitions` sets either.
    resolved: Definitions,
    view: ViewState,
    next_id: u64,
}

impl Default for Document {
    fn default() -> Self {
        Document {
            entries: Vec::new(),
            definitions: Vec::new(),
            resolved: Definitions::default(),
            view: ViewState::default(),
            next_id: 1,
        }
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
        entries.push(Entry { id, object, hidden: false });
        (Document { next_id: self.next_id + 1, ..self.with_entries(entries) }, id)
    }

    /// Every plot that's drawn (not hidden), in order.
    pub fn visible_plots(&self) -> impl Iterator<Item = (ObjectId, &Plot)> {
        self.plots().filter(|(id, _)| !self.is_hidden(*id))
    }

    pub fn is_hidden(&self, id: ObjectId) -> bool {
        self.entries.iter().any(|e| e.id == id && e.hidden)
    }

    /// A new document with object `id` hidden or shown. `None` if there's no such object.
    pub fn with_hidden(&self, id: ObjectId, hidden: bool) -> Option<Document> {
        let index = self.entries.iter().position(|e| e.id == id)?;
        let mut entries = self.entries.clone();
        entries[index].hidden = hidden;
        Some(self.with_entries(entries))
    }

    /// A new document with the object `id` replaced, keeping its id and position.
    /// `None` if there's no such object.
    pub fn replace(&self, id: ObjectId, object: SceneObject) -> Option<Document> {
        let index = self.entries.iter().position(|e| e.id == id)?;
        let mut entries = self.entries.clone();
        entries[index] = Entry { id, object, hidden: entries[index].hidden }; // an edit keeps it hidden or shown
        Some(self.with_entries(entries))
    }

    /// A new document without the object `id`. `None` if there's no such object.
    pub fn remove(&self, id: ObjectId) -> Option<Document> {
        let index = self.entries.iter().position(|e| e.id == id)?;
        let mut entries = self.entries.clone();
        entries.remove(index);
        Some(self.with_entries(entries))
    }

    /// The same view, with no objects and no definitions. Ids still aren't reused afterwards.
    pub fn cleared(&self) -> Document {
        Document {
            definitions: Vec::new(),
            resolved: Definitions::default(),
            ..self.with_entries(Vec::new())
        }
    }

    /// No objects or definitions and the default view, like a new document, but with this
    /// document's id counter: ids stay unique across `new` and `open` in one session.
    pub fn blank(&self) -> Document {
        Document { next_id: self.next_id, ..Document::default() }
    }

    /// The same objects in the same order, the same definitions and sliders (in any order) and the same
    /// view, whatever their ids: what a file records.
    pub fn same_content(&self, other: &Document) -> bool {
        let by_name = |doc: &Document| -> BTreeMap<String, (Definition, Option<Slider>)> {
            let entries = doc.definitions.iter();
            entries
                .map(|e| (e.definition.name().to_string(), (e.definition.clone(), e.slider_range)))
                .collect()
        };
        self.view == other.view
            && self.entries.iter().map(|e| &e.object).eq(other.entries.iter().map(|e| &e.object))
            && by_name(self) == by_name(other)
    }

    pub fn with_view(&self, view: ViewState) -> Document {
        Document { view, ..self.clone() }
    }

    /// This document's definitions, view and id counter, with `entries`.
    fn with_entries(&self, entries: Vec<Entry>) -> Document {
        Document {
            entries,
            definitions: self.definitions.clone(),
            resolved: self.resolved.clone(),
            view: self.view.clone(),
            next_id: self.next_id,
        }
    }

    // ---- definitions ------------------------------------------------------------------

    /// In the order they were typed.
    pub fn definitions(&self) -> &[DefinitionEntry] {
        &self.definitions
    }

    /// The definitions, worked out: what equations are read against.
    pub fn resolved(&self) -> &Definitions {
        &self.resolved
    }

    pub fn definition(&self, id: ObjectId) -> Option<&Definition> {
        self.definitions.iter().find(|e| e.id == id).map(|e| &e.definition)
    }

    pub fn definition_named(&self, name: &str) -> Option<(ObjectId, &Definition)> {
        self.definitions.iter().find(|e| e.definition.name() == name).map(|e| (e.id, &e.definition))
    }

    /// A new document with `definition` added at the end, and its id.
    pub fn add_definition(&self, definition: Definition) -> Result<(Document, ObjectId), Rejected> {
        let id = ObjectId(self.next_id);
        let mut definitions = self.definitions.clone();
        definitions.push(DefinitionEntry { id, definition, slider_range: None });
        let doc = self.with_definitions(definitions)?;
        Ok((Document { next_id: self.next_id + 1, ..doc }, id))
    }

    /// A new document with the definition `id` replaced, keeping its id and position.
    /// `Ok(None)` if there's no such definition.
    pub fn replace_definition(
        &self,
        id: ObjectId,
        definition: Definition,
    ) -> Result<Option<Document>, Rejected> {
        let Some(index) = self.definitions.iter().position(|e| e.id == id) else { return Ok(None) };
        let mut definitions = self.definitions.clone();
        // a slider's range stays while the definition is still a plain number
        let slider_range = definition.number().and(definitions[index].slider_range);
        definitions[index] = DefinitionEntry { id, definition, slider_range };
        self.with_definitions(definitions).map(Some)
    }

    /// A new document with the slider range of definition `id` set. `None` if there's no such
    /// definition, or it has no slider (it isn't a plain number).
    pub fn with_slider_range(&self, id: ObjectId, range: Slider) -> Option<Document> {
        let index = self.definitions.iter().position(|e| e.id == id)?;
        self.definitions[index].definition.number()?;
        let mut definitions = self.definitions.clone();
        definitions[index].slider_range = Some(range);
        Some(Document { definitions, ..self.clone() })
    }

    /// A new document without the definition `id`. `Ok(None)` if there's no such definition.
    pub fn remove_definition(&self, id: ObjectId) -> Result<Option<Document>, Rejected> {
        let Some(index) = self.definitions.iter().position(|e| e.id == id) else { return Ok(None) };
        let mut definitions = self.definitions.clone();
        definitions.remove(index);
        self.with_definitions(definitions).map(Some)
    }

    /// This document with `definitions`, and every plot read again from its typed text
    /// against them, so changing `a` changes every plot that uses it. Refused if the
    /// definitions don't work out, or if any plot would stop working.
    fn with_definitions(&self, definitions: Vec<DefinitionEntry>) -> Result<Document, Rejected> {
        let list: Vec<Definition> = definitions.iter().map(|e| e.definition.clone()).collect();
        let resolved = Definitions::new(&list).map_err(Rejected::Definitions)?;
        let mut entries = Vec::with_capacity(self.entries.len());
        let mut broken = Vec::new();
        for entry in &self.entries {
            let object = match &entry.object {
                SceneObject::Plot(plot) => match plot.with_text(plot.text(), &resolved) {
                    Ok(plot) => SceneObject::Plot(plot),
                    Err(e) => {
                        broken.push((plot.label(), e));
                        continue;
                    }
                },
                SceneObject::Lorenz(lorenz) => SceneObject::Lorenz(*lorenz),
            };
            entries.push(Entry { id: entry.id, object, hidden: entry.hidden });
        }
        if !broken.is_empty() {
            return Err(Rejected::Plots(broken));
        }
        Ok(Document { entries, definitions, resolved, view: self.view.clone(), next_id: self.next_id })
    }
}
