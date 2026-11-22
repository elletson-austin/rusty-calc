//! Sidebar panels. Every button calls a pure action through the session: the same
//! actions typed commands use.

use document::{Plane, Session, Simulation, ViewMode, actions};
use eframe::egui;
use mathcore::Axis;

use crate::layout::right_to_left_row;
use crate::plot_list::PlotList;

// ---- Plots ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddKind {
    /// A curve or surface, whichever fits the equation.
    #[default]
    Graph,
    Contour,
    /// The text is `<surface> at (a, b)`.
    Tangent,
    Gradient,
}

impl AddKind {
    fn name(self) -> &'static str {
        match self {
            AddKind::Graph => "graph",
            AddKind::Contour => "contour",
            AddKind::Tangent => "tangent",
            AddKind::Gradient => "gradient",
        }
    }

    /// The example shown in the empty box.
    fn hint(self) -> &'static str {
        match self {
            AddKind::Graph | AddKind::Contour | AddKind::Gradient => PLOT_HINT,
            AddKind::Tangent => "e.g. z = x^2 + y^2 at (1, 2)",
        }
    }
}

pub const PLOT_HINT: &str = "e.g. z = sin(x)*cos(y)";
/// The new-plot box's name for screen readers (and tests).
pub const NEW_PLOT_NAME: &str = "New plot";

#[derive(Debug, Clone, Default)]
pub struct PlotsPanel {
    pub input: String,
    pub kind: AddKind,
    pub list: PlotList,
}

impl PlotsPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let mut add = false;
        // right to left, so the text box can take whatever width the button and menu leave
        right_to_left_row(ui, |ui| {
            let button = ui.add_sized([50.0, 20.0], egui::Button::new("Add"));
            egui::ComboBox::from_id_salt("plot kind")
                .width(70.0)
                .selected_text(self.kind.name())
                .show_ui(ui, |ui| {
                    for kind in [AddKind::Graph, AddKind::Contour, AddKind::Tangent, AddKind::Gradient] {
                        ui.selectable_value(&mut self.kind, kind, kind.name());
                    }
                })
                .response
                .on_hover_text("graph: a curve or surface, whichever fits the equation")
                .accessible_name("Plot kind");
            let input = ui
                .add(
                    egui::TextEdit::singleline(&mut self.input)
                        .hint_text(self.kind.hint())
                        .desired_width(f32::INFINITY),
                )
                .accessible_name(NEW_PLOT_NAME);
            add = button.clicked() || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        });

        let text = self.input.trim().to_string();
        if add && !text.is_empty() {
            let added = match self.kind {
                AddKind::Graph => session.apply(|doc| actions::add_plot(doc, &text, None)),
                AddKind::Contour => session.apply(|doc| actions::add_contour(doc, &text, None, None)),
                AddKind::Tangent => session.apply(|doc| actions::add_tangent(doc, &text, None)),
                AddKind::Gradient => session.apply(|doc| actions::add_gradient(doc, &text, false, None)),
            };
            if added.is_some() {
                self.input.clear();
            }
        }

        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list.show(ui, session));
    }
}

// ---- Simulations ----------------------------------------------------------------------

/// The Lorenz parameter boxes. Values apply when "Apply" is pressed.
#[derive(Debug, Clone)]
pub struct SimulationsPanel {
    sigma: f64,
    rho: f64,
    beta: f64,
    dt: f64,
    steps: f64,
}

impl Default for SimulationsPanel {
    fn default() -> Self {
        SimulationsPanel { sigma: 10.0, rho: 28.0, beta: 8.0 / 3.0, dt: 0.001, steps: 5.0 }
    }
}

