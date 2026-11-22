//! Level curves: where does f(u, v) = c?  All pure functions.
//!
//! - `marching_squares`: grid of values → line segments where the grid crosses one level
//! - `contour_levels`: values + interval → the levels c = k·interval inside their range
//! - `sample_contours`: Equation → 3D line segments for each level (the output axis = c)

use crate::equation::Equation;
use crate::error::{MathError, Result};
use crate::grid::{Grid, linspace};
use crate::sampling::Point;
use crate::ticks::nice_spacing;

/// A line segment in the (u, v) plane: two endpoints.
pub type Segment2 = [[f64; 2]; 2];
/// A line segment in 3D: two (x, y, z) endpoints.
pub type Segment3 = [Point; 2];

// Each grid cell has corners a (u0,v0), b (u1,v0), c (u1,v1), d (u0,v1) and edges
//   0: a–b (bottom)   1: b–c (right)   2: d–c (top)   3: a–d (left)
// The case number has one bit per corner above the level: a=1, b=2, c=4, d=8.
// EDGES[case] = the edges joined by the cell's first segment and (saddles only) second.
// Cases 0 and 15 (all below / all above) have no crossing.
type EdgePair = Option<[usize; 2]>;
const EDGES: [[EdgePair; 2]; 16] = [
    //  first          second
    [None, None],                 // 0
    [Some([3, 0]), None],         // 1   a
    [Some([0, 1]), None],         // 2   b
    [Some([3, 1]), None],         // 3   a b
    [Some([1, 2]), None],         // 4   c
    [Some([3, 0]), Some([1, 2])], // 5   a c    saddle (see below)
    [Some([0, 2]), None],         // 6   b c
    [Some([3, 2]), None],         // 7   a b c
    [Some([2, 3]), None],         // 8   d
    [Some([0, 2]), None],         // 9   a d
    [Some([0, 1]), Some([2, 3])], // 10  b d    saddle (see below)
    [Some([1, 2]), None],         // 11  a b d
    [Some([1, 3]), None],         // 12  c d
    [Some([0, 1]), None],         // 13  a c d
    [Some([0, 3]), None],         // 14  b c d
    [None, None],                 // 15
];

/// Segments where `values` crosses `level`.
///
/// `values.get(row, col)` is f(u[col], v[row]). Cells with an undefined corner (NaN)
/// are skipped.
pub fn marching_squares(values: &Grid<f64>, u: &[f64], v: &[f64], level: f64) -> Vec<Segment2> {
    assert_eq!((values.rows(), values.cols()), (v.len(), u.len()), "grid shape must be (v, u)");
    let mut segments = Vec::new();
    for row in 0..values.rows().saturating_sub(1) {
        for col in 0..values.cols().saturating_sub(1) {
            let a = *values.get(row, col);
            let b = *values.get(row, col + 1);
            let c = *values.get(row + 1, col + 1);
            let d = *values.get(row + 1, col);
            if ![a, b, c, d].iter().all(|f| f.is_finite()) {
                continue;
            }
            let above = |f: f64| f > level;
            let mut case = above(a) as usize
                | (above(b) as usize) << 1
                | (above(c) as usize) << 2
                | (above(d) as usize) << 3;

            // Saddles (two opposite corners above) are ambiguous, so look at the cell's
            // center. If it's above, the two "above" corners connect through the middle,
            // and the lines must cut off the other two corners instead: swap 5 and 10.
            if (a + b + c + d) / 4.0 > level {
                case = match case {
                    5 => 10,
                    10 => 5,
                    other => other,
                };
            }

            let (u0, u1, v0, v1) = (u[col], u[col + 1], v[row], v[row + 1]);
            // how far along an edge (0..1) the level is crossed
            let cross = |from: f64, to: f64| (level - from) / (to - from);
            let edge_point = |edge: usize| match edge {
                0 => [u0 + cross(a, b) * (u1 - u0), v0], // bottom
                1 => [u1, v0 + cross(b, c) * (v1 - v0)], // right
                2 => [u0 + cross(d, c) * (u1 - u0), v1], // top
                _ => [u0, v0 + cross(a, d) * (v1 - v0)], // left
            };
            for [e1, e2] in EDGES[case].iter().flatten() {
                segments.push([edge_point(*e1), edge_point(*e2)]);
            }
        }
    }
    segments
}

