//! Where ∇f = 0 over a rectangle (docs/design/critical-points.md): what `critical(f)` and
//! the `critical points` line search with, the two-variable partner of `find_roots`.
//!
//! Newton's method on (f_x, f_y) = 0, whose Jacobian is f's Hessian (four dual-number
//! passes, `Compiled::eval_jvp`: the partials are compiled by the caller), started from a
//! fixed grid of seeds at the centres of `SEEDS_PER_SIDE`² equal cells. A run that leaves
//! the rectangle (padded by its own size), meets a singular Jacobian or a NaN, or hasn't
//! settled within `MAX_ITERATIONS` (its last step longer than the distance two points are
//! merged within) is dropped. A run that settles is kept when it lies in
//! the rectangle and its gradient is small next to its seed's; near-duplicates are merged.
//!
//! Bounded: `SEEDS_PER_SIDE`² runs of at most `MAX_ITERATIONS` steps, at most `MAX_POINTS`
//! kept. Approximate by nature: a point no seed's basin reaches is missed, and a line of
//! critical points (f = x²) has a singular Hessian everywhere, so none is found.

use crate::numeric::compile::Compiled;

/// Seeds along each side of the rectangle.
pub const SEEDS_PER_SIDE: usize = 17;
/// Newton steps per seed. A multiple root (x⁴) converges only linearly, so this is generous.
pub const MAX_ITERATIONS: usize = 60;
/// Most points reported.
pub const MAX_POINTS: usize = 100;
/// Two points closer than this fraction of the rectangle's larger side are one.
pub(crate) const MERGE: f64 = 1e-5;
/// A step shorter than this (relative to the point) is settled.
pub(crate) const SETTLED: f64 = 1e-13;
/// A settled run is kept when its gradient is below this fraction of 1 + its seed's.
pub(crate) const SMALL_GRADIENT: f64 = 1e-7;

/// The points found, sorted by x then y, and whether more than `MAX_POINTS` were found;
/// plus the Hessian's typical size over the rectangle, for judging "D ≈ 0".
#[derive(Debug, Clone, PartialEq)]
pub struct StationaryScan {
    pub points: Vec<[f64; 2]>,
    pub truncated: bool,
    /// The median over the seeds of the largest finite entry of the Hessian (0 if none).
    pub hessian_scale: f64,
}

/// The Hessian at `p` from the two partials, and the gradient: ([f_x, f_y], [[f_xx, f_xy],
/// [f_yx, f_yy]]).
#[must_use]
pub fn derivatives(fx: &Compiled, fy: &Compiled, p: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
    let (gx, fxx) = fx.eval_jvp(&p, &[1.0, 0.0]);
    let (_, fxy) = fx.eval_jvp(&p, &[0.0, 1.0]);
    let (gy, fyx) = fy.eval_jvp(&p, &[1.0, 0.0]);
    let (_, fyy) = fy.eval_jvp(&p, &[0.0, 1.0]);
    ([gx, gy], [[fxx, fxy], [fyx, fyy]])
}

fn size(v: [f64; 2]) -> f64 {
    v[0].abs().max(v[1].abs())
}

/// The critical points of the surface whose partials are `fx` and `fy` (two inputs each),
/// in `x` × `y`, at most `MAX_POINTS`. `None` if a range isn't a finite interval (`lo < hi`).
#[must_use]
pub fn find_stationary(fx: &Compiled, fy: &Compiled, x: (f64, f64), y: (f64, f64)) -> Option<StationaryScan> {
    let mut scan = find_every_stationary(fx, fy, x, y)?;
    scan.truncated = scan.points.len() > MAX_POINTS;
    scan.points.truncate(MAX_POINTS);
    Some(scan)
}

