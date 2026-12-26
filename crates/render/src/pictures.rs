//! Pictures of maps (docs/design/maps.md, "Drawing it"; the GPU side is gpu-compute.md, G5): a
//! rule run at every point of a grid, each point's cell colored by how long it went on. Pure:
//! what the viewport needs to run one, and the legend's bar.
//!
//! ```text
//! document → pictures → Picture { map, constants, grid, start, steps }
//!                         the viewport restarts its run when anything here changes, and
//!                         builds a new shader only when `map` does
//! ```

use document::{Color, Document, ObjectId, Plot};
use mathcore::PointGrid;

use crate::meshes::height_color;

/// One map over one grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The line it comes from.
    pub id: ObjectId,
    /// mathcore's WGSL for the rule and its condition (`wgsl_map`).
    pub map: String,
    /// The values the rule reads as constants, (re, im).
    pub constants: Vec<[f64; 2]>,
    /// The grid's lower left and upper right points.
    pub lo: [f64; 2],
    pub hi: [f64; 2],
    /// Points across and up.
    pub across: u32,
    pub up: u32,
    pub start: Start,
    /// Steps a point is run at most.
    pub steps: u32,
}

/// Where a point's run starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    /// The same value for every point; the grid's point is a constant of the rule (the
    /// Mandelbrot set).
    Fixed([f64; 2]),
    /// The grid's point itself (a Julia set).
    Point,
}

impl Picture {
    /// The picture's points, as mathcore's grid: where the math of them lives.
    fn grid(&self) -> PointGrid {
        PointGrid::new(self.lo, self.hi, self.across, self.up)
    }

    /// The distance between neighbouring points, across and up.
    #[must_use]
    pub fn spacing(&self) -> [f64; 2] {
        self.grid().spacing()
    }

    /// The point (i, j): i across from the left, j up from the bottom.
    #[must_use]
    pub fn point(&self, i: u32, j: u32) -> [f64; 2] {
        self.grid().point(i, j)
    }

    /// The corners of the rectangle the cells cover: each point is its cell's centre, so half
    /// a cell past the grid's corners.
    #[must_use]
    pub fn cells(&self) -> ([f64; 2], [f64; 2]) {
        let [dx, dy] = self.spacing();
        let [x, y] = self.point(self.across.saturating_sub(1), self.up.saturating_sub(1));
        ([self.lo[0] - dx / 2.0, self.lo[1] - dy / 2.0], [x + dx / 2.0, y + dy / 2.0])
    }

    /// Whether the GPU's numbers (f32) can tell neighbouring points apart.
    #[must_use]
    pub fn resolvable(&self) -> bool {
        self.grid().resolvable()
    }
}

/// The pictures the document asks for: each visible run over a grid that the GPU can draw
/// (one it can't says so on its line).
#[must_use]
pub fn pictures(doc: &Document) -> Vec<Picture> {
    doc.visible_plots().filter_map(|(id, plot)| picture(id, plot)).collect()
}

fn picture(id: ObjectId, plot: &Plot) -> Option<Picture> {
    let run = plot.orbit_of()?.picture()?;
    let shader = run.shader().ok()?;
    let grid = run.grid();
    Some(Picture {
        id,
        map: shader.wgsl.clone(),
        constants: shader.constants.clone(),
        lo: grid.lo(),
        hi: grid.hi(),
        across: grid.across(),
        up: grid.up(),
        start: run.start().map_or(Start::Point, |z| Start::Fixed([z.re, z.im])),
        steps: run.steps() as u32,
    })
}

/// Where `count` steps of at most `steps` sit on the color ramp, 0 to 1: by ln(1 + count),
/// since most points leave in the first few steps.
#[must_use]
pub fn count_position(count: u32, steps: u32) -> f64 {
    if steps == 0 {
        return 0.0;
    }
    (f64::from(count).ln_1p() / f64::from(steps).ln_1p()).min(1.0)
}

/// The color of a point that left after `count` steps.
#[must_use]
pub fn count_color(count: u32, steps: u32) -> Color {
    height_color(count_position(count, steps))
}

/// The color of a point whose run still goes on.
pub const INSIDE_COLOR: Color = [0.0; 3];

/// Evenly spaced colors of the ramp. 4 parts each of 16: the ramp's own corners are among
/// them, so reading between two of these is the ramp.
pub const RAMP: usize = 65;

/// The colormap, sampled: what the cells' shader and the legend's bar read.
#[must_use]
pub fn ramp() -> [Color; RAMP] {
    std::array::from_fn(|i| height_color(i as f64 / (RAMP - 1) as f64))
}

/// The legend's bar of a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureBar {
    /// The bar's colors, evenly along it.
    pub colors: Vec<Color>,
    /// Counts written along it: where each sits (0 to 1) and the count.
    pub marks: Vec<(f64, u32)>,
    /// The color beside the bar, and what it says: never "in the set", which no number of
    /// steps proves.
    pub inside: Color,
    pub inside_label: String,
}

/// Marks this close to the bar's end are left out, so they don't run into its number.
const MARK_GAP: f64 = 0.08;

/// The bar for a run of `steps` steps.
#[must_use]
pub fn picture_bar(steps: u32) -> PictureBar {
    const ROUND: [u32; 14] = [0, 1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000];
    let marks = ROUND
        .into_iter()
        .filter(|&k| k < steps && count_position(k, steps) <= 1.0 - MARK_GAP)
        .chain([steps])
        .map(|k| (count_position(k, steps), k))
        .collect();
    let plural = if steps == 1 { "" } else { "s" };
    PictureBar {
        colors: ramp().to_vec(),
        marks,
        inside: INSIDE_COLOR,
        inside_label: format!("still inside after {steps} step{plural}"),
    }
}
