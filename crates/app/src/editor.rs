//! The editor (E3): the document's lines, one row each, like a code editor.
//!
//! ```text
//!  1 ● a = 2                      the line number, the gutter, the line's text
//!  2   z = x^2 + a*y^2            a formula row: no dot
//!  3 ○     plot                   indented by padding; a ring: hidden
//!  5 ⚠ z = f(x, q)
//!        uses q, which isn't …    an error's message, under its line
//!  6                              the empty slot: typing here adds a line
//! ```
//!
//! Each frame the editor reads a plain snapshot of the rows from the document, draws them,
//! and then asks for what the user did, through `Session` and the pure actions in
//! `document::actions`. Typing takes effect as you type, so a row's text box is simply
//! filled from the document every frame: nothing typed is kept here. The only state is
//! where the cursor goes next, the empty slot's text, and the gestures that make the
//! edits of one line (or one color pick) one undo step.
//!
//! Keys that act on lines (Enter, Backspace at the start, Tab, ↑/↓, …) are decided by the
//! pure `editor_keys::edit_for`, before the line's text box sees them.

use std::collections::BTreeMap;
use std::sync::Arc;

use document::actions::Subplot;
use document::display::Display;
use document::reading::Item;
use document::{Color, Gesture, ObjectId, Plane, Session, actions};
use eframe::egui;

use crate::display_column;
use crate::editor_keys::{Caret, Edit, Key, LineShape, edit_for};
use crate::highlight;
use crate::messages::{self, Severity};
use crate::syntax::Names;

/// A line's text box's name for screen readers (and tests): `Line 3`.
pub fn line_name(number: usize) -> String {
    format!("Line {number}")
}
/// The empty slot's name for screen readers (and tests).
pub const SLOT_NAME: &str = "New line";
const SLOT_HINT: &str = "type here: z = x*y, a = 2, plot y = x^2 …";

const ERROR: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
/// Points per indent level.
const INDENT_WIDTH: f32 = 18.0;
const NUMBER_WIDTH: f32 = 26.0;
const GUTTER_WIDTH: f32 = 16.0;
const PLUS_WIDTH: f32 = 18.0;
/// The display column: this share of the editor's width, within these limits.
const COLUMN_SHARE: f32 = 0.5;
const MIN_COLUMN: f32 = 140.0;
const MAX_COLUMN: f32 = 600.0;

#[derive(Debug, Default)]
pub struct Editor {
    /// What's typed in the empty slot (it becomes a line at its first character).
    slot: String,
    /// A key pressed in the slot while nothing had the keyboard (`press_in_slot`).
    slot_key: Option<Key>,
    /// The line being typed in, and the gesture that makes its edits one undo step.
    typing: Option<(ObjectId, Gesture)>,
    /// The line whose color is being picked, and its gesture.
    coloring: Option<(ObjectId, Gesture)>,
    /// Where the cursor goes when the rows are next drawn.
    focus_next: Option<Focus>,
    /// Whether one of the editor's text boxes had the keyboard last frame (so Ctrl+Z is
    /// the document's undo, not the text box's).
    has_focus: bool,
}

/// Where the cursor goes: a line (`None`: the slot), with the characters `from..to`
/// selected (a plain cursor when they're equal).
#[derive(Debug, Clone, Copy)]
struct Focus {
    line: Option<ObjectId>,
    from: usize,
    to: usize,
}

impl Focus {
    fn at(line: Option<ObjectId>, column: usize) -> Focus {
        Focus { line, from: column, to: column }
    }
}

/// One row, as read from the document.
struct Row {
    id: ObjectId,
    indent: u8,
    /// A formula row (a working `z = …` or `plot …` at indent 0): it has a "+".
    drawable: bool,
    /// A grid's row, in a view its points are in: it has the button that fits it to the view.
    grid: bool,
    text: String,
    mark: Mark,
    /// Where the line's parse error is, in characters of `text`.
    error_at: Option<usize>,
    warning: Option<String>,
    /// A small note under the line: a tangent's plane, or a hessdet's D, worked out.
    note: Option<String>,
    /// What the view said about how it drew the line's plot: a widened contour interval.
    drawn: Option<String>,
    /// The row's type, under its display (R3h): `f : ℝ² → ℝ`; `None` when it has none or
    /// `types off` hides it.
    caption: Option<String>,
    /// What the display column shows beside the row.
    display: Display,
}

