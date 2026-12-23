//! Equilibria of a system in the plane or in space (docs/design/equilibria.md): where
//! F = 0, each classified from the eigenvalues of the Jacobian J there.
//!
//! ```text
//! Equilibria::new(&system)      a system of two or three variables that doesn't use its time
//!                               (or one equation of the second or third order, in (y, y′, …))
//! .exact()                      every equilibrium, exactly, over the whole plane
//!                               (`cas/stationary.rs`); can't tell when no exact method
//!                               answers, and in space (so far)
//! .find(ranges)                 the numeric search in a box, one range per variable
//!                               (`numeric/find_critical.rs`: Newton on F, whose Jacobian is J):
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
//! tr < 0. The eigenvalues listed are `eigen`'s.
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
use crate::matrix::eigen::{Eigen, eigen, eigenvalues3, eigenvectors3};
use crate::matrix::value::Matrix;
use crate::numeric::compile::{Compiled, DUAL_COST, compile};
use crate::numeric::find_critical::{
    SEEDS_PER_SIDE, SEEDS_PER_SIDE_3, derivatives, derivatives3, find_stationary, find_zeros3,
};
use crate::numeric::ode::Method;
use crate::ode::OdeSystem;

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

/// Stable (trajectories near it go in) or unstable (they leave).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stability {
    Stable,
    Unstable,
}

/// The dimension of a saddle's unstable manifold in space: how many of J's eigenvalues have
/// a positive real part (the other 3 − that many are stable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnstableDimension {
    One,
    Two,
}

/// What J's eigenvalues say about an equilibrium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquilibriumKind {
    /// In the plane: real eigenvalues of opposite signs.
    Saddle,
    /// Real eigenvalues of one sign (a repeated one too).
    Node(Stability),
    /// In the plane: complex eigenvalues, their real part not 0.
    Spiral(Stability),
    /// In space: a complex pair, and all three real parts of one sign.
    FocusNode(Stability),
    /// In space: real eigenvalues of both signs.
    SpaceSaddle(UnstableDimension),
    /// In space: a complex pair and a real eigenvalue of the other sign than its real part.
    SaddleFocus(UnstableDimension),
    /// In the plane: purely imaginary eigenvalues, a center of the linearization, which
    /// doesn't decide what the system does (decision 4).
    LinearCenter,
    /// In space: two eigenvalues purely imaginary; the linearization doesn't decide either.
    ImaginaryPair,
    /// An eigenvalue 0: the linearization doesn't decide either.
    Degenerate,
}

