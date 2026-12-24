//! Whether a numeric search's critical points form a curve (docs/design/critical-points.md,
//! "Curves of critical points"): where ∇f = 0 all along a line or a circle, a list of the
//! points the seeds landed on would say nothing. Such points are taken off the list and the
//! answer is "can't tell" with that as its reason, as for extrema (`constrained/curves.rs`,
//! whose steps and words these are).
//!
//! A point is on a curve if, stepping 1% and 3% of the range's side along the direction in
//! which its Hessian is flat and correcting back across it, ∇f is still 0 to rounding and f
//! the same. A degenerate point on its own, x⁴ + y⁴, has a gradient there.

use crate::constrained::curves::{STEPS, same_value};
use crate::numeric::compile::Compiled;
use crate::numeric::find_critical::{MAX_ITERATIONS, derivatives};

/// A Hessian eigenvalue below this fraction of the Hessian's size is flat.
const FLAT_DIRECTION: f64 = 1e-6;
/// ∇f at a step along a curve is below this fraction of the size times the step.
const STILL_FLAT: f64 = 1e-10;
/// Corrections back onto the curve after a step.
const CORRECTIONS: usize = 20;

/// What lies along a point's flat directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Along {
    Curve,
    /// Every direction tried is flat: f is constant around the point.
    Region,
}

/// f, its partials and the sizes the tolerances are taken from.
pub(crate) struct Flats<'a> {
    pub f: &'a Compiled,
    pub fx: &'a Compiled,
    pub fy: &'a Compiled,
    /// The Hessian's typical size over the range (`StationaryScan::hessian_scale`).
    pub scale: f64,
    /// The range's longest side.
    pub side: f64,
}

/// The eigenvalues of the symmetric part of `h`, the larger in size first, each with a unit
/// eigenvector.
fn eigen(h: [[f64; 2]; 2]) -> [(f64, [f64; 2]); 2] {
    let (a, b, c) = (h[0][0], 0.5 * (h[0][1] + h[1][0]), h[1][1]);
    // the angle of the first principal axis
    let angle = 0.5 * (2.0 * b).atan2(a - c);
    let (s, co) = angle.sin_cos();
    let first = (a * co * co + 2.0 * b * s * co + c * s * s, [co, s]);
    let second = (a * s * s - 2.0 * b * s * co + c * co * co, [-s, co]);
    if first.0.abs() >= second.0.abs() { [first, second] } else { [second, first] }
}

fn size(v: [f64; 2]) -> f64 {
    v[0].abs().max(v[1].abs())
}

impl Flats<'_> {
    /// Whether the Hessian at `p` is singular next to its size, as it is all along a curve
    /// of critical points (and at a degenerate point).
    #[must_use]
    pub(crate) fn is_degenerate(&self, p: [f64; 2]) -> bool {
        let [(big, _), (small, _)] = eigen(derivatives(self.fx, self.fy, p).1);
        small.abs() <= FLAT_DIRECTION * big.abs().max(self.scale)
    }

    /// Where a run from `start` across the flat direction settles: Newton's method with the
    /// steep direction alone where the other is flat. `None` if it meets a NaN or doesn't
    /// bring ∇f near 0 (next to `start`'s).
    #[must_use]
    pub(crate) fn settle(&self, start: [f64; 2]) -> Option<[f64; 2]> {
        let first = size(derivatives(self.fx, self.fy, start).0);
        let mut p = start;
        for _ in 0..MAX_ITERATIONS {
            let (g, h) = derivatives(self.fx, self.fy, p);
            let mut step = [0.0; 2];
            let [(big, u), (small, v)] = eigen(h);
            for (value, axis) in [(big, u), (small, v)] {
                if value != 0.0 && value.abs() > FLAT_DIRECTION * big.abs() {
                    let along = (g[0] * axis[0] + g[1] * axis[1]) / value;
                    step = [step[0] + along * axis[0], step[1] + along * axis[1]];
                }
            }
            p = [p[0] - step[0], p[1] - step[1]];
            if !p.iter().all(|c| c.is_finite()) || size(step) <= 1e-13 * (1.0 + size(p)) {
                break;
            }
        }
        let left = size(derivatives(self.fx, self.fy, p).0);
        (p.iter().all(|c| c.is_finite()) && left <= 1e-7 * (1.0 + first)).then_some(p)
    }

    /// What goes on from the critical point `p`, if something does.
    #[must_use]
    pub(crate) fn along(&self, p: [f64; 2]) -> Option<Along> {
        if !self.is_degenerate(p) {
            return None;
        }
        let [(big, _), (_, flat)] = eigen(derivatives(self.fx, self.fy, p).1);
        if big.abs() > FLAT_DIRECTION * self.scale {
            return self.goes_on(p, flat).then_some(Along::Curve);
        }
        // the whole Hessian is flat here: the axes, and the diagonal that tells a region
        // from two curves that cross
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        let axes = [[1.0, 0.0], [0.0, 1.0]].map(|d| self.goes_on(p, d));
        if axes == [true, true] && self.goes_on(p, [diagonal, diagonal]) {
            return Some(Along::Region);
        }
        (axes[0] || axes[1]).then_some(Along::Curve)
    }

    /// Whether, to one side of `p` along `direction`, both steps end where ∇f is still 0 and
    /// f the same, at least half the step away.
    fn goes_on(&self, p: [f64; 2], direction: [f64; 2]) -> bool {
        let value = self.f.eval(&p);
        let slope = size(derivatives(self.fx, self.fy, p).0);
        let same = |distance: f64| {
            let mut q = [p[0] + distance * direction[0], p[1] + distance * direction[1]];
            for _ in 0..CORRECTIONS {
                let (g, h) = derivatives(self.fx, self.fy, q);
                let [(big, u), _] = eigen(h);
                let along = (g[0] * u[0] + g[1] * u[1]) / big;
                if !along.is_finite() || along.abs() <= 1e-15 * (1.0 + size(q)) {
                    break;
                }
                q = [q[0] - along * u[0], q[1] - along * u[1]];
            }
            let moved = (q[0] - p[0]).hypot(q[1] - p[1]);
            let left = size(derivatives(self.fx, self.fy, q).0);
            moved >= 0.5 * distance.abs()
                && left <= STILL_FLAT * self.scale * distance.abs()
                && same_value(value, self.f.eval(&q), slope, moved)
        };
        [1.0, -1.0].into_iter().any(|sign| STEPS.iter().all(|&step| same(sign * step * self.side)))
    }
}