/// What the gutter shows.
enum Mark {
    None,
    Dot { color: Color, hidden: bool },
    Error(String),
}

/// What the user asked for while the rows were drawn; done after drawing.
enum Todo {
    SetText(ObjectId, String),
    /// A display was clicked: the cursor goes to its row, at the end of the text.
    Focus(ObjectId),
    Key(Edit),
    Paste(ObjectId, usize, String),
    /// Several lines pasted into the empty slot: they're added at the end.
    PasteNew(String),
    AddLine(String),
    ToggleHidden(ObjectId, bool),
    SetColor(ObjectId, Color),
    /// A pick from a row's "+" menu.
    AddSubplot(ObjectId, Subplot),
    /// A grid row's button: the view's ranges become its corners.
    GridToView(ObjectId),
}

impl Editor {
    /// Press `key` in the empty slot on the next frame: the app gives it Enter and Tab when
    /// nothing has the keyboard (as when the program starts), so line 1 is a line like any.
    pub fn press_in_slot(&mut self, key: Key) {
        self.slot_key = Some(key);
    }

    /// Did one of the editor's text boxes have the keyboard last frame?
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    /// `notes`: what the viewport said about how each plot was drawn (see `Viewport::notes`);
    /// `shown`: the range of each axis the view shows (`Viewport::shown_ranges`), which the
    /// "+" menu writes a search's guards from.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        session: &mut Session,
        notes: &BTreeMap<ObjectId, String>,
        shown: [(f64, f64); 3],
    ) {
        let rows = rows(session, notes);
        let names = defined_names(session);
        let column = display_column_width(ui);
        let shapes: Vec<LineShape> =
            rows.iter().map(|r| LineShape { indent: r.indent, chars: r.text.chars().count() }).collect();
        let mut todo = Vec::new();
        let mut has_focus = false;

        for (index, row) in rows.iter().enumerate() {
            let id = text_id(Some(row.id));
            let focus_here = self.take_focus(ui.ctx(), Some(row.id), id);
            if focus_here || ui.ctx().memory(|m| m.has_focus(id)) {
                has_focus = true;
                todo.extend(keys(ui, id, &shapes, index, row.id));
            }
            let mut text = row.text.clone();
            let in_column = display_column::has_cell(&row.display);
            let line = ui.horizontal(|ui| {
                let number = egui::RichText::new((index + 1).to_string()).monospace().weak();
                ui.add_sized([NUMBER_WIDTH, 18.0], egui::Label::new(number));
                gutter(ui, row, &mut todo);
                ui.add_space(INDENT_WIDTH * f32::from(row.indent));
                let mut colored = colored_layouter(&names, row.indent > 0, row_error(row).and(row.error_at));
                let spacing = ui.spacing().item_spacing.x;
                if !row.drawable && !row.grid && !in_column {
                    ui.add(line_box(&mut text, id, &mut colored)).accessible_name(line_name(index + 1));
                    return None;
                }
                // the text box leaves room at the right for the "+" and the display column
                let reserved = PLUS_WIDTH + spacing + if in_column { column + spacing } else { 0.0 };
                let width = (ui.available_width() - reserved).max(0.0);
                ui.add(line_box(&mut text, id, &mut colored).desired_width(width))
                    .accessible_name(line_name(index + 1));
                let spot = ui.allocate_exact_size(egui::vec2(PLUS_WIDTH, 18.0), egui::Sense::hover()).0;
                if in_column {
                    let cell = egui::Id::unique(("display", row.id));
                    if display_column::show(ui, cell, column, &row.display, row.caption.as_deref()) {
                        todo.push(Todo::Focus(row.id));
                    }
                }
                (row.drawable || row.grid).then_some(spot)
            });
            if let Some(spot) = line.inner {
                let focused = ui.ctx().memory(|m| m.has_focus(id));
                if row.grid {
                    fit_grid(ui, spot, line.response.rect, focused, row.id, index + 1, &mut todo);
                } else {
                    plus(ui, spot, line.response.rect, focused, row.id, index + 1, session, &mut todo);
                }
            }
            if text != row.text {
                todo.push(Todo::SetText(row.id, text));
            }
            // an error shows in the column, so it isn't repeated under the row
            let under = [
                row_error(row).filter(|_| !in_column).map(|e| (e, Severity::Error)),
                row.warning.clone().map(|w| (w, Severity::Warning)),
                row.note.clone().map(|n| (n, Severity::Note)),
                row.drawn.clone().map(|n| (n, Severity::Note)),
            ];
            for (n, (message, severity)) in under.into_iter().flatten().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space(NUMBER_WIDTH + GUTTER_WIDTH + 2.0 * ui.spacing().item_spacing.x);
                    ui.add_space(INDENT_WIDTH * f32::from(row.indent));
                    messages::show(ui, egui::Id::unique(("message", row.id, n)), severity, &message);
                });
            }
        }

        // the empty slot after the last line
        let id = text_id(None);
        let focus_here = self.take_focus(ui.ctx(), None, id);
        if focus_here || ui.ctx().memory(|m| m.has_focus(id)) {
            has_focus = true;
            if let Some(text) = take_paste(ui) {
                todo.push(Todo::PasteNew(text));
            }
            if let Some(edit) = slot_keys(ui, &shapes) {
                todo.push(Todo::Key(edit));
            }
        }
        // a key the app gave the slot because nothing had the keyboard (`press_in_slot`)
        if let Some(key) = self.slot_key.take()
            && let Some(edit) = edit_for(key, &shapes, Caret { line: shapes.len(), column: 0 })
        {
            todo.push(Todo::Key(edit));
        }
        ui.horizontal(|ui| {
            let number = egui::RichText::new((rows.len() + 1).to_string()).monospace().weak();
            ui.add_sized([NUMBER_WIDTH, 18.0], egui::Label::new(number));
            ui.add_space(GUTTER_WIDTH);
            let mut colored = colored_layouter(&names, false, None);
            ui.add(line_box(&mut self.slot, id, &mut colored).hint_text(SLOT_HINT))
                .accessible_name(SLOT_NAME);
        });
        if !self.slot.is_empty() {
            todo.push(Todo::AddLine(std::mem::take(&mut self.slot)));
        }

        self.has_focus = has_focus;
        let line_at = |i: usize| rows.get(i).map(|r| r.id);
        for item in todo {
            self.carry_out(item, session, &line_at, shown);
        }
    }

    /// If the cursor was sent to this text box (`line`; `None`: the slot), put it there.
    fn take_focus(&mut self, ctx: &egui::Context, line: Option<ObjectId>, id: egui::Id) -> bool {
        match self.focus_next {
            Some(Focus { line: target, from, to }) if target == line => {
                self.focus_next = None;
                ctx.memory_mut(|m| m.request_focus(id));
                let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                let range = egui::text::CCursorRange::two(
                    egui::text::CCursor::new(from),
                    egui::text::CCursor::new(to),
                );
                state.cursor.set_char_range(Some(range));
                state.store(ctx, id);
                true
            }
            _ => false,
        }
    }

    fn carry_out(
        &mut self,
        todo: Todo,
        session: &mut Session,
        line_at: &impl Fn(usize) -> Option<ObjectId>,
        shown: [(f64, f64); 3],
    ) {
        match todo {
            Todo::Focus(id) => {
                self.typing = None;
                let end = session.doc().line(id).map_or(0, |l| l.text.chars().count());
                self.focus_next = Some(Focus::at(Some(id), end));
            }
            Todo::SetText(id, text) => {
                let gesture = match self.typing {
                    Some((typing, gesture)) if typing == id => gesture,
                    _ => session.begin_gesture(),
                };
                self.typing = Some((id, gesture));
                session.apply_in(gesture, |doc| actions::set_line_text(doc, id, &text));
            }
            Todo::AddLine(text) => {
                // the first characters typed in the slot; the rest of the typing joins them
                let gesture = session.begin_gesture();
                let count = session.doc().entries().len();
                let id = session.apply_in(gesture, |doc| actions::insert_line(doc, count, 0, &text));
                self.typing = Some((id, gesture));
                self.focus_next = Some(Focus::at(Some(id), text.chars().count()));
            }
            Todo::Key(edit) => {
                self.typing = None;
                match edit {
                    Edit::Split { line, column } => {
                        let Some(id) = line_at(line) else { return };
                        if let Some(new) = session.apply(|doc| actions::split_line(doc, id, column)) {
                            self.focus_next = Some(Focus::at(Some(new), 0));
                        }
                    }
                    Edit::AddBlankLine => {
                        let count = session.doc().entries().len();
                        let _ = session.apply(|doc| actions::insert_line(doc, count, 0, ""));
                        // the cursor stays in the empty slot, now below the new line
                        self.focus_next = Some(Focus::at(None, 0));
                    }
                    Edit::StartLine { indent } => {
                        let count = session.doc().entries().len();
                        let id = session.apply(|doc| actions::insert_line(doc, count, indent, ""));
                        self.focus_next = Some(Focus::at(Some(id), 0));
                    }
                    Edit::JoinWithPrevious { line } => {
                        let Some(id) = line_at(line) else { return };
                        if let Some((above, column)) =
                            session.apply(|doc| actions::join_with_previous(doc, id))
                        {
                            self.focus_next = Some(Focus::at(Some(above), column));
                        }
                    }
                    Edit::SetIndent { line, indent } => {
                        let Some(id) = line_at(line) else { return };
                        session.apply(|doc| actions::set_indent(doc, id, indent));
                    }
                    Edit::MoveTo(Caret { line, column }) => {
                        self.focus_next = Some(Focus::at(line_at(line), column))
                    }
                }
            }
            Todo::Paste(id, column, text) => {
                self.typing = None;
                if let Some(caret) = session.apply(|doc| actions::paste(doc, id, column, &text)) {
                    self.focus_next = Some(Focus::at(Some(caret.0), caret.1));
                }
            }
            Todo::PasteNew(text) => {
                self.typing = None;
                let count = session.doc().entries().len();
                let caret = session.apply(|doc| {
                    let added = actions::insert_line(doc, count, 0, "");
                    actions::paste(&added.doc, added.value, 0, &text)
                });
                if let Some((line, column)) = caret {
                    self.focus_next = Some(Focus::at(Some(line), column));
                }
            }
            Todo::ToggleHidden(id, hidden) => session.apply(|doc| actions::set_hidden(doc, id, hidden)),
            Todo::SetColor(id, color) => {
                let gesture = match self.coloring {
                    Some((coloring, gesture)) if coloring == id => gesture,
                    _ => session.begin_gesture(),
                };
                self.coloring = Some((id, gesture));
                session.apply_in(gesture, |doc| actions::set_color(doc, id, color));
            }
            Todo::GridToView(id) => {
                self.typing = None;
                session.apply(|doc| actions::grid_to_view(doc, id, shown));
            }
            Todo::AddSubplot(row, way) => {
                self.typing = None;
                let Some(new) = session.apply(|doc| actions::add_subplot(doc, row, way, shown)) else {
                    return;
                };
                let text = session.doc().line(new).map_or(String::new(), |l| l.text.clone());
                let end = text.chars().count();
                let (from, to) = point_of(&text).unwrap_or((end, end));
                self.focus_next = Some(Focus { line: Some(new), from, to });
            }
        }
    }
}

