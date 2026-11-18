//! The one error type the math core returns for bad user input.

use std::fmt;

/// Something the user typed can't be parsed, differentiated, or plotted.
#[derive(Debug, Clone, PartialEq)]
pub struct MathError {
    pub message: String,
    /// Character position in the typed text, for errors found while parsing.
    pub pos: Option<usize>,
}

impl MathError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), pos: None }
    }

    pub fn at(message: impl Into<String>, pos: usize) -> Self {
        Self { message: message.into(), pos: Some(pos) }
    }
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.pos {
            Some(pos) => write!(f, "{} (at position {pos})", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for MathError {}

pub type Result<T> = std::result::Result<T, MathError>;
