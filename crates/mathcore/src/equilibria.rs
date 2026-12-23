//! Equilibria of a system in the plane (docs/design/equilibria.md): where F = (f, g) = 0,
//! each classified from the eigenvalues of the Jacobian J there.
//!
//! ```text
//! Equilibria::new(&system)      a system of two variables that doesn't use its time (or one
//!                               second-order equation, in its phase plane (y, y′))
//! .exact()                      every equilibrium, exactly, over the whole plane
//!                               (`cas/stationary.rs`); an error when no exact method answers
//! .find(x, y)                   the numeric search in a rectangle (`numeric/find_critical.rs`:
//!                               Newton on F, whose Jacobian is J): found, never "all"
//! .exact_in_window(&exact, x, y) an exact answer's points inside a window, families enumerated
//! .directions(at)               J's real eigenvectors at a point, as numbers (for drawing)
//! .separatrices(saddle, …)      a saddle's stable and unstable manifolds, stepped (RK4)
//! ```
//!
//! Classifying (decision 3): by the signs of det J, tr J and tr² − 4 det, decided exactly
//! where the CAS can sign them (`exact_points::sign`), else in floating point. det < 0: a
//! saddle; det = 0: degenerate (an eigenvalue 0); det > 0 and tr = 0: a linear center, which
//! the linearization doesn't decide (decision 4: "can't tell", with the reason); otherwise a
//! node (real eigenvalues, tr² − 4 det ≥ 0) or a spiral, stable when tr < 0. The eigenvalues
//! listed are `eigen`'s.
//!
//! Bounded: the exact solve by its own caps, the search by its seeds and steps, a
//! separatrix by `MAX_SEPARATRIX_STEPS`, and at most `MAX_SEPARATRIX_SADDLES` saddles traced.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::cas::simplify::simplify;
use crate::cas::stationary::{MAX_STATIONARY_POINTS, solve_stationary};
use crate::derivatives::jacobian::partials;
use crate::exact_points::{
    MAX_WINDOW_POINTS, conditions_of, defined_at, every_point, in_window, indices_of, ordered, outcomes_at,
    place, sign,
};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr};
use crate::lang::verdict::{CantTell, Methods, Stop, Stopped, Verdict};
use crate::matrix::eigen::{Eigen, eigen};
use crate::matrix::value::Matrix;
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_critical::{SEEDS_PER_SIDE, derivatives, find_stationary};
use crate::numeric::ode::Method;
use crate::ode::OdeSystem;

/// The most steps one branch of a separatrix takes.
pub const MAX_SEPARATRIX_STEPS: usize = 2000;
/// The most saddles whose separatrices are traced in one window.
pub const MAX_SEPARATRIX_SADDLES: usize = 16;
/// The Newton steps per seed the cost estimate assumes (as `critical.rs`'s).
const TYPICAL_ITERATIONS: usize = 10;
/// A numeric det J below this fraction of J's size squared "is zero" (as `critical.rs`'s D).
const FLAT: f64 = 1e-8;
/// Steps along a separatrix: this fraction of the window's larger side each.
const STEPS_PER_SIDE: f64 = 300.0;
/// The longest a separatrix step may go, in steps of the usual length: a longer one is a
/// jump (a stiff step or a blow-up), and ends the branch.
const MAX_JUMP: f64 = 10.0;

/// Stable (trajectories near it go in) or unstable (they leave).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stability {
    Stable,
    Unstable,
}

/// What J's eigenvalues say about an equilibrium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquilibriumKind {
    /// Real eigenvalues of opposite signs.
    Saddle,
    /// Real eigenvalues of one sign (a repeated one too).
    Node(Stability),
    /// Complex eigenvalues, their real part not 0.
    Spiral(Stability),
    /// Purely imaginary eigenvalues: a center of the linearization, which doesn't decide
    /// what the system does (decision 4).
    LinearCenter,
    /// An eigenvalue 0: the linearization doesn't decide either.
    Degenerate,
}

