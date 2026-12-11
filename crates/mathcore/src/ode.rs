//! ODE systems in prime notation (Step 5a, docs/design/odes.md, decision 1), read into an
//! `OdeSystem`: its state, its independent variable and its rates, compiled for stepping
//! (`numeric/ode.rs`).
//!
//! ```text
//! x' = y, y' = -x          state (x, y), in t         rates (y, −x)
//! y' = x - y               state (y), in x            a course's y′ = f(x, y)
//! y'' = -y - 0.5*y'        state (y, y′), in x        rates (y′, −y − 0.5·y′)
//! ```
//!
//! An equation of order k gives k state variables, the name and its derivatives below the
//! k-th (`y'` is a variable to the tokenizer). At most 3 in all: they're drawn on the axes.

use std::collections::BTreeSet;

use crate::defined::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::compile;
use crate::numeric::ode::{MAX_STEPS, Method, Rates};
use crate::numeric::random::Random;
use crate::numeric::wgsl::{wgsl_rates, wgsl_slope_rates};
use crate::parametric::{number_in, range_texts_in, split_tuple};
use crate::vector::VectorField;
use crate::work_out::{parse_naming_constants, parse_with};

/// The most state variables a system has.
pub const MAX_STATE: usize = 3;

/// A system s′ = f(t, s), read from prime notation.
#[derive(Debug, Clone, PartialEq)]
pub struct OdeSystem {
    /// As typed.
    pub text: String,
    state: Vec<String>,
    independent: String,
    rates: Vec<Expr>,
    compiled: Rates,
    /// The rates read again with each defined constant left as its name, for the GPU's text
    /// (G4, docs/design/gpu-compute.md).
    named: NamedRates,
}

impl OdeSystem {
    /// The state variables, in order: each equation's name and its lower derivatives.
    #[must_use]
    pub fn state(&self) -> &[String] {
        &self.state
    }

    /// `t` for a system, `x` for one equation in y.
    #[must_use]
    pub fn independent(&self) -> &str {
        &self.independent
    }

    /// The rate of each state variable, with definitions inlined.
    #[must_use]
    pub fn rates(&self) -> &[Expr] {
        &self.rates
    }

    #[must_use]
    pub fn dimension(&self) -> usize {
        self.state.len()
    }

    /// How many nodes one evaluation of every rate visits.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.compiled.cost()
    }

    /// The solution from `start` at `t0` to `t1` in `steps` steps (see `Rates::trajectory`).
    pub fn trajectory(
        &self,
        method: Method,
        t0: f64,
        start: &[f64],
        t1: f64,
        steps: usize,
    ) -> Result<Vec<(f64, Vec<f64>)>> {
        self.compiled.trajectory(method, t0, start, t1, steps)
    }

    /// One step of `dt` for many states at once (see `Rates::step_all`).
    pub fn step_all(&self, method: Method, t: f64, states: &mut [f64], dt: f64) {
        self.compiled.step_all(method, t, states, dt);
    }

    /// The rates as WGSL, for the GPU to step particles with (Step 5e, decision 6):
    /// `fn rates(t: f32, s: vec3<f32>) -> vec3<f32>` after its helpers, t the independent
    /// variable and s the state, padded with zeros (see `numeric/wgsl.rs`), constants' values
    /// written in (a `particles` line's flow reads them as inputs instead: `particle_flow`).
    /// Refused: a function the GPU doesn't have, an integral, or rates too long for a shader.
    pub fn wgsl_rates(&self) -> Result<String> {
        wgsl_rates(self.compiled.compiled(), 0)
    }
}

// ---- where particles start (Step 5e) ---------------------------------------------------

/// The most particles one flow has.
pub const MAX_PARTICLES: usize = 1_000_000;

/// How many times a normal cloud draws a point before settling for a uniform one.
const MAX_DRAWS: usize = 32;

/// The cloud a flow's particles start from, always inside a box (one range (lo, hi) per
/// coordinate): particles are only stepped inside the box (the user's, 2026-11-25), so a
/// start outside it would never move.
#[derive(Debug, Clone, PartialEq)]
pub enum Cloud {
    /// Normal about the origin with spread `sigma` (Python's Lorenz cloud: σ = 8), inside
    /// `within`: a point outside it is drawn again, up to `MAX_DRAWS` times, then placed
    /// uniformly in it instead (so a box far from the origin still fills).
    Normal { sigma: f64, within: Vec<(f64, f64)> },
    /// Uniform in the box: a typed system's, in its view.
    Uniform(Vec<(f64, f64)>),
}

