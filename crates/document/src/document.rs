//! The document: everything the user has made, as one immutable value.
//!
//! It holds the editor's *lines* (what the user wrote, each with its style and an id), and
//! their *reading* (what they mean: definitions, plots, errors), which is recomputed by the
//! pure `reading::read` whenever the lines change. Only `with_entries` sets either, so they
//! always agree. Every method takes `&self` and returns a new `Document`, so an old document
//! is never changed. That's what makes undo simple: keep the old ones.
//!
//! The object-level methods (`plots`, `definitions`, …) are views of the reading,
//! so code that draws or lists things doesn't need to know about lines.

use std::collections::BTreeMap;

use mathcore::{Definition, Definitions, MathError};

use crate::display::{Display, Shown, displays, displays_again, shown_text};
use crate::plot::Plot;
use crate::reading::{Item, Line, LineReading, Reading, block_of, read};
use crate::view::ViewState;
use crate::window::Window;

/// Names one line of a document. Ids are never reused, even after a remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u64);

/// A line and its id. The id lives beside the line, not inside it: a `Line` is what the
/// user wrote, and the id is the document's bookkeeping. Edits, hiding and moves keep it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: ObjectId,
    pub line: Line,
}

/// A definition line that works, its id, and its slider range (a view of the document,
/// for listing definitions).
#[derive(Debug, Clone, PartialEq)]
pub struct DefinitionEntry {
    pub id: ObjectId,
    pub definition: Definition,
    /// The slider's range, if set with the `slider` command. Only a constant that's a plain
    /// number has a slider (see `slider`), or two if it's written `a + bi` (`complex_slider`);
    /// without a range set, each gets `Slider::around`.
    pub slider_range: Option<SliderRange>,
}

impl DefinitionEntry {
    /// The slider for this definition: `None` unless it's a constant that's a plain number.
    #[must_use]
    pub fn slider(&self) -> Option<Slider> {
        let value = self.definition.number()?;
        Some(match self.slider_range {
            Some(SliderRange::Real(slider)) => slider,
            Some(SliderRange::Complex { .. }) | None => Slider::around(value),
        })
    }

    /// The Re and Im sliders of a constant written as a complex number (`c = -0.8 +
    /// 0.156i`), each with its part's value: `None` for any other definition.
    #[must_use]
    pub fn complex_slider(&self) -> Option<[(Slider, f64); 2]> {
        let [re, im] = self.definition.complex_number()?.map(|part| part.to_f64());
        let [re_range, im_range] = match self.slider_range {
            Some(SliderRange::Complex { re, im }) => [re, im],
            Some(SliderRange::Real(_)) | None => [Slider::around(re), Slider::around(im)],
        };
        Some([(re_range, re), (im_range, im)])
    }
}

/// The range set for a definition's slider, or for its two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderRange {
    /// A real constant's.
    Real(Slider),
    /// A complex constant's, one for each part.
    Complex { re: Slider, im: Slider },
}

impl SliderRange {
    /// Whether `definition` has the sliders this is the range of.
    fn fits(&self, definition: &Definition) -> bool {
        match self {
            SliderRange::Real(_) => definition.number().is_some(),
            SliderRange::Complex { .. } => definition.complex_number().is_some(),
        }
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
    #[must_use]
    pub fn around(value: f64) -> Slider {
        let (lo, hi) = (value.min(-10.0), value.max(10.0));
        Slider { lo, hi, step: (hi - lo) / 100.0 }
    }

    #[must_use]
    pub fn lo(&self) -> f64 {
        self.lo
    }

    #[must_use]
    pub fn hi(&self) -> f64 {
        self.hi
    }

    #[must_use]
    pub fn step(&self) -> f64 {
        self.step
    }
}

/// Why a change from the command bar was refused (nothing changed). Typing in the editor is
/// never refused: a line that stops working just shows its error.
#[derive(Debug, Clone, PartialEq)]
pub enum Rejected {
    /// The definitions themselves don't work out (a cycle, a bad body, ...).
    Definitions(MathError),
    /// These lines would stop working: each one's label, and why.
    Plots(Vec<(String, String)>),
}

/// Equal when the lines and the view are: what the views show (`seen`) is the screen's, not
/// the document's, and what hangs on it is worked out from these.
#[derive(Debug, Clone)]
pub struct Document {
    /// The editor's lines, in order.
    entries: Vec<Entry>,
    /// What `entries` mean. Always in step with them: only `with_entries` sets either.
    reading: Reading,
    /// What each line shows in the display column, one per entry: made with `reading`, by
    /// `with_entries` only, so always in step.
    displays: Vec<Display>,
    /// What the views show, as the app last told (window.rs); `None` before it has.
    seen: Option<[(f64, f64); 3]>,
    view: ViewState,
    next_id: u64,
}

impl PartialEq for Document {
    fn eq(&self, other: &Document) -> bool {
        // the reading and the displays follow from these (and `seen`)
        self.entries == other.entries && self.view == other.view && self.next_id == other.next_id
    }
}

impl Default for Document {
    fn default() -> Self {
        Document {
            entries: Vec::new(),
            reading: Reading::default(),
            displays: Vec::new(),
            seen: None,
            view: ViewState::default(),
            next_id: 1,
        }
    }
}

impl Document {
    // ---- lines --------------------------------------------------------------------------

