//! `c = grid(a, b, n)` (docs/design/maps.md, "The points"): points the user makes, a value
//! above `Expr` as a matrix is. It holds two corners and two counts, never a list of points.
//!
//! ```text
//! p = grid(0, 1, 5)                     5 points in ℝ, from 0 to 1
//! c = grid(-2 - 1.5i, 1 + 1.5i, 600)    600 across, and as many up as make the cells square
//! ```

use crate::lang::components::split_tuple;
use crate::lang::error::{MathError, Result};

/// The most points one grid has.
pub const MAX_GRID_POINTS: u64 = 1_000_000;

/// An evenly spaced set of points: a rectangle of ℂ, or an interval of ℝ (`up` is then 1).
#[derive(Debug, Clone, PartialEq)]
pub struct PointGrid {
    /// The lower left and upper right corners, (re, im).
    lo: [f64; 2],
    hi: [f64; 2],
    across: u32,
    up: u32,
    complex: bool,
}

impl PointGrid {
    /// The points of `across` by `up` from `lo` to `hi`, in ℂ: for code that has the numbers
    /// already (a picture). Reading text goes through a definition.
    #[must_use]
    pub fn new(lo: [f64; 2], hi: [f64; 2], across: u32, up: u32) -> PointGrid {
        PointGrid { lo, hi, across, up, complex: true }
    }

    /// `grid(a, b, n)` from its corners and count.
    pub(crate) fn between(a: [f64; 2], b: [f64; 2], n: f64, complex: bool) -> Result<PointGrid> {
        if n.fract() != 0.0 || n < 2.0 {
            return Err(MathError::new(format!("a grid has a whole number of points, 2 or more, not {n}")));
        }
        if a == b {
            return Err(MathError::new("a grid's two corners are different points"));
        }
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        let (width, height) = (hi[0] - lo[0], hi[1] - lo[1]);
        if !(width.is_finite() && height.is_finite()) {
            return Err(MathError::new("a grid's corners are too far apart"));
        }
        // counted in f64, so a huge count is refused and never cast
        let (across, up) = if !complex {
            (n, 1.0)
        } else if width == 0.0 {
            (1.0, n)
        } else {
            (n, ((n - 1.0) * height / width).round() + 1.0)
        };
        if across * up > MAX_GRID_POINTS as f64 {
            return Err(MathError::new(format!(
                "a grid has at most {MAX_GRID_POINTS} points, and this one has {}",
                (across * up).min(1e300)
            )));
        }
        Ok(PointGrid { lo, hi, across: across as u32, up: up as u32, complex })
    }

    #[must_use]
    pub fn lo(&self) -> [f64; 2] {
        self.lo
    }

    #[must_use]
    pub fn hi(&self) -> [f64; 2] {
        self.hi
    }

    #[must_use]
    pub fn across(&self) -> u32 {
        self.across
    }

    #[must_use]
    pub fn up(&self) -> u32 {
        self.up
    }

    /// Whether its points are in ℂ (`grid(0, 1, 5)` is in ℝ).
    #[must_use]
    pub fn is_complex(&self) -> bool {
        self.complex
    }

    #[must_use]
    pub fn count(&self) -> u64 {
        u64::from(self.across) * u64::from(self.up)
    }

    /// The distance between neighbouring points, across and up. A grid one point wide has the
    /// other direction's, so its cells are square.
    #[must_use]
    pub fn spacing(&self) -> [f64; 2] {
        let along = |i: usize, n: u32| (n > 1).then(|| (self.hi[i] - self.lo[i]) / f64::from(n - 1));
        let (x, y) = (along(0, self.across), along(1, self.up));
        [x.or(y).unwrap_or(1.0), y.or(x).unwrap_or(1.0)]
    }

    /// The point (i, j): i across from the left, j up from the bottom.
    #[must_use]
    pub fn point(&self, i: u32, j: u32) -> [f64; 2] {
        let [dx, dy] = self.spacing();
        [self.lo[0] + f64::from(i) * dx, self.lo[1] + f64::from(j) * dy]
    }

    /// The (i, j) of the point whose cell holds `at`: each point is its cell's centre.
    #[must_use]
    pub fn cell(&self, at: [f64; 2]) -> Option<(u32, u32)> {
        let [dx, dy] = self.spacing();
        let index = |v: f64, lo: f64, d: f64, n: u32| {
            let k = ((v - lo) / d).round();
            (k >= 0.0 && k <= f64::from(n - 1)).then_some(k as u32)
        };
        Some((index(at[0], self.lo[0], dx, self.across)?, index(at[1], self.lo[1], dy, self.up)?))
    }

    /// Whether the GPU's numbers (f32) can tell neighbouring points apart.
    #[must_use]
    pub fn resolvable(&self) -> bool {
        let spacing = self.spacing();
        [self.across, self.up].into_iter().enumerate().all(|(i, n)| {
            let far = self.lo[i].abs().max(self.hi[i].abs()) as f32;
            let ulp = f64::from(far.next_up()) - f64::from(far);
            n <= 1 || spacing[i] >= ulp
        })
    }

    /// `600 × 600 points in ℂ`, or `800 points in ℝ`.
    #[must_use]
    pub fn caption(&self) -> String {
        if self.complex {
            format!("{} × {} points in ℂ", self.across, self.up)
        } else {
            format!("{} points in ℝ", self.across)
        }
    }
}

/// The arguments of a body that is one `grid(…)` call, in their parentheses.
pub(crate) fn arguments(body: &str) -> Option<&str> {
    let rest = body.trim().strip_prefix("grid")?.trim_start();
    let (_, after) = split_tuple(rest)?;
    after.is_empty().then_some(rest)
}

/// The three arguments of a body that is one `grid(a, b, n)`: for showing it.
#[must_use]
pub fn grid_arguments(body: &str) -> Option<Vec<&str>> {
    let (parts, _) = split_tuple(arguments(body)?)?;
    (parts.len() == 3).then_some(parts)
}

/// Whether `grid(` is written anywhere in `text`.
pub(crate) fn mentions_grid(text: &str) -> bool {
    text.match_indices("grid").any(|(at, word)| {
        let before = text[..at].chars().next_back();
        !before.is_some_and(|c| c.is_ascii_alphabetic())
            && text[at + word.len()..].trim_start().starts_with('(')
    })
}
