//! Where f has its extrema on the surface g = 0 inside a box (docs/design/
//! constrained-extrema.md, "Three variables"): `find_constrained.rs` with one more unknown.
//!
//! Lagrange's condition with its multiplier: ∇f − λ∇g = 0 and g = 0, four equations in
//! (x, y, z, λ), by Newton's method from a grid of seeds, each first moved onto the surface
//! (steps along ∇g) and given the λ that fits ∇f ≈ λ∇g best. Points where ∇g = 0 on the
//! surface (a cone's tip) have no λ: they are found as the zeros of ∇g that lie on it, and
//! reported apart.
//!
//! Bounded: `SEEDS_PER_SIDE`³ seeds, at most `PROJECTIONS` steps to the surface and
//! `MAX_ITERATIONS` Newton steps each, at most `MAX_POINTS` points kept. Approximate: a
//! point no seed's basin reaches is missed; a curve of extrema gives points along it.

use crate::numeric::compile::Compiled;
use crate::numeric::find_constrained::{ON_CURVE, PROJECTIONS};
use crate::numeric::find_critical::{MAX_ITERATIONS, MAX_POINTS, MERGE, SETTLED, SMALL_GRADIENT};
use crate::numeric::find_space::{SEEDS_PER_SIDE, find_in_space, linear_step, values_and_jacobian};

/// A regular point this close to a singular one (a fraction of the box's longest side) is it.
const NEAR_SINGULAR: f64 = 1e-4;

/// g and the partials of f and g (three inputs each).
#[derive(Debug, Clone, Copy)]
pub struct SurfaceProblem<'a> {
    pub g: &'a Compiled,
    pub grad_f: &'a [Compiled; 3],
    pub grad_g: &'a [Compiled; 3],
}

/// A point where ∇f = λ∇g on the surface, and its λ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Multiplied {
    pub at: [f64; 3],
    pub lambda: f64,
}

/// The points found, sorted by x, y, then z.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceScan {
    pub points: Vec<Multiplied>,
    /// Where ∇g = 0 on the surface.
    pub singular: Vec<[f64; 3]>,
    pub truncated: bool,
}

fn size(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, c| m.max(c.abs()))
}

/// `p` moved onto g = 0 by steps along ∇g.
fn onto_surface(problem: &SurfaceProblem<'_>, mut p: [f64; 3], tolerance: f64) -> Option<[f64; 3]> {
    for _ in 0..PROJECTIONS {
        let g = problem.g.eval(&p);
        let (grad, _) = values_and_jacobian(problem.grad_g, p);
        let norm: f64 = grad.iter().map(|c| c * c).sum();
        if !(g.is_finite() && norm.is_finite()) {
            return None;
        }
        if g.abs() <= tolerance {
            return Some(p);
        }
        if norm == 0.0 {
            return None;
        }
        for (c, d) in p.iter_mut().zip(grad) {
            *c -= g * d / norm;
        }
    }
    None
}

