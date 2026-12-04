//! The 3D box and the 2D grid: axes, ticks, the numbers along them.

use super::{
    Bounds, GRID_TEXT, GridVertex, Label, MAX_GRID_LINES, Mesh, Place, Range, Shape, fits_f32, line_vertex,
    span, to_f32,
};
use document::{Color, Plane, format_g};
use mathcore::{Axis, Point, nice_spacing};

/// The color of the 3D box's edges.
pub const BOX_EDGES: Color = [0.35; 3];

/// Which of the box's walls face the camera, along x and along y: where the tick numbers go,
/// so they're in front of the plots, not behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearWalls {
    /// The +x wall (`true`) or the -x wall.
    pub x_high: bool,
    /// The +y wall (`true`) or the -y wall.
    pub y_high: bool,
}

/// The walls on the eye's side of the box's middle.
#[must_use]
pub fn near_walls(bounds: Bounds, eye: Point) -> NearWalls {
    let middle = |(lo, hi): Range| (lo + hi) / 2.0;
    NearWalls { x_high: eye[0] >= middle(bounds[0]), y_high: eye[1] >= middle(bounds[1]) }
}

/// The most ticks along one edge (a guard: `nice_spacing` gives about 5).
const MAX_TICKS: usize = 12;

/// The 3D view's frame: three colored axis lines through the origin, wall to wall (x red,
/// y green, z blue), then the box's 12 edges in grey, so it shows where plots are cut off,
/// then tick marks. An axis line that misses the box (the origin is outside it) is cut off
/// entirely.
///
/// Labels: each axis's name past its + end, in its colour; and about 5 tick numbers per
/// axis (in grey, at `nice_spacing` multiples) just outside the box's edges nearest the
/// camera (`near`): x along the bottom edge on the near y wall, y along the bottom edge on
/// the near x wall, z up the side edge on the near x wall and the far y wall (a side of the
/// picture, not its front, so the numbers don't cover the plot).
#[must_use]
pub fn axes_mesh(bounds: Bounds, near: NearWalls) -> Mesh {
    let mut segments: Vec<(Point, Point, Color)> = Vec::with_capacity(3 + 12 + 3 * MAX_TICKS);
    for axis in Axis::ALL {
        let mut color = [0.0; 3];
        color[axis.index()] = 1.0;
        let (lo, hi) = bounds[axis.index()];
        let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
        (a[axis.index()], b[axis.index()]) = (lo, hi);
        segments.push((a, b, color));
    }
    // each edge runs along one axis, at one of the two walls of each of the other two
    for axis in 0..3 {
        let (other1, other2) = ((axis + 1) % 3, (axis + 2) % 3);
        for wall1 in [bounds[other1].0, bounds[other1].1] {
            for wall2 in [bounds[other2].0, bounds[other2].1] {
                let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
                (a[axis], b[axis]) = bounds[axis];
                (a[other1], b[other1]) = (wall1, wall1);
                (a[other2], b[other2]) = (wall2, wall2);
                segments.push((a, b, BOX_EDGES));
            }
        }
    }

    let mut labels = Vec::new();
    let wall = |axis: usize, high: bool| if high { bounds[axis].1 } else { bounds[axis].0 };
    // a step outward from the box along `axis`, toward wall `high`: a fraction of its span
    let out = |axis: usize, high: bool, fraction: f64| {
        let step = span(bounds[axis]) * fraction;
        if high { step } else { -step }
    };
    // (the axis the edge runs along, and the two walls it lies on: (axis, high wall?))
    let edges = [
        (0, [(1, near.y_high), (2, false)]),
        (1, [(0, near.x_high), (2, false)]),
        (2, [(0, near.x_high), (1, !near.y_high)]),
    ];
    for (axis, walls) in edges {
        for (value, text) in ticks(bounds[axis]) {
            let (mut on_edge, mut mark_end, mut anchor) = ([0.0; 3], [0.0; 3], [0.0; 3]);
            for p in [&mut on_edge, &mut mark_end, &mut anchor] {
                p[axis] = value;
            }
            for (other, high) in walls {
                on_edge[other] = wall(other, high);
                mark_end[other] = wall(other, high) + out(other, high, 0.025);
                anchor[other] = wall(other, high) + out(other, high, 0.08);
            }
            segments.push((on_edge, mark_end, BOX_EDGES));
            labels.push(Label { text, anchor, color: GRID_TEXT, place: Place::Center });
        }
    }
    for axis in Axis::ALL {
        let i = axis.index();
        // the axis's colour, lightened so the name reads on the dark background
        let mut color = [0.6; 3];
        color[i] = 1.0;
        let mut anchor = [0.0; 3];
        anchor[i] = bounds[i].1 + span(bounds[i]) * 0.06;
        labels.push(Label { text: axis.name().to_string(), anchor, color, place: Place::Name });
    }
    labels.retain(|l| fits_f32(&l.anchor));

    let vertices = segments
        .into_iter()
        .filter(|(a, b, _)| fits_f32(a) && fits_f32(b))
        .flat_map(|(a, b, color)| [line_vertex(a, color), line_vertex(b, color)])
        .collect();
    Mesh { shape: Shape::Lines(vertices), labels, note: None }
}