impl EquilibriumKind {
    /// The label beside its dot and in its list: `saddle`, `stable spiral`, `linear center:
    /// can't tell`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            EquilibriumKind::Saddle => "saddle",
            EquilibriumKind::Node(Stability::Stable) => "stable node",
            EquilibriumKind::Node(Stability::Unstable) => "unstable node",
            EquilibriumKind::Spiral(Stability::Stable) => "stable spiral",
            EquilibriumKind::Spiral(Stability::Unstable) => "unstable spiral",
            EquilibriumKind::LinearCenter => "linear center: can't tell",
            EquilibriumKind::Degenerate => "degenerate: can't tell",
        }
    }

    /// Why it can't be told, for the two that can't (said with the label in a list).
    #[must_use]
    pub fn reason(self) -> Option<&'static str> {
        match self {
            EquilibriumKind::LinearCenter => Some(
                "the eigenvalues are purely imaginary, so the linearization doesn't decide: the nonlinear terms make it a center or a spiral",
            ),
            EquilibriumKind::Degenerate => Some("an eigenvalue is 0, so the linearization doesn't decide"),
            EquilibriumKind::Saddle | EquilibriumKind::Node(_) | EquilibriumKind::Spiral(_) => None,
        }
    }

    /// From the signs of det J, tr J and tr² − 4 det.
    #[must_use]
    fn of(det: Ordering, trace: Ordering, discriminant: Ordering) -> EquilibriumKind {
        let stability = if trace == Ordering::Less { Stability::Stable } else { Stability::Unstable };
        match (det, trace, discriminant) {
            (Ordering::Less, _, _) => EquilibriumKind::Saddle,
            (Ordering::Equal, _, _) => EquilibriumKind::Degenerate,
            (Ordering::Greater, Ordering::Equal, _) => EquilibriumKind::LinearCenter,
            (Ordering::Greater, _, Ordering::Less) => EquilibriumKind::Spiral(stability),
            (Ordering::Greater, _, Ordering::Equal | Ordering::Greater) => EquilibriumKind::Node(stability),
        }
    }
}

/// What J says at one exact point (or one point of a family): its kind and eigenvalues.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactEquilibriumOutcome {
    pub kind: EquilibriumKind,
    /// J's eigenvalues (and eigenvectors) there, exact.
    pub eigen: Eigen,
}

/// One equilibrium, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactEquilibrium {
    /// (first state variable, second), exact; a family has its indices in it.
    pub at: [Expr; 2],
    /// The whole numbers a family ranges over (empty for a single point).
    pub indices: Vec<String>,
    /// One for a point; for a family each different outcome among the indices tried.
    pub outcomes: Vec<ExactEquilibriumOutcome>,
}

/// Every equilibrium, exact, and the method that found them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactEquilibria {
    /// Single points by their coordinates, then the families.
    pub points: Vec<ExactEquilibrium>,
    /// Which of `cas/stationary.rs`'s methods found them.
    pub methods: Methods,
}

impl ExactEquilibria {
    /// Whether some point is a family: infinitely many equilibria.
    #[must_use]
    pub fn infinite(&self) -> bool {
        self.points.iter().any(|p| !p.indices.is_empty())
    }

    /// The method that answered, in words.
    #[must_use]
    pub fn method(&self) -> &'static str {
        self.methods.words()
    }
}

/// One equilibrium found by the search, or one point of an exact answer, in floating point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoundEquilibrium {
    pub at: [f64; 2],
    pub kind: EquilibriumKind,
}

/// The search's answer, sorted by the first coordinate then the second.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundEquilibria {
    pub points: Vec<FoundEquilibrium>,
    /// More were found than are kept.
    pub truncated: bool,
}

/// A real eigenvalue of J at a point and its eigenvector (unit length), as numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction {
    pub value: f64,
    pub vector: [f64; 2],
}

/// One branch of a saddle's separatrix: the points from the saddle out, and whether it is
/// the stable manifold (trajectories on it go into the saddle) or the unstable one.
#[derive(Debug, Clone, PartialEq)]
pub struct Separatrix {
    pub points: Vec<[f64; 2]>,
    pub stable: bool,
}

/// A system in the plane, ready to have its equilibria found.
#[derive(Debug, Clone, PartialEq)]
pub struct Equilibria {
    /// The two state variables, in the order the points give them.
    pub names: [String; 2],
    system: OdeSystem,
    rates: [Expr; 2],
    p: Compiled,
    q: Compiled,
}

impl Equilibria {
    /// The equilibria of `system`: two state variables (a system of two, or one equation of
    /// the second order in its phase plane), and no time on the right.
    pub fn new(system: &OdeSystem) -> Result<Equilibria> {
        let state = system.state();
        let [a, b] = state else {
            return Err(MathError::new(format!(
                "equilibria are for a system of two variables (or a second-order equation, in its phase plane) so far; this has {}",
                state.len()
            )));
        };
        if system.uses_time() {
            return Err(MathError::new(format!(
                "this system uses {}, so its field changes with time: equilibria are for a system that doesn't",
                system.independent()
            )));
        }
        let names = [a.clone(), b.clone()];
        let rates = [system.rates()[0].clone(), system.rates()[1].clone()];
        let inputs = [a.as_str(), b.as_str()];
        let p = compile(&rates[0], &inputs)?;
        let q = compile(&rates[1], &inputs)?;
        Ok(Equilibria { names, system: system.clone(), rates, p, q })
    }

