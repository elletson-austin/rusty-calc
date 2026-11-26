//! The Interactive panel (E3), under the editor: a slider for each constant that's a plain
//! number (`a = 2`), and the Lorenz attractor's settings while there's a `lorenz` line,
//! with Play/Pause and Restart for its particles (5e2), which change no line.
//! Both change lines: a slider rewrites `a = 2` as `a = 2.5`, a setting rewrites `lorenz …`.
//!
//! A drag is one gesture (`Session::apply_in`): the plots follow while you drag, and the
//! whole drag is one undo step with one message in the log.

use document::{Gesture, ObjectId, Session, Simulation, actions};

use crate::viewport::Flows;
use eframe::egui;

/// Which control the pointer is held on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Slider(ObjectId),
    Lorenz(&'static str),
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
    doc.lorenz().is_some() || doc.definitions().iter().any(|e| e.slider().is_some())
}

impl Interactive {
    /// `flows` is the viewport's: play, pause and restart change only how the particles
    /// move, never the document (time isn't saved).
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session, flows: &mut Flows) {
        let mut todo = Vec::new();
        let doc = session.doc();

        for entry in doc.definitions() {
            let (Some(slider), Some(current)) = (entry.slider(), entry.definition.number()) else { continue };
            let control = Control::Slider(entry.id);
            let name = entry.definition.name().to_string();
            ui.horizontal(|ui| {
                ui.add_sized([28.0, 18.0], egui::Label::new(egui::RichText::new(&name).monospace()));
                let mut value = current;
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0); // room for the number
                let response = ui
                    .add(
                        egui::Slider::new(&mut value, slider.lo()..=slider.hi())
                            .step_by(slider.step())
                            // dragging stays in the range; a value typed in the box may go outside it
                            .clamping(egui::SliderClamping::Edits),
                    )
                    .accessible_name(format!("Slider {name}"));
                self.track(&response, control, value, current, &mut todo);
            });
        }

        if let Some((id, lorenz)) = doc.lorenz() {
            ui.label(egui::RichText::new("Lorenz attractor").strong());
            ui.horizontal(|ui| {
                let play = if flows.is_paused(id) { "Play" } else { "Pause" };
                if ui.button(play).clicked() {
                    flows.toggle_pause(id);
                }
                if ui.button("Restart").on_hover_text("Back to the starting points").clicked() {
                    flows.restart(id);
                }
            });
            egui::Grid::new("lorenz settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let settings: [(&'static str, f64, f64, usize); 5] = [
                    ("sigma", lorenz.sigma, 0.1, 2),
                    ("rho", lorenz.rho, 0.1, 2),
                    ("beta", lorenz.beta, 0.01, 2),
                    ("dt", lorenz.dt, 0.0001, 4),
                    ("steps", f64::from(lorenz.steps), 1.0, 0),
                ];
                for (name, current, speed, decimals) in settings {
                    ui.label(name);
                    let mut value = current;
                    let response = ui
                        .add(egui::DragValue::new(&mut value).speed(speed).fixed_decimals(decimals))
                        .accessible_name(format!("lorenz {name}"));
                    self.track(&response, Control::Lorenz(name), value, current, &mut todo);
                    ui.end_row();
                }
            });
        }

        for item in todo {
            match item {
                Todo::StartDrag(control) => self.dragging = Some((control, session.begin_gesture())),
                Todo::EndDrag => self.dragging = None,
                Todo::Set(control, value, held) => {
                    let action = |doc: &document::Document| match control {
                        Control::Slider(id) => actions::slide(doc, id, value),
                        Control::Lorenz(name) => {
                            let value = if name == "steps" { value.round().max(0.0) } else { value };
                            actions::update_simulation(doc, Simulation::Lorenz, &[(name, value)])
                        }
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
