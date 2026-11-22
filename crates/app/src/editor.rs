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

use document::reading::Item;
use document::{Color, Gesture, ObjectId, Session, actions};
use eframe::egui;

use crate::editor_keys::{Caret, Edit, Key, LineShape, edit_for};

/// A line's text box's name for screen readers (and tests): `Line 3`.
pub fn line_name(number: usize) -> String {
    format!("Line {number}")
}
/// The empty slot's name for screen readers (and tests).
pub const SLOT_NAME: &str = "New line";
const SLOT_HINT: &str = "type here: z = x*y, a = 2, plot y = x^2 …";

const ERROR: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
const WARNING: egui::Color32 = egui::Color32::from_rgb(0xF0, 0xC0, 0x40);
/// Points per indent level.
const INDENT_WIDTH: f32 = 18.0;
const NUMBER_WIDTH: f32 = 26.0;
const GUTTER_WIDTH: f32 = 16.0;

#[derive(Debug, Default)]
pub struct Editor {
    /// What's typed in the empty slot (it becomes a line at its first character).
    slot: String,
    /// The line being typed in, and the gesture that makes its edits one undo step.
    typing: Option<(ObjectId, Gesture)>,
    /// The line whose color is being picked, and its gesture.
    coloring: Option<(ObjectId, Gesture)>,
    /// Where the cursor goes when the rows are next drawn: a line (`None`: the slot) and a
    /// column.
    focus_next: Option<(Option<ObjectId>, usize)>,
    /// Whether one of the editor's text boxes had the keyboard last frame (so Ctrl+Z is
    /// the document's undo, not the text box's).
    has_focus: bool,
}

/// One row, as read from the document.
struct Row {
    id: ObjectId,
    indent: u8,
    text: String,
    mark: Mark,
    warning: Option<String>,
    /// A small note under the line: a tangent's plane, worked out.
    note: Option<String>,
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
    Key(Edit),
    Paste(ObjectId, usize, String),
    /// Several lines pasted into the empty slot: they're added at the end.
    PasteNew(String),
    AddLine(String),
    ToggleHidden(ObjectId, bool),
    SetColor(ObjectId, Color),
}

impl Editor {
    /// Did one of the editor's text boxes have the keyboard last frame?
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let rows = rows(session);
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
            ui.horizontal(|ui| {
                let number = egui::RichText::new((index + 1).to_string()).monospace().weak();
                ui.add_sized([NUMBER_WIDTH, 18.0], egui::Label::new(number));
                gutter(ui, row, &mut todo);
                ui.add_space(INDENT_WIDTH * f32::from(row.indent));
                ui.add(line_box(&mut text, id)).accessible_name(line_name(index + 1));
            });
            if text != row.text {
                todo.push(Todo::SetText(row.id, text));
            }
            let under = [
                row_error(row).map(|e| (e, ERROR)),
                row.warning.clone().map(|w| (w, WARNING)),
                row.note.clone().map(|n| (n, ui.visuals().weak_text_color())),
            ];
            for (message, color) in under.into_iter().flatten() {
                ui.horizontal(|ui| {
                    ui.add_space(NUMBER_WIDTH + GUTTER_WIDTH + 2.0 * ui.spacing().item_spacing.x);
                    ui.add_space(INDENT_WIDTH * f32::from(row.indent));
                    ui.add(egui::Label::new(egui::RichText::new(message).small().color(color)).wrap());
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
        ui.horizontal(|ui| {
            let number = egui::RichText::new((rows.len() + 1).to_string()).monospace().weak();
            ui.add_sized([NUMBER_WIDTH, 18.0], egui::Label::new(number));
            ui.add_space(GUTTER_WIDTH);
            ui.add(line_box(&mut self.slot, id).hint_text(SLOT_HINT)).accessible_name(SLOT_NAME);
        });
        if !self.slot.is_empty() {
            todo.push(Todo::AddLine(std::mem::take(&mut self.slot)));
        }

        self.has_focus = has_focus;
        let line_at = |i: usize| rows.get(i).map(|r| r.id);
        for item in todo {
            self.carry_out(item, session, &line_at);
        }
    }

    /// If the cursor was sent to this text box (`line`; `None`: the slot), put it there.
    fn take_focus(&mut self, ctx: &egui::Context, line: Option<ObjectId>, id: egui::Id) -> bool {
        match self.focus_next {
            Some((target, column)) if target == line => {
                self.focus_next = None;
                ctx.memory_mut(|m| m.request_focus(id));
                let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                let cursor = egui::text::CCursor::new(column);
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                state.store(ctx, id);
                true
            }
            _ => false,
        }
    }

    fn carry_out(&mut self, todo: Todo, session: &mut Session, line_at: &impl Fn(usize) -> Option<ObjectId>) {
        match todo {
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
                self.focus_next = Some((Some(id), text.chars().count()));
            }
            Todo::Key(edit) => {
                self.typing = None;
                match edit {
                    Edit::Split { line, column } => {
                        let Some(id) = line_at(line) else { return };
                        if let Some(new) = session.apply(|doc| actions::split_line(doc, id, column)) {
                            self.focus_next = Some((Some(new), 0));
                        }
                    }
                    Edit::JoinWithPrevious { line } => {
                        let Some(id) = line_at(line) else { return };
                        if let Some((above, column)) =
                            session.apply(|doc| actions::join_with_previous(doc, id))
                        {
                            self.focus_next = Some((Some(above), column));
                        }
                    }
                    Edit::SetIndent { line, indent } => {
                        let Some(id) = line_at(line) else { return };
                        session.apply(|doc| actions::set_indent(doc, id, indent));
                    }
                    Edit::MoveTo(Caret { line, column }) => self.focus_next = Some((line_at(line), column)),
                }
            }
            Todo::Paste(id, column, text) => {
                self.typing = None;
                if let Some(caret) = session.apply(|doc| actions::paste(doc, id, column, &text)) {
                    self.focus_next = Some((Some(caret.0), caret.1));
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
                    self.focus_next = Some((Some(line), column));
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
        }
    }
}

/// The rows, read from the document.
fn rows(session: &Session) -> Vec<Row> {
    let doc = session.doc();
    doc.entries()
        .iter()
        .map(|entry| {
            let reading = doc.reading_of(entry.id).expect("every line has a reading");
            let line = &entry.line;
            let (mark, note) = match &reading.item {
                Item::Plot(plot) => (
                    Mark::Dot { color: line.color, hidden: line.hidden },
                    plot.tangent_plane().map(|t| t.plane.text.clone()),
                ),
                Item::Error(message) => (Mark::Error(message.clone()), None),
                Item::Blank
                | Item::Comment
                | Item::Definition(_)
                | Item::Function(_)
                | Item::Simulation(_) => (Mark::None, None),
            };
            Row {
                id: entry.id,
                indent: line.indent,
                text: line.text.clone(),
                mark,
                warning: reading.warning.clone(),
                note,
            }
        })
        .collect()
}

/// A line's error message, if it has one and isn't blank (an empty line being typed isn't
/// worth a message).
fn row_error(row: &Row) -> Option<String> {
    match &row.mark {
        Mark::Error(message) if !row.text.trim().is_empty() => Some(message.clone()),
        _ => None,
    }
}

fn text_id(line: Option<ObjectId>) -> egui::Id {
    egui::Id::unique(("editor line", line))
}

/// A line's text box: one line, monospace, filling the row. Tab and Enter are the editor's.
fn line_box(text: &mut String, id: egui::Id) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .id(id)
        .font(egui::TextStyle::Monospace)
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
