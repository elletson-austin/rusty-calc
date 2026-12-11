//! Filled contours in a 2D view (docs/design/view-2d.md, board D): the plane is cut into
//! bands between the contour levels, each filled with one colour of the colour map, with the
//! level curves drawn over it: every `index_every`-th level (an index line) bright and labelled,
//! the others thin and dark. A colorbar (`colorbar`) names the colours.
//!
//! Bands come from the same grid of values as the lines, `CONTOUR_SAMPLES` squared: each cell is
//! two triangles, the function taken as linear over each, and a triangle is clipped against the
//! levels it crosses (Sutherland-Hodgman against `value >= low` and `value <= high`). So band
//! edges meet the level curves, and neighbouring bands share their vertices exactly (an edge's
//! crossing is always worked out from its lower end), leaving no cracks. Bounded: the grid is
//! fixed, a triangle crosses at most `MAX_LEVELS + 1` bands.
//!
//! Band triangles carry a zero normal: the surface shader draws that as its plain colour, unlit.

use super::contours::{level_labels, widened};
use super::{
    BOLD, CONTOUR_SAMPLES, LineVertex, Mesh, Region, Shape, SurfaceVertex, fits_f32, line_vertex, to_f32,
};
use crate::colormap::colormap;
use document::{Color, Plot, PlotKind};
use mathcore::{
    ANY_VALUE, Axis, ContourLevel, FieldSamples, MAX_LEVELS, Point, contour_levels_within, including_level,
};
use mathcore::{marching_squares, sample_field};

/// The colour of the thin, non-index level lines, and the bright index lines.
const THIN_LINE: Color = [0.0; 3];
const INDEX_LINE: Color = [0.96; 3];
/// Their widths, in line widths.
const THIN_WIDTH: f32 = 0.5;
pub(super) const INDEX_WIDTH: f32 = 1.3;

/// A contour's values on its plane: the samples, the levels, and where the inputs land.
struct Field {
    samples: FieldSamples,
    /// The levels, rising.
    levels: Vec<f64>,
    /// The axes the two inputs lie along, and the output's (which is flattened to 0).
    inputs: [Axis; 2],
    output: Axis,
}