/// `find_stationary` without the cut: a point per seed at most (`SEEDS_PER_SIDE`²), for a
/// caller that takes some off the list first.
#[must_use]
pub(crate) fn find_every_stationary(
    fx: &Compiled,
    fy: &Compiled,
    x: (f64, f64),
    y: (f64, f64),
) -> Option<StationaryScan> {
    let valid = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo < hi;
    if !(valid(x) && valid(y)) {
        return None;
    }
    let (wx, wy) = (x.1 - x.0, y.1 - y.0);
    let side = wx.max(wy);
    let seed = |lo: f64, w: f64, i: usize| lo + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * w;
    let mut found: Vec<([f64; 2], f64)> = Vec::new(); // (point, gradient size there)
    let mut scales: Vec<f64> = Vec::new();
    for j in 0..SEEDS_PER_SIDE {
        for i in 0..SEEDS_PER_SIDE {
            let start = [seed(x.0, wx, i), seed(y.0, wy, j)];
            let (g0, h0) = derivatives(fx, fy, start);
            let entries = [h0[0][0], h0[0][1], h0[1][0], h0[1][1]];
            if entries.iter().all(|e| e.is_finite()) {
                scales.push(entries.iter().fold(0.0f64, |m, e| m.max(e.abs())));
            }
            if let Some(hit) = newton(fx, fy, start, size(g0), x, y) {
                found.push(hit);
            }
        }
    }
    // each point is snapped to 0 when it's within rounding of it, so (0, 0) prints as (0, 0)
    let snap = |v: f64, w: f64| if v.abs() < 1e-9 * w { 0.0 } else { v };
    found.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
    let mut points: Vec<([f64; 2], f64)> = Vec::new();
    for (p, g) in found {
        let p = [snap(p[0], wx), snap(p[1], wy)];
        let near = |q: &([f64; 2], f64)| (q.0[0] - p[0]).abs().max((q.0[1] - p[1]).abs()) <= MERGE * side;
        match points.iter_mut().find(|q| near(q)) {
            Some(q) if g < q.1 => *q = (p, g), // the better of the two
            Some(_) => {}
            None => points.push((p, g)),
        }
    }
    points.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
    scales.sort_by(f64::total_cmp);
    let hessian_scale = scales.get(scales.len() / 2).copied().unwrap_or(0.0);
    Some(StationaryScan {
        points: points.into_iter().map(|(p, _)| p).collect(),
        truncated: false,
        hessian_scale,
    })
}

/// One run from `start`: the point it settles at inside the rectangle and the gradient
/// there, or `None`. `g0` is the gradient's size at the start.
fn newton(
    fx: &Compiled,
    fy: &Compiled,
    start: [f64; 2],
    g0: f64,
    x: (f64, f64),
    y: (f64, f64),
) -> Option<([f64; 2], f64)> {
    let (wx, wy) = (x.1 - x.0, y.1 - y.0);
    let inside = |p: [f64; 2], pad: f64| {
        (x.0 - pad * wx..=x.1 + pad * wx).contains(&p[0]) && (y.0 - pad * wy..=y.1 + pad * wy).contains(&p[1])
    };
    if !g0.is_finite() {
        return None;
    }
    let mut p = start;
    // how far the last step went: a run cut off while still moving has not found anything
    let mut moved = 0.0;
    for _ in 0..MAX_ITERATIONS {
        let (g, h) = derivatives(fx, fy, p);
        let det = h[0][0] * h[1][1] - h[0][1] * h[1][0];
        if !(g.iter().all(|c| c.is_finite()) && det.is_finite()) {
            return None;
        }
        if size(g) == 0.0 {
            return inside(p, 1e-9).then_some((p, 0.0));
        }
        if det == 0.0 {
            return None;
        }
        // J·step = g, by Cramer's rule
        let step = [(g[0] * h[1][1] - g[1] * h[0][1]) / det, (g[1] * h[0][0] - g[0] * h[1][0]) / det];
        let next = [p[0] - step[0], p[1] - step[1]];
        if !(next.iter().all(|c| c.is_finite()) && inside(next, 1.0)) {
            return None;
        }
        p = next;
        moved = size(step);
        if step[0].abs() <= SETTLED * (1.0 + p[0].abs()) && step[1].abs() <= SETTLED * (1.0 + p[1].abs()) {
            break;
        }
    }
    let (g, _) = derivatives(fx, fy, p);
    let gradient = size(g);
    (moved <= MERGE * wx.max(wy)
        && gradient.is_finite()
        && gradient <= SMALL_GRADIENT * (1.0 + g0)
        && inside(p, 1e-9))
    .then_some((p, gradient))
}
