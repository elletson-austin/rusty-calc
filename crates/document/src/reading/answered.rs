//! A reading whose plots hold the exact answers of their searches (plot/exact.rs).

use super::{Item, LineReading, Reading};
use crate::plot::Plot;

impl Reading {
    /// This reading with every plot that searches holding its exact answer (plot/exact.rs):
    /// a line's above it or one of `before`'s where the search is the same, so an edit works
    /// out only what it changed.
    pub(crate) fn answered(self, before: &Reading) -> Reading {
        let mut lines: Vec<LineReading> = Vec::with_capacity(self.lines.len());
        for line in self.lines {
            let line = match line.item {
                Item::Plot(plot) if plot.wants_answer() => {
                    let known = lines.iter().chain(&before.lines).filter_map(LineReading::plot);
                    let plot = plot.answered(known);
                    LineReading { item: Item::Plot(Box::new(plot)), ..line }
                }
                item => LineReading { item, ..line },
            };
            lines.push(line);
        }
        Reading { lines, ..self }
    }
}

impl LineReading {
    fn plot(&self) -> Option<&Plot> {
        if let Item::Plot(plot) = &self.item { Some(plot) } else { None }
    }
}