/// The field of a contour plot in a 2D region (`None` in 3D, or if the plot isn't flat in
/// this plane).
fn field(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Field> {
    let eq = plot.function()?;
    let Region::Plane { plane, h_range, v_range } = region else { return None };
    let (h_axis, v_axis, _) = plane.axes();
    let visible =
        |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
    let [a, b] = eq.inputs[..] else { return None };
    let samples = sample_field(eq, visible(a)?, visible(b)?, CONTOUR_SAMPLES).ok()?;
    let levels = contour_levels_within(samples.values.values(), ANY_VALUE, interval, MAX_LEVELS);
    Some(Field { samples, levels, inputs: [a, b], output: eq.output })
}

impl Field {
    fn point(&self, p: f64, q: f64) -> Point {
        let mut point = [0.0; 3];
        point[self.inputs[0].index()] = p;
        point[self.inputs[1].index()] = q;
        point
    }
}

/// How many bands the levels make: one more than the levels.
fn band_count(levels: &[f64]) -> usize {
    levels.len() + 1
}

/// The colour of band `k` of `count`.
fn band_color(k: usize, count: usize) -> Color {
    colormap(if count > 1 { k as f64 / (count - 1) as f64 } else { 0.0 })
}

/// A corner of a cell: where it is and its value.
type Corner = ([f64; 2], f64);

/// `polygon` cut to where the value is at least (`above`) or at most `t`. An edge's crossing is
/// worked out from its end with the lower value, so a neighbour cutting the same edge gets the
/// same point.
fn clip(polygon: &[Corner], above: bool, t: f64) -> Vec<Corner> {
    let inside = |value: f64| if above { value >= t } else { value <= t };
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (i, &(p, vp)) in polygon.iter().enumerate() {
        let (q, vq) = polygon[(i + 1) % polygon.len()];
        if inside(vp) {
            out.push((p, vp));
        }
        if inside(vp) != inside(vq) {
            let ((lo, v_lo), (hi, v_hi)) = if vp <= vq { ((p, vp), (q, vq)) } else { ((q, vq), (p, vp)) };
            let f = (t - v_lo) / (v_hi - v_lo);
            out.push(([lo[0] + (hi[0] - lo[0]) * f, lo[1] + (hi[1] - lo[1]) * f], t));
        }
    }
    out
}

/// One triangle's pieces, one per band it touches: (band, polygon).
fn bands_of(triangle: [Corner; 3], levels: &[f64]) -> Vec<(usize, Vec<Corner>)> {
    let values = triangle.map(|c| c.1);
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // band k holds values in (levels[k - 1], levels[k]]
    let first = levels.partition_point(|l| *l < lo);
    let last = levels.partition_point(|l| *l < hi);
    if first == last {
        return vec![(first, triangle.to_vec())];
    }
    (first..=last)
        .filter_map(|k| {
            let mut piece = triangle.to_vec();
            if k > 0 {
                piece = clip(&piece, true, levels[k - 1]);
            }
            if k < levels.len() && piece.len() >= 3 {
                piece = clip(&piece, false, levels[k]);
            }
            (piece.len() >= 3).then_some((k, piece))
        })
        .collect()
}

/// A contour in a 2D region as filled bands: triangles in the colour map's colours, unlit. The
/// widened interval's note rides on it. `None` when there are no levels (a constant, or nothing
/// defined) or in 3D.
pub(super) fn bands_mesh(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Mesh> {
    let field = field(plot, interval, region)?;
    if field.levels.is_empty() {
        return None;
    }
    let FieldSamples { u, v, values } = &field.samples;
    let count = band_count(&field.levels);
    let mut vertices: Vec<SurfaceVertex> = Vec::new();
    for row in 0..values.rows() - 1 {
        for col in 0..values.cols() - 1 {
            let corner = |r: usize, c: usize| ([u[c], v[r]], *values.get(r, c));
            let (a, b, c, d) =
                (corner(row, col), corner(row, col + 1), corner(row + 1, col + 1), corner(row + 1, col));
            if ![a.1, b.1, c.1, d.1].iter().all(|x| x.is_finite()) {
                continue;
            }
            for triangle in [[a, b, c], [a, c, d]] {
                for (k, polygon) in bands_of(triangle, &field.levels) {
                    let color = band_color(k, count);
                    let at = |p: &Corner| SurfaceVertex {
                        position: to_f32(field.point(p.0[0], p.0[1])),
                        normal: [0.0; 3],
                        color,
                    };
                    if polygon.iter().all(|p| fits_f32(&field.point(p.0[0], p.0[1]))) {
                        for i in 1..polygon.len() - 1 {
                            vertices.extend([at(&polygon[0]), at(&polygon[i]), at(&polygon[i + 1])]);
                        }
                    }
                }
            }
        }
    }
    let levels: Vec<ContourLevel> =
        field.levels.iter().map(|level| ContourLevel { level: *level, segments: Vec::new() }).collect();
    let note = widened(interval, &levels);
    (!vertices.is_empty()).then_some(Mesh { shape: Shape::Triangles(vertices), labels: Vec::new(), note })
}

/// Which levels are index lines: every 10th multiple of the interval when there are 20 levels or
/// more, every 5th from 10, every 2nd from 4, else all.
fn index_every(count: usize) -> i64 {
    if count >= 20 {
        10
    } else if count >= 10 {
        5
    } else if count >= 4 {
        2
    } else {
        1
    }
}

/// The level curves over the bands: the thin dark ones and the bright index lines, with the
/// index levels' values written on them, and the level `bold` bold and labelled (R3d),
/// whether or not it's one of the bands' levels.
pub(super) fn lines_over_bands(
    plot: &Plot,
    interval: Option<f64>,
    bold: Option<f64>,
    region: Region,
) -> Option<Mesh> {
    let field = field(plot, interval, region)?;
    let FieldSamples { u, v, values } = &field.samples;
    let every = index_every(field.levels.len());
    let step = if field.levels.len() >= 2 { field.levels[1] - field.levels[0] } else { 1.0 };
    let mut vertices: Vec<LineVertex> = Vec::new();
    let mut index_levels: Vec<ContourLevel> = Vec::new();
    let levels = including_level(field.levels.clone(), bold, values.values(), ANY_VALUE);
    for &level in &levels {
        let is_bold = Some(level) == bold;
        let is_index = is_bold || (level / step).round() as i64 % every == 0;
        let (color, width) = match (is_bold, is_index) {
            (true, _) => (INDEX_LINE, BOLD),
            (false, true) => (INDEX_LINE, INDEX_WIDTH),
            (false, false) => (THIN_LINE, THIN_WIDTH),
        };
        let mut segments = Vec::new();
        for [p, q] in marching_squares(values, u, v, level) {
            let ends = [field.point(p[0], p[1]), field.point(q[0], q[1])];
            if ends.iter().all(fits_f32) {
                vertices.extend(ends.map(|end| LineVertex { width, ..line_vertex(end, color) }));
                segments.push(ends);
            }
        }
        if is_index {
            index_levels.push(ContourLevel { level, segments });
        }
    }
    let labels = level_labels(&index_levels, region, field.output.index(), INDEX_LINE);
    (!vertices.is_empty()).then_some(Mesh { shape: Shape::Lines(vertices), labels, note: None })
}

/// The most level-line segments `level_segments` gives (a hover test walks them all).
pub const MAX_LEVEL_SEGMENTS: usize = 200_000;

/// Every level line of a contour in a 2D region (the lines `lines_over_bands` draws), as
/// segments in the plane's own (horizontal, vertical) coordinates: what hover focus measures
/// the cursor against. Empty in 3D, for a plot not flat in the plane, or with no levels; at
/// most `MAX_LEVEL_SEGMENTS`.
#[must_use]
pub fn level_segments(plot: &Plot, region: Region) -> Vec<[(f64, f64); 2]> {
    let PlotKind::Contour { interval, bold } = plot.kind() else { return Vec::new() };
    let Region::Plane { plane, .. } = region else { return Vec::new() };
    let Some(field) = field(plot, interval, region) else { return Vec::new() };
    let (h, v, _) = plane.axes();
    let FieldSamples { u, v: grid_v, values } = &field.samples;
    let levels = including_level(field.levels.clone(), bold, values.values(), ANY_VALUE);
    let mut segments = Vec::new();
    'levels: for &level in &levels {
        for [p, q] in marching_squares(values, u, grid_v, level) {
            let ends = [field.point(p[0], p[1]), field.point(q[0], q[1])];
            segments.push(ends.map(|e| (e[h.index()], e[v.index()])));
            if segments.len() == MAX_LEVEL_SEGMENTS {
                break 'levels;
            }
        }
    }
    segments
}

/// What a colorbar shows: the colour of each band and the value range it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Colorbar {
    /// The lowest and highest value seen in the sampled part of the plane.
    pub min: f64,
    pub max: f64,
    /// The bands from lowest to highest: (colour, lowest value, highest value), the values
    /// clipped to `min..=max`.
    pub bands: Vec<(Color, f64, f64)>,
}

/// The colorbar for a contour plot over a 2D region (the sampling window the bands were cut
/// from). `None` if the plot isn't a contour here or has no bands.
#[must_use]
pub fn colorbar(plot: &Plot, region: Region) -> Option<Colorbar> {
    let document::PlotKind::Contour { interval, .. } = plot.kind() else { return None };
    let field = field(plot, interval, region)?;
    if field.levels.is_empty() {
        return None;
    }
    let finite = field.samples.values.values().iter().copied().filter(|x| x.is_finite());
    let (min, max) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let count = band_count(&field.levels);
    let edge = |k: usize| -> f64 {
        // the lower edge of band k, and (k + 1) the upper
        if k == 0 { min } else { field.levels[k - 1].clamp(min, max) }
    };
    let bands = (0..count)
        .map(|k| {
            let top = if k < field.levels.len() { field.levels[k].clamp(min, max) } else { max };
            (band_color(k, count), edge(k), top)
        })
        .collect();
    Some(Colorbar { min, max, bands })
}
