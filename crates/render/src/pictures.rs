//! Pictures over grids (docs/design/maps.md, "Drawing it"; the GPU side is gpu-compute.md,
//! G5): a rule run at every point of a grid, each point's cell colored by how long it went
//! on; or a value at every point, colored by its angle and size (a map of one step). Pure:
//! what the viewport needs to run one, the colors, and the legend's bar.
//!
//! ```text
//! document → pictures → Picture { map, constants, grid, start, steps }
//!                         the viewport restarts its run when anything here changes, and
//!                         builds a new shader only when `map` does
//! ```

use document::{Color, Document, ObjectId, Plot};
use mathcore::{MapShader, PointGrid};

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
    pub paint: Paint,
}

/// What a cell's color says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// How long the point's run went on.
    Counts,
    /// The angle and size of the point's value (`domain_color`): one step, whose next value
    /// is the point's.
    Values,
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
    if let Some(coloring) = plot.coloring_of() {
        let shader = coloring.shader().ok()?;
        return Some(over(id, shader, coloring.grid(), Start::Fixed([0.0; 2]), 1, Paint::Values));
    }
    let run = plot.orbit_of()?.picture()?;
    let shader = run.shader().ok()?;
    let start = run.start().map_or(Start::Point, |z| Start::Fixed([z.re, z.im]));
    Some(over(id, shader, run.grid(), start, run.steps() as u32, Paint::Counts))
}

fn over(
    id: ObjectId,
    shader: &MapShader,
    grid: &PointGrid,
    start: Start,
    steps: u32,
    paint: Paint,
) -> Picture {
    Picture {
        id,
        map: shader.wgsl.clone(),
        constants: shader.constants.clone(),
        lo: grid.lo(),
        hi: grid.hi(),
        across: grid.across(),
        up: grid.up(),
        start,
        steps,
        paint,
    }
}

/// The color of a point with no value.
pub const UNDEFINED_COLOR: Color = [0.5; 3];

/// Domain coloring (complex.md, 8d): the hue is the value's angle (red at 0, green at 2π/3,
/// blue at −2π/3, cyan at π), the lightness its size: black at 0, the pure hue at |w| = 1,
/// white toward ∞. Grey where there is no value. shaders.wgsl has the same rule.
#[must_use]
pub fn domain_color([re, im]: [f64; 2]) -> Color {
    if re.is_nan() || im.is_nan() {
        return UNDEFINED_COLOR;
    }
    if re.is_infinite() || im.is_infinite() {
        return [1.0; 3];
    }
    let root = re.hypot(im).sqrt();
    let light = if root.is_finite() { root / (1.0 + root) } else { 1.0 };
    // the hue's place around the wheel, 0 to 6
    let turn = (im.atan2(re) / std::f64::consts::TAU).rem_euclid(1.0) * 6.0;
    let chroma = 1.0 - (2.0 * light - 1.0).abs();
    let channel = |shift: f64| {
        let k = (turn + shift).rem_euclid(6.0);
        let pure = ((k - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        (light + chroma * (pure - 0.5)) as f32
    };
    [channel(0.0), channel(4.0), channel(2.0)]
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
    /// What's written along it: where (0 to 1) and the words.
    pub marks: Vec<(f64, String)>,
    /// The color beside the bar, if any, and what's said under the bar: never "in the set",
    /// which no number of steps proves.
    pub inside: Option<Color>,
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
        .map(|k| (count_position(k, steps), k.to_string()))
        .collect();
    let plural = if steps == 1 { "" } else { "s" };
    PictureBar {
        colors: ramp().to_vec(),
        marks,
        inside: Some(INSIDE_COLOR),
        inside_label: format!("still inside after {steps} step{plural}"),
    }
}

/// The bar of a domain coloring: the hues at |w| = 1, from angle −π to π, and what the
/// other colors mean.
#[must_use]
pub fn domain_bar() -> PictureBar {
    let colors = (0..RAMP)
        .map(|i| {
            let angle = (i as f64 / (RAMP - 1) as f64 * 2.0 - 1.0) * std::f64::consts::PI;
            domain_color([angle.cos(), angle.sin()])
        })
        .collect();
    let marks = [(0.0, "arg −π"), (0.25, "−π/2"), (0.5, "0"), (0.75, "π/2"), (1.0, "π")];
    PictureBar {
        colors,
        marks: marks.map(|(at, words)| (at, words.to_string())).to_vec(),
        inside: Some(UNDEFINED_COLOR),
        inside_label: "no value (black: |w| = 0, white: |w| large)".to_string(),
    }
}

/// The bar of a modulus surface of the value `name`: the same hues, at full strength (its
/// size is the height, so there is no black or white, and no value is a hole).
#[must_use]
pub fn modulus_bar(name: &str) -> PictureBar {
    PictureBar { inside: None, inside_label: format!("height: |{name}|"), ..domain_bar() }
}