/// About 5 tidy values across `range` (multiples of `nice_spacing`), at most `MAX_TICKS`,
/// each with its text: as many significant digits as it takes to tell neighbours apart
/// (on a box from 1000000 to 1000007, `1000003`, not `1e+06`).
fn ticks((lo, hi): Range) -> Vec<(f64, String)> {
    let spacing = nice_spacing(hi - lo, 5);
    if !(spacing > 0.0 && spacing.is_finite()) {
        return Vec::new();
    }
    let first = (lo / spacing - 1e-9).ceil();
    let biggest = lo.abs().max(hi.abs());
    let apart = biggest.log10().floor() - spacing.log10().floor() + 1.0;
    // and every digit before the point, up to %g's six (60 to one digit is 6e+01)
    let whole = (biggest.log10().floor() + 1.0).min(6.0);
    let digits = apart.max(whole).clamp(1.0, 15.0) as usize;
    (0..MAX_TICKS)
        .map(|j| (first + j as f64) * spacing)
        .take_while(|v| *v <= hi + spacing * 1e-9)
        .map(|v| {
            // tidied first, so 0.30000000000000004 reads 0.3
            let tidy = (v / spacing).round() * spacing;
            (v, format_g(tidy + 0.0, digits.max(1)))
        })
        .collect()
}

/// A grid covering the visible ranges of a 2D view, with every `major_every`-th line major.
/// Major lines are labelled with their value: vertical ones on the bottom edge,
/// horizontal ones on the left edge.
#[must_use]
pub fn grid_mesh(plane: Plane, h_range: Range, v_range: Range, major_every: i64) -> Mesh {
    let (h_axis, v_axis, _) = plane.axes();
    let shared = nice_spacing((h_range.1 - h_range.0).min(v_range.1 - v_range.0), 10);

    // (value, is it major?) for every grid line across a range
    let line_values = |(lo, hi): Range| -> Vec<(f64, bool)> {
        let too_many = (hi - lo) / shared > MAX_GRID_LINES as f64;
        let spacing = if too_many { nice_spacing(hi - lo, 10) } else { shared };
        let (first, last) = ((lo / spacing).floor(), (hi / spacing).ceil());
        // bounded, in case k is so large that k + 1 == k in floating point
        (0..=MAX_GRID_LINES + 2)
            .map(|j| first + j as f64)
            .take_while(|k| *k <= last)
            .map(|k| (k * spacing, k.rem_euclid(major_every as f64) == 0.0))
            .collect()
    };
    let (h_lines, v_lines) = (line_values(h_range), line_values(v_range));

    let mut vertices = Vec::new();
    // a line at `value` on axis `across`, running the length of `extent` along axis `along`
    let mut add_lines = |lines: &[(f64, bool)], along: Axis, across: Axis, extent: Range| {
        for &(value, major) in lines {
            let color = if major { [0.7; 3] } else { [0.4; 3] };
            let ends = [extent.0, extent.1].map(|end| {
                let mut position = [0.0; 3];
                position[along.index()] = end;
                position[across.index()] = value;
                position
            });
            if ends.iter().all(fits_f32) {
                for position in ends {
                    let is_major = if major { 1.0 } else { 0.0 };
                    vertices.push(GridVertex { position: to_f32(position), color, is_major });
                }
            }
        }
    };
    add_lines(&v_lines, h_axis, v_axis, h_range); // horizontal lines
    add_lines(&h_lines, v_axis, h_axis, v_range); // vertical lines

    let mut labels = Vec::new();
    for (lines, axis, place) in [(&h_lines, h_axis, Place::BottomEdge), (&v_lines, v_axis, Place::LeftEdge)] {
        for &(value, _) in lines.iter().filter(|(_, major)| *major) {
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
