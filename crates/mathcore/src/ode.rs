//! ODE systems in prime notation (Step 5a, docs/design/odes.md, decision 1), read into an
//! `OdeSystem`: its state, its time and its rates, compiled for stepping (`numeric/ode.rs`).
//!
//! ```text
//! x' = y, y' = -x          state (x, y), in t         rates (y, −x)
//! y' = x - y               state (y), in x            a course's y′ = f(x, y)
//! y' = t*y                 state (y), in t
//! y'' = -y - 0.5*y'        state (y, y′), in t        rates (y′, −y − 0.5·y′)
//! ```
//!
//! The time is read from the text (R3e, decision 7): the variable on the right that is
//! neither a state variable nor a constant; with none, t; with two, an error naming them.
//! A named vector field `F(x, y) = (…)` is a system too (`system_of`): x′ = F₁, y′ = F₂.
//!
//! An equation of order k gives k state variables, the name and its derivatives below the
//! k-th (`y'` is a variable to the tokenizer). At most 3 in all: they're drawn on the axes.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::calculus::substitute_all;
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Expr, free_vars};
use crate::numeric::compile::compile;
use crate::numeric::ode::{Method, Rates};
use crate::numeric::random::Random;
use crate::numeric::wgsl::{wgsl_rates, wgsl_slope_rates};
use crate::plot::parametric::split_tuple;
use crate::vectors::field::VectorField;
use crate::work_out::{parse_naming_constants, parse_with};

/// The most state variables a system has.
pub const MAX_STATE: usize = 3;

/// A system s′ = f(t, s), read from prime notation.
#[derive(Debug, Clone, PartialEq)]
pub struct OdeSystem {
    /// As typed (a named field's name).
    pub text: String,
    state: Vec<String>,
    independent: String,
    /// One equation (of any order), drawn over (time, its state): `y' = x - y`'s solutions
    /// are graphs y(x), its field a course's slope field. A system's are in its state.
    one_equation: bool,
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

    /// The time, read from the text (R3e): `x` for `y' = x - y`, `t` for `y' = t*y` and for
    /// a system or an equation with no time on the right.
    #[must_use]
    pub fn independent(&self) -> &str {
        &self.independent
    }

    /// Whether it's one equation (of any order), drawn over (time, its state).
    #[must_use]
    pub fn is_one_equation(&self) -> bool {
        self.one_equation
    }

    /// Whether the rates use the time: then the field changes as time goes.
    #[must_use]
    pub fn uses_time(&self) -> bool {
        self.rates.iter().any(|rate| free_vars(rate).contains(&self.independent))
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
    named_rates(rates, defs, inputs)
}

/// `rates`, written with constants as names, and the constants they use with their values:
/// what's free beyond `inputs` (unknown names were refused already).
fn named_rates(mut rates: Vec<Expr>, defs: &Definitions, inputs: &[&str]) -> Result<NamedRates> {
    // a rate's constants are `f32`s on the GPU, so a complex one (in `abs(a)`) is written in
    let free: BTreeSet<String> = rates.iter().flat_map(free_vars).collect();
    let complex: BTreeMap<String, Expr> = free
        .into_iter()
        .filter(|name| defs.complex_value(name).is_some())
        .filter_map(|name| defs.constant(&name).map(|value| (name, value)))
        .collect();
    if !complex.is_empty() {
        rates = rates.iter().map(|r| substitute_all(r, &complex)).collect::<Result<_>>()?;
    }
    let names: BTreeSet<String> =
        rates.iter().flat_map(free_vars).filter(|v| !inputs.contains(&v.as_str())).collect();
    let mut constants = Vec::with_capacity(names.len());
    for name in names {
        let value = defs.value(&name).ok_or_else(|| MathError::new(format!("unknown variable {name}")))?;
        constants.push((name, value.to_f64()));
    }
    Ok(NamedRates { rates, constants })
}

/// Reads `x' = f, y' = g[, z' = h]`, inlining `defs`. The time is the variable on the right
/// that is neither a state variable nor a constant (R3e, decision 7): `y' = x - y` is in x,
/// `y' = t*y` in t; none, t; two, an error naming them.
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
    let mut state = Vec::new();
    for &(name, order, _) in &equations {
        if defs.order().iter().any(|d| *d == name.to_string()) {
            return Err(MathError::new(format!("{name} is defined, so it can't be a state variable")));
        }
        state.extend((0..order).map(|j| nth(name, j)));
    }
    let mut rates = Vec::new();
    for &(name, order, rhs) in &equations {
        rates.extend((1..order).map(|j| Expr::var(&nth(name, j))));
        rates.push(parse_with(rhs, defs)?);
    }
    let independent = time_of(&rates, &state)?;
    let inputs: Vec<&str> =
        std::iter::once(independent.as_str()).chain(state.iter().map(String::as_str)).collect();
    let compiled = rates.iter().map(|r| compile(r, &inputs)).collect::<Result<Vec<_>>>()?;
    // read with names where that works out; where it doesn't (a symbolic constant can grow
    // an `expand` past its limit), the values stay in the text, as before G4
    let named = naming_constants(&equations, defs, &inputs)
        .unwrap_or_else(|_| NamedRates { rates: rates.clone(), constants: Vec::new() });
    Ok(OdeSystem {
        text: text.to_string(),
        state,
        independent,
        one_equation: equations.len() == 1,
        rates,
        compiled: Rates::new(compiled),
        named,
    })
}

