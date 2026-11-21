//! The Definitions tab: a box to define a name, and one editable row per definition, with
//! a slider under each constant that's a plain number.
//!
//! Like the plot list, rows keep only what the user is typing, and remember the text they
//! last read from the document so a change made elsewhere (a command, undo) shows up.
//!
//! A slider drag is one gesture (`Session::apply_in`): the plots follow while you drag, and
//! the whole drag is one undo step with one message in the log.

use std::collections::BTreeMap;

use document::{Gesture, ObjectId, Session, actions};
use eframe::egui;

use crate::layout::right_to_left_row;

pub const DEFINITION_HINT: &str = "e.g. a = 2   or   f(x) = x^2 + a";
/// The new-definition box's name for screen readers (and tests).
pub const NEW_DEFINITION_NAME: &str = "New definition";

#[derive(Debug, Clone, Default)]
pub struct DefinitionsPanel {
    pub input: String,
    rows: BTreeMap<ObjectId, RowEdit>,
    /// The slider the pointer is held on, and its gesture.
    dragging: Option<(ObjectId, Gesture)>,
}

#[derive(Debug, Clone)]
struct RowEdit {
    text: String,
    synced_text: String,
}

/// What the user asked for while the list was drawn; applied after drawing.
enum RowAction {
    Edit(ObjectId, String),
    Remove(ObjectId),
    /// A slider drag began: start its gesture.
    StartDrag(ObjectId),
    /// Move a slider; `true` while the pointer is held on it (part of the drag's gesture).
    Slide(ObjectId, f64, bool),
    /// A slider drag ended.
    EndDrag,
}

impl DefinitionsPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let mut add = false;
        right_to_left_row(ui, |ui| {
            let button = ui.add_sized([50.0, 20.0], egui::Button::new("Define"));
            let input = ui
                .add(
                    egui::TextEdit::singleline(&mut self.input)
                        .hint_text(DEFINITION_HINT)
                        .desired_width(f32::INFINITY),
                )
                .accessible_name(NEW_DEFINITION_NAME);
            add = button.clicked() || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        });
        let text = self.input.trim().to_string();
        if add && !text.is_empty() && session.apply(|doc| actions::define(doc, &text)).is_some() {
            self.input.clear();
        }

        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list(ui, session));
    }

    fn list(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let mut todo = Vec::new();
        let doc = session.doc();
        self.rows.retain(|id, _| doc.definition(*id).is_some()); // forget removed definitions
        if doc.definitions().is_empty() {
            ui.weak("Nothing defined yet. Constants get a slider; plots can use any name: y = a*x");
        }

        for entry in doc.definitions() {
            let (id, text) = (entry.id, entry.definition.to_string());
            let row = self
                .rows
                .entry(id)
                .or_insert_with(|| RowEdit { text: text.clone(), synced_text: text.clone() });

            let (remove, edit) = right_to_left_row(ui, |ui| {
                let remove = ui
                    .add_sized([24.0, 18.0], egui::Button::new("×").frame(false))
                    .on_hover_text("Remove")
                    .accessible_name(format!("Remove {}", entry.definition.name()));
                let edit = ui
                    .add(egui::TextEdit::singleline(&mut row.text).desired_width(f32::INFINITY))
                    .accessible_name(format!("Definition of {}", entry.definition.name()));
                (remove, edit)
            });
            if text != row.synced_text && !edit.has_focus() {
                row.text = text.clone(); // changed elsewhere: show it
                row.synced_text = text;
            }
            if edit.lost_focus() && row.text.trim() != row.synced_text {
                todo.push(RowAction::Edit(id, row.text.clone()));
                row.text = row.synced_text.clone(); // the new text arrives from the document if accepted
            }
            if remove.clicked() {
                todo.push(RowAction::Remove(id));
            }

            if let (Some(slider), Some(current)) = (entry.slider(), entry.definition.number()) {
                let mut value = current;
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(60.0); // leave room for the number box
                let response = ui
                    .add(
                        egui::Slider::new(&mut value, slider.lo()..=slider.hi())
                            .step_by(slider.step())
                            // dragging stays in the range; a value typed in the box may go outside it
                            .clamping(egui::SliderClamping::Edits),
                    )
                    .accessible_name(format!("Slider {}", entry.definition.name()));
                // the gesture lasts while the pointer is held on the slider: pressing on the rail
                // already moves it, before egui counts a drag
                let held = response.is_pointer_button_down_on();
                let ours = self.dragging.is_some_and(|(dragging, _)| dragging == id);
                if held && !ours {
                    todo.push(RowAction::StartDrag(id));
                }
                if response.changed() && value != current {
                    todo.push(RowAction::Slide(id, value, held));
                }
                if !held && ours {
                    todo.push(RowAction::EndDrag);
                }
            }
            ui.add_space(4.0);
        }

        for action in todo {
            match action {
                RowAction::Edit(id, text) => {
                    session.apply(|doc| actions::edit_definition(doc, id, &text));
                }
                RowAction::Remove(id) => session.apply(|doc| actions::remove_definition(doc, id)),
                RowAction::StartDrag(id) => self.dragging = Some((id, session.begin_gesture())),
                RowAction::Slide(id, value, dragged) => match self.dragging {
                    Some((dragging, gesture)) if dragged && dragging == id => {
                        session.apply_in(gesture, |doc| actions::slide(doc, id, value));
                    }
                    _ => session.apply(|doc| actions::slide(doc, id, value)),
                },
                RowAction::EndDrag => self.dragging = None,
            }
        }
    }
}
