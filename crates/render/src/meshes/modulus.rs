//! The modulus surface (docs/design/complex.md, 8e): `plot colormap` under a value over a
//! grid in ℂ, drawn in the 3D box. Re on x, Im on y, |w| up, each point in the hue of w's
//! angle (`domain_color` of w/|w|: the flat picture's hues, without its darkening by size,
//! which the height says). In the xy view the same line is the flat picture (pictures.rs).
//!
//! The surface is sampled at the grid's own points, up to `SURFACE_SAMPLES` a side, and cut at
//! the box's floor and ceiling: where an edge crosses one, the crossing is looked for by
//! halving the edge and working w out, so a pole leaves the box along a rim at that height,
//! not along the samples' jagged edge.

use document::{MAX_PLOT_COST, Plot};
use mathcore::Coloring;

use super::{
    Bounds, Mesh, Range, Region, SOFT_NORMAL, SURFACE_SAMPLES, Shape, SurfaceVertex, fits_f32, to_f32,
};
use crate::pictures::domain_color;

/// Halvings of an edge that crosses the floor or the ceiling.
const HALVINGS: u32 = 16;

/// A point of the plane with its value: |w|, and w itself for the hue.
#[derive(Debug, Clone, Copy)]
struct Sample {
    at: [f64; 2],
    value: [f64; 2],
    height: f64,
}

/// The surface's values, and how many more of them the crossings may take.
struct Values<'a> {
    coloring: &'a Coloring,
    left: u64,
}

impl Values<'_> {
    fn at(&self, at: [f64; 2]) -> Sample {
        let value = self.coloring.at(at);
        Sample { at, value, height: value[0].hypot(value[1]) }
    }

    /// The point of the edge from `inside` to `outside` nearest the latter that is still on
    /// `inside`'s side of the plane `keeps` tells apart; `inside` itself once the work runs out.
    fn crossing(&mut self, inside: Sample, outside: Sample, keeps: impl Fn(f64) -> bool) -> Sample {
        let (mut near, mut far) = (inside, outside.at);
        for _ in 0..HALVINGS {
            let Some(left) = self.left.checked_sub(1) else { break };
            self.left = left;
            let middle = self.at(std::array::from_fn(|i| (near.at[i] + far[i]) / 2.0));
            if keeps(middle.height) {
                near = middle;
            } else {
                far = middle.at;
            }
        }
        near
    }

    /// The part of the polygon on the side of a plane that `keeps` says.
    fn cut(&mut self, polygon: &[Sample], keeps: impl Fn(f64) -> bool + Copy) -> Vec<Sample> {
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for (i, &here) in polygon.iter().enumerate() {
            let next = polygon[(i + 1) % polygon.len()];
            if keeps(here.height) {
                kept.push(here);
            }
            if keeps(here.height) != keeps(next.height) {
                let (inside, outside) = if keeps(here.height) { (here, next) } else { (next, here) };
                kept.push(self.crossing(inside, outside, keeps));
            }
        }
        kept
    }
}

/// The points sampled along one side: the grid's own from `lo` to `hi` where the box holds
/// them all and they're few enough, else evenly over what the box shows of them.
fn along((lo, hi): Range, (min, max): Range, points: u32) -> Option<Vec<f64>> {
    let (from, to) = (lo.max(min), hi.min(max));
    let n = (points as usize).min(SURFACE_SAMPLES);
    if from >= to || n < 2 {
        return None;
    }
    Some((0..n).map(|i| from + (to - from) * i as f64 / (n - 1) as f64).collect())
}

/// The x and y ranges the surface is drawn over in `bounds`, or `None` when none is drawn:
/// no two of the grid's points a side in the box, or a value too slow for the samples.
pub(crate) fn sampled_rect(coloring: &Coloring, bounds: Bounds) -> Option<[Range; 2]> {
    let (xs, ys) = sides(coloring, bounds)?;
    ((xs.len() * ys.len()) as u64 <= most(coloring)).then(|| [ends(&xs), ends(&ys)])
}

/// The first and last of `along`'s points (it gives two at least).
fn ends(points: &[f64]) -> Range {
    (points[0], points[points.len() - 1])
}

/// The points sampled along x and along y.
fn sides(coloring: &Coloring, bounds: Bounds) -> Option<(Vec<f64>, Vec<f64>)> {
    let grid = coloring.grid();
    let (lo, hi) = (grid.lo(), grid.hi());
    let xs = along((lo[0], hi[0]), bounds[0], grid.across())?;
    Some((xs, along((lo[1], hi[1]), bounds[1], grid.up())?))
}

/// The most evaluations of the value drawing the surface may take.
fn most(coloring: &Coloring) -> u64 {
    (MAX_PLOT_COST / coloring.cost().max(1.0)) as u64
}

fn nothing(note: &str) -> Mesh {
    let note = Some(note.to_string());
    Mesh { shape: Shape::Triangles(Vec::new()), labels: Vec::new(), note }
}

pub(super) fn modulus_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let Region::ThreeD(bounds) = region else {
        return None; // the flat picture is the GPU's (pictures.rs)
    };
    let coloring = plot.coloring_of().expect("a Plot with PlotKind::Domain has its values");
    let Some((xs, ys)) = sides(coloring, bounds) else {
        return Some(nothing("no surface: none of the grid's points, two by two, are in the box"));
    };
    // the samples and, at most, as much again to find the rims
    let samples = (xs.len() * ys.len()) as u64;
    let Some(left) = most(coloring).checked_sub(samples) else {
        return Some(nothing("no surface: the value takes too long to work out at so many points"));
    };
    let mut values = Values { coloring, left };
    let points: Vec<Sample> =
        ys.iter().flat_map(|&y| xs.iter().map(move |&x| [x, y])).map(|at| values.at(at)).collect();

    let (floor, ceiling) = bounds[2];
    let mut vertices = Vec::new();
    for row in 0..ys.len() - 1 {
        for col in 0..xs.len() - 1 {
            let corner = |r: usize, c: usize| points[r * xs.len() + c];
            let (p1, p2) = (corner(row, col), corner(row, col + 1));
            let (p3, p4) = (corner(row + 1, col), corner(row + 1, col + 1));
            for triangle in [[p1, p2, p3], [p2, p4, p3]] {
                // no value at a corner: a hole (a pole, |w| = ∞, is above every ceiling)
                if triangle.iter().any(|p| p.height.is_nan()) {
                    continue;
                }
                let under = values.cut(&triangle, |h| h <= ceiling);
                let polygon = values.cut(&under, |h| h >= floor);
                fan(&polygon, &mut vertices);
            }
        }
    }
    Some(Mesh { shape: Shape::Triangles(vertices), labels: Vec::new(), note: None })
}

/// A convex polygon as triangles, each lit by its own normal.
fn fan(polygon: &[Sample], vertices: &mut Vec<SurfaceVertex>) {
    let position = |p: &Sample| [p.at[0], p.at[1], p.height];
    for pair in polygon.windows(2).skip(1) {
        let corners = [&polygon[0], &pair[0], &pair[1]];
        let at = corners.map(position);
        if !at.iter().all(fits_f32) {
            continue;
        }
        let normal = to_f32(super::surfaces::face_normal(at)).map(|n| n * SOFT_NORMAL);
        for (corner, at) in corners.into_iter().zip(at) {
            let [re, im] = corner.value;
            let color = if corner.height > 0.0 {
                domain_color([re / corner.height, im / corner.height])
            } else {
                domain_color([1.0, 0.0]) // 0 has no angle
            };
            vertices.push(SurfaceVertex { position: to_f32(at), normal, color });
        }
    }
}