/// The time of a system with these `rates` (constants inlined) over `state`: the variable
/// on the right that isn't a state variable; t when there's none.
fn time_of(rates: &[Expr], state: &[String]) -> Result<String> {
    let others: BTreeSet<String> = rates.iter().flat_map(free_vars).filter(|v| !state.contains(v)).collect();
    if let Some(primed) = others.iter().find(|v| v.contains('\'')) {
        return Err(MathError::new(format!(
            "{primed} isn't a variable of this system ({}), and a derivative can't be its time",
            state.join(", ")
        )));
    }
    match others.len() {
        0 if state.iter().any(|s| s == "t") => Err(MathError::new(
            "t is the time when none is on the right, so t' can't be given: name the state otherwise",
        )),
        0 => Ok("t".to_string()),
        1 => Ok(others.into_iter().next().expect("one")),
        _ => {
            let names: Vec<String> = others.into_iter().collect();
            Err(MathError::new(format!(
                "{} are on the right, besides the state: one is the time, so define the other as a constant ({} = 1)",
                names.join(" and "),
                names[names.len() - 1]
            )))
        }
    }
}

/// The system `text` is: prime notation (`x' = y, y' = -x`), or a named vector field's
/// (R3e, decision 7: `F(x, y) = (…)` is x′ = F₁, y′ = F₂ in t), so a field takes `from`,
/// `slopes` and `particles` as a system does.
pub fn system_of(text: &str, defs: &Definitions) -> Result<OdeSystem> {
    let name = text.trim();
    let (Some((params, parts)), Some((_, named))) =
        (defs.vector(name), defs.vector_as(name, crate::definitions::set::Constants::Names))
    else {
        return parse_ode_with(text, defs);
    };
    let state: Vec<String> = params.to_vec();
    if state.len() > MAX_STATE {
        return Err(MathError::new(format!(
            "{name} has {} variables; a system at most {MAX_STATE}",
            state.len()
        )));
    }
    let rates: Vec<Expr> = parts.into_iter().cloned().collect();
    let independent = time_of(&rates, &state)?;
    let inputs: Vec<&str> =
        std::iter::once(independent.as_str()).chain(state.iter().map(String::as_str)).collect();
    let compiled = rates.iter().map(|r| compile(r, &inputs)).collect::<Result<Vec<_>>>()?;
    let named = named_rates(named.into_iter().cloned().collect(), defs, &inputs)
        .unwrap_or_else(|_| NamedRates { rates: rates.clone(), constants: Vec::new() });
    Ok(OdeSystem {
        text: name.to_string(),
        state,
        independent,
        one_equation: false,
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
/// Without `phase`: one first-order equation y′ = f(x, y) (its field is (1, f) over (time,
/// y), a course's slope field), or a system of two variables that doesn't use its time
/// (F = (f, g)). With it: a second-order equation y″ = f(y, y′) that doesn't use its time,
/// F = (y′, f). Refused, saying why: three variables, second order without `phase`, a
/// system or a phase plane that uses its time (their fields change as they go), and
/// `phase` on anything but second order.
pub fn plane_field(system: &OdeSystem, phase: bool) -> Result<PlaneField> {
    let n = system.dimension();
    let time = system.independent();
    let of = match (system.is_one_equation(), n, phase) {
        (true, 2, true) => {
            if system.uses_time() {
                return Err(MathError::new(format!(
                    "this equation uses {time}, so its phase field changes with {time}: draw its solutions with from ({time}0, y0, y0') phase"
                )));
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
            if system.uses_time() {
                return Err(MathError::new(format!(
                    "this system uses {time}, so its field changes with time: draw its solutions with from (a, b)"
                )));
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
/// second order without `phase` (a graph y(x) doesn't flow), a phase plane that uses its
/// time, `phase` on anything but second order, an equation of order 3, or rates the GPU
/// can't run (gamma, an integral, …).
pub fn particle_flow(system: &OdeSystem, phase: bool) -> Result<ParticleFlow> {
    let n = system.dimension();
    let time = system.independent();
    let of = match (system.is_one_equation(), n, phase) {
        (true, 2, true) => {
            if system.uses_time() {
                return Err(MathError::new(format!(
                    "this equation uses {time}, so its phase plane changes with {time}: particles can't flow in it"
                )));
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

mod solution;

pub use solution::{DEFAULT_RANGE, DEFAULT_STEP, Solution, parse_solution_with};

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
    crate::vectors::field::from_components(&system.text, axes.iter().map(|a| rate_of(a)).collect())
}
