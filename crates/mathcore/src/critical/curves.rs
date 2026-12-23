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
