//! The 2D view's grid: grey graph paper in three levels, and the axes.
//!
//! White lines on the dark background (docs/design/view-2d.md, decision 1): every 0.2 units
//! at 4% opacity, every 1 at 9%, every 5 at 19%, all 1 px; the axes at 60%, 1.5 px, at the
//! default zoom. As the view zooms, the steps follow `nice_spacing` (1-2-5), so the three
//! levels keep their ratio (1 : 5 : 25 fine to major). One mesh, its lines sorted back to
//! front (fine, unit, major, axes) so the brighter ones are never covered; a line that
//! coincides with a higher level is drawn only at the higher one.

use super::{GRID_TEXT, GridVertex, Label, MAX_GRID_LINES, Mesh, Place, Range, Shape, fits_f32, to_f32};
use document::{Plane, format_g};
use mathcore::{Axis, nice_spacing};

/// One level of the grid, from the faintest to the axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridLevel {
    /// Every 0.2 units at the default zoom: a fifth of the unit step.
    Fine,
    /// Every 1 unit at the default zoom.
    Unit,
    /// Every 5 units at the default zoom: five unit steps.
    Major,
    /// The lines through zero.
    Axis,
}

impl GridLevel {
    /// The levels in drawing order, back to front.
    pub const ALL: [GridLevel; 4] = [GridLevel::Fine, GridLevel::Unit, GridLevel::Major, GridLevel::Axis];

    /// The line's opacity (white over the background).
    #[must_use]
    pub fn alpha(self) -> f32 {
        match self {
            GridLevel::Fine => 0.04,
            GridLevel::Unit => 0.09,
            GridLevel::Major => 0.19,
            GridLevel::Axis => 0.60,
        }
    }

    /// The line's width, in line widths (1 px at a pixel ratio of 1).
    #[must_use]
    pub fn width(self) -> f32 {
        match self {
            GridLevel::Fine | GridLevel::Unit | GridLevel::Major => 1.0,
            GridLevel::Axis => 1.5,
        }
    }
}

/// Unit steps per major step, and fine steps per unit step.
const MAJOR_UNITS: i64 = 5;
const FINE_PER_UNIT: i64 = 5;
/// The unit step is the `nice_spacing` that puts this many across the shorter side: 20, so
/// the default view (about 20 units across) has steps of 1.
const UNITS_ACROSS: usize = 20;

/// The grid's lines across one range: (value, level), each line at its highest level.
fn line_values((lo, hi): Range, shared_unit: f64) -> Vec<(f64, GridLevel)> {
    let too_many = (hi - lo) / shared_unit > MAX_GRID_LINES as f64;
    let unit = if too_many { nice_spacing(hi - lo, UNITS_ACROSS) } else { shared_unit };
    // the fine level only while there aren't too many of them
    let fine_fits = (hi - lo) / unit * FINE_PER_UNIT as f64 <= MAX_GRID_LINES as f64;
    let (step, per_unit) = if fine_fits { (unit / FINE_PER_UNIT as f64, FINE_PER_UNIT) } else { (unit, 1) };
    let per_major = per_unit * MAJOR_UNITS;
    let (first, last) = ((lo / step).floor(), (hi / step).ceil());
    // bounded, in case k is so large that k + 1 == k in floating point
    (0..=MAX_GRID_LINES + 2)
        .map(|j| first + j as f64)
        .take_while(|k| *k <= last)
        .map(|k| {
            let level = if k == 0.0 {
                GridLevel::Axis
            } else if k.rem_euclid(per_major as f64) == 0.0 {
                GridLevel::Major
            } else if k.rem_euclid(per_unit as f64) == 0.0 {
                GridLevel::Unit
            } else {
                GridLevel::Fine
            };
            (k * step, level)
        })
        .collect()
}

