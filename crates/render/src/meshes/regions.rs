//! Regions (M6d): a plot's restriction, its clipping and its outline.

use super::{CONTOUR_SAMPLES, LineVertex, Mesh, Range, Region, Shape, SurfaceVertex, lines};
use document::Plot;
use mathcore::{Axis, Grid, Point, linspace, marching_squares};

/// A plot's restriction as one function of a point in the world: m ≤ 0 inside. It reads
/// the plot's inputs from the point, and works the output out from them when the
/// restriction uses it (`{z >= 0}`), since a flattened contour's point has lost it. `None`
/// for a plot drawn everywhere.
pub(crate) fn region_test(plot: &Plot) -> Option<impl Fn(Point) -> f64> {
    let restriction = plot.restriction();
    if restriction.is_empty() {
        return None;
    }
    let vars = plot.restriction_vars()?;
    let compiled = restriction.compile(&vars).ok()?;
    let graph = plot.restricted_graph()?.clone();
    let uses_output = restriction.uses().iter().any(|v| v == graph.output.name());
    Some(move |p: Point| {
        let mut args: Vec<f64> = graph.inputs.iter().map(|a| p[a.index()]).collect();
        let output = if uses_output { graph.eval(&args) } else { 0.0 };
        args.push(output);
        compiled.m(&args)
    })
}

/// `mesh` with only what's inside `m ≤ 0`: line segments cut where they cross, triangles
/// clipped along it (so the edge is clean, not stepped), labels left out when their anchor
/// is outside. Gradient arrows (`arrows`: six vertices each) are kept whole, by their tail.
/// The note stays.
/// `None` if nothing's left, not even a note.
pub(super) fn restricted(mesh: Mesh, m: &impl Fn(Point) -> f64, arrows: bool) -> Option<Mesh> {
    let at = |v: [f32; 3]| m(v.map(f64::from));
    let shape = match mesh.shape {
        Shape::Lines(vertices) if arrows => {
            Shape::Lines(vertices.chunks(6).filter(|a| at(a[0].position) <= 0.0).flatten().copied().collect())
        }
        Shape::Lines(vertices) => {
            let mut kept = Vec::new();
            for pair in vertices.as_chunks::<2>().0 {
                if let Some([a, b]) =
                    clip_segment([pair[0], pair[1]], [at(pair[0].position), at(pair[1].position)])
                {
                    kept.extend([a, b]);
                }
            }
            Shape::Lines(kept)
        }
        Shape::Triangles(vertices) => {
            let mut kept = Vec::new();
            for t in vertices.as_chunks::<3>().0 {
                let ms = [at(t[0].position), at(t[1].position), at(t[2].position)];
                kept.extend(clip_triangle([t[0], t[1], t[2]], ms));
            }
            Shape::Triangles(kept)
        }
        grid @ Shape::Grid(_) => grid,
        // only a map's diagram, whose restriction is on the map's row
        dots @ Shape::Dots(_) => dots,
    };
    let labels = mesh.labels.into_iter().filter(|l| m(l.anchor) <= 0.0).collect::<Vec<_>>();
    let empty = match &shape {
        Shape::Lines(v) => v.is_empty(),
        Shape::Triangles(v) => v.is_empty(),
        Shape::Grid(v) => v.is_empty(),
        Shape::Dots(v) => v.is_empty(),
    };
    // a note alone is kept: "no critical points found in …" says what the search covered
    (!empty || !labels.is_empty() || mesh.note.is_some()).then_some(Mesh { shape, labels, note: mesh.note })
}

