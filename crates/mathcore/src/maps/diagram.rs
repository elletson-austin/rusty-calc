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
use crate::numeric::lanes::{LANES, Lanes, Program};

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
        match self.rule.program() {
            Some(program) => self.walk_together(&program, &mut dot),
            None => self.walk_one_by_one(&mut dot),
        }
    }

    /// The most dots `walk` gives: one for every step from `skip` on, at every point.
    #[must_use]
    pub fn most_dots(&self) -> usize {
        self.grid.across() as usize * (self.steps + 1 - self.skip.min(self.steps))
    }

    /// `walk` for a rule with no braces that takes the same road at every point: `LANES`
    /// runs step together, and their dots are given when they're done, in the order of the
    /// runs one by one. A run ends where `iterate` ends it: at its last finite value.
    fn walk_together(&self, rule: &Program, dot: &mut impl FnMut(f64, f64)) -> usize {
        let mut early = 0;
        let mut stack = Vec::new();
        // every run's values from `skip` on, x_k of them all side by side
        let mut kept: Vec<Lanes> = Vec::new();
        for first in (0..self.grid.across()).step_by(LANES) {
            let count = LANES.min((self.grid.across() - first) as usize);
            // the last lanes may stand for no point: they run at the first's, unread
            let points: Lanes = std::array::from_fn(|lane| {
                self.grid.point(first + if lane < count { lane as u32 } else { 0 }, 0)[0]
            });
            let mut inputs = [self.start.map_or(points, |x| [x; LANES]), points];
            kept.clear();
            if self.skip == 0 {
                kept.push(inputs[0]);
            }
            // how many values each run has, its start among them
            let mut values = [1; LANES];
            let mut going = [true; LANES];
            for k in 1..=self.steps {
                let next = rule.run(&inputs, &mut stack);
                for lane in 0..LANES {
                    going[lane] &= next[lane].is_finite();
                    values[lane] += usize::from(going[lane]);
                }
                if !going[..count].contains(&true) {
                    break;
                }
                if k >= self.skip {
                    kept.push(next);
                }
                inputs[0] = next;
            }
            for lane in 0..count {
                for row in kept.iter().take(values[lane].saturating_sub(self.skip)) {
                    dot(points[lane], row[lane]);
                }
                early += usize::from(values[lane] <= self.steps);
            }
        }
        early
    }

    /// `walk`, a run at a time.
    fn walk_one_by_one(&self, dot: &mut impl FnMut(f64, f64)) -> usize {
        let mut early = 0;
        // the braces' and the rule's working space, kept over the runs: a step allocates nothing
        let (mut held, mut slots) = (Vec::new(), Vec::new());
        for i in 0..self.grid.across() {
            let p = self.grid.point(i, 0)[0];
            let mut k = 0;
            let _ = iterate(
                self.start.unwrap_or(p),
                self.steps,
                |x| self.rule.holds_in(&[x, p], &mut held),
                |x| self.rule.next_in(&[x, p], &mut slots),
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