/// The rows, read from the document.
fn rows(session: &Session, notes: &BTreeMap<ObjectId, String>) -> Vec<Row> {
    let doc = session.doc();
    doc.entries()
        .iter()
        .map(|entry| {
            let reading = doc.reading_of(entry.id).expect("every line has a reading");
            let line = &entry.line;
            let (mark, note) = match &reading.item {
                Item::Plot(plot) => (
                    Mark::Dot { color: line.color, hidden: line.hidden },
                    plot.tangent_plane()
                        .map(|t| t.plane.text.clone())
                        .or_else(|| plot.hessdet_of().map(|h| format!("D = {}", h.d_shown))),
                ),
                Item::Error(message) => (Mark::Error(message.clone()), None),
                Item::Blank
                | Item::Comment
                | Item::Definition(_)
                | Item::Function(_)
                | Item::Solve { .. }
                | Item::Unanswered(_) => (Mark::None, None),
            };
            // a `critical(…)` row draws itself: nothing to add under it
            let drawable = line.indent == 0
                && document::vector_rows::is_drawable_row(doc, entry.id)
                && doc.plot(entry.id).is_none_or(|p| p.space_of().is_none());
            Row {
                id: entry.id,
                indent: line.indent,
                drawable,
                grid: !matches!(doc.view().plane(), Some(Plane::Xz | Plane::Yz))
                    && actions::grid_line(doc, entry.id).is_some(),
                text: line.text.clone(),
                mark,
                error_at: reading.error_at,
                warning: reading.warning.clone(),
                note,
                drawn: notes.get(&entry.id).cloned(),
                caption: document::display::type_caption(doc, entry.id),
                display: doc.display_of(entry.id).cloned().unwrap_or(Display::Nothing),
            }
        })
        .collect()
}