    /// Every line with its id, in order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub fn line(&self, id: ObjectId) -> Option<&Line> {
        self.entries.iter().find(|e| e.id == id).map(|e| &e.line)
    }

    /// What line `id` means.
    #[must_use]
    pub fn reading_of(&self, id: ObjectId) -> Option<&LineReading> {
        let index = self.index_of(id)?;
        Some(&self.reading.lines()[index])
    }

    /// What line `id` shows in the display column (see `display.rs`).
    #[must_use]
    pub fn display_of(&self, id: ObjectId) -> Option<&Display> {
        let index = self.index_of(id)?;
        self.displays.get(index)
    }

    /// Whether the views were last seen showing `shown`.
    #[must_use]
    pub(crate) fn is_seeing(&self, shown: [(f64, f64); 3]) -> bool {
        self.seen == Some(shown)
    }

    /// Whether some row shows something else than in `other` (`==` leaves out what the
    /// views show, and so what hangs on it).
    #[must_use]
    pub(crate) fn displays_differ(&self, other: &Document) -> bool {
        self.displays != other.displays
    }

    /// `text` (a plot's label) as it would be written, read against this document's
    /// definitions: the legend's formulas.
    #[must_use]
    pub fn display_of_text(&self, text: &str) -> Shown {
        shown_text(&self.reading, text)
    }

    fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// A new document with `line` added at the end, and its id.
    #[must_use]
    pub fn push_line(&self, line: Line) -> (Document, ObjectId) {
        let id = ObjectId(self.next_id);
        let mut entries = self.entries.clone();
        entries.push(Entry { id, line });
        (Document { next_id: self.next_id + 1, ..self.with_entries(entries) }, id)
    }

    /// A new document with `lines` added at the end, read once (not once per line, as
    /// pushing them one by one would be), and their ids.
    #[must_use]
    pub fn push_lines(&self, lines: Vec<Line>) -> (Document, Vec<ObjectId>) {
        let ids: Vec<ObjectId> = (0..lines.len() as u64).map(|i| ObjectId(self.next_id + i)).collect();
        let mut entries = self.entries.clone();
        entries.extend(ids.iter().zip(lines).map(|(&id, line)| Entry { id, line }));
        let next_id = self.next_id + ids.len() as u64;
        (Document { next_id, ..self.with_entries(entries) }, ids)
    }

    /// A new document with `line` inserted at `index` (clamped to the end), and its id.
    #[must_use]
    pub fn insert_line(&self, index: usize, line: Line) -> (Document, ObjectId) {
        let id = ObjectId(self.next_id);
        let mut entries = self.entries.clone();
        entries.insert(index.min(entries.len()), Entry { id, line });
        (Document { next_id: self.next_id + 1, ..self.with_entries(entries) }, id)
    }

    /// A new document with line `id` replaced (its id and position kept). `None` if there's
    /// no such line.
    #[must_use]
    pub fn with_line(&self, id: ObjectId, line: Line) -> Option<Document> {
        let index = self.index_of(id)?;
        let mut entries = self.entries.clone();
        entries[index].line = line;
        Some(self.with_entries(entries))
    }

