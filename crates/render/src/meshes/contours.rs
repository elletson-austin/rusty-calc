//! Contours (a hessdet's too, since R3d): level curves, their labels.

use super::{
    BOLD, CONTOUR_SAMPLES, Label, LineVertex, Mesh, Place, Range, Region, Shape, fits_f32, line_vertex, span,
};
use document::{Color, Plot, PlotKind, format_g};
use mathcore::{ANY_VALUE, Axis, ContourLevel, MAX_LEVELS, Point, sample_contours};

/// Level curves, the level `bold` bold. In 3D each one floats at its height c; in the 2D
/// plane of the equation's inputs (xy for z = f(x, y)) they're drawn flat, like a
/// topographic map. A hessdet's are D's (R3d: drawn as any function's contours).
pub(super) fn contour_mesh(
    plot: &Plot,
    interval: Option<f64>,
    bold: Option<f64>,
    region: Region,
) -> Option<Mesh> {
    let (levels, output) = contour_levels(plot, interval, bold, region)?;
    let flat = matches!(region, Region::Plane { .. });
    let mut kept = Vec::new();
    for level in &levels {
        let width = if Some(level.level) == bold { BOLD } else { 1.0 };
        kept.extend(level_vertices(level, flat, output, width, plot.color()));
    }
    let mut mesh = (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))?;
    mesh.labels = level_labels(&levels, region, output, plot.color());
    mesh.note = widened(interval, &levels);
    Some(mesh)
}

/// The one level line `level` of a contour (as `level_lines` gave it), unlabelled, in the
/// plot's colour: what hover focus draws over it. `None` if the plot isn't a contour or has
/// no such level here.
pub(super) fn level_mesh(plot: &Plot, level: f64, region: Region) -> Option<Mesh> {
    let PlotKind::Contour { interval, bold } = plot.kind() else { return None };
    let (levels, output) = contour_levels(plot, interval, bold, region)?;
    let flat = matches!(region, Region::Plane { .. });
    let found = levels.iter().find(|l| l.level == level)?;
    let width = if Some(level) == bold { BOLD } else { 1.0 };
    let kept = level_vertices(found, flat, output, width, plot.color());
    (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))
}

/// The most level-line segments `level_lines` gives (a hover test walks them all).
pub const MAX_LEVEL_SEGMENTS: usize = 200_000;

/// A contour's level lines in a 2D region (the ones `contour_mesh` draws there), each its
/// value and its segments in the plane's own (horizontal, vertical) coordinates: what hover
/// focus measures the cursor against. Empty in 3D, for a plot not flat in the plane, or with
/// no levels; at most `MAX_LEVEL_SEGMENTS` segments in all.
#[must_use]
pub fn level_lines(plot: &Plot, region: Region) -> crate::focus::LevelLines {
    let PlotKind::Contour { interval, bold } = plot.kind() else { return Vec::new() };
    let Region::Plane { plane, .. } = region else { return Vec::new() };
    let Some((levels, _)) = contour_levels(plot, interval, bold, region) else { return Vec::new() };
    let (h, v, _) = plane.axes();
    let mut lines = Vec::new();
    let mut count = 0;
    for level in levels {
        let take = level.segments.len().min(MAX_LEVEL_SEGMENTS - count);
        count += take;
        let segments =
            level.segments[..take].iter().map(|s| s.map(|e| (e[h.index()], e[v.index()]))).collect();
        lines.push((level.level, segments));
        if count == MAX_LEVEL_SEGMENTS {
            break;
        }
    }
    lines
}

/// One level's segments as line vertices, flattened into the plane in a 2D view.
fn level_vertices(
    level: &ContourLevel,
    flat: bool,
    output: usize,
    width: f32,
    color: Color,
) -> Vec<LineVertex> {
    let mut kept = Vec::new();
    for segment in &level.segments {
        let ends = segment.map(|mut p| {
            if flat {
                p[output] = 0.0; // flatten into the plane
            }
            p
        });
        if ends.iter().all(fits_f32) {
            kept.extend(ends.map(|p| LineVertex { width, ..line_vertex(p, color) }));
        }
    }
    kept
}