/// A grid covering the visible ranges of a 2D view, which is `size` points across and high.
/// The axes carry numbers at every whole number (`label_values`): `Place::AxisH` for the
/// vertical lines' along the horizontal axis, `Place::AxisV` for the horizontal lines'
/// along the vertical axis.
#[must_use]
pub fn grid_mesh(plane: Plane, h_range: Range, v_range: Range, size: (f64, f64)) -> Mesh {
    let (h_axis, v_axis, _) = plane.axes();
    let shared = nice_spacing((h_range.1 - h_range.0).min(v_range.1 - v_range.0), UNITS_ACROSS);
    let (h_lines, v_lines) = (line_values(h_range, shared), line_values(v_range, shared));

    let mut vertices = Vec::new();
    // every line at `level`: a line at `value` on axis `across`, running the length of
    // `extent` along axis `along`
    let mut add_lines =
        |level: GridLevel, lines: &[(f64, GridLevel)], along: Axis, across: Axis, extent: Range| {
            for &(value, _) in lines.iter().filter(|(_, l)| *l == level) {
                let ends = [extent.0, extent.1].map(|end| {
                    let mut position = [0.0; 3];
                    position[along.index()] = end;
                    position[across.index()] = value;
                    position
                });
                if ends.iter().all(fits_f32) {
                    for position in ends {
                        vertices.push(GridVertex {
                            position: to_f32(position),
                            color: [1.0; 3],
                            alpha: level.alpha(),
                            width: level.width(),
                        });
                    }
                }
            }
        };
    for level in GridLevel::ALL {
        add_lines(level, &v_lines, h_axis, v_axis, h_range); // horizontal lines
        add_lines(level, &h_lines, v_axis, h_axis, v_range); // vertical lines
    }

    // the numbers: on the axes, anchored on the axis line (the view moves one whose axis is
    // off screen to the edge, and puts the halo behind it)
    let mut labels = Vec::new();
    for (range, along, extent, place) in
        [(h_range, h_axis, size.0, Place::AxisH), (v_range, v_axis, size.1, Place::AxisV)]
    {
        let unit = axis_unit(range, shared);
        for value in label_values(range, unit, extent, place == Place::AxisH) {
            // zero is written once, at the vertical axis's foot (beside the origin)
            if value == 0.0 && place == Place::AxisH {
                continue;
            }
            let mut anchor = [0.0; 3]; // on the axis line: the other coordinate is 0
            anchor[along.index()] = value;
            labels.push(Label { text: grid_number(value), anchor, color: GRID_TEXT, place });
        }
    }
    Mesh { shape: Shape::Grid(vertices), labels, note: None }
}

/// A digit of a grid number is about this many points wide (12-point text), and a number
/// needs this much more room than its digits (the gap between neighbours).
pub(super) const CHAR_POINTS: f64 = 6.5;
const NUMBER_PAD: f64 = 8.0;
/// Numbers along the vertical axis are 14 points high; they need this much room.
const V_LABEL_POINTS: f64 = 20.0;

/// The most numbers along one axis (a guard: a view this wide would be thousands of points).
const MAX_LABELS: usize = 100;

/// The unit step along one axis (`line_values`' choice).
fn axis_unit((lo, hi): Range, shared_unit: f64) -> f64 {
    if (hi - lo) / shared_unit > MAX_GRID_LINES as f64 {
        nice_spacing(hi - lo, UNITS_ACROSS)
    } else {
        shared_unit
    }
}

/// Where the numbers go along an axis `extent` points long: at every whole number (every
/// multiple of the unit step); when they would crowd (a number plus `NUMBER_PAD` wider than
/// the room between neighbours; along the vertical axis, `V_LABEL_POINTS`), at every 5th
/// (the major lines), then every 10th, 50th, 100th, ... until there is room. So the numbers
/// are always on lines of the grid and never overlap. At most `MAX_LABELS`.
#[must_use]
pub fn label_values((lo, hi): Range, unit: f64, extent: f64, horizontal: bool) -> Vec<f64> {
    if !(unit > 0.0 && unit.is_finite() && hi > lo && extent > 0.0) {
        return Vec::new();
    }
    let points_per_unit = extent / (hi - lo) * unit;
    // 1, 5, 10, 50, 100, ... (a bounded search; 1e20 steps is plenty)
    let mut every = 1.0_f64;
    for step in 0..40 {
        let values: Vec<f64> = {
            let (step_size, first) = (unit * every, (lo / (unit * every)).ceil());
            (0..MAX_LABELS)
                .map(|j| (first + j as f64) * step_size)
                .take_while(|v| *v <= hi)
                .filter(|v| v.is_finite())
                .collect()
        };
        let room = points_per_unit * every;
        let needed = if horizontal {
            let digits = values.iter().map(|v| grid_number(*v).chars().count()).max().unwrap_or(0);
            digits as f64 * CHAR_POINTS + NUMBER_PAD
        } else {
            V_LABEL_POINTS
        };
        if room >= needed || step == 39 {
            return values;
        }
        every *= if step % 2 == 0 { MAJOR_UNITS as f64 } else { 2.0 };
    }
    Vec::new()
}

/// A grid value as a short label: 0.30000000000000004 → "0.3", -0 → "0".
#[must_use]
pub fn grid_number(value: f64) -> String {
    let tidy: f64 = format!("{value:.10}").parse().expect("a formatted f64 parses");
    format_g(tidy + 0.0, 6)
}