/// The extremum candidates of f on g = 0 inside `ranges`. `None` if a range isn't a finite
/// interval (`lo < hi`).
#[must_use]
pub fn find_on_surface(problem: &SurfaceProblem<'_>, ranges: [(f64, f64); 3]) -> Option<SurfaceScan> {
    let valid = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo < hi;
    if !ranges.iter().all(|&r| valid(r)) {
        return None;
    }
    let widths = ranges.map(|(lo, hi)| hi - lo);
    let side = size(&widths);
    let seeds: Vec<[f64; 3]> = (0..SEEDS_PER_SIDE.pow(3))
        .map(|n| {
            let index = [n % SEEDS_PER_SIDE, n / SEEDS_PER_SIDE % SEEDS_PER_SIDE, n / SEEDS_PER_SIDE.pow(2)];
            let at = |a: usize| ranges[a].0 + (index[a] as f64 + 0.5) / SEEDS_PER_SIDE as f64 * widths[a];
            [at(0), at(1), at(2)]
        })
        .collect();
    let mut sizes: Vec<f64> =
        seeds.iter().map(|p| problem.g.eval(p).abs()).filter(|g| g.is_finite()).collect();
    sizes.sort_by(f64::total_cmp);
    let g_scale = 1.0 + sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
    let tolerance = ON_CURVE * g_scale;
    let inside = |p: [f64; 3], pad: f64| {
        p.iter().zip(ranges).all(|(&c, (lo, hi))| c >= lo - pad * (hi - lo) && c <= hi + pad * (hi - lo))
    };
    let near =
        |a: [f64; 3], b: [f64; 3], tol: f64| size(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]]) <= tol * side;
    let snap = |p: [f64; 3]| {
        let mut p = p;
        for (c, w) in p.iter_mut().zip(widths) {
            if c.abs() < 1e-9 * w {
                *c = 0.0;
            }
        }
        p
    };

    let mut singular: Vec<[f64; 3]> = Vec::new();
    for p in find_in_space(problem.grad_g, ranges)?.points {
        if problem.g.eval(&p).abs() <= tolerance {
            singular.push(p);
        }
    }
    let mut points: Vec<Multiplied> = Vec::new();
    for seed in seeds {
        let Some(start) = onto_surface(problem, seed, tolerance) else {
            continue;
        };
        let Some(hit) = newton(problem, start, tolerance, &inside) else {
            continue;
        };
        let hit = Multiplied { at: snap(hit.at), lambda: hit.lambda };
        let known = |q: &Multiplied| near(q.at, hit.at, MERGE);
        if !points.iter().any(known) && !singular.iter().any(|&s| near(s, hit.at, NEAR_SINGULAR)) {
            points.push(hit);
        }
    }
    points.sort_by(|a, b| {
        a.at[0].total_cmp(&b.at[0]).then(a.at[1].total_cmp(&b.at[1])).then(a.at[2].total_cmp(&b.at[2]))
    });
    let truncated = points.len() > MAX_POINTS || singular.len() > MAX_POINTS;
    points.truncate(MAX_POINTS);
    singular.truncate(MAX_POINTS);
    Some(SurfaceScan { points, singular, truncated })
}

/// Newton's method on (∇f − λ∇g, g) from a point of the surface.
fn newton(
    problem: &SurfaceProblem<'_>,
    start: [f64; 3],
    tolerance: f64,
    inside: &impl Fn([f64; 3], f64) -> bool,
) -> Option<Multiplied> {
    let (df, _) = values_and_jacobian(problem.grad_f, start);
    let (dg, _) = values_and_jacobian(problem.grad_g, start);
    let norm: f64 = dg.iter().map(|c| c * c).sum();
    let mut lambda = df.iter().zip(dg).map(|(a, b)| a * b).sum::<f64>() / norm;
    let mut p = start;
    let mut settled = false;
    for _ in 0..MAX_ITERATIONS {
        let (df, hf) = values_and_jacobian(problem.grad_f, p);
        let (dg, hg) = values_and_jacobian(problem.grad_g, p);
        let mut residual: Vec<f64> = (0..3).map(|i| df[i] - lambda * dg[i]).collect();
        residual.push(problem.g.eval(&p));
        let mut jacobian: Vec<Vec<f64>> = (0..3)
            .map(|i| {
                let mut row: Vec<f64> = (0..3).map(|k| hf[i][k] - lambda * hg[i][k]).collect();
                row.push(-dg[i]);
                row
            })
            .collect();
        jacobian.push(vec![dg[0], dg[1], dg[2], 0.0]);
        if !residual.iter().chain(jacobian.iter().flatten()).all(|c| c.is_finite()) {
            return None;
        }
        if size(&residual) == 0.0 {
            settled = true;
            break;
        }
        let step = linear_step(jacobian, residual)?;
        for (c, s) in p.iter_mut().zip(&step) {
            *c -= s;
        }
        lambda -= step[3];
        if !(lambda.is_finite() && inside(p, 1.0)) {
            return None;
        }
        if (0..3).all(|k| step[k].abs() <= SETTLED * (1.0 + p[k].abs())) {
            settled = true;
            break;
        }
    }
    let (df, _) = values_and_jacobian(problem.grad_f, p);
    let (dg, _) = values_and_jacobian(problem.grad_g, p);
    let left = (0..3).fold(0.0f64, |m, i| m.max((df[i] - lambda * dg[i]).abs()));
    let terms = size(&df) + (lambda * size(&dg)).abs();
    // only a run whose step settled: one that wandered to the cap can end near a point by luck
    (settled
        && left <= SMALL_GRADIENT * (1.0 + terms)
        && problem.g.eval(&p).abs() <= tolerance
        && inside(p, 1e-9))
    .then_some(Multiplied { at: p, lambda })
}
