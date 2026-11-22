//! The list of plots in the sidebar: one editable row per plot.
//!
//! egui redraws from the document every frame, so the list is always in sync with it,
//! whether a plot was added from the panel, the command bar, or undo.
//!
//! The only state kept here is what the user is typing. Each row remembers the value it
//! last read from the document (`synced_*`), so it can tell "the user changed the box"
//! from "a command changed the plot", and never pushes a stale value back.

use std::collections::BTreeMap;

use document::{ObjectId, PlotKind, Session, actions, format_g};
use eframe::egui;

use crate::layout::right_to_left_row;

#[derive(Debug, Clone, Default)]
pub struct PlotList {
    rows: BTreeMap<ObjectId, RowEdit>,
}

#[derive(Debug, Clone)]
struct RowEdit {
    text: String,
    synced_text: String,
    /// The contour interval box; 0 means automatic.
    interval: f64,
    synced_interval: f64,
}

/// What the user asked for while the list was drawn; applied after drawing.
enum RowAction {
    Edit(ObjectId, String),
    SetInterval(ObjectId, Option<f64>),
    Remove(ObjectId),
    SetHidden(ObjectId, bool),
    SetNormed(ObjectId, bool),
}

impl PlotList {
    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let mut todo = Vec::new();
        let doc = session.doc();
        self.rows.retain(|id, _| doc.plot(*id).is_some()); // forget removed plots

        for (id, plot) in doc.plots() {
            let interval = match plot.kind() {
                PlotKind::Contour { interval } => Some(interval.unwrap_or(0.0)),
                PlotKind::Curve
                | PlotKind::Surface
                | PlotKind::Parametric
                | PlotKind::Point
                | PlotKind::Tangent
                | PlotKind::Gradient { .. } => None,
            };
            let row = self.rows.entry(id).or_insert_with(|| RowEdit {
                text: plot.text().to_string(),
                synced_text: plot.text().to_string(),
                interval: interval.unwrap_or(0.0),
                synced_interval: interval.unwrap_or(0.0),
            });

            ui.horizontal(|ui| {
                // the color dot is the hide/show toggle: filled while drawn, a ring while hidden
                let hidden = doc.is_hidden(id);
                let (dot, toggle) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                let [r, g, b] = plot.color().map(|c| (c * 255.0).round() as u8);
                let color = egui::Color32::from_rgb(r, g, b);
                if hidden {
                    ui.painter().circle_stroke(dot.center(), 4.5, egui::Stroke::new(1.5, color));
                } else {
                    ui.painter().circle_filled(dot.center(), 5.0, color);
                }
                let (verb, tip) =
                    if hidden { ("Show", "Hidden: click to draw it") } else { ("Hide", "Click to hide") };
                let toggle = toggle.on_hover_text(tip).accessible_name(format!("{verb} {}", plot.text()));
                if toggle.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if toggle.clicked() {
                    todo.push(RowAction::SetHidden(id, !hidden));
                }
                ui.add_sized(
                    [52.0, 18.0],
                    egui::Label::new(egui::RichText::new(plot.kind().name()).small().weak()),
                );

                // the remove button at the end, the equation filling the middle
                let (remove, edit) = right_to_left_row(ui, |ui| {
                    let remove = ui
                        .add_sized([24.0, 18.0], egui::Button::new("×").frame(false))
                        .on_hover_text("Remove")
                        .accessible_name(format!("Remove {}", plot.text()));
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut row.text).desired_width(f32::INFINITY))
                        .accessible_name("Equation");
                    (remove, edit)
                });

                if plot.text() != row.synced_text && !edit.has_focus() {
                    row.text = plot.text().to_string(); // changed elsewhere: show it
                    row.synced_text = row.text.clone();
                }
                if edit.lost_focus() && row.text.trim() != row.synced_text {
                    todo.push(RowAction::Edit(id, row.text.clone()));
                    row.text = row.synced_text.clone(); // the new text arrives from the document if accepted
                }
                if remove.clicked() {
                    todo.push(RowAction::Remove(id));
                }
            });

            if let Some(tangent) = plot.tangent_plane() {
                // the plane's equation under the row, worked out
                ui.horizontal(|ui| {
                    ui.add_space(67.0); // line up under the equation box
                    let text = egui::RichText::new(&tangent.plane.text).small().weak();
                    ui.add(egui::Label::new(text).truncate()).on_hover_text(&tangent.plane.text);
                });
            }
            if let PlotKind::Gradient { normed } = plot.kind() {
                ui.horizontal(|ui| {
                    ui.add_space(67.0); // line up under the equation box
                    let mut checked = normed;
                    let toggle = ui
                        .checkbox(&mut checked, "normed")
                        .on_hover_text("All arrows the same length: only the direction shows");
                    if toggle.changed() {
                        todo.push(RowAction::SetNormed(id, checked));
                    }
                });
            }
            if let Some(current) = interval {
                ui.horizontal(|ui| {
                    ui.add_space(67.0); // line up under the equation box
                    ui.label("every");
                    let field = ui
                        .add(
                            egui::DragValue::new(&mut row.interval)
                                .range(0.0..=1e6)
                                .speed(0.1)
                                .update_while_editing(false)
                                .custom_formatter(
                                    |v, _| if v == 0.0 { "auto".into() } else { format_g(v, 6) },
                                )
                                .custom_parser(|s| {
                                    let s = s.trim();
                                    if s.eq_ignore_ascii_case("auto") { Some(0.0) } else { s.parse().ok() }
                                }),
                        )
                        .on_hover_text("Draw a level curve at every multiple of this (auto = choose for me)")
                        .accessible_name("Contour interval");

                    if current != row.synced_interval {
                        row.interval = current; // changed elsewhere: show it
                        row.synced_interval = current;
                    } else if row.interval != row.synced_interval && !field.dragged() && !field.has_focus() {
                        // one change per drag or typed value, so one undo step
                        todo.push(RowAction::SetInterval(id, (row.interval > 0.0).then_some(row.interval)));
                        row.interval = row.synced_interval;
                    }
                });
            }
            ui.add_space(4.0);
        }

        for action in todo {
            match action {
                RowAction::Edit(id, text) => {
                    session.apply(|doc| actions::edit_plot(doc, id, &text));
                }
                RowAction::SetInterval(id, interval) => {
                    session.apply(|doc| actions::set_contour_interval(doc, id, interval));
                }
                RowAction::Remove(id) => session.apply(|doc| actions::remove_plot(doc, id)),
                RowAction::SetHidden(id, hidden) => session.apply(|doc| actions::set_hidden(doc, id, hidden)),
                RowAction::SetNormed(id, normed) => {
                    session.apply(|doc| actions::set_gradient_normed(doc, id, normed));
                }
            }
        }
    }
}