/// A contour's levels over `region` (in 3D, those within the box's height), and the index
/// of the output's axis.
fn contour_levels(
    plot: &Plot,
    interval: Option<f64>,
    bold: Option<f64>,
    region: Region,
) -> Option<(Vec<ContourLevel>, usize)> {
    let eq = plot.function().expect("a Plot with PlotKind::Contour has a function to draw");
    // the inputs' ranges, and the values whose levels can show
    let (ranges, within) = match region {
        Region::ThreeD(bounds) => match eq.inputs[..] {
            [a, b] => ((bounds[a.index()], bounds[b.index()]), bounds[eq.output.index()]),
            _ => return None,
        },
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            match eq.inputs[..] {
                [a, b] => ((visible(a)?, visible(b)?), ANY_VALUE),
                _ => return None,
            }
        }
    };

    let levels = sample_contours(eq, ranges, interval, bold, within, CONTOUR_SAMPLES)
        .expect("a Plot with PlotKind::Contour has 2 inputs");
    Some((levels, eq.output.index()))
}

/// Each level's value, written once on its curve, in a 2D view (in 3D the heights show
/// on the box): at the point of the curve nearest the region's middle that's at least a
/// twelfth of the region from every label placed so far, in its middle 60%. (The region
/// is the sampling window, `frame::SampleWindow`, 1.5 views wide.) A level with no
/// such point is left unlabelled, so labels never crowd. Levels are placed in order, and
/// at most `LABEL_CANDIDATES` points of each are tried, so the work is bounded.
fn level_labels(levels: &[ContourLevel], region: Region, output: usize, color: Color) -> Vec<Label> {
    const LABEL_CANDIDATES: usize = 400;
    let Region::Plane { plane, h_range, v_range } = region else { return Vec::new() };
    let (h_axis, v_axis, _) = plane.axes();
    let (h, v) = (h_axis.index(), v_axis.index());
    // the region is the sampling window, 1.5 views wide: a twelfth of it is about an eighth
    // of the view
    let gap = span(h_range).min(span(v_range)) / 12.0;
    let inside = |p: &Point| {
        // inside the window's middle 1/1.5 (the view it was made around): 5% of the view in
        let within = |x: f64, (lo, hi): Range| x > lo + 0.2 * (hi - lo) && x < hi - 0.2 * (hi - lo);
        within(p[h], h_range) && within(p[v], v_range)
    };
    let middle = ((h_range.0 + h_range.1) / 2.0, (v_range.0 + v_range.1) / 2.0);
    let distance = |p: &Point, (a, b): (f64, f64)| (p[h] - a).hypot(p[v] - b);

    let mut placed: Vec<Label> = Vec::new();
    for level in levels {
        let step = level.segments.len().div_ceil(LABEL_CANDIDATES).max(1);
        let spot = level
            .segments
            .iter()
            .step_by(step)
            .map(|[p, q]| {
                let mut m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0];
                m[output] = 0.0; // flat in the plane, like the curve
                m
            })
            .filter(|m| inside(m) && fits_f32(m))
            .filter(|m| placed.iter().all(|l| distance(m, (l.anchor[h], l.anchor[v])) >= gap))
            .min_by(|a, b| distance(a, middle).total_cmp(&distance(b, middle)));
        if let Some(anchor) = spot {
            placed.push(Label { text: format_g(level.level + 0.0, 5), anchor, color, place: Place::OnLine });
        }
    }
    placed
}

/// When the levels drawn are further apart than `interval` asked (the levels were capped at
/// `MAX_LEVELS`), a note saying so: "every 0.01 is too fine here: drawn every 1 (at most 50 levels)". (No arrows: egui's
/// fonts have no →.).
fn widened(interval: Option<f64>, levels: &[ContourLevel]) -> Option<String> {
    let asked = interval?;
    let [first, second, ..] = levels else { return None };
    let drawn = second.level - first.level;
    (drawn > asked * 1.5).then(|| {
        format!(
            "every {} is too fine here: drawn every {} (at most {MAX_LEVELS} levels)",
            format_g(asked, 6),
            format_g(drawn, 6)
        )
    })
}