/// More lines than this is unreadable, and slow to redraw while panning.
pub const MAX_LEVELS: usize = 50;
pub const AUTO_LEVEL_COUNT: usize = 10;

/// Every multiple of `interval` strictly inside the range of the (finite) values.
///
/// `None` picks a round interval giving about 10 levels. If the interval would give
/// more than `max_levels`, it's multiplied up (×2, ×3, …) until it fits, so the levels
/// shown are always multiples of the interval asked for. An interval that isn't a
/// positive number has no levels.
pub fn contour_levels(values: &[f64], interval: Option<f64>, max_levels: usize) -> Vec<f64> {
    contour_levels_within(values, ANY_VALUE, interval, max_levels)
}

/// No limit, for `contour_levels_within` and `sample_contours`.
pub const ANY_VALUE: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

/// Like `contour_levels`, for only the values within `within`: the levels, automatic or
/// not, are the ones inside the part of the range that shows (the 3D box's height).
pub fn contour_levels_within(
    values: &[f64],
    within: (f64, f64),
    interval: Option<f64>,
    max_levels: usize,
) -> Vec<f64> {
    let finite = values.iter().copied().filter(|v| v.is_finite());
    let (lo, hi) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (lo, hi) = (lo.max(within.0), hi.min(within.1));
    if lo > hi || hi - lo < 1e-12 {
        return vec![]; // no values, or a constant: its "level set" is the whole plane
    }
    let interval = interval.unwrap_or_else(|| nice_spacing(hi - lo, AUTO_LEVEL_COUNT));
    if !(interval > 0.0 && interval.is_finite()) {
        return vec![];
    }
    let interval = interval * effective_multiplier(lo, hi, interval, max_levels);

    // At most max_levels multiples fit now, but loop a bounded number of times anyway: with
    // values far from 0, k can be so large that k + 1 == k in floating point.
    let first = (lo / interval).ceil();
    (0..=max_levels + 1)
        .map(|j| round_to_12_decimals((first + j as f64) * interval))
        .take_while(|c| *c < hi)
        .filter(|c| lo < *c)
        .collect()
}

/// 0.30000000000000004 → 0.3, so levels print and compare as the round numbers they are.
fn round_to_12_decimals(x: f64) -> f64 {
    let rounded: f64 = format!("{x:.12}").parse().expect("a formatted f64 parses");
    rounded + 0.0 // turns -0.0 into 0.0
}

/// How many intervals to skip per drawn level so at most `max_levels` fit in [lo, hi].
///
/// A float, not an integer: a tiny interval over a huge range needs a multiplier far
/// beyond any integer type (1e-6 over 0..1e300 needs about 1e304).
pub fn effective_multiplier(lo: f64, hi: f64, interval: f64, max_levels: usize) -> f64 {
    ((hi - lo) / interval / max_levels as f64).ceil().max(1.0)
}

/// The level curves at one level.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourLevel {
    pub level: f64,
    pub segments: Vec<Segment3>,
}

/// Level curves of a 2-input equation, as 3D segments with the output axis set to the level.
///
/// One entry per multiple of `interval` within the values seen in this range, and within
/// `within` (see `contour_levels_within`; `ANY_VALUE` for no limit). `range1` is for
/// `eq.inputs[0]`, `range2` for `eq.inputs[1]`.
pub fn sample_contours(
    eq: &Equation,
    range1: (f64, f64),
    range2: (f64, f64),
    interval: Option<f64>,
    within: (f64, f64),
    n: usize,
) -> Result<Vec<ContourLevel>> {
    let [a, b] = eq.inputs[..] else {
        return Err(MathError::new(format!("'{}' needs 2 inputs to have level curves", eq.text)));
    };
    let (u, v) = (linspace(range1.0, range1.1, n), linspace(range2.0, range2.1, n));
    let values = Grid::from_fn(n, n, |row, col| eq.eval(&[u[col], v[row]]));

    let lift = |[p, q]: [f64; 2], level: f64| {
        let mut point = [0.0; 3];
        point[a.index()] = p;
        point[b.index()] = q;
        point[eq.output.index()] = level;
        point
    };
    Ok(contour_levels_within(values.values(), within, interval, MAX_LEVELS)
        .into_iter()
        .map(|level| ContourLevel {
            level,
            segments: marching_squares(&values, &u, &v, level)
                .into_iter()
                .map(|[p, q]| [lift(p, level), lift(q, level)])
                .collect(),
        })
        .collect())
}
