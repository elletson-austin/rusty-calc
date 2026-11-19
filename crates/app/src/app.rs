//! The main window: holds the session and lays out every part around it.
//!
//! ```text
//! ┌──────────── sidebar ───────────┬──────────── viewport ────────────┐
//! │ [Plots | Simulations | View]   │                                  │
//! │                                │        plots, drawn with wgpu    │
//! │ output log                     │                                  │
//! │                                ├──────────────────────────────────┤
//! │                                │ command bar                      │
//! └────────────────────────────────┴──────────────────────────────────┘
//! ```
//!
//! Every frame redraws from `session.doc()`, so nothing can fall out of sync. Widgets
//! only remember what the user is typing; everything else lives in the session.

use document::Session;
use eframe::egui;

use crate::command_bar::CommandBar;
use crate::output_log;
use crate::panels::{PlotsPanel, SimulationsPanel, ViewPanel};
use crate::viewport::Viewport;

pub const TITLE: &str = "The Calcutorium";
pub const WELCOME: &str = "Welcome to The Calcutorium. Type 'help' in the bar below the view.";
pub const SIDEBAR_WIDTH: f32 = 320.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Plots,
    Simulations,
    View,
}

pub struct CalcApp {
    pub session: Session,
    pub tab: Tab,
    command_bar: CommandBar,
    plots: PlotsPanel,
    simulations: SimulationsPanel,
    view: ViewPanel,
    pub viewport: Viewport,
}

impl Default for CalcApp {
    /// An app without a GPU: everything works except drawing plots (for UI tests).
    fn default() -> Self {
        CalcApp::with_viewport(Viewport::new(None))
    }
}

impl CalcApp {
    /// The real app, drawing with eframe's wgpu device.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        CalcApp::with_viewport(Viewport::new(cc.wgpu_render_state.as_ref()))
    }

    fn with_viewport(viewport: Viewport) -> Self {
        let mut session = Session::new();
        session.info(WELCOME);
        CalcApp {
            session,
            tab: Tab::default(),
            command_bar: CommandBar::default(),
            plots: PlotsPanel::default(),
            simulations: SimulationsPanel::default(),
            view: ViewPanel::default(),
            viewport,
        }
    }

    /// Draw the whole window (and react to this frame's input).
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.handle_shortcuts(ui.ctx());

        egui::Panel::left("sidebar").exact_size(SIDEBAR_WIDTH).resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Plots, "Plots");
                ui.selectable_value(&mut self.tab, Tab::Simulations, "Simulations");
                ui.selectable_value(&mut self.tab, Tab::View, "View");
            });
            ui.separator();

            // tabs on the top 3/5, the log below
            let tab_height = (ui.available_height() * 0.6).max(100.0);
            ui.allocate_ui(egui::vec2(ui.available_width(), tab_height), |ui| {
                ui.set_min_height(tab_height);
                match self.tab {
                    Tab::Plots => self.plots.show(ui, &mut self.session),
                    Tab::Simulations => self.simulations.show(ui, &mut self.session),
                    Tab::View => self.view.show(ui, &mut self.session),
                }
            });
            ui.separator();
            output_log::show(ui, self.session.log());
        });

        egui::Panel::bottom("command bar").show(ui, |ui| {
            ui.add_space(4.0);
            if let Some(line) = self.command_bar.show(ui) {
                self.session.info(&format!("> {line}"));
                self.session.run_command(&line);
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.viewport.show(ui, &mut self.session));
    }

    /// Ctrl+Z undoes and Ctrl+Y (or Ctrl+Shift+Z) redoes, unless a text box has focus:
    /// then the text box gets them and undoes typing instead.
    /// Tab over the viewport toggles perspective/orthographic (instead of moving focus).
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.viewport.pointer_over(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            self.viewport.toggle_projection();
            // egui already planned to move keyboard focus to the next widget on this Tab;
            // cancel that, or focus lands in a text box and WASD stops moving the camera
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let shortcut = |modifiers, key| egui::KeyboardShortcut::new(modifiers, key);
        let redo_shift_z = shortcut(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        let redo_y = shortcut(egui::Modifiers::COMMAND, egui::Key::Y);
        let undo = shortcut(egui::Modifiers::COMMAND, egui::Key::Z);
        // check Ctrl+Shift+Z before Ctrl+Z, so the shift isn't ignored
        if ctx.input_mut(|i| i.consume_shortcut(&redo_shift_z) || i.consume_shortcut(&redo_y)) {
            self.session.redo();
        } else if ctx.input_mut(|i| i.consume_shortcut(&undo)) {
            self.session.undo();
        }
    }
}

impl eframe::App for CalcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
