//! Equilibria of a system in the plane or in space (docs/design/equilibria.md): where
//! F = 0, each classified from the eigenvalues of the Jacobian J there.
//!
//! ```text
//! Equilibria::new(&system)      a system of two or three variables that doesn't use its time
//!                               (or one equation of the second or third order, in (y, y′, …))
//! .exact()                      every equilibrium, exactly, over the whole plane or space
//!                               (`cas/stationary.rs`); can't tell when no exact method
//!                               answers
//! .find(ranges)                 the numeric search in a box, one range per variable
//!                               (`numeric/find_critical.rs` in the plane, `find_space.rs` in
//!                               space: Newton on F, whose Jacobian is J):
//!                               found, never "all"
//! .exact_in_window(&exact, ranges) an exact answer's points inside a window, families enumerated
//! .directions(at)               J's real eigenvectors at a point, as numbers (for drawing)
//! .separatrices(saddle, …)      a saddle's one-dimensional manifolds, stepped (RK4)
//! ```
//!
//! Classifying (decision 3), in the plane: by the signs of det J, tr J and tr² − 4 det,
//! decided exactly where the CAS can sign them (`exact_points::sign`), else in floating
//! point. det < 0: a saddle; det = 0: degenerate (an eigenvalue 0); det > 0 and tr = 0: a
//! linear center, which the linearization doesn't decide (decision 4: "can't tell", with the
//! reason); otherwise a node (real eigenvalues, tr² − 4 det ≥ 0) or a spiral, stable when
//! tr < 0. The eigenvalues listed are `eigen`'s, or numbers where it has no exact form.
//!
//! In space, by the eigenvalues (Strogatz, "Nonlinear Dynamics and Chaos"; Kuznetsov,
//! "Elements of Applied Bifurcation Theory", §2.2): all real parts of one sign, a node, or a
//! focus-node with a complex pair; mixed signs, a saddle, or a saddle-focus with a complex
//! pair, named by the dimension of its unstable manifold (how many real parts are positive).
//! A zero real part: can't tell (an eigenvalue 0, or a pair on the imaginary axis).
//!
//! Bounded: the exact solve by its own caps, the search by its seeds and steps, a
//! separatrix by `MAX_SEPARATRIX_STEPS`, and at most `MAX_SEPARATRIX_SADDLES` saddles traced.

use std::cmp::Ordering;
use std::collections::BTreeMap;

mod kind;
mod trace;

use crate::cas::stationary::{
    MAX_STATIONARY_POINTS, index_names, index_names3, solve_stationary, solve_stationary3,
};
use crate::critical::proven::{Proven, prove};
use crate::derivatives::jacobian::partials;
use crate::exact_points::{
    MAX_WINDOW_POINTS, conditions_of, defined_at, every_point, in_box, indices_of, numeric, ordered,
    outcomes_at, place,
};
use crate::lang::cause::Cause;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::Expr;
use crate::lang::verdict::{Coverage, Methods, Stop, Stopped, Verdict};
use crate::matrix::eigen::{eigenvalues, eigenvalues3};
use crate::matrix::value::Matrix;
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_critical::{MAX_POINTS, SEEDS_PER_SIDE, derivatives, find_stationary};
use crate::numeric::find_space::{self, find_in_space, values_and_jacobian};
use crate::numeric::ode::Method;
use crate::ode::OdeSystem;
pub use kind::{EquilibriumKind, Stability, UnstableDimension};
use kind::{jacobian_there, kind_exact};
pub use trace::{Direction, Separatrix};

/// The most steps one branch of a separatrix takes.
pub const MAX_SEPARATRIX_STEPS: usize = 2000;
/// The most saddles whose separatrices are traced in one window.
pub const MAX_SEPARATRIX_SADDLES: usize = 16;
/// The Newton steps per seed the cost estimate assumes (as `critical.rs`'s).
const TYPICAL_ITERATIONS: usize = 10;
/// A numeric det J below this fraction of J's size squared "is zero" (as `critical.rs`'s D).
/// In space, an eigenvalue below this fraction of J's size is.
const FLAT: f64 = 1e-8;
/// Steps along a separatrix: this fraction of the window's larger side each.
const STEPS_PER_SIDE: f64 = 300.0;
/// The longest a separatrix step may go, in steps of the usual length: a longer one is a
/// jump (a stiff step or a blow-up), and ends the branch.
const MAX_JUMP: f64 = 10.0;

