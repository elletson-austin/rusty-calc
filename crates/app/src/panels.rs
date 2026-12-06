//! The View tab. Every button calls a pure action through the session: the same
//! actions typed commands use.

use document::{Plane, Session, ViewMode, actions};
use eframe::egui;
use mathcore::Axis;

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
    /// What's typed in the 3D scale boxes (how the box is drawn along each axis), and the
    /// scales they were last set from, as for the walls.
    scale_fields: [f64; 3],
    synced_scales: [f64; 3],
}

impl Default for ViewPanel {
    fn default() -> Self {
        let default = [document::DEFAULT_RANGE; 3];
        ViewPanel {
            ranges: [(-10.0, 10.0); 3],
            box_fields: default,
            synced_box: default,
            scale_fields: [1.0; 3],
            synced_scales: [1.0; 3],
        }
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
        let equal_scales = !view.stretched();
        let bounds = view.bounds();
        if bounds != self.synced_box {
            (self.box_fields, self.synced_box) = (bounds, bounds);
        }
        let scales = view.scales();
        if scales != self.synced_scales {
            (self.scale_fields, self.synced_scales) = (scales, scales);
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
                ui.label(
                    egui::RichText::new("Plots are cut off at its walls. Scale: drawn range/scale long.")
                        .small()
                        .weak(),
                );
            }
            let columns = if in_3d { 5 } else { 4 };
            let scale_fields = &mut self.scale_fields;
            egui::Grid::new("ranges").num_columns(columns).spacing([6.0, 4.0]).show(ui, |ui| {
                if in_3d {
                    for heading in ["", "min", "max", "scale"] {
                        ui.label(egui::RichText::new(heading).small().weak());
                    }
                    ui.end_row();
                }
                for (axis, (lo, hi)) in Axis::ALL.into_iter().zip(fields.iter_mut()) {
                    ui.label(axis.name().to_uppercase());
                    let name = axis.name().to_uppercase();
                    ui.add(egui::DragValue::new(lo).range(-limit..=limit).speed(0.1))
                        .accessible_name(format!("{name} min"));
                    ui.add(egui::DragValue::new(hi).range(-limit..=limit).speed(0.1))
                        .accessible_name(format!("{name} max"));
                    let scale = &mut scale_fields[axis.index()];
                    if in_3d {
                        ui.add(egui::DragValue::new(scale).range(1e-6..=1e6).speed(0.01))
                            .accessible_name(format!("{name} scale"));
                    }
                    if ui.button("Set").accessible_name(format!("Set {name}")).clicked() {
                        let (lo, hi, scale) = (*lo, *hi, *scale);
                        if in_3d {
                            session.apply(|doc| actions::set_box_axis(doc, axis, (lo, hi), scale));
                        } else {
                            session.apply(|doc| actions::set_range(doc, axis, lo, hi));
                        }
                    }
                    ui.end_row();
                }
            });
            if ui.button(reset).clicked() {
                session.apply(actions::auto_range);
            }
            if !in_3d {
                let mut equal = equal_scales;
                let label = "Equal scales (one unit the same length on both axes)";
                if ui.checkbox(&mut equal, label).changed() {
                    session.apply(|doc| actions::set_equal_scales(doc, equal));
                }
            }
        });
    }
}