// Three variables (docs/design/critical-points.md, "Curves of critical points in space"):
// the Hessian is 3×3, so a flat direction can be one-dimensional (a curve) or
// two-dimensional (a surface of critical points, as x² has a plane of them once z is free).
// A point is classified the same way as in the plane: stepped along each flat eigenvector
// (or, where the whole Hessian is flat, along the coordinate axes) and corrected back using
// whatever isn't flat; on a curve or a surface if ∇f stays 0 and f the same. Both a surface
// and a fully three-dimensional flat spot are reported with `Along::Region`
// (`constrained/curves.rs`'s "fill a region" wording, reused unchanged): either is more
// than a line, and the search can't always tell the two apart.

use crate::numeric::find_space::values_and_jacobian;

/// A cross product in three dimensions.
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm3(v: [f64; 3]) -> f64 {
    dot3(v, v).sqrt()
}

fn normalize3(v: [f64; 3]) -> [f64; 3] {
    let n = norm3(v);
    if n > 0.0 { [v[0] / n, v[1] / n, v[2] / n] } else { v }
}

fn size3(v: [f64; 3]) -> f64 {
    v[0].abs().max(v[1].abs()).max(v[2].abs())
}

/// The three eigenvalues of symmetric `h`, in algebraic order (largest first): Smith's
/// trigonometric solution of the characteristic cubic λ³ − t·λ² + s·λ − d, exact because a
/// symmetric matrix's eigenvalues are real.
fn eigenvalues3(h: [[f64; 3]; 3]) -> [f64; 3] {
    let q = (h[0][0] + h[1][1] + h[2][2]) / 3.0;
    let off = h[0][1] * h[0][1] + h[0][2] * h[0][2] + h[1][2] * h[1][2];
    let diag = (h[0][0] - q).powi(2) + (h[1][1] - q).powi(2) + (h[2][2] - q).powi(2);
    let p2 = ((diag + 2.0 * off) / 6.0).max(0.0);
    if p2 == 0.0 {
        // h is (numerically) q times the identity: every direction is an eigenvector
        let mut v = [h[0][0], h[1][1], h[2][2]];
        v.sort_by(|a, b| b.total_cmp(a));
        return v;
    }
    let p = p2.sqrt();
    let b = |i: usize, j: usize| (h[i][j] - if i == j { q } else { 0.0 }) / p;
    let det_b = b(0, 0) * (b(1, 1) * b(2, 2) - b(1, 2) * b(2, 1))
        - b(0, 1) * (b(1, 0) * b(2, 2) - b(1, 2) * b(2, 0))
        + b(0, 2) * (b(1, 0) * b(2, 1) - b(1, 1) * b(2, 0));
    let phi = (det_b / 2.0).clamp(-1.0, 1.0).acos() / 3.0;
    let e1 = q + 2.0 * p * phi.cos();
    let e3 = q + 2.0 * p * (phi + 2.0 * std::f64::consts::PI / 3.0).cos();
    [e1, 3.0 * q - e1 - e3, e3]
}