impl EquilibriumKind {
    /// The label beside its dot and in its list: `saddle`, `stable spiral`, `saddle-focus
    /// (2-D unstable)`, `linear center: can't tell`.
    #[must_use]
    pub fn label(self) -> &'static str {
        use UnstableDimension::{One, Two};
        match self {
            EquilibriumKind::Saddle => "saddle",
            EquilibriumKind::Node(Stability::Stable) => "stable node",
            EquilibriumKind::Node(Stability::Unstable) => "unstable node",
            EquilibriumKind::Spiral(Stability::Stable) => "stable spiral",
            EquilibriumKind::Spiral(Stability::Unstable) => "unstable spiral",
            EquilibriumKind::FocusNode(Stability::Stable) => "stable focus-node",
            EquilibriumKind::FocusNode(Stability::Unstable) => "unstable focus-node",
            EquilibriumKind::SpaceSaddle(One) => "saddle (1-D unstable)",
            EquilibriumKind::SpaceSaddle(Two) => "saddle (2-D unstable)",
            EquilibriumKind::SaddleFocus(One) => "saddle-focus (1-D unstable)",
            EquilibriumKind::SaddleFocus(Two) => "saddle-focus (2-D unstable)",
            EquilibriumKind::LinearCenter => "linear center: can't tell",
            EquilibriumKind::ImaginaryPair => "imaginary pair: can't tell",
            EquilibriumKind::Degenerate => "degenerate: can't tell",
        }
    }

    /// Why it can't be told, for those that can't (said with the label in a list).
    #[must_use]
    pub fn reason(self) -> Option<&'static str> {
        match self {
            EquilibriumKind::LinearCenter => Some(
                "the eigenvalues are purely imaginary, so the linearization doesn't decide: the nonlinear terms make it a center or a spiral",
            ),
            EquilibriumKind::ImaginaryPair => Some(
                "two eigenvalues are purely imaginary, so the linearization doesn't decide what the system does",
            ),
            EquilibriumKind::Degenerate => Some("an eigenvalue is 0, so the linearization doesn't decide"),
            EquilibriumKind::Saddle
            | EquilibriumKind::Node(_)
            | EquilibriumKind::Spiral(_)
            | EquilibriumKind::FocusNode(_)
            | EquilibriumKind::SpaceSaddle(_)
            | EquilibriumKind::SaddleFocus(_) => None,
        }
    }

    /// Whether it has a one-dimensional manifold apart from the rest, which
    /// `separatrices` traces.
    #[must_use]
    pub fn has_separatrices(self) -> bool {
        match self {
            EquilibriumKind::Saddle | EquilibriumKind::SpaceSaddle(_) | EquilibriumKind::SaddleFocus(_) => {
                true
            }
            EquilibriumKind::Node(_)
            | EquilibriumKind::Spiral(_)
            | EquilibriumKind::FocusNode(_)
            | EquilibriumKind::LinearCenter
            | EquilibriumKind::ImaginaryPair
            | EquilibriumKind::Degenerate => false,
        }
    }

    /// In the plane, from the signs of det J, tr J and tr² − 4 det.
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

    /// In space, for a hyperbolic point: from how many real parts are positive (more than
    /// three is three) and whether there is a complex pair.
    #[must_use]
    fn in_space(positive: usize, pair: bool) -> EquilibriumKind {
        use UnstableDimension::{One, Two};
        let node = |s| if pair { EquilibriumKind::FocusNode(s) } else { EquilibriumKind::Node(s) };
        let saddle = |d| if pair { EquilibriumKind::SaddleFocus(d) } else { EquilibriumKind::SpaceSaddle(d) };
        match positive {
            0 => node(Stability::Stable),
            1 => saddle(One),
            2 => saddle(Two),
            3.. => node(Stability::Unstable),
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
}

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
        let rates = self.system.rates();
        let ([a, b], [p, q]) = (self.names.as_slice(), rates) else {
            return Err(
                CantTell::outside_scope("equilibria of three variables aren't solved exactly yet").into()
            );
        };
        let names = [a.as_str(), b.as_str()];
        let stationary = solve_stationary(p, q, names)?;
        let conditions = conditions_of(&[p, q])?;
        let indices = crate::cas::stationary::index_names(names);
        let jacobian = self.jacobian()?;
        let mut points = Vec::new();
        for at in stationary.points {
            if !defined_at(&conditions, names, &at, &indices)? {
                continue;
            }
            let found = indices_of(&at);
            let outcomes = outcomes_at(names, &at, &found, |here| classify_exact(&jacobian, here))?;
            let point = ExactEquilibrium { at: at.to_vec(), indices: found.clone(), outcomes };
            points.push((point, at, found));
        }
        let points = ordered(points)?;
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(CantTell::too_costly("too many equilibria to list").into());
        }
        Ok(ExactEquilibria { points, methods: stationary.methods })
    }

    /// The points of `found` (from `exact`) inside `ranges` (one per variable), in floating
    /// point, each classified exactly at its own indices; `true` when the list was cut at
    /// `MAX_WINDOW_POINTS`.
    pub fn exact_in_window(
        &self,
        found: &ExactEquilibria,
        ranges: &[(f64, f64)],
    ) -> Result<(Vec<FoundEquilibrium>, bool)> {
        let ([a, b], &[x, y]) = (self.names.as_slice(), ranges) else {
            // `exact` answers in the plane only, so there's nothing to show in space
            return Ok((Vec::new(), false));
        };
        let names = [a.as_str(), b.as_str()];
        let jacobian = self.jacobian()?;
        let mut drawn = Vec::new();
        let mut cut = false;
        for point in &found.points {
            let Ok(at) = <&[Expr; 2]>::try_from(point.at.as_slice()) else { continue };
            let (shown, more) = in_window(at, &point.indices, x, y)?;
            cut |= more;
            for s in shown {
                let here = place(names, at, &s.assignment)?;
                let kind = if point.indices.is_empty() && point.outcomes.len() == 1 {
                    point.outcomes[0].kind
                } else {
                    classify_exact(&jacobian, &here)?.kind
                };
                drawn.push(FoundEquilibrium { at: s.at.to_vec(), kind });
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
                let seeds = (SEEDS_PER_SIDE_3 * SEEDS_PER_SIDE_3 * SEEDS_PER_SIDE_3) as f64;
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

    /// The equilibria found in `ranges` (one per state variable) by the numeric search:
    /// approximate, and only what was found. An error if a range isn't a finite interval.
    pub fn find(&self, ranges: &[(f64, f64)]) -> Result<FoundEquilibria> {
        let bad = || MathError::new("equilibria need finite ranges, each with its lower end below its upper");
        match &self.compiled {
            Rates::Plane([p, q]) => {
                let &[x, y] = ranges else { return Err(bad()) };
                let scan = find_stationary(p, q, x, y).ok_or_else(bad)?;
                let points = scan
                    .points
                    .iter()
                    .map(|at| FoundEquilibrium {
                        at: at.to_vec(),
                        kind: self.classify_numeric(at, scan.hessian_scale),
                    })
                    .collect();
                Ok(FoundEquilibria { points, truncated: scan.truncated })
            }
            Rates::Space(rates) => {
                let &[x, y, z] = ranges else { return Err(bad()) };
                let scan = find_zeros3(rates, [x, y, z]).ok_or_else(bad)?;
                let points = scan
                    .points
                    .iter()
                    .map(|at| FoundEquilibrium {
                        at: at.to_vec(),
                        kind: self.classify_numeric(at, scan.jacobian_scale),
                    })
                    .collect();
                Ok(FoundEquilibria { points, truncated: scan.truncated })
            }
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
    derivatives3(rates, at).1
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
