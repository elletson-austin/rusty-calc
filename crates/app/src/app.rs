//! The main window: holds the session and lays out every part around it.
//!
//! ```text
//! ┌ File ──────────────────────────┬──────────────────────────────────┐
//! ├──── sidebar (drag to widen) ───┼──────────── viewport ────────────┤
//! │ [Editor | View]                │                                  │
//! │  1 ● a = 2                     │        plots, drawn with wgpu    │
//! │  2   z = x^2 + a*y^2           │                                  │
//! │ Interactive: sliders, lorenz   ├──── (drag up to see the log) ────┤
//! │                                │ command bar                      │
//! │                                │ output log                       │
//! └────────────────────────────────┴──────────────────────────────────┘
//! ```
//!
//! Every frame redraws from `session.doc()`, so nothing can fall out of sync. Widgets
//! only remember what the user is doing right now; everything else lives in the session.
//!
//! Files: the session knows which file each document belongs to (and so does undo); the
//! app reads and writes them. Anything that would throw away unsaved changes (New, Open,
//! closing the window) asks "Save changes?" first. Typed relative paths are relative to
//! the current file's folder, or to Documents.

use std::path::{Path, PathBuf};

use document::{FileCommand, Session, actions, commands, load_script, to_script};
use eframe::egui;

use crate::command_bar::CommandBar;
use crate::editor::Editor;
use crate::files;
use crate::interactive::{self, Interactive};
use crate::output_log;
use crate::panels::ViewPanel;
use crate::viewport::Viewport;

pub const TITLE: &str = "The Calcutorium";
pub const WELCOME: &str = "Welcome to The Calcutorium. Type 'help' in the bar below the view.";
/// The sidebar's width to begin with; its edge drags.
pub const SIDEBAR_WIDTH: f32 = 700.0;
/// The unsaved-changes prompt's buttons.
pub const SAVE: &str = "Save";
pub const DISCARD: &str = "Don't Save";
pub const CANCEL: &str = "Cancel";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Editor,
    View,
}

/// Something that would replace the document, waiting for "Save changes?" to be answered.
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    New,
    Open(PathBuf),
    Close,
}

/// The File menu's entries, which the keyboard shortcuts also run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileAction {
    New,
    Open,
    Save,
    SaveAs,
}

impl FileAction {
    const ALL: [FileAction; 4] = [FileAction::New, FileAction::Open, FileAction::Save, FileAction::SaveAs];

    fn label(self) -> &'static str {
        match self {
            FileAction::New => "New",
            FileAction::Open => "Open…",
            FileAction::Save => "Save",
            FileAction::SaveAs => "Save As…",
        }
    }

    fn shortcut(self) -> egui::KeyboardShortcut {
        let ctrl = egui::Modifiers::COMMAND;
        match self {
            FileAction::New => egui::KeyboardShortcut::new(ctrl, egui::Key::N),
            FileAction::Open => egui::KeyboardShortcut::new(ctrl, egui::Key::O),
            FileAction::Save => egui::KeyboardShortcut::new(ctrl, egui::Key::S),
            FileAction::SaveAs => egui::KeyboardShortcut::new(ctrl | egui::Modifiers::SHIFT, egui::Key::S),
        }
    }
}

