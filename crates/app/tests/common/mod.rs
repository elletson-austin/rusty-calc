//! Helpers shared by the UI test files.
#![allow(dead_code)] // each test file uses a different subset

use eframe::egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rusty_calc::CalcApp;
use rusty_calc::command_bar::NAME as COMMAND;

/// Type a line into the command bar and press Enter.
pub fn type_command(harness: &mut Harness<'static, CalcApp>, line: &str) {
    harness.get_by_label(COMMAND).click();
    harness.run();
    harness.get_by_label(COMMAND).type_text(line);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}