/// J's eigenvalues at an exact point: exact where they all have an exact form, else (a cubic
/// with no rational root) as numbers, marked so where they're shown.
#[derive(Debug, Clone)]
pub enum Eigenvalues {
    /// The real ones as `eigen` lists them, then the others.
    Exact(Vec<Expr>),
    /// (real part, imaginary part) each, as `Equilibria::eigenvalues_at` gives them.
    Approximate(Vec<(f64, f64)>),
}

/// Numbers within rounding of each other are one outcome of a family.
impl PartialEq for Eigenvalues {
    fn eq(&self, other: &Eigenvalues) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (1.0 + a.abs());
        match (self, other) {
            (Eigenvalues::Exact(a), Eigenvalues::Exact(b)) => a == b,
            (Eigenvalues::Approximate(a), Eigenvalues::Approximate(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1))
            }
            (Eigenvalues::Exact(_), Eigenvalues::Approximate(_))
            | (Eigenvalues::Approximate(_), Eigenvalues::Exact(_)) => false,
        }
    }
}

/// What J says at one exact point (or one point of a family): its kind and eigenvalues.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactEquilibriumOutcome {
    /// Decided from the signs of J's characteristic polynomial's parts, so it's told even
    /// where the eigenvalues have no exact form.
    pub kind: EquilibriumKind,
    pub eigen: Eigenvalues,
}

/// One equilibrium, or a family of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactEquilibrium {
    /// The state variables' values, exact, in their order; a family has its indices in it.
    pub at: Vec<Expr>,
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
#[derive(Debug, Clone, PartialEq)]
pub struct FoundEquilibrium {
    /// One value per state variable.
    pub at: Vec<f64>,
    pub kind: EquilibriumKind,
}

/// The search's answer, sorted by the coordinates in turn.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundEquilibria {
    pub points: Vec<FoundEquilibrium>,
    /// More were found than are kept.
    pub truncated: bool,
    /// Whether these are proven to be all there are in the ranges (V2: in the plane).
    pub coverage: Coverage,
}

/// The rates, compiled, in as many variables as there are: what tells the plane from space.
#[derive(Debug, Clone, PartialEq)]
enum Rates {
    Plane([Compiled; 2]),
    Space([Compiled; 3]),
}

/// A system in the plane or in space, ready to have its equilibria found.
#[derive(Debug, Clone, PartialEq)]
pub struct Equilibria {
    /// The state variables (two or three), in the order the points give them.
    pub names: Vec<String>,
    system: OdeSystem,
    compiled: Rates,
}

impl Equilibria {
    /// The equilibria of `system`: two or three state variables (a system, or one equation
    /// of the second or third order in (y, y′, …)), and no time on the right.
    pub fn new(system: &OdeSystem) -> Result<Equilibria> {
        let names = system.state().to_vec();
        let too_many = || {
            MathError::new(format!(
                "equilibria are for a system of two or three variables (or an equation of the second or third order); this has {}",
                names.len()
            ))
        };
        if !(2..=3).contains(&names.len()) {
            return Err(too_many());
        }
        if system.uses_time() {
            return Err(MathError::new(format!(
                "this system uses {}, so its field changes with time: equilibria are for a system that doesn't",
                system.independent()
            )));
        }
        let inputs: Vec<&str> = names.iter().map(String::as_str).collect();
        let compiled: Vec<Compiled> =
            system.rates().iter().map(|rate| compile(rate, &inputs)).collect::<Result<_>>()?;
        let compiled = match <[Compiled; 2]>::try_from(compiled) {
            Ok(two) => Rates::Plane(two),
            Err(rates) => Rates::Space(<[Compiled; 3]>::try_from(rates).map_err(|_| too_many())?),
        };
        Ok(Equilibria { names, system: system.clone(), compiled })
    }