/// A line's error message, if it has one and isn't blank (an empty line being typed isn't
/// worth a message).
fn row_error(row: &Row) -> Option<String> {
    match &row.mark {
        Mark::Error(message) if !row.text.trim().is_empty() => Some(message.clone()),
        Mark::Error(_) | Mark::None | Mark::Dot { .. } => None,
    }
}

/// Where a tangent line's point is, in characters, so it can be selected for typing over:
/// `tangent at (0, 0)` → the `0, 0` inside the parentheses, `tangent at 0` → the `0`.
/// `None` for a line with no ` at `. A plane's guards after it (R3d3) aren't the point.
pub fn point_of(text: &str) -> Option<(usize, usize)> {
    let text = mathcore::split_restrictions(text).0;
    let at = text.find(" at ")? + " at ".len();
    let point = &text[at..];
    let start = text[..at].chars().count();
    let length = point.chars().count();
    if point.starts_with('(') && point.ends_with(')') && length >= 2 {
        Some((start + 1, start + length - 1))
    } else {
        Some((start, start + length))
    }
}

/// How wide the display column is: a share of the editor, between a width a fraction fits in
/// and one that wastes the row.
fn display_column_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() * COLUMN_SHARE).clamp(MIN_COLUMN, MAX_COLUMN)
}