impl Cloud {
    fn within(&self) -> &[(f64, f64)] {
        match self {
            Cloud::Normal { within, .. } | Cloud::Uniform(within) => within,
        }
    }
}

/// `count` points from `cloud`, the same for the same seed, laid out one after another (as
/// `step_all` takes states), each inside the cloud's box. Refused: more than
/// `MAX_PARTICLES`, a dimension outside 1 to `MAX_STATE`, a spread that isn't a finite
/// number ≥ 0, a range that isn't finite or runs backwards.
pub fn seed_points(seed: u64, count: usize, cloud: &Cloud) -> Result<Vec<f64>> {
    if count > MAX_PARTICLES {
        return Err(MathError::new(format!("at most {MAX_PARTICLES} particles")));
    }
    let within = cloud.within();
    let n = within.len();
    if !(1..=MAX_STATE).contains(&n) {
        return Err(MathError::new(format!("particles have 1 to {MAX_STATE} coordinates, not {n}")));
    }
    if let Some((lo, hi)) = within.iter().find(|(lo, hi)| !(lo.is_finite() && hi.is_finite() && lo <= hi)) {
        return Err(MathError::new(format!("a cloud's range runs from low to high, not {lo} to {hi}")));
    }
    let mut random = Random::new(seed);
    let uniform = |random: &mut Random| -> Vec<f64> {
        within.iter().map(|(lo, hi)| lo + (hi - lo) * random.uniform()).collect()
    };
    let inside = |p: &[f64]| p.iter().zip(within).all(|(v, (lo, hi))| lo <= v && v <= hi);
    let mut points = Vec::with_capacity(count * n);
    match cloud {
        Cloud::Normal { sigma, .. } => {
            if !(sigma.is_finite() && *sigma >= 0.0) {
                return Err(MathError::new(format!("a cloud's spread is a number ≥ 0, not {sigma}")));
            }
            for _ in 0..count {
                let drawn = (0..MAX_DRAWS)
                    .map(|_| (0..n).map(|_| sigma * random.normal()).collect::<Vec<f64>>())
                    .find(|p| inside(p));
                points.extend(drawn.unwrap_or_else(|| uniform(&mut random)));
            }
        }
        Cloud::Uniform(_) => {
            for _ in 0..count {
                points.extend(uniform(&mut random));
            }
        }
    }
    Ok(points)
}

/// Whether `text` is written as an ODE: its first equation's left side is a letter with
/// primes (`x' = …`, `y'' = …`). Checked before a line is read as a definition, which
/// `x' = y` would otherwise look like.
#[must_use]
pub fn is_ode(text: &str) -> bool {
    let first = text.split(',').next().unwrap_or("");
    first.split_once('=').is_some_and(|(lhs, _)| derivative_name(lhs.trim()).is_some())
}

/// `y''` → ("y", 2); `None` unless it's one letter and at least one prime.
fn derivative_name(lhs: &str) -> Option<(char, usize)> {
    let mut chars = lhs.chars();
    let letter = chars.next().filter(|c| c.is_alphabetic())?;
    let rest = chars.as_str();
    (!rest.is_empty() && rest.chars().all(|c| c == '\'')).then_some((letter, rest.len()))
}

/// The variable for the j-th derivative of `name` (`y`, `y'`, `y''`).
fn nth(name: char, j: usize) -> String {
    format!("{name}{}", "'".repeat(j))
}

/// A system's rates for the GPU's text (G4): each defined constant left as its name, so a
/// slider's drag changes numbers, not the text.
#[derive(Debug, Clone, PartialEq)]
struct NamedRates {
    /// The rates, constants as names.
    rates: Vec<Expr>,
    /// The constants they use and their values, in name order: inputs after the state.
    constants: Vec<(String, f64)>,
}