/// A unit eigenvector of symmetric `h` for its eigenvalue `lambda`, assumed not repeated:
/// the cross product of two rows of `h − λI`, the largest of the three pairs (one of them is
/// always a valid eigenvector direction, since `h − λI` is singular).
fn eigenvector3(h: [[f64; 3]; 3], lambda: f64) -> [f64; 3] {
    let m = [
        [h[0][0] - lambda, h[0][1], h[0][2]],
        [h[1][0], h[1][1] - lambda, h[1][2]],
        [h[2][0], h[2][1], h[2][2] - lambda],
    ];
    let candidates = [cross(m[0], m[1]), cross(m[0], m[2]), cross(m[1], m[2])];
    let best =
        candidates.into_iter().max_by(|a, b| norm3(*a).total_cmp(&norm3(*b))).expect("three candidates");
    normalize3(best)
}

/// Two more unit vectors completing `v` to an orthonormal basis: Gram-Schmidt from the
/// coordinate axis least parallel to `v`, then their cross product. Used for a repeated
/// eigenvalue's eigenspace, which a single cross product (`eigenvector3`) can't find since
/// every pair of rows of `h − λI` is degenerate there.
fn complement(v: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let seed =
        axes.into_iter().min_by(|a, b| dot3(*a, v).abs().total_cmp(&dot3(*b, v).abs())).expect("three axes");
    let along = dot3(seed, v);
    let u = normalize3([seed[0] - along * v[0], seed[1] - along * v[1], seed[2] - along * v[2]]);
    (u, normalize3(cross(v, u)))
}

/// The eigenvalues of the symmetric `h`, the largest in size first, each with a unit
/// eigenvector: the 3D partner of `eigen` above. A repeated eigenvalue (two of the three
/// equal, as all along a curve or surface of critical points) has its eigenspace completed
/// from the one eigenvector found directly, since a cross product alone can't find it.
fn eigen3(h: [[f64; 3]; 3]) -> [(f64, [f64; 3]); 3] {
    let values = eigenvalues3(h);
    let scale = values.iter().fold(1.0f64, |m, &v| m.max(v.abs()));
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * scale;
    let vectors = if close(values[0], values[1]) && close(values[1], values[2]) {
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
    } else if close(values[0], values[1]) {
        let v3 = eigenvector3(h, values[2]);
        let (u1, u2) = complement(v3);
        (u1, u2, v3)
    } else if close(values[1], values[2]) {
        let v1 = eigenvector3(h, values[0]);
        let (u2, u3) = complement(v1);
        (v1, u2, u3)
    } else {
        let v1 = eigenvector3(h, values[0]);
        let v3 = eigenvector3(h, values[2]);
        (v1, normalize3(cross(v3, v1)), v3)
    };
    let mut pairs = [(values[0], vectors.0), (values[1], vectors.1), (values[2], vectors.2)];
    pairs.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    pairs
}

/// Newton's correction at a point whose gradient is `g` and whose Hessian's eigenpairs are
/// `eigs`: a step using every direction whose eigenvalue isn't flat next to the largest one.
fn correction3(g: [f64; 3], eigs: [(f64, [f64; 3]); 3]) -> [f64; 3] {
    let big = eigs[0].0.abs();
    let mut step = [0.0; 3];
    for (value, axis) in eigs {
        if value != 0.0 && value.abs() > FLAT_DIRECTION * big {
            let along = (g[0] * axis[0] + g[1] * axis[1] + g[2] * axis[2]) / value;
            step = [step[0] + along * axis[0], step[1] + along * axis[1], step[2] + along * axis[2]];
        }
    }
    step
}

/// f, its gradient and the sizes the tolerances are taken from, for a function of three
/// variables (the 3D partner of `Flats`).
pub(crate) struct Flats3<'a> {
    pub f: &'a Compiled,
    pub gradient: &'a [Compiled; 3],
    /// The Jacobian's typical size over the box (`SpaceScan::jacobian_scale`).
    pub scale: f64,
    /// The box's longest side.
    pub side: f64,
}