fn text_id(line: Option<ObjectId>) -> egui::Id {
    egui::Id::unique(("editor line", line))
}

type Layouter<'a> = dyn FnMut(&egui::Ui, &dyn egui::TextBuffer, f32) -> Arc<egui::Galley> + 'a;

/// How a row's text is laid out: colored by `syntax` (`indented`: a drawing line, whose words
/// are keywords), with a parse error's position
/// underlined.
fn colored_layouter(
    names: &Names,
    indented: bool,
    error: Option<usize>,
) -> impl FnMut(&egui::Ui, &dyn egui::TextBuffer, f32) -> Arc<egui::Galley> + '_ {
    move |ui, text, _wrap_width| {
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let line_height = ui.fonts_mut(|f| f.row_height(&font)) + ui.spacing().extra_text_line_spacing;
        let job = highlight::layout_job(
            text.as_str(),
            names,
            indented,
            error,
            &font,
            ui.visuals().text_color(),
            line_height,
        );
        ui.fonts_mut(|f| f.layout_job(job))
    }
}

/// The names the user defined, for coloring.
fn defined_names(session: &Session) -> Names {
    let mut names = Names::default();
    for entry in session.doc().definitions() {
        let set = if entry.definition.is_function() { &mut names.functions } else { &mut names.variables };
        let _ = set.insert(entry.definition.name().to_string());
    }
    names
}

/// A line's text box: one line, monospace, filling the row. Tab and Enter are the editor's.
fn line_box<'t>(text: &'t mut String, id: egui::Id, layouter: &'t mut Layouter<'_>) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(text)
        .id(id)
        .font(egui::TextStyle::Monospace)
        .layouter(layouter)
        .desired_width(f32::INFINITY)
        .lock_focus(true)
        .return_key(None)
        .frame(egui::Frame::NONE)
}