/// The rates of `equations` (each a name, its order and its right side) with every defined
/// constant left as its name. `inputs` are the system's own variables, never constants.
fn naming_constants(
    equations: &[(char, usize, &str)],
    defs: &Definitions,
    inputs: &[&str],
) -> Result<NamedRates> {
    let mut rates = Vec::new();
    for &(name, order, rhs) in equations {
        rates.extend((1..order).map(|j| Expr::var(&nth(name, j))));
        rates.push(parse_naming_constants(rhs, defs)?);
    }
    // what's free beyond the inputs is the constants (unknown names were refused already)
    let names: BTreeSet<String> =
        rates.iter().flat_map(free_vars).filter(|v| !inputs.contains(&v.as_str())).collect();
    let mut constants = Vec::with_capacity(names.len());
    for name in names {
        let value = defs.value(&name).ok_or_else(|| MathError::new(format!("unknown variable {name}")))?;
        constants.push((name, value.to_f64()));
    }
    Ok(NamedRates { rates, constants })
}

/// Reads `x' = f, y' = g[, z' = h]`, inlining `defs`.
pub fn parse_ode_with(text: &str, defs: &Definitions) -> Result<OdeSystem> {
    let text = text.trim();
    // the equations, split at the commas outside parentheses
    let tuple = format!("({text})");
    let (parts, _) = split_tuple(&tuple).ok_or_else(|| MathError::new("unbalanced parentheses"))?;
    let mut equations: Vec<(char, usize, &str)> = Vec::new();
    for part in parts {
        let usage = || MathError::new(format!("each equation is written x' = …, not '{}'", part.trim()));
        let (lhs, rhs) = part.split_once('=').ok_or_else(usage)?;
        if rhs.contains('=') {
            return Err(usage());
        }
        let (name, order) = derivative_name(lhs.trim()).ok_or_else(usage)?;
        if equations.iter().any(|&(n, ..)| n == name) {
            return Err(MathError::new(format!("{name}' is given twice")));
        }
        equations.push((name, order, rhs));
    }
    let size: usize = equations.iter().map(|&(_, order, _)| order).sum();
    if size > MAX_STATE {
        return Err(MathError::new(format!(
            "a system has at most {MAX_STATE} state variables (they're drawn on the axes); this has {size}"
        )));
    }
    let independent = match equations.as_slice() {
        [('y', ..)] => "x",
        [_] => {
            return Err(MathError::new(
                "one equation is written in y, as y' = f(x, y); a system has two or three",
            ));
        }
        _ => "t",
    };
    let mut state = Vec::new();
    for &(name, order, _) in &equations {
        if name.to_string() == independent {
            return Err(MathError::new(format!(
                "{independent} is the independent variable here, so {name}' can't be given"
            )));
        }
        if defs.order().iter().any(|d| *d == name.to_string()) {
            return Err(MathError::new(format!("{name} is defined, so it can't be a state variable")));
        }
        state.extend((0..order).map(|j| nth(name, j)));
    }
    let mut rates = Vec::new();
    for &(name, order, rhs) in &equations {
        rates.extend((1..order).map(|j| Expr::var(&nth(name, j))));
        let rate = parse_with(rhs, defs)?;
        let unknown: Vec<String> =
            free_vars(&rate).into_iter().filter(|v| v != independent && !state.contains(v)).collect();
        if !unknown.is_empty() {
            let known: Vec<&str> =
                std::iter::once(independent).chain(state.iter().map(String::as_str)).collect();
            return Err(MathError::new(format!(
                "unknown variable(s) {} in {}': this system uses {}",
                unknown.join(", "),
                nth(name, order),
                known.join(", ")
            )));
        }
        rates.push(rate);
    }
    let inputs: Vec<&str> = std::iter::once(independent).chain(state.iter().map(String::as_str)).collect();
    let compiled = rates.iter().map(|r| compile(r, &inputs)).collect::<Result<Vec<_>>>()?;
    // read with names where that works out; where it doesn't (a symbolic constant can grow
    // an `expand` past its limit), the values stay in the text, as before G4
    let named = naming_constants(&equations, defs, &inputs)
        .unwrap_or_else(|_| NamedRates { rates: rates.clone(), constants: Vec::new() });
    Ok(OdeSystem {
        text: text.to_string(),
        state,
        independent: independent.to_string(),
        rates,
        compiled: Rates::new(compiled),
        named,
    })
}

// ---- fields in the plane: `arrows` and `slopes` lines (Step 5c) ----------------------

/// A system's field on the xy plane, F(x, y) (Step 5c, docs/design/odes.md): what `arrows`
/// and `slopes` draw. Only systems whose field is one picture in the plane have one (see
/// `plane_field`), so a `PlaneField` is always drawable.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneField {
    system: OdeSystem,
    of: FieldOf,
}