    /// The system, as typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.system.text
    }

    fn name_refs(&self) -> [&str; 2] {
        [self.names[0].as_str(), self.names[1].as_str()]
    }

    /// Every equilibrium, exactly and over the whole plane: F = 0 by `solve_stationary`,
    /// points where F isn't defined left out, each classified exactly (O9a): found, every one;
    /// none, proven; can't tell when no exact method answers (`find` is the numeric search
    /// then). An error for bad input.
    pub fn exact(&self) -> Result<Verdict<ExactEquilibria>> {
        Stop::into_verdict(self.exact_points(), |found| {
            let (empty, methods) = (found.points.is_empty(), found.methods);
            every_point(found, empty, methods)
        })
    }

    /// `exact`, before it is a verdict.
    fn exact_points(&self) -> Stopped<ExactEquilibria> {
        let names = self.name_refs();
        let stationary = solve_stationary(&self.rates[0], &self.rates[1], names)?;
        let conditions = conditions_of(&[&self.rates[0], &self.rates[1]])?;
        let indices = crate::cas::stationary::index_names(names);
        let jacobian = self.jacobian()?;
        let mut points = Vec::new();
        for at in stationary.points {
            if !defined_at(&conditions, names, &at, &indices)? {
                continue;
            }
            let found = indices_of(&at);
            let outcomes = outcomes_at(names, &at, &found, |here| classify_exact(&jacobian, here))?;
            points.push((ExactEquilibrium { at: at.clone(), indices: found.clone(), outcomes }, at, found));
        }
        let points = ordered(points)?;
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(CantTell::too_costly("too many equilibria to list").into());
        }
        Ok(ExactEquilibria { points, methods: stationary.methods })
    }

    /// The points of `found` (from `exact`) inside `x` × `y`, in floating point, each
    /// classified exactly at its own indices; `true` when the list was cut at
    /// `MAX_WINDOW_POINTS`.
    pub fn exact_in_window(
        &self,
        found: &ExactEquilibria,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<(Vec<FoundEquilibrium>, bool)> {
        let names = self.name_refs();
        let jacobian = self.jacobian()?;
        let mut drawn = Vec::new();
        let mut cut = false;
        for point in &found.points {
            let (shown, more) = in_window(&point.at, &point.indices, x, y)?;
            cut |= more;
            for s in shown {
                let here = place(names, &point.at, &s.assignment)?;
                let kind = if point.indices.is_empty() && point.outcomes.len() == 1 {
                    point.outcomes[0].kind
                } else {
                    classify_exact(&jacobian, &here)?.kind
                };
                drawn.push(FoundEquilibrium { at: s.at, kind });
            }
        }
        cut |= drawn.len() > MAX_WINDOW_POINTS;
        drawn.truncate(MAX_WINDOW_POINTS);
        Ok((drawn, cut))
    }

    /// About how many evaluations of a rate a search takes (as `CriticalSurface::cost`).
    #[must_use]
    pub fn cost(&self) -> f64 {
        let seeds = (SEEDS_PER_SIDE * SEEDS_PER_SIDE * TYPICAL_ITERATIONS) as f64;
        seeds * 4.0 * DUAL_COST * (self.p.cost() + self.q.cost()) / 2.0
    }

    /// About how many evaluations of a rate tracing every separatrix in a window takes, at
    /// most: every branch of every saddle traced, each RK4 step four evaluations.
    #[must_use]
    pub fn separatrix_cost(&self) -> f64 {
        let steps = (MAX_SEPARATRIX_SADDLES * 4 * MAX_SEPARATRIX_STEPS * Method::Rk4.stages()) as f64;
        steps * self.system.cost()
    }

    /// The equilibria found in `x` × `y` by the numeric search: approximate, and only what
    /// was found. An error if a range isn't a finite interval.
    pub fn find(&self, x: (f64, f64), y: (f64, f64)) -> Result<FoundEquilibria> {
        let scan = find_stationary(&self.p, &self.q, x, y).ok_or_else(|| {
            MathError::new("equilibria need finite ranges, each with its lower end below its upper")
        })?;
        let points = scan
            .points
            .iter()
            .map(|&at| FoundEquilibrium { at, kind: self.classify_numeric(at, scan.hessian_scale) })
            .collect();
        Ok(FoundEquilibria { points, truncated: scan.truncated })
    }

    /// J at `at` as numbers: [[f_a, f_b], [g_a, g_b]].
    #[must_use]
    pub fn jacobian_at(&self, at: [f64; 2]) -> [[f64; 2]; 2] {
        derivatives(&self.p, &self.q, at).1
    }

    /// J's eigenvalues at `at` as numbers: (real part, imaginary part) each.
    #[must_use]
    pub fn eigenvalues_at(&self, at: [f64; 2]) -> [(f64, f64); 2] {
        let j = self.jacobian_at(at);
        let (trace, det) = (j[0][0] + j[1][1], j[0][0] * j[1][1] - j[0][1] * j[1][0]);
        let discriminant = trace * trace - 4.0 * det;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            [((trace - root) / 2.0, 0.0), ((trace + root) / 2.0, 0.0)]
        } else {
            let root = (-discriminant).sqrt();
            [(trace / 2.0, -root / 2.0), (trace / 2.0, root / 2.0)]
        }
    }

    /// The kind by J in floating point: det within rounding of 0 (next to J's typical size
    /// over the search, `scale`) is degenerate, tr within rounding a linear center.
    fn classify_numeric(&self, at: [f64; 2], scale: f64) -> EquilibriumKind {
        let j = self.jacobian_at(at);
        let own = j.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs()));
        let size = scale.max(own);
        let (trace, det) = (j[0][0] + j[1][1], j[0][0] * j[1][1] - j[0][1] * j[1][0]);
        if !(trace.is_finite() && det.is_finite()) {
            return EquilibriumKind::Degenerate;
        }
        let near = |v: f64, unit: f64| -> Ordering {
            if v.abs() <= unit {
                Ordering::Equal
            } else if v < 0.0 {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        };
        let discriminant = trace * trace - 4.0 * det;
        EquilibriumKind::of(
            near(det, FLAT * size * size),
            near(trace, 1e-8 * size),
            near(discriminant, FLAT * size * size),
        )
    }

    /// J's real eigenvalues at `at` and a unit eigenvector of each, as numbers: none where
    /// they are complex, two (along the axes) where J is a multiple of the identity.
    #[must_use]
    pub fn directions(&self, at: [f64; 2]) -> Vec<Direction> {
        let j = self.jacobian_at(at);
        let [(l1, i1), (l2, _)] = self.eigenvalues_at(at);
        if i1 != 0.0 || !(l1.is_finite() && l2.is_finite()) {
            return Vec::new();
        }
        let size = j.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs())).max(f64::MIN_POSITIVE);
        let unit = |v: [f64; 2]| -> Option<[f64; 2]> {
            let n = v[0].hypot(v[1]);
            (n > 1e-9 * size && n.is_finite()).then(|| [v[0] / n, v[1] / n])
        };
        let vector_of = |l: f64| -> Option<[f64; 2]> {
            // a row of J − λI is (a − λ, b); a vector it sends to 0 is (b, λ − a): the
            // longer of the two rows' choices
            let first = [j[0][1], l - j[0][0]];
            let second = [l - j[1][1], j[1][0]];
            let longer = if first[0].hypot(first[1]) >= second[0].hypot(second[1]) { first } else { second };
            unit(longer)
        };
        let values: Vec<f64> = if (l1 - l2).abs() <= 1e-12 * size { vec![l1] } else { vec![l1, l2] };
        let mut found = Vec::new();
        for value in values {
            match vector_of(value) {
                Some(vector) => found.push(Direction { value, vector }),
                // J = λI: every direction is an eigenvector; the axes stand for them
                None => {
                    found.push(Direction { value, vector: [1.0, 0.0] });
                    found.push(Direction { value, vector: [0.0, 1.0] });
                }
            }
        }
        found
    }

    /// The separatrices of the saddle at `saddle`: from just off it along each real
    /// eigenvector, both ways, the unstable branches stepped forward in time and the stable
    /// ones backward, until a branch leaves `x` × `y` (padded a little), comes near one of
    /// `others` (or back to the saddle), stalls, stops being finite or has taken
    /// `MAX_SEPARATRIX_STEPS` steps. Each step goes about the same distance (a 300th of the
    /// window's larger side): its time is that distance over the speed there. Empty where
    /// `saddle` isn't a saddle.
    #[must_use]
    pub fn separatrices(
        &self,
        saddle: [f64; 2],
        others: &[[f64; 2]],
        x: (f64, f64),
        y: (f64, f64),
    ) -> Vec<Separatrix> {
        let directions = self.directions(saddle);
        let saddle_like = directions.len() == 2 && directions[0].value * directions[1].value < 0.0;
        let side = (x.1 - x.0).max(y.1 - y.0);
        if !saddle_like || !(side.is_finite() && side > 0.0) {
            return Vec::new();
        }
        let ds = side / STEPS_PER_SIDE;
        let fastest = directions.iter().map(|d| d.value.abs()).fold(0.0, f64::max);
        let max_dt = 0.2 / fastest;
        let pad = 0.05 * side;
        let inside =
            |s: [f64; 2]| s[0] >= x.0 - pad && s[0] <= x.1 + pad && s[1] >= y.0 - pad && s[1] <= y.1 + pad;
        let near = |s: [f64; 2], p: [f64; 2]| (s[0] - p[0]).hypot(s[1] - p[1]) < 2.0 * ds;
        let mut branches = Vec::with_capacity(4);
        for direction in &directions {
            let stable = direction.value < 0.0;
            let forward = if stable { -1.0 } else { 1.0 };
            for side_sign in [1.0, -1.0] {
                let start = [
                    saddle[0] + side_sign * 0.01 * ds * direction.vector[0],
                    saddle[1] + side_sign * 0.01 * ds * direction.vector[1],
                ];
                let mut points = vec![saddle, start];
                let mut s = start;
                // whether it has gone well away from the saddle: only then does coming back end it
                let mut left = false;
                for _ in 0..MAX_SEPARATRIX_STEPS {
                    let speed = self.p.eval(&s).hypot(self.q.eval(&s));
                    if !(speed.is_finite() && speed > 0.0) {
                        break;
                    }
                    // near the saddle the speed is tiny: no step longer than a fifth of the
                    // saddle's fastest time scale, so each step there grows the distance by
                    // at most e^0.2 and RK4 stays stable; leaving takes about 25 steps
                    let dt = forward * (ds / speed).min(max_dt);
                    let mut state = s;
                    self.system.step_all(Method::Rk4, 0.0, &mut state, dt);
                    if !state.iter().all(|v| v.is_finite()) {
                        break;
                    }
                    // a step that jumped (stiff, or blowing up) ends the branch: never a
                    // straight line across the window that the system didn't take
                    if (state[0] - s[0]).hypot(state[1] - s[1]) > MAX_JUMP * ds {
                        break;
                    }
                    s = state;
                    points.push(s);
                    left = left || (s[0] - saddle[0]).hypot(s[1] - saddle[1]) > 4.0 * ds;
                    if !inside(s) || others.iter().any(|&p| near(s, p)) || (left && near(s, saddle)) {
                        break;
                    }
                }
                branches.push(Separatrix { points, stable });
            }
        }
        branches
    }

    /// J in the state variables, exact (each entry `diff`'s, with its guards).
    fn jacobian(&self) -> Result<Vec<Vec<Expr>>> {
        partials(&self.rates, &self.names)
    }
}

