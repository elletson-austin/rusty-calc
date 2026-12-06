//! Contours and the Hessian determinant: level curves, their labels.

use super::{
    BOLD, CONTOUR_SAMPLES, Label, LineVertex, Mesh, Place, Range, Region, Shape, fits_f32, line_vertex,
    lines, span,
};
use document::{Color, Plot, format_g};
use mathcore::{ANY_VALUE, Axis, ContourLevel, MAX_LEVELS, Point, sample_contours};

/// Level curves. In 3D each one floats at its height c; in the 2D plane of the equation's
/// inputs (xy for z = f(x, y)) they're drawn flat, like a topographic map.
pub(super) fn contour_mesh(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Mesh> {
    // in a 2D view they are filled bands (bands.rs), with their lines a separate item
    if let Region::Plane { .. } = region {
        return super::bands::bands_mesh(plot, interval, region);
    }
    let eq = plot.equation().expect("a Plot with PlotKind::Contour has an equation");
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

    let levels = sample_contours(eq, ranges.0, ranges.1, interval, within, CONTOUR_SAMPLES)
        .expect("a Plot with PlotKind::Contour has 2 inputs");
    let mut vertices: Vec<Point> = levels.iter().flat_map(|l| l.segments.iter().flatten().copied()).collect();
    if let Region::Plane { .. } = region {
        for vertex in &mut vertices {
            vertex[eq.output.index()] = 0.0; // flatten into the plane
        }
    }
    let mut mesh = lines(&vertices, plot.color())?;
    mesh.labels = level_labels(&levels, region, eq.output.index(), plot.color());
    mesh.note = widened(interval, &levels);
    Some(mesh)
}

/// Each level's value, written once on its curve, in a 2D view (in 3D the heights show
/// on the box): at the point of the curve nearest the region's middle that's at least a
/// twelfth of the region from every label placed so far, in its middle 60%. (The region
/// is the sampling window, `frame::SampleWindow`, 1.5 views wide.) A level with no
/// such point is left unlabelled, so labels never crowd. Levels are placed in order, and
/// at most `LABEL_CANDIDATES` points of each are tried, so the work is bounded.
pub(super) fn level_labels(
    levels: &[ContourLevel],
    region: Region,
    output: usize,
    color: Color,
) -> Vec<Label> {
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
pub(super) fn widened(interval: Option<f64>, levels: &[ContourLevel]) -> Option<String> {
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

/// A hessdet: D's level curves, D = 0 bold (where saddles give way to maxima and minima).
/// Flat in the 2D view of the surface's inputs, like a contour; in 3D on the box's floor,
/// like gradient arrows, since D's values aren't heights on the surface (every level shows,
/// not just those within the box's height).
pub(super) fn hessdet_mesh(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Mesh> {
    let d = &plot.hessdet_of().expect("a Plot with PlotKind::Hessdet has a hessdet").d;
    let [a, b] = d.inputs[..] else { unreachable!("a hessdet's D has its surface's 2 inputs") };
    let (ranges, height) = match region {
        Region::ThreeD(bounds) => ((bounds[a.index()], bounds[b.index()]), bounds[d.output.index()].0),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            ((visible(a)?, visible(b)?), 0.0)
        }
    };
    let levels = sample_contours(d, ranges.0, ranges.1, interval, ANY_VALUE, CONTOUR_SAMPLES)
        .expect("a hessdet's D has 2 inputs");
    let mut kept = Vec::new();
    for level in &levels {
        let width = if level.level == 0.0 { BOLD } else { 1.0 };
        for segment in &level.segments {
            let ends = segment.map(|mut p| {
                p[d.output.index()] = height; // on the floor, or flat in the plane
                p
            });
            if ends.iter().all(fits_f32) {
                kept.extend(ends.map(|p| LineVertex { width, ..line_vertex(p, plot.color()) }));
            }
        }
    }
    let mut mesh = (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))?;
    mesh.labels = level_labels(&levels, region, d.output.index(), plot.color());
    mesh.note = widened(interval, &levels);
    Some(mesh)
}