pub struct CalcApp {
    pub session: Session,
    pub tab: Tab,
    command_bar: CommandBar,
    editor: Editor,
    interactive: Interactive,
    view: ViewPanel,
    pub viewport: Viewport,
    /// Waiting for an answer to "Save changes?" before doing this.
    pub pending: Option<Pending>,
    /// Closing was confirmed: let the next close request through.
    closing: bool,
    /// The bundled fonts are installed (done on the first frame, so tests get them too).
    fonts_installed: bool,
    /// The window title last sent to the window.
    title: String,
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
            editor: Editor::default(),
            interactive: Interactive::default(),
            view: ViewPanel::default(),
            viewport,
            pending: None,
            closing: false,
            fonts_installed: false,
            title: TITLE.to_string(),
        }
    }

    /// Draw the whole window (and react to this frame's input).
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !std::mem::replace(&mut self.fonts_installed, true) {
            crate::fonts::install(&ctx);
        }
        if let Some(action) = self.handle_shortcuts(&ctx) {
            self.file_action(&ctx, action);
        }
        self.handle_close_request(&ctx);

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    for action in FileAction::ALL {
                        let shortcut = ui.ctx().format_shortcut(&action.shortcut());
                        if ui.add(egui::Button::new(action.label()).shortcut_text(shortcut)).clicked() {
                            self.file_action(&ctx, action);
                        }
                    }
                });
            });
        });

        egui::Panel::left("sidebar")
            .default_size(SIDEBAR_WIDTH)
            .size_range(240.0..=1400.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, Tab::Editor, "Editor");
                    ui.selectable_value(&mut self.tab, Tab::View, "View");
                });
                ui.separator();
                match self.tab {
                    Tab::Editor => self.show_editor(ui),
                    Tab::View => self.view.show(ui, &mut self.session),
                }
            });

        // the command bar, and the log under it: the panel is just the bar's height until its
        // top edge is dragged up, which shows the log
        let bar_height = ui.spacing().interact_size.y + 8.0 + ui.spacing().item_spacing.y;
        egui::Panel::bottom("command bar")
            .default_size(bar_height)
            .min_size(bar_height)
            .resizable(true)
            .show(ui, |ui| {
                ui.add_space(4.0);
                if let Some(line) = self.command_bar.show(ui) {
                    self.run_line(&ctx, &line);
                }
                ui.add_space(4.0);
                if ui.available_height() > 0.0 {
                    output_log::show(ui, self.session.log());
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.viewport.show(ui, &mut self.session));
        self.report_view(&ctx);

        self.show_unsaved_prompt(&ctx);
        self.update_title(&ctx);
    }

    /// Tell the document what the views show, so its searches follow them (`solve`'s
    /// numeric roots, planar critical points and equilibria). Not while the view is being
    /// moved (a button, a key or the wheel): a search each frame of a pan would stall it.
    fn report_view(&mut self, ctx: &egui::Context) {
        let moving = ctx.input(|i| {
            i.pointer.any_down()
                || !i.keys_down.is_empty()
                || i.smooth_scroll_delta() != egui::Vec2::ZERO
                || i.zoom_delta() != 1.0
        });
        let shown = self.viewport.shown_ranges(self.session.doc());
        // the editor was drawn before this: draw it again with the new answers
        if !moving && self.session.see(shown) {
            ctx.request_repaint();
        }
    }

    /// The Editor tab: the lines, scrolling, and the Interactive panel under them while
    /// there's something to slide.
    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let controls = interactive::has_controls(&self.session);
        let editor_height = if controls { ui.available_height() * 0.65 } else { ui.available_height() };
        let notes = self.viewport.notes();
        let shown = self.viewport.shown_ranges(self.session.doc());
        egui::ScrollArea::vertical()
            .id_salt("editor")
            .max_height(editor_height)
            .auto_shrink([false, true])
            .show(ui, |ui| self.editor.show(ui, &mut self.session, &notes, shown));
        if controls {
            ui.separator();
            ui.label(egui::RichText::new("Interactive").strong());
            egui::ScrollArea::vertical()
                .id_salt("interactive")
                .auto_shrink([false, true])
                .show(ui, |ui| self.interactive.show(ui, &mut self.session, self.viewport.flows_mut()));
        }
    }

    /// A line from the command bar. File commands run here (they do I/O); everything else
    /// goes to the session.
    fn run_line(&mut self, ctx: &egui::Context, line: &str) {
        self.session.info(&format!("> {line}"));
        match commands::file_command(line) {
            None => self.session.run_command(line),
            Some(Err(usage)) => self.session.error(usage),
            Some(Ok(FileCommand::New)) => self.request(ctx, Pending::New),
            Some(Ok(FileCommand::Open(path))) => {
                let path = files::calc_path(&path, &self.folder());
                self.request(ctx, Pending::Open(path));
            }
            Some(Ok(FileCommand::Save(Some(path)))) => {
                self.save_to(&files::calc_path(&path, &self.folder()));
            }
            Some(Ok(FileCommand::Save(None))) => match self.session.file().map(Path::to_path_buf) {
                Some(file) => {
                    self.save_to(&file);
                }
                None => self.session.error("Usage: save <path>"),
            },
        }
    }

    fn file_action(&mut self, ctx: &egui::Context, action: FileAction) {
        match action {
            FileAction::New => self.request(ctx, Pending::New),
            FileAction::Open => {
                if let Some(path) = files::pick_open(&self.folder()) {
                    self.request(ctx, Pending::Open(path));
                }
            }
            FileAction::Save => {
                self.save();
            }
            FileAction::SaveAs => {
                self.save_as();
            }
        }
    }

    /// Where typed relative paths and the file dialogs start: the current file's folder,
    /// or Documents if there's no file yet.
    fn folder(&self) -> PathBuf {
        match self.session.file().and_then(Path::parent) {
            Some(folder) => folder.to_path_buf(),
            None => files::default_folder(),
        }
    }

    /// The current file's name, if there is one.
    fn file_name(&self) -> Option<String> {
        self.session.file().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned())
    }

    /// `hw3.calc — The Calcutorium`, with a `*` before the name while there are unsaved changes.
    pub fn window_title(&self) -> String {
        let star = if self.session.has_unsaved_changes() { "*" } else { "" };
        match self.file_name() {
            Some(name) => format!("{star}{name} — {TITLE}"),
            None if star.is_empty() => TITLE.to_string(),
            None => format!("*untitled — {TITLE}"),
        }
    }

    /// Do `pending` now, or first ask "Save changes?" if it would lose unsaved changes.
    fn request(&mut self, ctx: &egui::Context, pending: Pending) {
        if self.session.has_unsaved_changes() {
            self.pending = Some(pending);
        } else {
            self.carry_out(ctx, pending);
        }
    }

    fn carry_out(&mut self, ctx: &egui::Context, pending: Pending) {
        match pending {
            Pending::New => self.session.start_scene(None, actions::new_document),
            Pending::Open(path) => self.open(&path),
            Pending::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Replace the document with the file at `path`, as one undo step that starts a new
    /// scene (so undo goes back to the previous file too). Doesn't ask about unsaved
    /// changes: `request` does that.
    pub fn open(&mut self, path: &Path) {
        let text = match files::read(path) {
            Ok(text) => text,
            Err(e) => return self.session.error(&format!("Couldn't open {}: {e}", path.display())),
        };
        let outcome = load_script(self.session.doc(), &text);
        if outcome.value {
            self.session.info(&format!("Opened {}", path.display()));
            // logs the line errors after "Opened"
            self.session.start_scene(Some(path.to_path_buf()), |_| outcome);
        } else {
            self.session.apply(|_| outcome); // refused, and the document is unchanged: just its message
        }
    }

    /// Save to the current file, or ask where if there isn't one. Whether it saved.
    pub fn save(&mut self) -> bool {
        match self.session.file().map(Path::to_path_buf) {
            Some(file) => self.save_to(&file),
            None => self.save_as(),
        }
    }

    /// Ask where to save, then save there. Whether it saved.
    fn save_as(&mut self) -> bool {
        match files::pick_save(&self.folder(), self.file_name().as_deref()) {
            Some(path) => self.save_to(&path),
            None => false,
        }
    }

    /// Write the document to `path`, which becomes the current file. Whether it saved.
    pub fn save_to(&mut self, path: &Path) -> bool {
        match files::write(path, &to_script(self.session.doc())) {
            Ok(()) => {
                self.session.info(&format!("Saved {}", path.display()));
                self.session.mark_saved(path.to_path_buf());
                true
            }
            Err(e) => {
                self.session.error(&format!("Couldn't save {}: {e}", path.display()));
                false
            }
        }
    }

    /// While something is pending: "Save changes?" with Save / Don't Save / Cancel.
    /// Escape or a click outside the box cancels.
    fn show_unsaved_prompt(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending.clone() else {
            return;
        };
        let name = self.file_name();
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Save changes?");
            ui.label(format!("{} has unsaved changes.", name.as_deref().unwrap_or("This scene")));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for label in [SAVE, DISCARD, CANCEL] {
                    if ui.button(label).clicked() {
                        answer = Some(label);
                    }
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(CANCEL);
        }
        match answer {
            Some(SAVE) => {
                // a cancelled Save As leaves the question open
                if self.save() {
                    self.pending = None;
                    self.carry_out(ctx, pending);
                }
            }
            Some(DISCARD) => {
                self.pending = None;
                self.carry_out(ctx, pending);
            }
            Some(_) => self.pending = None,
            None => {}
        }
    }

    /// Closing the window with unsaved changes asks first.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.closing
            && self.session.has_unsaved_changes()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = self.window_title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Ctrl+N/O/S and Ctrl+Shift+S work everywhere, and return the File menu entry to run.
    /// Ctrl+Z undoes and Ctrl+Y (or Ctrl+Shift+Z) redoes the document, also while typing in
    /// the editor (its lines are the document); in another text box (the command bar, the
    /// View tab's fields) the text box gets them and undoes typing instead.
    /// Tab over the viewport toggles perspective/orthographic (instead of moving focus).
    fn handle_shortcuts(&mut self, ctx: &egui::Context) -> Option<FileAction> {
        if self.pending.is_some() {
            return None; // the prompt is open: answer it first
        }
        // Ctrl+Shift+S before Ctrl+S, so the shift isn't ignored
        let file_action = [FileAction::SaveAs, FileAction::Save, FileAction::Open, FileAction::New]
            .into_iter()
            .find(|action| ctx.input_mut(|i| i.consume_shortcut(&action.shortcut())));
        if file_action.is_some() {
            return file_action;
        }

        if self.viewport.pointer_over(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            self.viewport.toggle_projection();
            // egui already planned to move keyboard focus to the next widget on this Tab;
            // cancel that, or focus lands in a text box and WASD stops moving the camera
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        // nothing has the keyboard (as when the program starts) and the editor is showing:
        // Enter and Tab are line 1's, as in any line, without a click first. Letters stay
        // the view's (WASD); Tab over the view was taken above.
        if self.tab == Tab::Editor && ctx.memory(|m| m.focused().is_none()) {
            for (key, editor_key) in [
                (egui::Key::Enter, crate::editor_keys::Key::Enter),
                (egui::Key::Tab, crate::editor_keys::Key::Tab),
            ] {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                    // egui planned to move focus to the next widget on a Tab: the editor
                    // puts the cursor where the edit says instead
                    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                    self.editor.press_in_slot(editor_key);
                }
            }
        }
        if ctx.egui_wants_keyboard_input() && !self.editor.has_focus() {
            return None;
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
        None
    }
}

impl eframe::App for CalcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
