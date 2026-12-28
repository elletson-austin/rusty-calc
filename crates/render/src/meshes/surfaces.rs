//! Surfaces z = f(x, y) and parametric surfaces over their uv square (R3f): shaded
//! triangles, plain or colored by height.

use super::{Mesh, Range, Region, SURFACE_SAMPLES, Shape, SurfaceVertex, fits_f32, to_f32};
use document::{Color, Plot, PlotKind};
use mathcore::{Grid, Point, sample_parametric_surface, sample_surface};

pub(super) fn surface_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let Region::ThreeD(bounds) = region else {
        return None; // a surface has no flat picture; use a contour for that
    };
    let n = SURFACE_SAMPLES;
    let colormap = matches!(plot.kind(), PlotKind::Surface { colormap: true });
    if let Some(surface) = plot.parametric_surface_of() {
        // R3f: a mesh over its uv square, shaded like any surface; the box clips it
        let paint =
            if colormap { Paint::Height { axis: 2, range: bounds[2] } } else { Paint::Plain(plot.color()) };
        let grid = sample_parametric_surface(surface, n);
        return triangles(&grid, n, paint).map(|vertices| Mesh::new(Shape::Triangles(vertices)));
    }
    let eq = plot.function().expect("a Plot with PlotKind::Surface has a function");
    let [a, b] = eq.inputs[..] else { unreachable!("a Plot with PlotKind::Surface has 2 inputs") };
    let grid = sample_surface(eq, bounds[a.index()], bounds[b.index()], n)
        .expect("a Plot with PlotKind::Surface has 2 inputs");
    let paint = if colormap {
        Paint::Height { axis: eq.output.index(), range: bounds[eq.output.index()] }
    } else {
        Paint::Plain(plot.color())
    };
    triangles(&grid, n, paint).map(|vertices| Mesh::new(Shape::Triangles(vertices)))
}

/// How a surface's vertices are coloured.
#[derive(Debug, Clone, Copy)]
pub(super) enum Paint {
    /// All one colour.
    Plain(Color),
    /// By height along `axis` (its coordinate index), from the ramp's bottom at `range.0` to
    /// its top at `range.1` (`height_color`).
    Height { axis: usize, range: Range },
}

impl Paint {
    fn at(self, point: Point) -> Color {
        match self {
            Paint::Plain(color) => color,
            Paint::Height { axis, range: (lo, hi) } => height_color((point[axis] - lo) / (hi - lo)),
        }
    }
}

/// The colour-by-height ramp at `t` (0 at the bottom of the box, 1 at its top): dark blue
/// through teal and green to yellow, brighter all the way up (viridis, simplified to five
/// stops). Outside 0..1, and NaN, it's the nearest end.
#[must_use]
pub fn height_color(t: f64) -> Color {
    const STOPS: [Color; 5] = [
        [0.267, 0.005, 0.329],
        [0.229, 0.322, 0.546],
        [0.128, 0.567, 0.551],
        [0.369, 0.789, 0.383],
        [0.993, 0.906, 0.144],
    ];
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) } as f32;
    let scaled = t * (STOPS.len() - 1) as f32;
    let i = (scaled.floor() as usize).min(STOPS.len() - 2);
    let f = scaled - i as f32;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// An n×n grid of points as lit triangles, two per cell, coloured by `paint`, leaving out
/// any the GPU can't draw. `None` if none are left.
pub(super) fn triangles(grid: &Grid<Point>, n: usize, paint: Paint) -> Option<Vec<SurfaceVertex>> {
    let mut vertices = Vec::new();
    for row in 0..n - 1 {
        for col in 0..n - 1 {
            // Each grid cell becomes two triangles: (p1, p3, p2) and (p2, p3, p4)
            let (p1, p2) = (*grid.get(row, col), *grid.get(row, col + 1));
            let (p3, p4) = (*grid.get(row + 1, col), *grid.get(row + 1, col + 1));
            for triangle in [[p1, p3, p2], [p2, p3, p4]] {
                if !triangle.iter().all(fits_f32) {
                    continue;
                }
                let normal = to_f32(face_normal(triangle));
                for corner in triangle {
                    vertices.push(SurfaceVertex {
                        position: to_f32(corner),
                        normal,
                        color: paint.at(corner),
                    });
                }
            }
        }
    }
    (!vertices.is_empty()).then_some(vertices)
}

/// The unit normal of a triangle (zero for a degenerate one).
pub(super) fn face_normal([a, b, c]: [Point; 3]) -> Point {
    let sub = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let (u, v) = (sub(b, a), sub(c, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 1e-12 { n.map(|x| x / length) } else { n }
}
