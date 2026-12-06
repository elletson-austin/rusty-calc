//! Where f has its extrema on the curve g = 0 over a rectangle (docs/design/
//! constrained-extrema.md): what `extrema(f, g = c)` and the `extrema on` line search with.
//!
//! Lagrange's condition ∇f = λ∇g, without λ (two variables): h = f_x·g_y − f_y·g_x = 0 on
//! the curve g = 0. Newton's method on (h, g) = 0 in (x, y), the Jacobian from the compiled
//! partials' dual numbers (`find_critical::derivatives`, for f and for g), started from a
//! grid of seeds each moved onto the curve (steps along ∇g). Points where ∇g = 0 on the
//! curve (cusps, crossings) satisfy h = 0 too but Lagrange doesn't apply there: they are
//! reported apart, found as the critical points of g (`find_stationary`) that lie on the curve.
//!
//! Bounded: `SEEDS_PER_SIDE`² seeds, at most `PROJECTIONS` steps to the curve and
//! `MAX_ITERATIONS` Newton steps each, at most `MAX_POINTS` points kept. Approximate: a point
//! no seed's basin reaches is missed.

use crate::numeric::compile::Compiled;
use crate::numeric::find_critical::{derivatives, find_stationary};

/// Seeds along each side of the rectangle.
pub const SEEDS_PER_SIDE: usize = 25;
/// Newton steps per seed.
pub const MAX_ITERATIONS: usize = 50;
/// Steps along ∇g from a seed to the curve.
pub const PROJECTIONS: usize = 30;
/// Most points reported (and most singular points).
pub const MAX_POINTS: usize = 100;
const MERGE: f64 = 1e-5;
const SETTLED: f64 = 1e-13;
/// A point is on the curve when |g| is below this fraction of 1 + the median |g| over the seeds.
pub const ON_CURVE: f64 = 1e-9;
/// h counts as zero below this fraction of the median |f_x·g_y| + |f_y·g_x| over the seeds.
pub const H_SMALL: f64 = 1e-9;

/// f and g, compiled with the partials the search needs (two inputs each).
#[derive(Debug, Clone, Copy)]
pub struct Problem<'a> {
    pub fx: &'a Compiled,
    pub fy: &'a Compiled,
    pub g: &'a Compiled,
    pub gx: &'a Compiled,
    pub gy: &'a Compiled,
}

/// Everything at one point: gradients and Hessians of f and g, h and its gradient.
#[derive(Debug, Clone, Copy)]
pub struct Local {
    pub grad_f: [f64; 2],
    pub hess_f: [[f64; 2]; 2],
    pub grad_g: [f64; 2],
    pub hess_g: [[f64; 2]; 2],
    pub g: f64,
    /// f_x·g_y − f_y·g_x.
    pub h: f64,
    /// ∂h/∂x, ∂h/∂y.
    pub dh: [f64; 2],
}

impl Local {
    /// |f_x·g_y| + |f_y·g_x|: what h is small next to.
    #[must_use]
    pub fn h_size(&self) -> f64 {
        (self.grad_f[0] * self.grad_g[1]).abs() + (self.grad_f[1] * self.grad_g[0]).abs()
    }

    fn all_finite(&self) -> bool {
        let finite = |v: &[f64]| v.iter().all(|c| c.is_finite());
        finite(&self.grad_f)
            && finite(&self.hess_f[0])
            && finite(&self.hess_f[1])
            && finite(&self.grad_g)
            && finite(&self.hess_g[0])
            && finite(&self.hess_g[1])
            && finite(&[self.g, self.h])
            && finite(&self.dh)
    }
}

/// The points found: where ∇f ∥ ∇g on the curve, where ∇g = 0 on the curve, whether more
/// than `MAX_POINTS` were found, and the scales to judge "small" by.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstrainedScan {
    pub points: Vec<[f64; 2]>,
    pub singular: Vec<[f64; 2]>,
    pub truncated: bool,
    /// 1 + the median |g| over the seeds: |g| ≤ `ON_CURVE`·this is "on the curve".
    pub g_scale: f64,
    /// The median over the seeds of |f_x·g_y| + |f_y·g_x| (0 if none).
    pub h_scale: f64,
}

impl Problem<'_> {
    /// The derivatives at `p`, or `None` where one isn't finite.
    #[must_use]
    pub fn local(&self, p: [f64; 2]) -> Option<Local> {
        let (grad_f, hess_f) = derivatives(self.fx, self.fy, p);
        let (grad_g, hess_g) = derivatives(self.gx, self.gy, p);
        let g = self.g.eval(&p);
        let h = grad_f[0] * grad_g[1] - grad_f[1] * grad_g[0];
        let dh = [
            hess_f[0][0] * grad_g[1] + grad_f[0] * hess_g[1][0]
                - hess_f[1][0] * grad_g[0]
                - grad_f[1] * hess_g[0][0],
            hess_f[0][1] * grad_g[1] + grad_f[0] * hess_g[1][1]
                - hess_f[1][1] * grad_g[0]
                - grad_f[1] * hess_g[0][1],
        ];
        let local = Local { grad_f, hess_f, grad_g, hess_g, g, h, dh };
        local.all_finite().then_some(local)
    }

    /// `p` moved onto the curve by steps along ∇g, or `None` if that doesn't get there (a
    /// flat spot, a NaN, no curve nearby). `tolerance` is the |g| to reach.
    #[must_use]
    pub fn onto_curve(&self, p: [f64; 2], tolerance: f64) -> Option<[f64; 2]> {
        let mut p = p;
        for _ in 0..PROJECTIONS {
            let g = self.g.eval(&p);
            let grad = [self.gx.eval(&p), self.gy.eval(&p)];
            let norm2 = grad[0] * grad[0] + grad[1] * grad[1];
            if !(g.is_finite() && norm2.is_finite()) {
                return None;
            }
            if g.abs() <= tolerance {
                return Some(p);
            }
            if norm2 == 0.0 {
                return None;
            }
            p = [p[0] - g * grad[0] / norm2, p[1] - g * grad[1] / norm2];
        }
        (self.g.eval(&p).abs() <= tolerance).then_some(p)
    }
}