impl SimulationsPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width()); // full sidebar width, like the other groups
            ui.strong("Lorenz Attractor");
            ui.horizontal(|ui| {
                if ui.button("Add").clicked() {
                    session.apply(|doc| actions::add_simulation(doc, Simulation::Lorenz));
                }
                if ui.button("Remove").clicked() {
                    session.apply(|doc| actions::remove_simulation(doc, Simulation::Lorenz));
                }
            });
            egui::Grid::new("lorenz params").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let field = |ui: &mut egui::Ui, name: &str, value: &mut f64, range, speed, decimals| {
                    ui.label(name);
                    ui.add(egui::DragValue::new(value).range(range).speed(speed).fixed_decimals(decimals))
                        .accessible_name(name);
                    ui.end_row();
                };
                field(ui, "sigma", &mut self.sigma, 0.1..=100.0, 0.1, 2);
                field(ui, "rho", &mut self.rho, 0.1..=100.0, 0.1, 2);
                field(ui, "beta", &mut self.beta, 0.01..=10.0, 0.01, 2);
                field(ui, "dt", &mut self.dt, 0.0001..=0.1, 0.0001, 4);
                field(ui, "steps", &mut self.steps, 1.0..=50.0, 1.0, 0);
            });
            if ui.button("Apply").clicked() {
                let params = [
                    ("sigma", self.sigma),
                    ("rho", self.rho),
                    ("beta", self.beta),
                    ("dt", self.dt),
                    ("steps", self.steps.round()),
                ];
                session.apply(|doc| actions::update_simulation(doc, Simulation::Lorenz, &params));
            }
        });
    }
}

// ---- View -----------------------------------------------------------------------------

/// The range boxes, per axis: (min, max). They follow the view, like the `range` command:
/// in 3D they set the box's walls, in 2D the view's ranges.
#[derive(Debug, Clone)]
pub struct ViewPanel {
    /// What's typed in the 2D boxes.
    ranges: [(f64, f64); 3],
    /// What's typed in the 3D boxes: the box's walls, unless edited since they last changed.
    box_fields: [(f64, f64); 3],
    /// The walls `box_fields` were last set from, to notice when they change elsewhere (a
    /// typed `range`, undo, opening a file) without overwriting an edit in progress.
    synced_box: [(f64, f64); 3],
}

impl Default for ViewPanel {
    fn default() -> Self {
        let default = [document::DEFAULT_RANGE; 3];
        ViewPanel { ranges: [(-10.0, 10.0); 3], box_fields: default, synced_box: default }
    }
}

impl ViewPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width()); // full sidebar width, like the other groups
            ui.strong("View");
            let current = session.doc().view().mode;
            let mut chosen = None;
            let full_width = ui.available_width();
            if ui
                .add_sized([full_width, 20.0], egui::Button::new("3D").selected(current == ViewMode::ThreeD))
                .clicked()
            {
                chosen = Some(ViewMode::ThreeD);
            }
            ui.columns(3, |columns| {
                for (column, plane) in columns.iter_mut().zip(Plane::ALL) {
                    let mode = ViewMode::Plane(plane);
                    let label = plane.name().to_uppercase();
                    let button = egui::Button::new(label).selected(current == mode);
                    if column.add_sized([column.available_width(), 20.0], button).clicked() {
                        chosen = Some(mode);
                    }
                }
            });
            if let Some(mode) = chosen {
                session.apply(|doc| actions::set_view(doc, mode));
            }
        });

        let view = session.doc().view();
        let in_3d = !view.is_2d();
        let bounds = view.bounds();
        if bounds != self.synced_box {
            (self.box_fields, self.synced_box) = (bounds, bounds);
        }
        // 2D boxes stay within what a view can be zoomed to; the box goes as far as `range`
        let (title, fields, limit, reset) = if in_3d {
            ("3D box", &mut self.box_fields, 1e30, "Reset Box")
        } else {
            ("Range (2D)", &mut self.ranges, 1e4, "Auto Range")
        };

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.set_min_width(ui.available_width()); // full sidebar width, like the other groups
            ui.strong(title);
            if in_3d {
                ui.label(egui::RichText::new("Plots are cut off at its walls.").small().weak());
            }
            egui::Grid::new("ranges").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
                for (axis, (lo, hi)) in Axis::ALL.into_iter().zip(fields.iter_mut()) {
                    ui.label(axis.name().to_uppercase());
                    let name = axis.name().to_uppercase();
                    ui.add(egui::DragValue::new(lo).range(-limit..=limit).speed(0.1))
                        .accessible_name(format!("{name} min"));
                    ui.add(egui::DragValue::new(hi).range(-limit..=limit).speed(0.1))
                        .accessible_name(format!("{name} max"));
                    if ui.button("Set").accessible_name(format!("Set {name}")).clicked() {
                        let (lo, hi) = (*lo, *hi);
                        session.apply(|doc| actions::set_range(doc, axis, lo, hi));
                    }
                    ui.end_row();
                }
            });
            if ui.button(reset).clicked() {
                session.apply(actions::auto_range);
            }
        });
    }
}