/// Which field in the plane: what (x, y) on screen stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldOf {
    /// One first-order equation: (x, y), F = (1, f).
    Slopes,
    /// A system of two variables: its state, F = (f, g).
    System,
    /// A second-order equation's phase plane (5d): (y, y′), F = (y′, y″).
    Phase,
}

impl PlaneField {
    #[must_use]
    pub fn system(&self) -> &OdeSystem {
        &self.system
    }

    /// Whether it's a second-order equation's phase plane, (y, y′) on the axes.
    #[must_use]
    pub fn is_phase(&self) -> bool {
        self.of == FieldOf::Phase
    }

    /// F at the point (u, v) on screen: (1, f(u, v)) for one equation y′ = f; the rates
    /// at the state (u, v) for a system (at t = 0, which it doesn't use) and for a phase
    /// plane (y′ and y″ at y = u, y′ = v; x isn't used). Not finite where the rates aren't
    /// defined.
    #[must_use]
    pub fn at(&self, u: f64, v: f64) -> (f64, f64) {
        let mut args = [0.0; 3];
        match self.of {
            FieldOf::Slopes => {
                let mut slope = [0.0];
                self.system.compiled.eval(u, &[v], &mut args[..2], &mut slope);
                (1.0, slope[0])
            }
            FieldOf::System | FieldOf::Phase => {
                let mut rates = [0.0; 2];
                self.system.compiled.eval(0.0, &[u, v], &mut args, &mut rates);
                (rates[0], rates[1])
            }
        }
    }

    /// How many nodes one evaluation of F visits.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.system.cost()
    }
}

/// The field of `system` in the plane, or in its phase plane when `phase` (5d).
///
/// Without `phase`: one first-order equation y′ = f(x, y) (its field is (1, f), a course's
/// slope field), or a system of two variables that doesn't use t (F = (f, g)). With it: a
/// second-order equation y″ = f(y, y′) that doesn't use x, F = (y′, f). Refused, saying
/// why: three variables, second order without `phase`, a system that uses t or a phase
/// plane that uses x (their fields change as they go), and `phase` on anything but second
/// order.
pub fn plane_field(system: &OdeSystem, phase: bool) -> Result<PlaneField> {
    let n = system.dimension();
    let one_equation = system.independent() == "x";
    let uses = |var: &str| system.rates.iter().any(|rate| free_vars(rate).contains(var));
    let of = match (one_equation, n, phase) {
        (true, 2, true) => {
            if uses("x") {
                return Err(MathError::new(
                    "this equation uses x, so its phase field changes with x: draw its solutions with from (x0, y0, y0') phase",
                ));
            }
            FieldOf::Phase
        }
        (_, _, true) => return Err(MathError::new(PHASE_USAGE)),
        (true, 1, false) => FieldOf::Slopes,
        (true, 2, false) => {
            return Err(MathError::new(
                "a second-order equation's field is in its phase plane, (y, y') on the axes: arrows phase, slopes phase",
            ));
        }
        (true, _, false) => {
            return Err(MathError::new(format!(
                "an equation of order {n} has no field in the plane: draw its solutions with from"
            )));
        }
        (false, 2, false) => {
            if uses("t") {
                return Err(MathError::new(
                    "this system uses t, so its field changes with time: draw its solutions with from (a, b)",
                ));
            }
            FieldOf::System
        }
        (false, _, false) => {
            return Err(MathError::new(format!(
                "arrows draw a system of 2 or 3 variables, slopes one of 2; this has {n}"
            )));
        }
    };
    Ok(PlaneField { system: system.clone(), of })
}

// ---- flows of particles: `particles` lines (Step 5e3) ----------------------------------

/// What a `particles` line moves (Step 5e3, docs/design/odes.md, decision 7): a system's
/// particles, and the WGSL the GPU steps them by (written once, when the line is read, so
/// a function the GPU doesn't have is an error on the line).
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleFlow {
    system: OdeSystem,
    of: FlowOf,
    wgsl: String,
    /// The values of the constants the text reads as `rc_constants[i]` (G4).
    constants: Vec<f64>,
}

/// What a particle is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowOf {
    /// A system's state, 2 or 3 numbers, stepped in t (which every particle shares, so a
    /// system may use t).
    System,
    /// One equation y′ = f(x, y): (x, y), moving by (1, f), so each particle has its own x.
    Slopes,
    /// A second-order equation's phase plane (5d): (y, y′).
    Phase,
}

