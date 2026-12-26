//! A preset's commands: `add lorenz`, `preset lorenz` and `lorenz`.

use super::{Command, ParseError, message_err};
use crate::presets::Preset;

/// `add lorenz`
pub(super) fn parse_add(rest: &str) -> Result<Command, ParseError> {
    match Preset::from_name(rest) {
        Some(preset) => Ok(Command::Add(preset)),
        None => {
            let names: Vec<&str> = Preset::ALL.iter().map(|p| p.name()).collect();
            message_err(format!("Usage: add {}   (to plot, use: plot <equation>)", names.join(" | ")))
        }
    }
}

/// `preset lorenz`
pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    match Preset::from_name(rest) {
        Some(preset) => Ok(Command::Add(preset)),
        None => message_err("Usage: preset lorenz | mandelbrot"),
    }
}

/// The Lorenz demo's settings were `set lorenz rho 20`; it's a preset now (5e5).
pub(super) fn old_setting() -> Result<Command, ParseError> {
    message_err(
        "the Lorenz attractor's settings are its lines now: its constants sigma, rho and b (with sliders), and its particles line",
    )
}
