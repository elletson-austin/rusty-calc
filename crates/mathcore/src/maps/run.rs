//! A map's run, the line under its row: `from <start> steps <n>` (docs/design/maps.md).

use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::maps::map::Map;
use crate::numeric::iterate::iterate;
use crate::plot::parametric::number_in;

/// The most steps one run takes.
pub const MAX_MAP_STEPS: usize = 10_000;

const USAGE: &str = "a map's run is written from x0 steps n: where it starts, and how many times at most";

/// One run of a map: where it starts and how many steps it may take.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The line's text after `from`.
    text: String,
    map: Map,
    start: f64,
    steps: usize,
}

impl Run {
    /// The line's text after `from`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn map(&self) -> &Map {
        &self.map
    }

    #[must_use]
    pub fn start(&self) -> f64 {
        self.start
    }

    /// The most steps it takes.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// The values x₀, x₁, …: the start, then one for each step taken.
    #[must_use]
    pub fn orbit(&self) -> Vec<f64> {
        let mut values = Vec::new();
        let _ = self.walk(|x| values.push(x)); // the count is one less than the values
        values
    }

    /// The steps taken while the braces held.
    #[must_use]
    pub fn count(&self) -> usize {
        self.walk(|_| {})
    }

    fn walk(&self, each: impl FnMut(f64)) -> usize {
        iterate(self.start, self.steps, |x| self.map.holds(x), |x| self.map.next(x), each)
    }
}

/// Reads a line's text after `from`, for `map`, inlining `defs`.
pub fn parse_run_with(map: &Map, text: &str, defs: &Definitions) -> Result<Run> {
    let text = text.trim();
    let words: Vec<&str> = text.split_whitespace().collect();
    let has = |name: &str| words.iter().any(|w| w.eq_ignore_ascii_case(name));
    if has("step") {
        return Err(MathError::new("a map's step has no size: steps n"));
    }
    if has("colormap") {
        return Err(MathError::new("one start has no picture to color"));
    }
    if has("for") || has("method") || has("phase") {
        return Err(MathError::new("a map has no time: from x0 steps n"));
    }
    let at =
        words.iter().position(|w| w.eq_ignore_ascii_case("steps")).ok_or_else(|| MathError::new(USAGE))?;
    let (start, steps) = (words[..at].join(" "), words[at + 1..].join(" "));
    if start.is_empty() || steps.is_empty() {
        return Err(MathError::new(USAGE));
    }
    let start = number_in(&start, defs, "a map's start")?;
    let steps = number_in(&steps, defs, "the number of steps")?;
    if steps.fract() != 0.0 || !(1.0..=MAX_MAP_STEPS as f64).contains(&steps) {
        return Err(MathError::new(format!(
            "steps is a whole number from 1 to {MAX_MAP_STEPS}, not {steps}"
        )));
    }
    Ok(Run { text: text.to_string(), map: map.clone(), start, steps: steps as usize })
}