impl ParticleFlow {
    #[must_use]
    pub fn system(&self) -> &OdeSystem {
        &self.system
    }

    /// How many coordinates a particle has: 2 in the plane, 3 for a system of three.
    #[must_use]
    pub fn dimension(&self) -> usize {
        match self.of {
            FlowOf::Slopes | FlowOf::Phase => 2,
            FlowOf::System => self.system.dimension(),
        }
    }

    #[must_use]
    pub fn is_phase(&self) -> bool {
        self.of == FlowOf::Phase
    }

    /// `fn rates(t: f32, s: vec3<f32>) -> vec3<f32>` and its helpers (`numeric/wgsl.rs`):
    /// s a particle, padded with zeros. Each defined constant the rates use is read as
    /// `rc_constants[i]`, so the text is the same whatever the sliders say (G4).
    #[must_use]
    pub fn wgsl_rates(&self) -> String {
        self.wgsl.clone()
    }

    /// The values `rc_constants` holds, in order: what the GPU writes to its buffer each
    /// time they change. At most `MAX_DEFINITIONS`.
    #[must_use]
    pub fn constants(&self) -> &[f64] {
        &self.constants
    }

    /// How many nodes one evaluation of the rates visits.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.system.cost()
    }
}

/// The flow of `system`'s particles, in its phase plane when `phase`. Refused, saying why:
/// second order without `phase` (a graph y(x) doesn't flow), a phase plane that uses x,
/// `phase` on anything but second order, an equation of order 3, or rates the GPU can't
/// run (gamma, an integral, …).
pub fn particle_flow(system: &OdeSystem, phase: bool) -> Result<ParticleFlow> {
    let n = system.dimension();
    let one_equation = system.independent() == "x";
    let of = match (one_equation, n, phase) {
        (true, 2, true) => {
            if system.rates.iter().any(|rate| free_vars(rate).contains("x")) {
                return Err(MathError::new(
                    "this equation uses x, so its phase plane changes with x: particles can't flow in it",
                ));
            }
            FlowOf::Phase
        }
        (_, _, true) => return Err(MathError::new(PHASE_USAGE)),
        (true, 1, false) => FlowOf::Slopes,
        (true, 2, false) => {
            return Err(MathError::new(
                "a second-order equation's particles flow in its phase plane, (y, y') on the axes: particles phase",
            ));
        }
        (true, _, false) => {
            return Err(MathError::new(format!(
                "an equation of order {n} has no flow to draw: draw its solutions with from"
            )));
        }
        (false, _, false) => FlowOf::System,
    };
    // the inputs are the system's, then its constants (G4)
    let inputs: Vec<&str> = std::iter::once(system.independent())
        .chain(system.state.iter().map(String::as_str))
        .chain(system.named.constants.iter().map(|(name, _)| name.as_str()))
        .collect();
    let rates = system.named.rates.iter().map(|r| compile(r, &inputs)).collect::<Result<Vec<_>>>()?;
    let count = system.named.constants.len();
    let wgsl = match of {
        FlowOf::Slopes => wgsl_slope_rates(&rates, count)?,
        FlowOf::System | FlowOf::Phase => wgsl_rates(&rates, count)?,
    };
    let constants = system.named.constants.iter().map(|&(_, value)| value).collect();
    Ok(ParticleFlow { system: system.clone(), of, wgsl, constants })
}

/// What `phase` is for, when it's used on something else.
const PHASE_USAGE: &str = "phase draws a second-order equation y'' = … in its (y, y') plane";

// ---- solutions: `from` lines (Step 5b) ----------------------------------------------

/// The step size h when none is given.
pub const DEFAULT_STEP: f64 = 0.01;
/// A system's t range when none is given.
pub const DEFAULT_RANGE: (f64, f64) = (0.0, 10.0);
/// The most steps one equation takes each way across the view, without a range of its own:
/// zoomed far out, the curve stops there (at h = 0.01, 200 units from its start).
pub const VIEW_STEPS: usize = 20_000;

