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

/// A grid covering the visible ranges of a 2D view. Major lines are labelled with their
/// value: vertical ones on the bottom edge, horizontal ones on the left edge.
#[must_use]
pub fn grid_mesh(plane: Plane, h_range: Range, v_range: Range) -> Mesh {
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

    let mut labels = Vec::new();
    for (lines, axis, place) in [(&h_lines, h_axis, Place::BottomEdge), (&v_lines, v_axis, Place::LeftEdge)] {
        for &(value, _) in lines.iter().filter(|(_, level)| *level >= GridLevel::Major) {
            // on the bottom-left corner's edges, moved along `axis` to the line
            let mut anchor = [0.0; 3];
            anchor[h_axis.index()] = h_range.0;
            anchor[v_axis.index()] = v_range.0;
            anchor[axis.index()] = value;
            labels.push(Label { text: grid_number(value), anchor, color: GRID_TEXT, place });
        }
    }
    Mesh { shape: Shape::Grid(vertices), labels, note: None }
}

/// A grid value as a short label: 0.30000000000000004 → "0.3", -0 → "0".
#[must_use]
pub fn grid_number(value: f64) -> String {
    let tidy: f64 = format!("{value:.10}").parse().expect("a formatted f64 parses");
    format_g(tidy + 0.0, 6)
}
