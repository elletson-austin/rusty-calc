//! Where three functions of three variables are 0 together, over a box (docs/design/
//! critical-points.md, "Three variables"): `find_critical.rs` with one more unknown.
//!
//! Newton's method, the Jacobian from dual-number passes (`Compiled::eval_jvp`), started
//! from a fixed grid of seeds at the centres of `SEEDS_PER_SIDE`³ equal cells. A run that
//! leaves the box (padded by its own size), meets a singular Jacobian or a NaN, or hasn't
//! settled within `MAX_ITERATIONS` is dropped; near-duplicates are merged.
//!
//! Bounded: `SEEDS_PER_SIDE`³ runs of at most `MAX_ITERATIONS` steps, at most `MAX_POINTS`
//! kept. Approximate: a point no seed's basin reaches is missed, and a curve or surface of
//! solutions has a singular Jacobian everywhere, so none is found on it.

use crate::numeric::compile::Compiled;
use crate::numeric::find_critical::{MAX_ITERATIONS, MAX_POINTS, MERGE, SETTLED, SMALL_GRADIENT};

/// Seeds along each side of the box.
pub const SEEDS_PER_SIDE: usize = 9;

/// The points found, sorted by x, y, then z; whether more than `MAX_POINTS` were found; and
/// the Jacobian's typical size over the box.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceScan {
    pub points: Vec<[f64; 3]>,
    pub truncated: bool,
    /// The median over the seeds of the largest finite entry of the Jacobian (0 if none).
    pub jacobian_scale: f64,
}

/// The values of `f` at `p` and their Jacobian (row i is ∇fᵢ).
#[must_use]
pub fn values_and_jacobian(f: &[Compiled; 3], p: [f64; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut values = [0.0; 3];
    let mut jacobian = [[0.0; 3]; 3];
    for ((f, value), row) in f.iter().zip(&mut values).zip(&mut jacobian) {
        for (k, entry) in row.iter_mut().enumerate() {
            let mut direction = [0.0; 3];
            direction[k] = 1.0;
            (*value, *entry) = f.eval_jvp(&p, &direction);
        }
    }
    (values, jacobian)
}

fn size(v: [f64; 3]) -> f64 {
    v[0].abs().max(v[1].abs()).max(v[2].abs())
}

/// J·step = g for a square system (`j`'s rows, as long as `g`), by elimination with partial
/// pivoting; `None` for a singular J or a step that isn't finite.
pub(crate) fn linear_step(mut j: Vec<Vec<f64>>, mut g: Vec<f64>) -> Option<Vec<f64>> {
    let n = g.len();
    for column in 0..n {
        let pivot = (column..n).max_by(|&a, &b| j[a][column].abs().total_cmp(&j[b][column].abs()))?;
        if j[pivot][column] == 0.0 {
            return None;
        }
        j.swap(column, pivot);
        g.swap(column, pivot);
        for row in column + 1..n {
            let factor = j[row][column] / j[column][column];
            let upper = j[column].clone();
            for (entry, above) in j[row].iter_mut().zip(upper) {
                *entry -= factor * above;
            }
            g[row] -= factor * g[column];
        }
    }
    let mut step = vec![0.0; n];
    for row in (0..n).rev() {
        let known: f64 = (row + 1..n).map(|k| j[row][k] * step[k]).sum();
        step[row] = (g[row] - known) / j[row][row];
    }
    step.iter().all(|c| c.is_finite()).then_some(step)
}

/// The points of `ranges` (x, y, z) where the three of `f` are 0, at most `MAX_POINTS`.
/// `None` if a range isn't a finite interval (`lo < hi`).
#[must_use]
pub fn find_in_space(f: &[Compiled; 3], ranges: [(f64, f64); 3]) -> Option<SpaceScan> {
    let mut scan = find_every_in_space(f, ranges)?;
    scan.truncated = scan.points.len() > MAX_POINTS;
    scan.points.truncate(MAX_POINTS);
    Some(scan)
}

/// `find_in_space` without the cut: a point per seed at most (`SEEDS_PER_SIDE`³), for a
/// caller that takes some off the list first (a curve or surface of critical points,
/// `critical::curves::Flats3`, the 3D partner of `find_critical::find_every_stationary`).
#[must_use]
pub(crate) fn find_every_in_space(f: &[Compiled; 3], ranges: [(f64, f64); 3]) -> Option<SpaceScan> {
    let valid = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo < hi;
    if !ranges.iter().all(|&r| valid(r)) {
        return None;
    }
    let widths = ranges.map(|(lo, hi)| hi - lo);
    let side = size(widths);
    let seed =
        |axis: usize, i: usize| ranges[axis].0 + (i as f64 + 0.5) / SEEDS_PER_SIDE as f64 * widths[axis];
    let mut found: Vec<([f64; 3], f64)> = Vec::new(); // (point, |f| there)
    let mut scales: Vec<f64> = Vec::new();
    for k in 0..SEEDS_PER_SIDE {
        for j in 0..SEEDS_PER_SIDE {
            for i in 0..SEEDS_PER_SIDE {
                let start = [seed(0, i), seed(1, j), seed(2, k)];
                let (g0, h0) = values_and_jacobian(f, start);
                if h0.iter().flatten().all(|e| e.is_finite()) {
                    scales.push(h0.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs())));
                }
                if let Some(hit) = newton(f, start, size(g0), ranges) {
                    found.push(hit);
                }
            }
        }
    }
    let order = |a: &[f64; 3], b: &[f64; 3]| {
        a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])).then(a[2].total_cmp(&b[2]))
    };
    found.sort_by(|a, b| order(&a.0, &b.0));
    let mut points: Vec<([f64; 3], f64)> = Vec::new();
    for (mut p, g) in found {
        // snapped to 0 when within rounding of it, so the origin prints as (0, 0, 0)
        for (c, w) in p.iter_mut().zip(widths) {
            if c.abs() < 1e-9 * w {
                *c = 0.0;
            }
        }
        let near = |q: &([f64; 3], f64)| size([q.0[0] - p[0], q.0[1] - p[1], q.0[2] - p[2]]) <= MERGE * side;
        match points.iter_mut().find(|q| near(q)) {
            Some(q) if g < q.1 => *q = (p, g), // the better of the two
            Some(_) => {}
            None => points.push((p, g)),
        }
    }
    points.sort_by(|a, b| order(&a.0, &b.0));
    scales.sort_by(f64::total_cmp);
    let jacobian_scale = scales.get(scales.len() / 2).copied().unwrap_or(0.0);
    Some(SpaceScan { points: points.into_iter().map(|(p, _)| p).collect(), truncated: false, jacobian_scale })
}

