//! Where two curves of a 2D view cross (the hovered one and another; view-2d.md, "Crossings
//! across orientations"). A curve here is a graph (y = f(x), or x = g(y)) or a parametric
//! curve. When one of the two is a graph, x_out = g(x_in), the other is walked by its own
//! parameter s (its input, or t) and the crossings are the roots of P_out(s) - g(P_in(s)):
//! one search, `find_roots`, poles and touching roots included. Two parametric curves meet
//! at two different t: their sampled segments are intersected and each hit refined.

use document::Plane;
use mathcore::{
    Axis, BinOp, Equation, Expr, MAX_DEPTH, Parametric, compile, depth, find_roots, size, substitute,
};

use super::{COST_LIMIT, PARAMETRIC_SAMPLES, plane_samples};
use crate::meshes::Range;
use crate::readout::PlanePoint;

/// The most nodes the composed difference of two curves may have (the walked curve is copied
/// into each place the other uses its input).
const MAX_COMPOSED_NODES: usize = 200_000;
/// Segment hits between two parametric curves past this: they run along each other.
const MAX_SEGMENT_HITS: usize = 50;
/// Newton's steps on each hit.
const NEWTON_STEPS: usize = 30;

/// A curve that can be crossed.
#[derive(Clone, Copy)]
pub(super) enum Crossable<'a> {
    /// A graph in the plane and its input axis (the other in-plane axis is its output).
    Graph(&'a Equation, Axis),
    /// A parametric curve lying flat in the plane.
    Path(&'a Parametric),
}

/// Where `a` crosses `b`, in the plane's (horizontal, vertical), in order along `a` when `b`
/// is a graph. `ranges` are the view's: a graph is followed only across it. `None`: the two
/// coincide somewhere (no single point to mark), or are too costly to compare.
pub(super) fn crossings(
    a: Crossable,
    b: Crossable,
    plane: Plane,
    h_range: Range,
    v_range: Range,
) -> Option<Vec<PlanePoint>> {
    match (a, b) {
        (Crossable::Path(p), Crossable::Path(q)) => path_path(p, q, plane),
        (walked, Crossable::Graph(eq, input)) => walk(walked, eq, input, plane, h_range, v_range),
        (Crossable::Graph(eq, input), walked @ Crossable::Path(_)) => {
            walk(walked, eq, input, plane, h_range, v_range)
        }
    }
}

/// The crossings of `walked` with the graph `x_out = g(x_in)`: the roots in s of
/// P_out(s) - g(P_in(s)).
fn walk(
    walked: Crossable,
    eq: &Equation,
    input: Axis,
    plane: Plane,
    h_range: Range,
    v_range: Range,
) -> Option<Vec<PlanePoint>> {
    let (h_axis, v_axis, _) = plane.axes();
    // the walked curve: its parameter's name and range, and (h, v) as expressions in it
    let (name, range, h, v) = match walked {
        Crossable::Graph(own, own_input) => {
            let along = Expr::var(own_input.name());
            if own_input == h_axis {
                (own_input.name(), h_range, along, own.expr.clone())
            } else {
                (own_input.name(), v_range, own.expr.clone(), along)
            }
        }
        Crossable::Path(curve) => {
            let component =
                |axis: Axis| curve.components.get(axis.index()).cloned().unwrap_or_else(|| Expr::int(0));
            ("t", curve.t_range, component(h_axis), component(v_axis))
        }
    };
    let (inner, outer) = if input == h_axis { (h, v) } else { (v, h) };
    // bounded before it's built: its size, and the stack its depth takes
    if size(&eq.expr).saturating_mul(size(&inner)) > MAX_COMPOSED_NODES
        || depth(&eq.expr) + depth(&inner) >= MAX_DEPTH
        || depth(&outer) >= MAX_DEPTH
    {
        return None;
    }
    let composed = substitute(&eq.expr, input.name(), &inner).ok()?;
    let difference = compile(&Expr::bin(BinOp::Sub, outer, composed), &[name]).ok()?;
    if difference.cost() > 4.0 * COST_LIMIT {
        return None;
    }
    let scan = find_roots(&difference, range.0, range.1)?;
    if scan.truncated {
        return None; // the curves coincide somewhere
    }
    let point = |s: f64| match walked {
        Crossable::Graph(own, own_input) => {
            let args: &[f64] = if own.inputs.is_empty() { &[] } else { &[s] };
            let value = own.eval(args);
            if own_input == h_axis { (s, value) } else { (value, s) }
        }
        Crossable::Path(curve) => {
            let p = curve.point(s);
            (p[h_axis.index()], p[v_axis.index()])
        }
    };
    Some(scan.roots.into_iter().map(point).collect())
}

/// Where two parametric curves meet, (t, u) with P(t) = Q(u): each pair of their sampled
/// segments that cross, refined by Newton's method. A touch without crossing can be missed.
fn path_path(p: &Parametric, q: &Parametric, plane: Plane) -> Option<Vec<PlanePoint>> {
    if p.components == q.components {
        return None; // the same curve
    }
    let (a, b) = (plane_samples(p, plane).0, plane_samples(q, plane).0);
    let t_of = |curve: &Parametric, i: f64| {
        let (lo, hi) = curve.t_range;
        lo + (hi - lo) * i / (PARAMETRIC_SAMPLES - 1) as f64
    };
    let mut hits: Vec<(f64, f64)> = Vec::new();
    for (i, first) in a.windows(2).enumerate() {
        for (j, second) in b.windows(2).enumerate() {
            let Some((s, u)) = segment_hit(first[0], first[1], second[0], second[1]) else { continue };
            if hits.len() == MAX_SEGMENT_HITS {
                return None; // they run along each other
            }
            hits.push((t_of(p, i as f64 + s), t_of(q, j as f64 + u)));
        }
    }
    Some(hits.into_iter().filter_map(|(t, u)| refine(p, q, plane, t, u)).collect())
}

/// Where the segments a0-a1 and b0-b1 meet, as fractions along each (a hair past the ends is
/// still a hit: a crossing at a sample point). `None` for parallel or undefined ones.
fn segment_hit(a0: PlanePoint, a1: PlanePoint, b0: PlanePoint, b1: PlanePoint) -> Option<(f64, f64)> {
    let (da, db) = ((a1.0 - a0.0, a1.1 - a0.1), (b1.0 - b0.0, b1.1 - b0.1));
    let determinant = da.0 * db.1 - da.1 * db.0;
    if determinant == 0.0 || !determinant.is_finite() {
        return None;
    }
    let gap = (b0.0 - a0.0, b0.1 - a0.1);
    let s = (gap.0 * db.1 - gap.1 * db.0) / determinant;
    let u = (gap.0 * da.1 - gap.1 * da.0) / determinant;
    let on = |x: f64| (-1e-9..=1.0 + 1e-9).contains(&x);
    (on(s) && on(u)).then_some((s, u))
}

/// Newton's method on P(t) - Q(u) = 0 from a segment hit, the slopes by central differences,
/// t and u kept in their ranges. `None` if it doesn't come to a common point (a chord across
/// a jump, or a near miss).
fn refine(p: &Parametric, q: &Parametric, plane: Plane, mut t: f64, mut u: f64) -> Option<PlanePoint> {
    let (h, v, _) = plane.axes();
    let at = |curve: &Parametric, t: f64| {
        let point = curve.point(t);
        (point[h.index()], point[v.index()])
    };
    let slope = |curve: &Parametric, t: f64| {
        let d = (curve.t_range.1 - curve.t_range.0) * 1e-7;
        let (lo, hi) = (curve.t_range.0, curve.t_range.1);
        let (before, after) = ((t - d).max(lo), (t + d).min(hi));
        let (a, b) = (at(curve, before), at(curve, after));
        ((b.0 - a.0) / (after - before), (b.1 - a.1) / (after - before))
    };
    let clamp = |curve: &Parametric, t: f64| t.clamp(curve.t_range.0, curve.t_range.1);
    (t, u) = (clamp(p, t), clamp(q, u));
    // how far apart the two points are, relative to their size
    let apart = |a: PlanePoint, b: PlanePoint| (a.0 - b.0).hypot(a.1 - b.1) / (1.0 + a.0.hypot(a.1));
    for _ in 0..NEWTON_STEPS {
        let (a, b) = (at(p, t), at(q, u));
        let miss = (a.0 - b.0, a.1 - b.1);
        if apart(a, b) <= 1e-13 {
            break;
        }
        // [P' -Q'] (dt, du) = -miss
        let (dp, dq) = (slope(p, t), slope(q, u));
        let determinant = dq.0 * dp.1 - dp.0 * dq.1;
        if determinant == 0.0 || !determinant.is_finite() {
            break;
        }
        let dt = (miss.0 * dq.1 - miss.1 * dq.0) / determinant;
        let du = (miss.0 * dp.1 - miss.1 * dp.0) / determinant;
        (t, u) = (clamp(p, t + dt), clamp(q, u + du));
    }
    let a = at(p, t);
    (apart(a, at(q, u)) <= 1e-9).then_some(a)
}