/// The extrema of f on g = 0 in `x` × `y`; `None` if a range isn't a finite interval.
#[must_use]
pub fn find_constrained(problem: &Problem, x: (f64, f64), y: (f64, f64)) -> Option<ConstrainedScan> {
    let valid = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo < hi;
    if !(valid(x) && valid(y)) {
        return None;
    }
    let (wx, wy) = (x.1 - x.0, y.1 - y.0);
    let side = wx.max(wy);
    let seed = |lo: f64, w: f64, i: usize| lo + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * w;
    let mut seeds = Vec::with_capacity(SEEDS_PER_SIDE * SEEDS_PER_SIDE);
    let mut g_sizes = Vec::new();
    let mut h_sizes = Vec::new();
    for j in 0..SEEDS_PER_SIDE {
        for i in 0..SEEDS_PER_SIDE {
            let start = [seed(x.0, wx, i), seed(y.0, wy, j)];
            seeds.push(start);
            if let Some(local) = problem.local(start) {
                g_sizes.push(local.g.abs());
                h_sizes.push(local.h_size());
            }
        }
    }
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let g_scale = 1.0 + median(g_sizes);
    let h_scale = median(h_sizes);
    let (on_curve, h_small) = (ON_CURVE * g_scale, H_SMALL * h_scale);
    let inside = |p: [f64; 2], pad: f64| {
        (x.0 - pad * wx..=x.1 + pad * wx).contains(&p[0]) && (y.0 - pad * wy..=y.1 + pad * wy).contains(&p[1])
    };
    // where ∇g = 0 on the curve: the critical points of g that lie on it
    let mut singular: Vec<[f64; 2]> = find_stationary(problem.gx, problem.gy, x, y)
        .map_or_else(Vec::new, |scan| scan.points)
        .into_iter()
        .filter(|p| problem.g.eval(p).abs() <= on_curve)
        .collect();
    singular.truncate(MAX_POINTS);
    let near_singular =
        |p: [f64; 2]| singular.iter().any(|q| (q[0] - p[0]).abs().max((q[1] - p[1]).abs()) <= 1e-4 * side);
    let mut found: Vec<[f64; 2]> = Vec::new();
    for start in seeds {
        let Some(on) = problem.onto_curve(start, on_curve) else { continue };
        if !inside(on, 1.0) {
            continue;
        }
        if let Some(p) = newton(problem, on, &inside, on_curve, h_small)
            && !near_singular(p)
        {
            found.push(p);
        }
    }
    let snap = |v: f64, w: f64| if v.abs() < 1e-9 * w { 0.0 } else { v };
    let by_place = |a: &[f64; 2], b: &[f64; 2]| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]));
    let mut points: Vec<[f64; 2]> = Vec::new();
    found.sort_by(by_place);
    for p in found {
        let p = [snap(p[0], wx), snap(p[1], wy)];
        if !points.iter().any(|q| (q[0] - p[0]).abs().max((q[1] - p[1]).abs()) <= MERGE * side) {
            points.push(p);
        }
    }
    points.sort_by(by_place);
    let truncated = points.len() > MAX_POINTS;
    points.truncate(MAX_POINTS);
    Some(ConstrainedScan { points, singular, truncated, g_scale, h_scale })
}

/// One run from `start` (on the curve): the point where (h, g) = 0, if it settles inside.
fn newton(
    problem: &Problem,
    start: [f64; 2],
    inside: &impl Fn([f64; 2], f64) -> bool,
    on_curve: f64,
    h_small: f64,
) -> Option<[f64; 2]> {
    let mut p = start;
    let mut settled = false;
    for _ in 0..MAX_ITERATIONS {
        let local = problem.local(p)?;
        // J·step = (h, g), by Cramer's rule; J = [[h_x, h_y], [g_x, g_y]]
        let [hx, hy] = local.dh;
        let [gx, gy] = local.grad_g;
        let det = hx * gy - hy * gx;
        if local.h == 0.0 && local.g == 0.0 {
            return (inside(p, 1e-9) && gx.hypot(gy) > 0.0).then_some(p);
        }
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let step = [(local.h * gy - hy * local.g) / det, (hx * local.g - local.h * gx) / det];
        let next = [p[0] - step[0], p[1] - step[1]];
        if !(next.iter().all(|c| c.is_finite()) && inside(next, 1.0)) {
            return None;
        }
        p = next;
        if step[0].abs() <= SETTLED * (1.0 + p[0].abs()) && step[1].abs() <= SETTLED * (1.0 + p[1].abs()) {
            settled = true;
            break;
        }
    }
    // a run that wandered to the step cap may be near a point by luck, and not converged to it
    if !settled {
        return None;
    }
    let local = problem.local(p)?;
    let regular = local.grad_g[0].hypot(local.grad_g[1]) > 0.0;
    (regular
        && local.g.abs() <= on_curve
        && local.h.abs() <= h_small.max(1e-12 * local.h_size())
        && inside(p, 1e-9))
    .then_some(p)
}