/// One run from `start`: the point it settles at inside the box and |f| there, or `None`.
/// `g0` is |f| at the start.
fn newton(f: &[Compiled; 3], start: [f64; 3], g0: f64, ranges: [(f64, f64); 3]) -> Option<([f64; 3], f64)> {
    let inside = |p: [f64; 3], pad: f64| {
        p.iter().zip(ranges).all(|(&c, (lo, hi))| c >= lo - pad * (hi - lo) && c <= hi + pad * (hi - lo))
    };
    if !g0.is_finite() {
        return None;
    }
    let mut p = start;
    // how far the last step went: a run cut off while still moving has not found anything
    let mut moved = 0.0;
    for _ in 0..MAX_ITERATIONS {
        let (g, j) = values_and_jacobian(f, p);
        if !(g.iter().all(|c| c.is_finite()) && j.iter().flatten().all(|c| c.is_finite())) {
            return None;
        }
        if size(g) == 0.0 {
            return inside(p, 1e-9).then_some((p, 0.0));
        }
        let step = linear_step(j.map(|row| row.to_vec()).to_vec(), g.to_vec())?;
        let next = [p[0] - step[0], p[1] - step[1], p[2] - step[2]];
        if !(next.iter().all(|c| c.is_finite()) && inside(next, 1.0)) {
            return None;
        }
        p = next;
        moved = size([step[0], step[1], step[2]]);
        if step.iter().zip(p).all(|(s, c)| s.abs() <= SETTLED * (1.0 + c.abs())) {
            break;
        }
    }
    let (g, _) = values_and_jacobian(f, p);
    let left = size(g);
    let side = size(ranges.map(|(lo, hi)| hi - lo));
    (moved <= MERGE * side && left.is_finite() && left <= SMALL_GRADIENT * (1.0 + g0) && inside(p, 1e-9))
        .then_some((p, left))
}