/// One solution of a system, from an indented line `from (…) [for t from a to b]
/// [method euler|rk2|rk4] [step h] [phase]` (docs/design/odes.md, the drawing styles):
///
/// - a **system** (in t) starts at the point, its state at t = a, and goes to t = b
///   (0 to 10 unless given; b < a goes backwards);
/// - **one equation** (in x) starts at (x0, y0[, y0′]) and goes both ways from x0 to the
///   ends of its range: the view's x range unless `for x from a to b` is given.
/// - with **`phase`** (a second-order equation, 5d), the same solution is drawn as (y, y')
///   in its phase plane, x from x0 to x0 + 10 unless `for x from a to b` is given (the
///   view's x range means nothing there: the screen's x axis is y).
///
/// h is the step size (0.01 unless given), the h of "Euler with h = 0.1": the same however
/// the view moves. Each stretch takes ⌈length/h⌉ equal steps, so it ends exactly at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// The `from` line's text after `from`.
    pub text: String,
    system: OdeSystem,
    /// The independent variable's value at the start.
    at: f64,
    start: Vec<f64>,
    range: Option<(f64, f64)>,
    method: Method,
    step: f64,
    /// Drawn in the phase plane, (y, y'): only for a second-order equation.
    phase: bool,
}

impl Solution {
    #[must_use]
    pub fn system(&self) -> &OdeSystem {
        &self.system
    }

    #[must_use]
    pub fn method(&self) -> Method {
        self.method
    }

    /// The step size h.
    #[must_use]
    pub fn step(&self) -> f64 {
        self.step
    }

    /// Whether it's drawn in the phase plane (5d), as (y, y').
    #[must_use]
    pub fn is_phase(&self) -> bool {
        self.phase
    }

    /// Whether its range is the view's: one equation with no `for x from …`.
    #[must_use]
    pub fn follows_the_view(&self) -> bool {
        self.range.is_none() && self.system.independent() == "x"
    }

    /// How many steps drawing it takes at most, for a cost check: the most a view-wide
    /// stretch can take is `VIEW_STEPS` each way.
    #[must_use]
    pub fn max_steps(&self) -> usize {
        match self.range {
            Some((a, b)) => steps_for(self.at, a, self.step) + steps_for(self.at, b, self.step),
            None if self.follows_the_view() => 2 * VIEW_STEPS,
            None => unreachable!("a system always has a range"),
        }
    }

    /// The points of the curve, ending early where the solution blows up. A system's state
    /// is the point ((x, y) at z = 0 for two variables); one equation's is (x, y(x), 0), or
    /// (y, y', 0) in the phase plane.
    /// `view` is the x range shown, for one equation without a range of its own.
    #[must_use]
    pub fn points(&self, view: (f64, f64)) -> Vec<[f64; 3]> {
        let as_point = |(t, s): &(f64, Vec<f64>)| -> [f64; 3] {
            if self.phase {
                [s[0], s[1], 0.0]
            } else if self.system.independent() == "x" {
                [*t, s[0], 0.0]
            } else {
                [s[0], s[1], s.get(2).copied().unwrap_or(0.0)]
            }
        };
        let stretch = |to: f64| -> Vec<(f64, Vec<f64>)> {
            let steps = steps_for(self.at, to, self.step).min(if self.follows_the_view() {
                VIEW_STEPS
            } else {
                MAX_STEPS
            });
            if steps == 0 {
                return vec![(self.at, self.start.clone())];
            }
            // checked when read: the start fits, the steps are within the limits
            self.system.trajectory(self.method, self.at, &self.start, to, steps).unwrap_or_default()
        };
        if self.system.independent() == "x" {
            let (lo, hi) = self.range.unwrap_or(view);
            let mut back: Vec<[f64; 3]> = stretch(lo.min(self.at)).iter().map(as_point).collect();
            back.reverse();
            let ahead = stretch(hi.max(self.at));
            back.extend(ahead.iter().skip(1).map(as_point));
            back
        } else {
            let (_, b) = self.range.expect("a system always has a range");
            stretch(b).iter().map(as_point).collect()
        }
    }
}

/// ⌈|to − from|/h⌉: the steps from one end to the other (0 when they're the same).
fn steps_for(from: f64, to: f64, h: f64) -> usize {
    let n = ((to - from).abs() / h).ceil();
    if n >= MAX_STEPS as f64 { MAX_STEPS + 1 } else { n as usize }
}

