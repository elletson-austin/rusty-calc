//! A system's solutions: `from` lines (Step 5b), with R3e's range (decision 7: never the
//! camera's). Moved out of ode.rs, which reached its length cap.

use super::{OdeSystem, PHASE_USAGE};
use crate::definitions::set::Definitions;
use crate::lang::error::{MathError, Result};
use crate::numeric::ode::{MAX_STEPS, Method};
use crate::plot::parametric::{number_in, range_texts_in, split_tuple};

/// The step size h when none is given.
pub const DEFAULT_STEP: f64 = 0.01;
/// A solution's time range when none is given: t from 0 to 10 for a system; from its start
/// to 10 later for one equation (R3e, decision 7: never from the camera).
pub const DEFAULT_RANGE: (f64, f64) = (0.0, 10.0);

/// One solution of a system, from an indented line `from (…) [for t from a to b]
/// [method euler|rk2|rk4] [step h] [phase]` (docs/design/odes.md, the drawing styles), its
/// time and range as R3e reads them (decision 7):
///
/// - a **system** starts at the point, its state at t = a, and goes to t = b (0 to 10
///   unless given; b < a goes backwards);
/// - **one equation** starts at (x0, y0[, y0′]), x its time, and goes both ways from x0 to
///   the ends of its range: x0 to x0 + 10, forward, unless `for x from a to b` is given;
/// - with **`phase`** (a second-order equation, 5d), the same solution is drawn as (y, y')
///   in its phase plane.
///
/// h is the step size (0.01 unless given), the h of "Euler with h = 0.1": the same however
/// the view moves. Each stretch takes ⌈length/h⌉ equal steps, so it ends exactly at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// The `from` line's text after `from`.
    pub text: String,
    system: OdeSystem,
    /// The time at the start.
    at: f64,
    start: Vec<f64>,
    /// The time's range: (a, b) for a system, which starts at a; one equation's goes both
    /// ways from `at`.
    range: (f64, f64),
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

    /// The time's range.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        self.range
    }

    /// How many steps drawing it takes, for a cost check.
    #[must_use]
    pub fn max_steps(&self) -> usize {
        let (a, b) = self.range;
        steps_for(self.at, a, self.step) + steps_for(self.at, b, self.step)
    }

    /// The points of the curve, ending early where the solution blows up. A system's state
    /// is the point ((x, y) at z = 0 for two variables); one equation's is (time, y, 0), or
    /// (y, y', 0) in the phase plane.
    #[must_use]
    pub fn points(&self) -> Vec<[f64; 3]> {
        let as_point = |(t, s): &(f64, Vec<f64>)| -> [f64; 3] {
            if self.phase {
                [s[0], s[1], 0.0]
            } else if self.system.is_one_equation() {
                [*t, s[0], 0.0]
            } else {
                [s[0], s[1], s.get(2).copied().unwrap_or(0.0)]
            }
        };
        let stretch = |to: f64| -> Vec<(f64, Vec<f64>)> {
            let steps = steps_for(self.at, to, self.step).min(MAX_STEPS);
            if steps == 0 {
                return vec![(self.at, self.start.clone())];
            }
            // checked when read: the start fits, the steps are within the limits
            self.system.trajectory(self.method, self.at, &self.start, to, steps).unwrap_or_default()
        };
        let (lo, hi) = self.range;
        if self.system.is_one_equation() {
            let mut back: Vec<[f64; 3]> = stretch(lo.min(self.at)).iter().map(as_point).collect();
            back.reverse();
            let ahead = stretch(hi.max(self.at));
            back.extend(ahead.iter().skip(1).map(as_point));
            back
        } else {
            stretch(hi).iter().map(as_point).collect()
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
    let one_equation = system.is_one_equation();
    let var = system.independent();
    let names: Vec<String> = system.state().iter().map(|s| format!("{s}0")).collect();
    let shape = if one_equation {
        format!("({var}0, {})", names.join(", "))
    } else {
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
    let whose = if one_equation { "One equation's" } else { "A system's" };
    let range = match range_texts_in(&range_words.join(" "), var, whose)? {
        Some((lo, hi)) => {
            let what = format!("{var}'s range");
            (number_in(&lo, defs, &what)?, number_in(&hi, defs, &what)?)
        }
        // one equation from its own start, forward (its start has its time)
        None if one_equation => (numbers[0], numbers[0] + (DEFAULT_RANGE.1 - DEFAULT_RANGE.0)),
        None => DEFAULT_RANGE,
    };
    let (at, start) = if one_equation { (numbers[0], numbers[1..].to_vec()) } else { (range.0, numbers) };
    let (a, b) = range;
    if steps_for(at, a, step) > MAX_STEPS || steps_for(at, b, step) > MAX_STEPS {
        return Err(MathError::new(format!(
            "that's more than {MAX_STEPS} steps: a larger step, or a shorter range"
        )));
    }
    Ok(Solution { text: text.to_string(), system: system.clone(), at, start, range, method, step, phase })
}