/// Where along a → b the region's edge is, from m at each end (one ≤ 0, the other > 0):
/// m is taken as linear between them. `None` if that can't be said (m not finite).
fn crossing(ma: f64, mb: f64) -> Option<f32> {
    let t = ma / (ma - mb);
    (t.is_finite() && (0.0..=1.0).contains(&t)).then_some(t as f32)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The part of a segment inside (m ≤ 0), if any.
fn clip_segment([a, b]: [LineVertex; 2], [ma, mb]: [f64; 2]) -> Option<[LineVertex; 2]> {
    let cut = |t: f32| LineVertex {
        position: lerp3(a.position, b.position, t),
        color: lerp3(a.color, b.color, t),
        ..a
    };
    match (ma <= 0.0, mb <= 0.0) {
        (true, true) => Some([a, b]),
        (false, false) => None,
        (true, false) => Some([a, cut(crossing(ma, mb)?)]),
        (false, true) => Some([cut(crossing(ma, mb)?), b]),
    }
}

/// The part of a triangle inside (m ≤ 0), as triangles: the polygon left after cutting it
/// along m = 0 (taking m as linear across it), fanned out from its first corner.
fn clip_triangle(t: [SurfaceVertex; 3], ms: [f64; 3]) -> Vec<SurfaceVertex> {
    if ms.iter().all(|m| *m <= 0.0) {
        return t.to_vec();
    }
    let mut polygon: Vec<SurfaceVertex> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b, ma, mb) = (t[i], t[(i + 1) % 3], ms[i], ms[(i + 1) % 3]);
        if ma <= 0.0 {
            polygon.push(a);
        }
        if (ma <= 0.0) != (mb <= 0.0)
            && let Some(s) = crossing(ma, mb)
        {
            polygon.push(SurfaceVertex {
                position: lerp3(a.position, b.position, s),
                color: lerp3(a.color, b.color, s),
                normal: a.normal,
            });
        }
    }
    (1..polygon.len().saturating_sub(1)).flat_map(|i| [polygon[0], polygon[i], polygon[i + 1]]).collect()
}

/// The outline of a two-input plot's region: m's zero contour over its inputs, in the
/// plot's colour, on the box's floor in 3D and flat in the 2D view of its inputs. `None`
/// for a plot drawn everywhere, a curve (its piece shows its ends), or a view it isn't in.
#[must_use]
pub fn outline_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let m = region_test(plot)?;
    let graph = plot.restricted_graph()?.clone();
    let [a, b] = graph.inputs[..] else { return None };
    let (ranges, height) = match region {
        Region::ThreeD(bounds) => ((bounds[a.index()], bounds[b.index()]), bounds[graph.output.index()].0),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            ((visible(a)?, visible(b)?), 0.0)
        }
    };
    let n = CONTOUR_SAMPLES;
    let (u, v) = (linspace(ranges.0.0, ranges.0.1, n), linspace(ranges.1.0, ranges.1.1, n));
    let place = |p: f64, q: f64| {
        let mut point = [0.0; 3];
        point[a.index()] = p;
        point[b.index()] = q;
        point[graph.output.index()] = height;
        point
    };
    // m's values, finite (outside where undefined) so the crossings can be placed
    let values = Grid::from_fn(n, n, |row, col| {
        let value = m(place(u[col], v[row]));
        if value.is_nan() { 1e12 } else { value.clamp(-1e12, 1e12) }
    });
    let vertices: Vec<Point> = marching_squares(&values, &u, &v, 0.0)
        .into_iter()
        .flat_map(|[p, q]| [place(p[0], p[1]), place(q[0], q[1])])
        .collect();
    lines(&vertices, plot.color())
}

/// The ranges a search over a plot's inputs `a` and `b` covers (critical points, extrema):
/// each input's guards when the line's restriction bounds it on both sides
/// (`{-10 <= x <= 10}`, which the "+" menu writes: R3d5, the user's answer (D)), else the
/// region's range of it (the box in 3D, the sampling window in 2D). `None` in a 2D view that
/// doesn't show both inputs.
pub(super) fn search_ranges(plot: &Plot, [a, b]: [Axis; 2], region: Region) -> Option<(Range, Range)> {
    let (x, y) = match region {
        Region::ThreeD(bounds) => (bounds[a.index()], bounds[b.index()]),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            (visible(a)?, visible(b)?)
        }
    };
    let guard = |axis: Axis, range: Range| plot.restriction().interval_of(axis.name()).unwrap_or(range);
    Some((guard(a, x), guard(b, y)))
}