/// J's kind and eigenvalues at one exact point.
fn classify_exact(jacobian: &[Vec<Expr>], at: &BTreeMap<String, Expr>) -> Result<ExactEquilibriumOutcome> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    let rows: Vec<Vec<Expr>> = jacobian
        .iter()
        .map(|row| row.iter().map(there).collect::<Result<Vec<_>>>())
        .collect::<Result<_>>()?;
    let [[a, b], [c, d]] = [[&rows[0][0], &rows[0][1]], [&rows[1][0], &rows[1][1]]];
    let trace = simplify(&Expr::bin(BinOp::Add, a.clone(), d.clone())).expr;
    let det = simplify(&Expr::bin(
        BinOp::Sub,
        Expr::bin(BinOp::Mul, a.clone(), d.clone()),
        Expr::bin(BinOp::Mul, b.clone(), c.clone()),
    ))
    .expr;
    let discriminant = simplify(&Expr::bin(
        BinOp::Sub,
        Expr::bin(BinOp::Mul, trace.clone(), trace.clone()),
        Expr::bin(BinOp::Mul, Expr::int(4), det.clone()),
    ))
    .expr;
    let kind = EquilibriumKind::of(sign(&det)?, sign(&trace)?, sign(&discriminant)?);
    let eigen = eigen(&Matrix::new(rows)?, "J")?;
    Ok(ExactEquilibriumOutcome { kind, eigen })
}