/// The gutter: a line's dot (click: hide or show; right click: pick its color), ⚠ for an
/// error, or nothing.
fn gutter(ui: &mut egui::Ui, row: &Row, todo: &mut Vec<Todo>) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(GUTTER_WIDTH, 16.0), egui::Sense::click());
    match &row.mark {
        Mark::None => {}
        Mark::Error(message) => {
            warning_sign(ui.painter(), rect.center(), ERROR);
            let _ = response.on_hover_text(message);
        }
        Mark::Dot { color, hidden } => {
            let [r, g, b] = color.map(|c| (c * 255.0).round() as u8);
            let color32 = egui::Color32::from_rgb(r, g, b);
            if *hidden {
                ui.painter().circle_stroke(rect.center(), 4.5, egui::Stroke::new(1.5, color32));
            } else {
                ui.painter().circle_filled(rect.center(), 5.0, color32);
            }
            let (verb, tip) = if *hidden {
                ("Show", "Hidden: click to draw it")
            } else {
                ("Hide", "Click to hide; right click for its color")
            };
            let response = response.on_hover_text(tip).accessible_name(format!("{verb} {}", row.text));
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                todo.push(Todo::ToggleHidden(row.id, !hidden));
            }
            response.context_menu(|ui| {
                let mut picked = color32;
                if egui::color_picker::color_picker_color32(
                    ui,
                    &mut picked,
                    egui::color_picker::Alpha::Opaque,
                ) {
                    let [r, g, b, _] = picked.to_array();
                    todo.push(Todo::SetColor(row.id, document::rgb(r, g, b)));
                }
            });
        }
    }
}