/// Reads a `from` line's text after `from`, for `system`, inlining `defs`.
pub fn parse_solution_with(system: &OdeSystem, text: &str, defs: &Definitions) -> Result<Solution> {
    let text = text.trim();
    let one_equation = system.independent() == "x";
    let shape = if one_equation {
        let derivatives: Vec<String> = system.state().iter().skip(1).map(|s| format!("{s}0")).collect();
        let tail = derivatives.iter().map(|d| format!(", {d}")).collect::<String>();
        format!("(x0, y0{tail})")
    } else {
        let names: Vec<String> = system.state().iter().map(|s| format!("{s}0")).collect();
        format!("({})", names.join(", "))
    };
    let usage = || MathError::new(format!("a solution starts at a point: from {shape}"));
    let (parts, rest) = split_tuple(text).ok_or_else(usage)?;
    let wanted = system.dimension() + usize::from(one_equation);
    if parts.len() != wanted {
        return Err(MathError::new(format!("this starting point has {wanted} numbers: from {shape}")));
    }
    let numbers =
        parts.iter().map(|p| number_in(p, defs, "a starting point")).collect::<Result<Vec<f64>>>()?;

    // the options, in any order: method m, step h, phase; what's left is the range
    let (mut method, mut step, mut phase, mut range_words) = (Method::Rk4, DEFAULT_STEP, false, Vec::new());
    let mut words = rest.split_whitespace();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("method") {
            let name = words.next().unwrap_or("");
            method = Method::from_name(name).ok_or_else(|| {
                let all: Vec<&str> = Method::ALL.iter().map(|m| m.name()).collect();
                MathError::new(format!("the methods are {}, not '{name}'", all.join(", ")))
            })?;
        } else if word.eq_ignore_ascii_case("step") {
            step = number_in(words.next().unwrap_or(""), defs, "the step")?;
            if step <= 0.0 {
                return Err(MathError::new("the step has to be more than 0"));
            }
        } else if word.eq_ignore_ascii_case("phase") {
            if phase {
                return Err(MathError::new("phase is written once"));
            }
            phase = true;
        } else {
            range_words.push(word);
        }
    }
    if phase && !(one_equation && system.dimension() == 2) {
        return Err(MathError::new(PHASE_USAGE));
    }
    let var = system.independent();
    let whose = if one_equation { "One equation's" } else { "A system's" };
    let range = match range_texts_in(&range_words.join(" "), var, whose)? {
        Some((lo, hi)) => {
            let what = format!("{var}'s range");
            Some((number_in(&lo, defs, &what)?, number_in(&hi, defs, &what)?))
        }
        // the phase plane's x axis is y, so x's range can't be the view's
        None if phase => Some((numbers[0], numbers[0] + (DEFAULT_RANGE.1 - DEFAULT_RANGE.0))),
        None if one_equation => None,
        None => Some(DEFAULT_RANGE),
    };
    let (at, start) = if one_equation {
        (numbers[0], numbers[1..].to_vec())
    } else {
        (range.expect("a system has a range").0, numbers)
    };
    // a range of its own is checked here; the view's is capped at MAX_STEPS when drawn
    if let Some((a, b)) = range
        && (steps_for(at, a, step) > MAX_STEPS || steps_for(at, b, step) > MAX_STEPS)
    {
        return Err(MathError::new(format!(
            "that's more than {MAX_STEPS} steps: a larger step, or a shorter range"
        )));
    }
    Ok(Solution { text: text.to_string(), system: system.clone(), at, start, range, method, step, phase })
}

/// A system of three equations in x, y, z, with no time on the right, as the field it is
/// (ℝ³ → ℝ³, R3c): drawn by arrows like `F(x, y, z) = (…)`. The rates in the axes' order,
/// whatever order the equations were written in.
///
/// # Errors
/// Not three equations of x, y, z, or one uses the time.
pub fn system_field(system: &OdeSystem) -> Result<VectorField> {
    let axes = ["x", "y", "z"];
    let mut state: Vec<&str> = system.state().iter().map(String::as_str).collect();
    state.sort_unstable();
    if state != axes {
        return Err(MathError::new(format!(
            "arrows draw a system in x, y (or x, y, z): this one's variables are {}",
            system.state().join(", ")
        )));
    }
    let time = system.independent();
    if system.rates().iter().any(|r| free_vars(r).contains(time)) {
        return Err(MathError::new(format!(
            "this system uses {time}, so its field changes with time: draw its solutions with from (a, b, c)"
        )));
    }
    let rate_of = |axis: &str| {
        let at = system.state().iter().position(|s| s == axis).expect("the state is x, y, z: checked above");
        system.rates()[at].clone()
    };
    crate::vector::from_components(&system.text, axes.iter().map(|a| rate_of(a)).collect())
}