    /// The system, as typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.system.text
    }

    /// How many state variables there are: 2 or 3.
    #[must_use]
    pub fn dimension(&self) -> usize {
        self.names.len()
    }

    /// Every equilibrium, exactly and over the whole plane or space: F = 0 by
    /// `solve_stationary` or `solve_stationary3`,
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
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let names = names.as_slice();
        let rates = self.system.rates();
        let (stationary, indices, methods) = match (names, rates) {
            (&[a, b], [p, q]) => {
                let found = solve_stationary(p, q, [a, b])?;
                let points: Vec<Vec<Expr>> = found.points.into_iter().map(Vec::from).collect();
                (points, index_names([a, b]).to_vec(), found.methods)
            }
            (&[a, b, c], _) => {
                let found = solve_stationary3(rates, [a, b, c])?;
                let points = found.points.into_iter().map(Vec::from).collect();
                (points, index_names3([a, b, c]).to_vec(), found.methods)
            }
            // `new` takes only two or three state variables, and an `OdeSystem` has one rate
            // per state variable
            (_, _) => unreachable!("a system of equilibria has two or three variables, one rate each"),
        };
        let conditions = conditions_of(&rates.iter().collect::<Vec<_>>())?;
        let jacobian = self.jacobian()?;
        let mut points = Vec::new();
        for at in stationary {
            if !defined_at(&conditions, names, &at, &indices)? {
                continue;
            }
            let found = indices_of(&at);
            let outcomes = outcomes_at(names, &at, &found, |here| self.classify_exact(&jacobian, here))?;
            let point = ExactEquilibrium { at: at.clone(), indices: found.clone(), outcomes };
            points.push((point, at, found));
        }
        let points = ordered(points)?;
        // `solve_stationary` and `solve_stationary3` are can't tell past the cap, and nothing
        // above adds a point
        if points.len() > MAX_STATIONARY_POINTS {
            unreachable!("the stationary solvers give at most MAX_STATIONARY_POINTS points");
        }
        Ok(ExactEquilibria { points, methods })
    }

    /// J's kind and eigenvalues at one exact point.
    fn classify_exact(
        &self,
        jacobian: &[Vec<Expr>],
        at: &BTreeMap<String, Expr>,
    ) -> Result<ExactEquilibriumOutcome> {
        let rows = jacobian_there(jacobian, at)?;
        let kind = kind_exact(&rows)?;
        // every eigenvalue exactly, or else all of them as numbers
        let eigen = match eigenvalues(&Matrix::new(rows)?, "J") {
            Some(values) => Eigenvalues::Exact(values),
            None => {
                let point = self
                    .names
                    .iter()
                    .map(|n| at.get(n).map_or(Ok(f64::NAN), |e| numeric(e, &[])))
                    .collect::<Result<Vec<f64>>>()?;
                Eigenvalues::Approximate(self.eigenvalues_at(&point))
            }
        };
        Ok(ExactEquilibriumOutcome { kind, eigen })
    }

    /// The points of `found` (from `exact`) inside `ranges` (one per variable), in floating
    /// point, each classified exactly at its own indices; `true` when the list was cut at
    /// `MAX_WINDOW_POINTS`, or not every index of a family was tried.
    pub fn exact_in_window(
        &self,
        found: &ExactEquilibria,
        ranges: &[(f64, f64)],
    ) -> Result<(Vec<FoundEquilibrium>, bool)> {
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let names = names.as_slice();
        if ranges.len() != names.len() {
            return Err(MathError::new("equilibria need one range for each variable"));
        }
        let jacobian = self.jacobian()?;
        let mut drawn = Vec::new();
        let mut cut = false;
        for point in &found.points {
            let (shown, more) = in_box(&point.at, &point.indices, ranges)?;
            cut |= more;
            for s in shown {
                let kind = if point.indices.is_empty() && point.outcomes.len() == 1 {
                    point.outcomes[0].kind
                } else {
                    let here = place(names, &point.at, &s.assignment)?;
                    kind_exact(&jacobian_there(&jacobian, &here)?)?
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
        match &self.compiled {
            // two rates, two directions each
            Rates::Plane([p, q]) => {
                let seeds = (SEEDS_PER_SIDE * SEEDS_PER_SIDE * TYPICAL_ITERATIONS) as f64;
                seeds * 4.0 * DUAL_COST * (p.cost() + q.cost()) / 2.0
            }
            // three rates, three directions each
            Rates::Space([f, g, h]) => {
                let seeds = find_space::SEEDS_PER_SIDE.pow(3) as f64;
                seeds * TYPICAL_ITERATIONS as f64 * 3.0 * DUAL_COST * (f.cost() + g.cost() + h.cost())
            }
        }
    }

    /// About how many evaluations of a rate tracing every separatrix in a window takes, at
    /// most: every branch of every saddle traced, each RK4 step four evaluations.
    #[must_use]
    pub fn separatrix_cost(&self) -> f64 {
        let steps = (MAX_SEPARATRIX_SADDLES * 4 * MAX_SEPARATRIX_STEPS * Method::Rk4.stages()) as f64;
        steps * self.system.cost()
    }

    /// The equilibria found in `ranges` (one per state variable) by the numeric search,
    /// approximate; in the plane, with those a proof found beside them, and whether that
    /// proof says these are all (`coverage`). An error if a range isn't a finite interval.
    pub fn find(&self, ranges: &[(f64, f64)]) -> Result<FoundEquilibria> {
        let bad = || MathError::new("equilibria need finite ranges, each with its lower end below its upper");
        match &self.compiled {
            Rates::Plane([p, q]) => {
                let &[x, y] = ranges else { return Err(bad()) };
                let scan = find_stationary(p, q, x, y).ok_or_else(bad)?;
                let mut found = scan.points;
                let coverage = if scan.truncated {
                    Coverage::Some(Cause::TooManyPoints.into())
                } else {
                    self.coverage(&mut found, x, y)
                };
                let points: Vec<FoundEquilibrium> = found
                    .iter()
                    .map(|at| FoundEquilibrium {
                        at: at.to_vec(),
                        kind: self.classify_numeric(at, scan.hessian_scale),
                    })
                    .collect();
                let truncated = scan.truncated || points.len() > MAX_POINTS;
                let points = points.into_iter().take(MAX_POINTS).collect();
                Ok(FoundEquilibria { points, truncated, coverage })
            }
            Rates::Space(rates) => {
                let &[x, y, z] = ranges else { return Err(bad()) };
                let ranges = [x, y, z];
                let scan = find_in_space(rates, ranges).ok_or_else(bad)?;
                let points = scan
                    .points
                    .iter()
                    .map(|at| {
                        // one on a wall settles within rounding of it, either side: it is in
                        // the box, and drawn
                        let at: [f64; 3] = std::array::from_fn(|i| at[i].clamp(ranges[i].0, ranges[i].1));
                        FoundEquilibrium {
                            at: at.to_vec(),
                            kind: self.classify_numeric(&at, scan.jacobian_scale),
                        }
                    })
                    .collect();
                let coverage = Coverage::Some(Cause::SearchCanMiss.into());
                Ok(FoundEquilibria { points, truncated: scan.truncated, coverage })
            }
        }
    }

    /// Whether the plane search's points are all, proven; those it missed are added.
    fn coverage(&self, found: &mut Vec<[f64; 2]>, x: (f64, f64), y: (f64, f64)) -> Coverage {
        let ([p, q], [a, b]) = (self.system.rates(), self.names.as_slice()) else {
            unreachable!("a system in the plane has two rates and two variables")
        };
        let Proven { missed, coverage } = prove([p, q], [a, b], None, x, y, found);
        if !missed.is_empty() {
            found.extend(missed);
            found.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
        }
        match coverage {
            Coverage::All if found.len() > MAX_POINTS => Coverage::Some(Cause::TooManyPoints.into()),
            said @ (Coverage::All | Coverage::Some(_)) => said,
        }
    }

    /// J at `at` as numbers, row i the partials of the i-th rate. NaN where `at` hasn't one
    /// value per variable.
    #[must_use]
    pub fn jacobian_at(&self, at: &[f64]) -> Vec<Vec<f64>> {
        match &self.compiled {
            Rates::Plane(rates) => jacobian2(rates, at).map(|row| row.to_vec()).to_vec(),
            Rates::Space(rates) => jacobian3(rates, at).map(|row| row.to_vec()).to_vec(),
        }
    }

    /// J's eigenvalues at `at` as numbers, (real part, imaginary part) each: the real ones
    /// first, smallest first, then a complex pair.
    #[must_use]
    pub fn eigenvalues_at(&self, at: &[f64]) -> Vec<(f64, f64)> {
        match &self.compiled {
            Rates::Plane(rates) => {
                let j = jacobian2(rates, at);
                let (trace, det) = (j[0][0] + j[1][1], j[0][0] * j[1][1] - j[0][1] * j[1][0]);
                let discriminant = trace * trace - 4.0 * det;
                if discriminant >= 0.0 {
                    let root = discriminant.sqrt();
                    vec![((trace - root) / 2.0, 0.0), ((trace + root) / 2.0, 0.0)]
                } else {
                    let root = (-discriminant).sqrt();
                    vec![(trace / 2.0, -root / 2.0), (trace / 2.0, root / 2.0)]
                }
            }
            Rates::Space(rates) => eigenvalues3(&jacobian3(rates, at)).to_vec(),
        }
    }

    /// The kind by J in floating point, next to J's typical size over the search, `scale`:
    /// within rounding of 0 is 0. In the plane by det and tr; in space by the eigenvalues'
    /// real parts.
    fn classify_numeric(&self, at: &[f64], scale: f64) -> EquilibriumKind {
        let j = self.jacobian_at(at);
        let own = j.iter().flatten().fold(0.0f64, |m, e| m.max(e.abs()));
        let size = scale.max(own);
        if !j.iter().flatten().all(|e| e.is_finite()) {
            return EquilibriumKind::Degenerate;
        }
        match &self.compiled {
            Rates::Plane(_) => {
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
            Rates::Space(rates) => {
                let values = eigenvalues3(&jacobian3(rates, at));
                if values.iter().any(|&(re, im)| re.hypot(im) <= FLAT * size) {
                    return EquilibriumKind::Degenerate;
                }
                if values.iter().any(|&(re, _)| re.abs() <= 1e-8 * size) {
                    return EquilibriumKind::ImaginaryPair;
                }
                let positive = values.iter().filter(|&&(re, _)| re > 0.0).count();
                // a double eigenvalue off by rounding can come out as a pair with a tiny
                // imaginary part: that's two real ones
                let pair = values.iter().any(|&(_, im)| im.abs() > 1e-6 * size);
                EquilibriumKind::in_space(positive, pair)
            }
        }
    }

    /// J in the state variables, exact (each entry `diff`'s, with its guards).
    fn jacobian(&self) -> Result<Vec<Vec<Expr>>> {
        partials(self.system.rates(), &self.names)
    }
}

/// The plane's J at `at` as numbers; NaN where `at` isn't two values.
#[must_use]
fn jacobian2([p, q]: &[Compiled; 2], at: &[f64]) -> [[f64; 2]; 2] {
    let Ok(at) = <[f64; 2]>::try_from(at) else { return [[f64::NAN; 2]; 2] };
    derivatives(p, q, at).1
}

/// Space's J at `at` as numbers; NaN where `at` isn't three values.
#[must_use]
fn jacobian3(rates: &[Compiled; 3], at: &[f64]) -> [[f64; 3]; 3] {
    let Ok(at) = <[f64; 3]>::try_from(at) else { return [[f64::NAN; 3]; 3] };
    values_and_jacobian(rates, at).1
}
