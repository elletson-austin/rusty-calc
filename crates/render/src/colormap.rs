//! The colour map of filled contours and their colorbar: viridis, perceptually ordered (dark
//! purple, through blue and green, to yellow), which reads on the dark background. The stops
//! are the one place its colours are written down; `colormap` interpolates between them.

use document::Color;

/// Viridis at 9 evenly spaced values (matplotlib's, to 3 digits).
const VIRIDIS: [Color; 9] = [
    [0.267, 0.005, 0.329],
    [0.282, 0.157, 0.471],
    [0.244, 0.287, 0.537],
    [0.192, 0.408, 0.557],
    [0.149, 0.510, 0.557],
    [0.122, 0.620, 0.537],
    [0.208, 0.718, 0.475],
    [0.431, 0.808, 0.345],
    [0.992, 0.906, 0.145],
];

/// Where on viridis the lowest band starts: a little in from the very darkest purple, which is
/// close to the view's background.
const FIRST: f32 = 0.06;

/// The colour at `t` (0 lowest, 1 highest; outside is clamped).
#[must_use]
pub fn colormap(t: f64) -> Color {
    let t = (FIRST + (1.0 - FIRST) * (t as f32).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let scaled = t * (VIRIDIS.len() - 1) as f32;
    let i = (scaled.floor() as usize).min(VIRIDIS.len() - 2);
    let f = scaled - i as f32;
    std::array::from_fn(|k| VIRIDIS[i][k] + (VIRIDIS[i + 1][k] - VIRIDIS[i][k]) * f)
}
