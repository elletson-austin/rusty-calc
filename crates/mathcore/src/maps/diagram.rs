//! A run at every point of a real grid: the bifurcation diagram (docs/design/maps.md).
//!
//! ```text
//! r = grid(2.5, 4, 800)
//! x -> r*x*(1 - x)
//!     from 0.5 steps 1000 skip 500      dots (r, x_k) for k from 500 to 1000
//! ```

use crate::definitions::grid::PointGrid;
use crate::lang::error::{MathError, Result};
use crate::maps::map::RealRule;
use crate::numeric::iterate::iterate;

/// The most steps all of a diagram's runs take together (points × steps).
pub const MAX_DIAGRAM_WORK: u64 = 4_000_000;

/// The most dots a diagram draws.
pub const MAX_DIAGRAM_DOTS: u64 = 1_000_000;

/// One map over the points of a real grid, ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    grid: PointGrid,
    /// `None`: each point's run starts at the point.
    start: Option<f64>,
    steps: usize,
    skip: usize,
    /// Its inputs are the variable and the grid's point.
    rule: RealRule,
}

impl Diagram {
    /// Refused where the runs are too much work, or their dots too many: both counted as if
    /// no run ended early.
    pub(crate) fn new(
        grid: PointGrid,
        start: Option<f64>,
        steps: usize,
        skip: usize,
        rule: RealRule,
    ) -> Result<Diagram> {
        let points = grid.count();
        let work = points.saturating_mul(steps as u64);
        if work > MAX_DIAGRAM_WORK {
            return Err(MathError::new(format!(
                "{points} points × {steps} steps is {work} steps (the most is {MAX_DIAGRAM_WORK}): fewer points or steps"
            )));
        }
        let dots = points.saturating_mul((steps + 1 - skip.min(steps)) as u64);
        if dots > MAX_DIAGRAM_DOTS {
            return Err(MathError::new(format!(
                "that's {dots} dots (the most is {MAX_DIAGRAM_DOTS}): skip more steps, or fewer points"
            )));
        }
        Ok(Diagram { grid, start, steps, skip, rule })
    }

    #[must_use]
    pub fn grid(&self) -> &PointGrid {
        &self.grid
    }

    /// The first step that has a dot.
    #[must_use]
    pub fn skip(&self) -> usize {
        self.skip
    }

    /// Gives `dot` each (point, x_k) with k from `skip` on, point by point from the left, and
    /// returns how many of the runs ended before their last step (an orbit's rule: braces
    /// that fail, or no next value).
    pub fn walk(&self, mut dot: impl FnMut(f64, f64)) -> usize {
        let mut early = 0;
        for i in 0..self.grid.across() {
            let p = self.grid.point(i, 0)[0];
            let mut k = 0;
            let _ = iterate(
                self.start.unwrap_or(p),
                self.steps,
                |x| self.rule.holds(&[x, p]),
                |x| self.rule.next(&[x, p]),
                |x| {
                    if k >= self.skip {
                        dot(p, x);
                    }
                    k += 1;
                },
            ); // how it ended is how many values it gave
            early += usize::from(k <= self.steps);
        }
        early
    }
}
