//! Eigenvectors as numbers and the manifolds traced along them (for drawing).

use crate::matrix::eigen::eigenvectors3;
use crate::numeric::ode::Method;

use super::{Equilibria, MAX_JUMP, MAX_SEPARATRIX_STEPS, Rates, STEPS_PER_SIDE, jacobian3};

/// A real eigenvalue of J at a point and an eigenvector of it (unit length), as numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Direction {
    pub value: f64,
    pub vector: Vec<f64>,
}

/// One branch of a saddle's separatrix: the points from the saddle out, and whether it is
/// the stable manifold (trajectories on it go into the saddle) or the unstable one.
#[derive(Debug, Clone, PartialEq)]
pub struct Separatrix {
    pub points: Vec<Vec<f64>>,
    pub stable: bool,
}

impl Equilibria {
    /// J's real eigenvalues at `at` and unit eigenvectors of each, as numbers: none for a
    /// complex pair, two or three where an eigenvalue has a plane of eigenvectors or all of
    /// space (the axes stand for them).
    #[must_use]
    pub fn directions(&self, at: &[f64]) -> Vec<Direction> {
        let values = self.eigenvalues_at(at);
        if !values.iter().all(|&(re, im)| re.is_finite() && im.is_finite()) {
            return Vec::new();
        }
        let j = self.jacobian_at(at);
        let size = j.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs())).max(f64::MIN_POSITIVE);
        let mut real: Vec<f64> = Vec::new();
        for &(re, im) in &values {
            if im == 0.0 && real.last().is_none_or(|&last| (re - last).abs() > 1e-12 * size) {
                real.push(re);
            }
        }
        match &self.compiled {
            Rates::Plane(_) => plane_directions(&j, size, &real),
            Rates::Space(rates) => {
                let j = jacobian3(rates, at);
                real.iter()
                    .flat_map(|&value| {
                        eigenvectors3(&j, value)
                            .into_iter()
                            .map(move |v| Direction { value, vector: v.to_vec() })
                    })
                    .collect()
            }
        }
    }

    /// The eigenvalues whose manifold `separatrices` traces at a saddle: a real one whose
    /// sign no other eigenvalue's real part has (both of a planar saddle's; in space the one
    /// that makes the one-dimensional manifold).
    #[must_use]
    fn lone_directions(&self, saddle: &[f64]) -> Vec<Direction> {
        let values = self.eigenvalues_at(saddle);
        // every real part away from 0, and both signs among them
        let positive = values.iter().filter(|&&(re, _)| re > 0.0).count();
        let negative = values.iter().filter(|&&(re, _)| re < 0.0).count();
        if positive == 0 || negative == 0 || positive + negative != values.len() {
            return Vec::new();
        }
        self.directions(saddle)
            .into_iter()
            .filter(|d| if d.value > 0.0 { positive == 1 } else { negative == 1 })
            .collect()
    }

    /// The separatrices of the saddle at `saddle`: from just off it along each eigenvector
    /// whose manifold is a curve (`lone_directions`), both ways, the unstable branches
    /// stepped forward in time and the stable ones backward, until a branch leaves `ranges`
    /// (padded a little), comes near one of `others` (or back to the saddle), stalls, stops
    /// being finite or has taken `MAX_SEPARATRIX_STEPS` steps. Each step goes about the same
    /// distance (a 300th of the window's largest side): its time is that distance over the
    /// speed there. Empty where `saddle` isn't a saddle. A saddle's two-dimensional manifold
    /// in space isn't traced.
    #[must_use]
    pub fn separatrices(
        &self,
        saddle: &[f64],
        others: &[Vec<f64>],
        ranges: &[(f64, f64)],
    ) -> Vec<Separatrix> {
        if saddle.len() != self.dimension() || ranges.len() != self.dimension() {
            return Vec::new();
        }
        let side = ranges.iter().fold(0.0f64, |m, r| m.max(r.1 - r.0));
        if !(side.is_finite() && side > 0.0) {
            return Vec::new();
        }
        let directions = self.lone_directions(saddle);
        let ds = side / STEPS_PER_SIDE;
        let fastest = self.eigenvalues_at(saddle).iter().map(|&(re, im)| re.hypot(im)).fold(0.0, f64::max);
        let max_dt = 0.2 / fastest;
        let pad = 0.05 * side;
        let inside = |s: &[f64]| s.iter().zip(ranges).all(|(&v, r)| v >= r.0 - pad && v <= r.1 + pad);
        let distance = |s: &[f64], p: &[f64]| s.iter().zip(p).fold(0.0f64, |d, (a, b)| d.hypot(a - b));
        let mut branches = Vec::with_capacity(4);
        for direction in &directions {
            let stable = direction.value < 0.0;
            let forward = if stable { -1.0 } else { 1.0 };
            for side_sign in [1.0, -1.0] {
                let mut s: Vec<f64> = saddle
                    .iter()
                    .zip(&direction.vector)
                    .map(|(at, v)| at + side_sign * 0.01 * ds * v)
                    .collect();
                let mut points = vec![saddle.to_vec(), s.clone()];
                // whether it has gone well away from the saddle: only then does coming back end it
                let mut left = false;
                for _ in 0..MAX_SEPARATRIX_STEPS {
                    let speed = self.speed(&s);
                    if !(speed.is_finite() && speed > 0.0) {
                        break;
                    }
                    // near the saddle the speed is tiny: no step longer than a fifth of the
                    // saddle's fastest time scale, so each step there grows the distance by
                    // at most e^0.2 and RK4 stays stable; leaving takes about 25 steps
                    let dt = forward * (ds / speed).min(max_dt);
                    let mut state = s.clone();
                    self.system.step_all(Method::Rk4, 0.0, &mut state, dt);
                    if !state.iter().all(|v| v.is_finite()) {
                        break;
                    }
                    // a step that jumped (stiff, or blowing up) ends the branch: never a
                    // straight line across the window that the system didn't take
                    if distance(&state, &s) > MAX_JUMP * ds {
                        break;
                    }
                    s = state;
                    points.push(s.clone());
                    left = left || distance(&s, saddle) > 4.0 * ds;
                    if !inside(&s)
                        || others.iter().any(|p| distance(&s, p) < 2.0 * ds)
                        || (left && distance(&s, saddle) < 2.0 * ds)
                    {
                        break;
                    }
                }
                branches.push(Separatrix { points, stable });
            }
        }
        branches
    }

    /// |F| at `at`.
    #[must_use]
    fn speed(&self, at: &[f64]) -> f64 {
        match &self.compiled {
            Rates::Plane([p, q]) => p.eval(at).hypot(q.eval(at)),
            Rates::Space([f, g, h]) => f.eval(at).hypot(g.eval(at)).hypot(h.eval(at)),
        }
    }
}

/// A 2×2 J's eigenvectors for its real eigenvalues `real`: where J is a multiple of the
/// identity, the two axes.
#[must_use]
fn plane_directions(j: &[Vec<f64>], size: f64, real: &[f64]) -> Vec<Direction> {
    let unit = |v: [f64; 2]| -> Option<Vec<f64>> {
        let n = v[0].hypot(v[1]);
        (n > 1e-9 * size && n.is_finite()).then(|| vec![v[0] / n, v[1] / n])
    };
    let mut found = Vec::new();
    for &value in real {
        // a row of J − λI is (a − λ, b); a vector it sends to 0 is (b, λ − a): the longer
        // of the two rows' choices
        let first = [j[0][1], value - j[0][0]];
        let second = [value - j[1][1], j[1][0]];
        let longer = if first[0].hypot(first[1]) >= second[0].hypot(second[1]) { first } else { second };
        match unit(longer) {
            Some(vector) => found.push(Direction { value, vector }),
            // J = λI: every direction is an eigenvector; the axes stand for them
            None => {
                found.push(Direction { value, vector: vec![1.0, 0.0] });
                found.push(Direction { value, vector: vec![0.0, 1.0] });
            }
        }
    }
    found
}