/// A formula row's "+" (at `spot`, in the row `row_rect`): shown while the mouse is over
/// the row, the cursor is in it, or its menu is open. The menu lists the ways the row can
/// be drawn that it isn't drawn already (`subplot_choices`, worked out only while it's
/// open); picking one adds it as an indented line.
#[allow(clippy::too_many_arguments)] // plain inputs of one row's widget
fn plus(
    ui: &mut egui::Ui,
    spot: egui::Rect,
    row_rect: egui::Rect,
    focused: bool,
    row: ObjectId,
    number: usize,
    session: &Session,
    todo: &mut Vec<Todo>,
) {
    let menu_id = egui::Id::unique(("subplot menu", row));
    let open = egui::Popup::is_id_open(ui.ctx(), menu_id);
    if !(open || focused || ui.rect_contains_pointer(row_rect)) {
        return;
    }
    // Painted over the spot the row kept for it, without laying out a widget: a button's own
    // size can come out wider than the spot, which made the row wider than the sidebar, so
    // the sidebar grew to fit it, every frame (the sidebar drifted over the view).
    let button = ui
        .interact(spot, egui::Id::unique(("subplot plus", row)), egui::Sense::click())
        .on_hover_text("Draw this formula another way")
        .accessible_name(plus_name(number));
    let visuals = ui.style().interact_selectable(&button, open);
    let square = egui::Rect::from_center_size(spot.center(), egui::vec2(16.0, 16.0));
    ui.painter().rect(square, 3.0, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    ui.painter().text(
        square.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        egui::FontId::monospace(13.0),
        visuals.text_color(),
    );
    if button.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    egui::Popup::menu(&button).id(menu_id).show(|ui| {
        let choices = actions::subplot_choices(session.doc(), row);
        if choices.is_empty() {
            ui.label(egui::RichText::new("already drawn every way it can be").weak());
        }
        for way in choices {
            if ui.button(way.name()).clicked() {
                todo.push(Todo::AddSubplot(row, way));
            }
        }
    });
}

/// A grid row's button, in the "+" button's place and shown when it would be: the view's
/// ranges become the grid's corners.
fn fit_grid(
    ui: &mut egui::Ui,
    spot: egui::Rect,
    row_rect: egui::Rect,
    focused: bool,
    row: ObjectId,
    number: usize,
    todo: &mut Vec<Todo>,
) {
    if !(focused || ui.rect_contains_pointer(row_rect)) {
        return;
    }
    let button = ui
        .interact(spot, egui::Id::unique(("grid fit", row)), egui::Sense::click())
        .on_hover_text("Set the grid's corners to what the view shows")
        .accessible_name(fit_name(number));
    let visuals = ui.style().interact(&button);
    let square = egui::Rect::from_center_size(spot.center(), egui::vec2(16.0, 16.0));
    ui.painter().rect(square, 3.0, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    // four corners of a frame, painted: the fonts have no such sign
    let stroke = egui::Stroke::new(1.5, visuals.text_color());
    let frame = square.shrink(3.5);
    for (corner, x, y) in [
        (frame.left_top(), 3.0, 3.0),
        (frame.right_top(), -3.0, 3.0),
        (frame.left_bottom(), 3.0, -3.0),
        (frame.right_bottom(), -3.0, -3.0),
    ] {
        ui.painter().line_segment([corner, corner + egui::vec2(x, 0.0)], stroke);
        ui.painter().line_segment([corner, corner + egui::vec2(0.0, y)], stroke);
    }
    if button.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if button.clicked() {
        todo.push(Todo::GridToView(row));
    }
}

/// A grid row's button's name for screen readers (and tests): `Fit grid on line 1`.
pub fn fit_name(number: usize) -> String {
    format!("Fit grid on line {number}")
}

/// A row's "+" button's name for screen readers (and tests): `Draw line 3`.
pub fn plus_name(number: usize) -> String {
    format!("Draw line {number}")
}

/// ⚠, painted: egui's built-in fonts don't have the character.
fn warning_sign(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let (half, top, bottom) = (6.0, center.y - 6.0, center.y + 5.0);
    let corners = vec![
        egui::pos2(center.x, top),
        egui::pos2(center.x + half, bottom),
        egui::pos2(center.x - half, bottom),
    ];
    painter.add(egui::Shape::convex_polygon(corners, color, egui::Stroke::NONE));
    let mark = egui::FontId::proportional(9.0);
    painter.text(
        egui::pos2(center.x, center.y + 0.5),
        egui::Align2::CENTER_CENTER,
        "!",
        mark,
        egui::Color32::BLACK,
    );
}

/// The keys the editor handles for line `index` (whose text box is `id` and has the
/// keyboard), taken before the text box sees them.
fn keys(ui: &egui::Ui, id: egui::Id, shapes: &[LineShape], index: usize, line: ObjectId) -> Vec<Todo> {
    let column = egui::text_edit::TextEditState::load(ui.ctx(), id)
        .and_then(|s| s.cursor.char_range())
        .map_or(0, |range| range.primary.index.0);
    let caret = Caret { line: index, column };
    let mut todo = Vec::new();
    if let Some(text) = take_paste(ui) {
        todo.push(Todo::Paste(line, column, text));
    }
    if let Some(edit) = take_key(ui, shapes, caret) {
        todo.push(Todo::Key(edit));
    }
    todo
}

/// The keys the editor handles in the empty slot.
fn slot_keys(ui: &egui::Ui, shapes: &[LineShape]) -> Option<Edit> {
    take_key(ui, shapes, Caret { line: shapes.len(), column: 0 })
}

/// The first key pressed this frame that makes an edit at `caret`, taken out of the input
/// so the text box doesn't also act on it. Tab is always taken: it never moves focus out.
fn take_key(ui: &egui::Ui, shapes: &[LineShape], caret: Caret) -> Option<Edit> {
    use egui::{Key as K, Modifiers as M};
    let keys = [
        (M::NONE, K::Enter, Key::Enter),
        (M::NONE, K::Backspace, Key::Backspace),
        (M::NONE, K::Delete, Key::Delete),
        (M::SHIFT, K::Tab, Key::ShiftTab),
        (M::NONE, K::Tab, Key::Tab),
        (M::NONE, K::ArrowUp, Key::Up),
        (M::NONE, K::ArrowDown, Key::Down),
    ];
    for (modifiers, key, editor_key) in keys {
        let pressed = ui.input(|i| i.key_pressed(key) && i.modifiers.matches_exact(modifiers));
        if !pressed {
            continue;
        }
        let edit = edit_for(editor_key, shapes, caret);
        if edit.is_some() || matches!(editor_key, Key::Tab | Key::ShiftTab) {
            ui.ctx().input_mut(|i| i.consume_key(modifiers, key));
        }
        if edit.is_some() {
            return edit;
        }
    }
    None
}

/// A paste of several lines, taken out of the input (a text box would make it one line).
fn take_paste(ui: &egui::Ui) -> Option<String> {
    ui.ctx().input_mut(|i| {
        let index =
            i.events.iter().position(|e| matches!(e, egui::Event::Paste(text) if text.contains('\n')))?;
        match i.events.remove(index) {
            egui::Event::Paste(text) => Some(text),
            _ => unreachable!("the event at `index` is a paste"),
        }
    })
}