impl Flats3<'_> {
    fn derivatives(&self, p: [f64; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
        values_and_jacobian(self.gradient, p)
    }

    /// Whether the Hessian at `p` is singular next to its size, as it is all along a curve
    /// or surface of critical points (and at a degenerate point).
    #[must_use]
    pub(crate) fn is_degenerate(&self, p: [f64; 3]) -> bool {
        let eigs = eigen3(self.derivatives(p).1);
        let (big, small) = (eigs[0].0.abs(), eigs[2].0.abs());
        small <= FLAT_DIRECTION * big.max(self.scale)
    }

    /// Where a run from `start` settles, correcting only across the directions that aren't
    /// flat: Newton's method using whatever curvature is left. `None` if it meets a NaN or
    /// doesn't bring ∇f near 0 (next to `start`'s).
    #[must_use]
    pub(crate) fn settle(&self, start: [f64; 3]) -> Option<[f64; 3]> {
        let first = size3(self.derivatives(start).0);
        let mut p = start;
        for _ in 0..MAX_ITERATIONS {
            let (g, h) = self.derivatives(p);
            let step = correction3(g, eigen3(h));
            p = [p[0] - step[0], p[1] - step[1], p[2] - step[2]];
            if !p.iter().all(|c| c.is_finite()) || size3(step) <= 1e-13 * (1.0 + size3(p)) {
                break;
            }
        }
        let left = size3(self.derivatives(p).0);
        (p.iter().all(|c| c.is_finite()) && left <= 1e-7 * (1.0 + first)).then_some(p)
    }

    /// What goes on from the critical point `p`, if something does: `Along::Curve` for one
    /// flat direction, `Along::Region` for two (a surface) or three (f constant around `p`).
    #[must_use]
    pub(crate) fn along(&self, p: [f64; 3]) -> Option<Along> {
        if !self.is_degenerate(p) {
            return None;
        }
        let eigs = eigen3(self.derivatives(p).1);
        let flat = |v: f64| v.abs() <= FLAT_DIRECTION * self.scale;
        let flats: Vec<[f64; 3]> = eigs.iter().filter(|(v, _)| flat(*v)).map(|&(_, u)| u).collect();
        match flats.len() {
            0 => None,
            1 => self.goes_on(p, flats[0]).then_some(Along::Curve),
            2 => {
                let sum = [flats[0][0] + flats[1][0], flats[0][1] + flats[1][1], flats[0][2] + flats[1][2]];
                self.region_or_curve(p, &flats, normalize3(sum))
            }
            3.. => {
                let third = 1.0 / 3.0f64.sqrt();
                let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                self.region_or_curve(p, &axes, [third, third, third])
            }
        }
    }

    /// `Region` when every one of `axes` and `diagonal` goes on from `p`; `Curve` when some
    /// of `axes` do but not with the diagonal too; `None` when none does.
    fn region_or_curve(&self, p: [f64; 3], axes: &[[f64; 3]], diagonal: [f64; 3]) -> Option<Along> {
        let passed: Vec<bool> = axes.iter().map(|&d| self.goes_on(p, d)).collect();
        if passed.iter().all(|&ok| ok) && self.goes_on(p, diagonal) {
            return Some(Along::Region);
        }
        passed.iter().any(|&ok| ok).then_some(Along::Curve)
    }

    /// Whether, to one side of `p` along `direction`, both steps (`constrained::curves::STEPS`)
    /// end where ∇f is still 0 and f the same, at least half the step away.
    fn goes_on(&self, p: [f64; 3], direction: [f64; 3]) -> bool {
        let value = self.f.eval(&p);
        let slope = size3(self.derivatives(p).0);
        let same = |distance: f64| {
            let mut q = [
                p[0] + distance * direction[0],
                p[1] + distance * direction[1],
                p[2] + distance * direction[2],
            ];
            for _ in 0..CORRECTIONS {
                let (g, h) = self.derivatives(q);
                let step = correction3(g, eigen3(h));
                if !step.iter().all(|c| c.is_finite()) || size3(step) <= 1e-15 * (1.0 + size3(q)) {
                    break;
                }
                q = [q[0] - step[0], q[1] - step[1], q[2] - step[2]];
            }
            let moved = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
            let left = size3(self.derivatives(q).0);
            moved >= 0.5 * distance.abs()
                && left <= STILL_FLAT * self.scale * distance.abs()
                && same_value(value, self.f.eval(&q), slope, moved)
        };
        [1.0, -1.0].into_iter().any(|sign| STEPS.iter().all(|&step| same(sign * step * self.side)))
    }
}