    /// A new document with line `id`'s text set, its style kept.
    #[must_use]
    pub fn with_line_text(&self, id: ObjectId, text: &str) -> Option<Document> {
        let line = Line { text: text.to_string(), ..self.line(id)?.clone() };
        self.with_line(id, line)
    }

    /// A new document without line `id`, and without the lines indented under it (a row
    /// takes its block with it, an `equilibria` line the lines indented twice under it).
    /// `None` if there's no such line.
    #[must_use]
    pub fn remove_line(&self, id: ObjectId) -> Option<Document> {
        let index = self.index_of(id)?;
        let lines: Vec<Line> = self.entries.iter().map(|e| e.line.clone()).collect();
        let block = if lines[index].indent == 0 {
            block_of(&lines, index)
        } else if lines[index].indent == 1 {
            crate::reading::nested_under(&lines, index)
        } else {
            Vec::new()
        };
        let entries = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index && !block.contains(i))
            .map(|(_, e)| e.clone())
            .collect();
        Some(self.with_entries(entries))
    }

    /// A new document without line `id` only (its block, if it has one, stays: those lines
    /// then belong to the row above, as in a text editor). `None` if there's no such line.
    #[must_use]
    pub fn delete_line(&self, id: ObjectId) -> Option<Document> {
        let index = self.index_of(id)?;
        let mut entries = self.entries.clone();
        entries.remove(index);
        Some(self.with_entries(entries))
    }

    /// A new document with line `id` replaced by `lines` (at least one): the first keeps
    /// `id`, the rest get new ids, which are returned with it. `None` if there's no such line.
    #[must_use]
    pub fn splice(&self, id: ObjectId, lines: Vec<Line>) -> Option<(Document, Vec<ObjectId>)> {
        let index = self.index_of(id)?;
        assert!(!lines.is_empty(), "a line is replaced by at least one line");
        let ids: Vec<ObjectId> = std::iter::once(id)
            .chain((0..lines.len() as u64 - 1).map(|i| ObjectId(self.next_id + i)))
            .collect();
        let mut entries = self.entries.clone();
        let new = ids.iter().zip(lines).map(|(&id, line)| Entry { id, line });
        entries.splice(index..=index, new);
        let next_id = self.next_id + ids.len() as u64 - 1;
        Some((Document { next_id, ..self.with_entries(entries) }, ids))
    }

    /// The line just above line `id`.
    #[must_use]
    pub fn line_above(&self, id: ObjectId) -> Option<ObjectId> {
        let index = self.index_of(id)?;
        Some(self.entries.get(index.checked_sub(1)?)?.id)
    }

    /// The lines indented under row `id` (its block), in order.
    #[must_use]
    pub fn block(&self, id: ObjectId) -> Vec<ObjectId> {
        let Some(index) = self.index_of(id) else { return Vec::new() };
        let lines: Vec<Line> = self.entries.iter().map(|e| e.line.clone()).collect();
        block_of(&lines, index).into_iter().map(|i| self.entries[i].id).collect()
    }

    /// The row an indented line `id` belongs to.
    #[must_use]
    pub fn row_of(&self, id: ObjectId) -> Option<ObjectId> {
        let index = self.index_of(id)?;
        let lines: Vec<Line> = self.entries.iter().map(|e| e.line.clone()).collect();
        crate::reading::row_of(&lines, index).map(|i| self.entries[i].id)
    }

    /// This document's view and id counter, with `entries` and their reading.
    fn with_entries(&self, entries: Vec<Entry>) -> Document {
        let lines: Vec<Line> = entries.iter().map(|e| e.line.clone()).collect();
        let reading = read(&lines).answered(&self.reading);
        Document {
            displays: displays(&lines, &reading, &self.window()),
            seen: self.seen,
            reading,
            entries,
            view: self.view.clone(),
            next_id: self.next_id,
        }
    }

    // ---- what the lines mean ------------------------------------------------------------

    #[must_use]
    pub fn view(&self) -> &ViewState {
        &self.view
    }

    /// A change of view (a `range` typed, another mode) also forgets what was last seen: the
    /// app tells again from the new view.
    #[must_use]
    pub fn with_view(&self, view: ViewState) -> Document {
        if view == self.view {
            return self.clone();
        }
        Document { view, seen: None, ..self.clone() }.searched_again(self.window())
    }

    /// This document with the views showing `shown` (x, y, z): the rows that search what's
    /// shown (`solve`'s numeric roots, planar equilibria) are answered over it.
    #[must_use]
    pub fn seeing(&self, shown: [(f64, f64); 3]) -> Document {
        if self.is_seeing(shown) {
            return self.clone();
        }
        Document { seen: Some(shown), ..self.clone() }.searched_again(self.window())
    }

    /// The ranges the numeric searches cover: in the plane what the views show, in space the
    /// 3D box.
    pub(crate) fn window(&self) -> Window {
        Window::of(&self.view, self.seen)
    }

    /// This document, whose displays were made over `before`, with the searched rows
    /// answered over its own window.
    fn searched_again(mut self, before: Window) -> Document {
        if before != self.window() {
            let lines: Vec<Line> = self.entries.iter().map(|e| e.line.clone()).collect();
            self.displays = displays_again(&lines, &self.reading, &self.displays, &self.window());
        }
        self
    }

    /// Each line with its id and what it means, in order.
    fn items(&self) -> impl Iterator<Item = (&Entry, &Item)> {
        self.entries.iter().zip(self.reading.lines()).map(|(e, r)| (e, &r.item))
    }

    #[must_use]
    pub fn plot(&self, id: ObjectId) -> Option<&Plot> {
        match &self.reading_of(id)?.item {
            Item::Plot(plot) => Some(plot),
            _ => None,
        }
    }

    /// Every plot (a line that draws) with its line's id, in order.
    pub fn plots(&self) -> impl Iterator<Item = (ObjectId, &Plot)> {
        self.items().filter_map(|(e, item)| match item {
            Item::Plot(plot) => Some((e.id, plot.as_ref())),
            _ => None,
        })
    }

    /// Every plot that's drawn (not hidden), in order.
    pub fn visible_plots(&self) -> impl Iterator<Item = (ObjectId, &Plot)> {
        self.plots().filter(|(id, _)| !self.is_hidden(*id))
    }

    #[must_use]
    pub fn is_hidden(&self, id: ObjectId) -> bool {
        self.line(id).is_some_and(|line| line.hidden)
    }

    /// A new document with line `id` hidden or shown. `None` if there's no such line.
    #[must_use]
    pub fn with_hidden(&self, id: ObjectId, hidden: bool) -> Option<Document> {
        let line = Line { hidden, ..self.line(id)?.clone() };
        self.with_line(id, line)
    }

    /// No lines, the same view. Ids still aren't reused afterwards.
    #[must_use]
    pub fn cleared(&self) -> Document {
        self.with_entries(Vec::new())
    }

    /// No lines and the default view, like a new document, but with this document's id
    /// counter: ids stay unique across `new` and `open` in one session.
    #[must_use]
    pub fn blank(&self) -> Document {
        Document { next_id: self.next_id, ..Document::default() }
    }

    /// The same plots in the same order (and hidden alike), the same
    /// definitions and sliders (in any order) and the same view, whatever their ids: what a
    /// file records.
    #[must_use]
    pub fn same_content(&self, other: &Document) -> bool {
        let by_name = |doc: &Document| -> BTreeMap<String, (Definition, Option<SliderRange>)> {
            let entries = doc.definitions().into_iter();
            entries.map(|e| (e.definition.name().to_string(), (e.definition, e.slider_range))).collect()
        };
        let shown = |doc: &Document| -> Vec<(Item, bool)> {
            doc.items()
                .filter(|(_, item)| matches!(item, Item::Plot(_)))
                .map(|(e, item)| (item.clone(), e.line.hidden))
                .collect()
        };
        self.view == other.view && shown(self) == shown(other) && by_name(self) == by_name(other)
    }

    // ---- definitions --------------------------------------------------------------------

    /// Every definition line that works, in order.
    #[must_use]
    pub fn definitions(&self) -> Vec<DefinitionEntry> {
        self.items()
            .filter_map(|(e, item)| match item {
                Item::Definition(definition) => Some(DefinitionEntry {
                    id: e.id,
                    definition: definition.clone(),
                    slider_range: e.line.slider,
                }),
                _ => None,
            })
            .collect()
    }

    /// The definitions, worked out: what formulas are read against.
    #[must_use]
    pub fn resolved(&self) -> &Definitions {
        self.reading.resolved()
    }

    #[must_use]
    pub fn definition(&self, id: ObjectId) -> Option<&Definition> {
        match &self.reading_of(id)?.item {
            Item::Definition(definition) => Some(definition),
            _ => None,
        }
    }

    #[must_use]
    pub fn definition_named(&self, name: &str) -> Option<(ObjectId, &Definition)> {
        self.items().find_map(|(e, item)| match item {
            Item::Definition(definition) if definition.name() == name => Some((e.id, definition)),
            _ => None,
        })
    }

    /// A new document with `definition` added as a line at the end, and its id. Refused (the
    /// command bar's rule) if the definitions wouldn't work out.
    pub fn add_definition(
        &self,
        definition: Definition,
        line: Line,
    ) -> Result<(Document, ObjectId), Rejected> {
        let mut list = self.working_definitions();
        list.push(definition);
        Definitions::new(&list).map_err(Rejected::Definitions)?;
        let (doc, id) = self.push_line(line);
        self.unless_broken(doc).map(|doc| (doc, id))
    }

    /// A new document with definition line `id` changed to `definition` (its id, position
    /// and style kept; a slider's range stays while it's still a plain number). `Ok(None)` if
    /// there's no such definition. Refused if the definitions wouldn't work out, or if a
    /// line that works would stop working; but a constant may become complex under a line
    /// that needs a real number, which then says so (values.md, decision 17).
    pub fn replace_definition(
        &self,
        id: ObjectId,
        definition: Definition,
    ) -> Result<Option<Document>, Rejected> {
        let (Some(old), Some(line)) = (self.definition(id), self.line(id)) else { return Ok(None) };
        let list: Vec<Definition> = self
            .working_definitions()
            .into_iter()
            .map(|d| if d.name() == old.name() { definition.clone() } else { d })
            .collect();
        Definitions::new(&list).map_err(Rejected::Definitions)?;
        let slider = line.slider.filter(|range| range.fits(&definition));
        let new_line = Line { text: definition.to_string(), slider, ..line.clone() };
        let doc = self.with_line(id, new_line).expect("the line exists");
        if doc.resolved().complex_value(definition.name()).is_some() {
            return Ok(Some(doc));
        }
        self.unless_broken(doc).map(Some)
    }

    /// A new document with the slider range of definition `id` set. `None` if there's no such
    /// definition, or it hasn't the slider (or two) that `range` is for.
    #[must_use]
    pub fn with_slider_range(&self, id: ObjectId, range: SliderRange) -> Option<Document> {
        if !range.fits(self.definition(id)?) {
            return None;
        }
        let line = Line { slider: Some(range), ..self.line(id)?.clone() };
        self.with_line(id, line)
    }

    /// A new document without definition line `id`. `Ok(None)` if there's no such
    /// definition. Refused if the other definitions wouldn't work out, or a line that works
    /// would stop working.
    pub fn remove_definition(&self, id: ObjectId) -> Result<Option<Document>, Rejected> {
        let Some(old) = self.definition(id) else { return Ok(None) };
        let list: Vec<Definition> =
            self.working_definitions().into_iter().filter(|d| d.name() != old.name()).collect();
        Definitions::new(&list).map_err(Rejected::Definitions)?;
        let doc = self.remove_line(id).expect("the line exists");
        self.unless_broken(doc).map(Some)
    }

    /// The definitions that work now (the command bar checks a change against these, so a
    /// broken line someone is still typing doesn't block it).
    fn working_definitions(&self) -> Vec<Definition> {
        self.definitions().into_iter().map(|e| e.definition).collect()
    }

    /// `changed`, unless a line that works here (a plot, a formula row or a definition)
    /// doesn't there: then the lines that would break, each with its error.
    fn unless_broken(&self, changed: Document) -> Result<Document, Rejected> {
        let broken: Vec<(String, String)> = self
            .items()
            .filter_map(|(e, before)| {
                let label = match before {
                    Item::Plot(plot) => plot.label(),
                    Item::Function(text) => text.clone(),
                    Item::Solve { call, .. } => call.clone(),
                    _ => return None,
                };
                changed.reading_of(e.id)?.item.failure().map(|message| (label, message))
            })
            .collect();
        if broken.is_empty() { Ok(changed) } else { Err(Rejected::Plots(broken)) }
    }
}
