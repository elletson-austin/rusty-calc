//! The Interactive panel (E3), under the editor: a slider for each constant that's a plain
//! number (`a = 2`), which rewrites its line (`a = 2.5`), two (Re and Im) for one written as a
//! complex number (`c = -0.8 + 0.156i`), and Play/Pause and Restart for
//! each `particles` line's flow (5e3, 5e5), which change no line (time isn't saved). The
//! Lorenz preset's controls are these: its constants' sliders and its particles' buttons.
//!
//! A drag is one gesture (`Session::apply_in`): the plots follow while you drag, and the
//! whole drag is one undo step with one message in the log.

use document::actions::{self, SliderPart};
use document::{Gesture, ObjectId, PlotKind, Session, Slider};

use crate::viewport::Flows;
use eframe::egui;

/// Which control the pointer is held on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Slider(ObjectId),
    /// One of a complex constant's two.
    Part(ObjectId, SliderPart),
}

#[derive(Debug, Default)]
pub struct Interactive {
    /// The control being dragged, and its gesture.
    dragging: Option<(Control, Gesture)>,
}

/// What the user asked for while the panel was drawn; done after drawing.
enum Todo {
    StartDrag(Control),
    EndDrag,
    /// A new value; `true` while the pointer is held (part of the drag's gesture).
    Set(Control, f64, bool),
}

/// Is there anything to show? (The panel is hidden when there isn't.)
pub fn has_controls(session: &Session) -> bool {
    let doc = session.doc();
    doc.definitions().iter().any(|e| e.slider().is_some() || e.complex_slider().is_some())
        || doc.plots().any(|(_, plot)| plot.kind() == PlotKind::Particles)
}

impl Interactive {
    /// `flows` is the viewport's: play, pause and restart change only how the particles
    /// move, never the document (time isn't saved).
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session, flows: &mut Flows) {
        let mut todo = Vec::new();
        let doc = session.doc();

        // one width for every name, so the sliders line up; wider when one says "Re c"
        let complex = doc.definitions().iter().any(|e| e.complex_slider().is_some());
        let names = if complex { 40.0 } else { 28.0 };
        for entry in doc.definitions() {
            let name = entry.definition.name();
            if let (Some(slider), Some(current)) = (entry.slider(), entry.definition.number()) {
                let control = Control::Slider(entry.id);
                let words = [name, &format!("Slider {name}")];
                self.row(ui, names, words, (slider, current), control, &mut todo);
            } else if let Some([re, im]) = entry.complex_slider() {
                for (part, word, slider) in [(SliderPart::Re, "Re", re), (SliderPart::Im, "Im", im)] {
                    let label = format!("{word} {name}");
                    let control = Control::Part(entry.id, part);
                    let words = [label.as_str(), &format!("Slider {label}")];
                    self.row(ui, names, words, slider, control, &mut todo);
                }
            }
        }

        let particles: Vec<(ObjectId, String)> = doc
            .visible_plots()
            .filter(|(_, plot)| plot.kind() == PlotKind::Particles)
            .map(|(id, plot)| (id, plot.text().to_string()))
            .collect();
        if !particles.is_empty() {
            ui.label(egui::RichText::new("Particles").strong());
        }
        for (id, system) in particles {
            ui.horizontal(|ui| {
                let play = if flows.is_paused(id) { "Play" } else { "Pause" };
                if ui.button(play).clicked() {
                    flows.toggle_pause(id);
                }
                if ui.button("Restart").on_hover_text("Back to the starting points").clicked() {
                    flows.restart(id);
                }
                ui.add(egui::Label::new(egui::RichText::new(system).monospace().weak()).truncate());
            });
        }

        for item in todo {
            match item {
                Todo::StartDrag(control) => self.dragging = Some((control, session.begin_gesture())),
                Todo::EndDrag => self.dragging = None,
                Todo::Set(control, value, held) => {
                    let action = |doc: &document::Document| match control {
                        Control::Slider(id) => actions::slide(doc, id, value),
                        Control::Part(id, part) => actions::slide_part(doc, id, part, value),
                    };
                    match self.dragging {
                        Some((dragging, gesture)) if held && dragging == control => {
                            session.apply_in(gesture, action)
                        }
                        _ => session.apply(action),
                    }
                }
            }
        }
    }

    /// One slider, named at the left, with its number box. `value` is the number it holds now.
    fn row(
        &self,
        ui: &mut egui::Ui,
        width: f32,
        [label, accessible]: [&str; 2],
        (slider, current): (Slider, f64),
        control: Control,
        todo: &mut Vec<Todo>,
    ) {
        ui.horizontal(|ui| {
            ui.add_sized([width, 18.0], egui::Label::new(egui::RichText::new(label).monospace()));
            let mut value = current;
            ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0); // room for the number
            let response = ui
                .add(
                    egui::Slider::new(&mut value, slider.lo()..=slider.hi())
                        .step_by(slider.step())
                        // dragging stays in the range; a value typed in the box may go outside it
                        .clamping(egui::SliderClamping::Edits),
                )
                .accessible_name(accessible);
            self.track(&response, control, value, current, todo);
        });
    }

    /// The gesture lasts while the pointer is held on the control: pressing on a slider's rail
    /// already moves it, before egui counts a drag.
    fn track(
        &self,
        response: &egui::Response,
        control: Control,
        value: f64,
        current: f64,
        todo: &mut Vec<Todo>,
    ) {
        let held = response.is_pointer_button_down_on();
        let ours = self.dragging.is_some_and(|(dragging, _)| dragging == control);
        if held && !ours {
            todo.push(Todo::StartDrag(control));
        }
        if response.changed() && value != current {
            todo.push(Todo::Set(control, value, held));
        }
        if !held && ours {
            todo.push(Todo::EndDrag);
        }
    }
}
