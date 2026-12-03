//! Stepping ODEs (Step 5a, docs/design/odes.md): fixed-step Euler, RK2 and RK4 on the rates
//! of a system, for one state or many at once (the particles of decision 2).
//!
//! ```text
//! state s at t, rates f(t, s):
//!   Euler   s + dt·f(t, s)                                   error ~ dt
//!   RK2     Heun's "improved Euler": the average of the slopes at both ends   ~ dt²
//!   RK4     the classical four stages, weights 1, 2, 2, 1                    ~ dt⁴
//! ```
//!
//! Pure: the states go in and come out; nothing else changes.

use crate::lang::error::{MathError, Result};
use crate::numeric::compile::{Compiled, MAX_COST};

/// How a solution is stepped (decision 3: RK4 by default, the others to compare).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Euler,
    /// Heun's method ("improved Euler"), second order.
    Rk2,
    Rk4,
}

impl Method {
    pub const ALL: [Method; 3] = [Method::Euler, Method::Rk2, Method::Rk4];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Method::Euler => "euler",
            Method::Rk2 => "rk2",
            Method::Rk4 => "rk4",
        }
    }

    /// Any case: `euler`, `RK2`, `rk4`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Method> {
        Method::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(name))
    }

    /// How many times one step evaluates the rates.
    #[must_use]
    pub fn stages(self) -> usize {
        match self {
            Method::Euler => 1,
            Method::Rk2 => 2,
            Method::Rk4 => 4,
        }
    }
}

/// The most steps one trajectory takes.
pub const MAX_STEPS: usize = 100_000;

/// The right sides of a system s′ = f(t, s): one compiled rate per state variable, each a
/// function of (t, s₁, …, sₙ) in that order.
#[derive(Debug, Clone, PartialEq)]
pub struct Rates {
    rates: Vec<Compiled>,
}

impl Rates {
    /// `rates[i]` is sᵢ′, compiled with inputs (t, s₁, …, sₙ), n = `rates.len()` ≥ 1.
    pub(crate) fn new(rates: Vec<Compiled>) -> Rates {
        assert!(!rates.is_empty(), "a system has at least one rate");
        Rates { rates }
    }

    /// The compiled rates, sᵢ′ in order.
    pub(crate) fn compiled(&self) -> &[Compiled] {
        &self.rates
    }

    /// How many numbers a state has.
    #[must_use]
    pub fn dimension(&self) -> usize {
        self.rates.len()
    }

    /// How many nodes one evaluation of every rate visits.
    pub fn cost(&self) -> f64 {
        self.rates.iter().map(Compiled::cost).sum()
    }

    /// f(t, s) into `out`. `args` is scratch space of length n + 1.
    pub(crate) fn eval(&self, t: f64, s: &[f64], args: &mut [f64], out: &mut [f64]) {
        args[0] = t;
        args[1..].copy_from_slice(s);
        for (rate, value) in self.rates.iter().zip(out.iter_mut()) {
            *value = rate.eval(args);
        }
    }

    /// One step of `dt` from t for every state in `states`, laid out one after another
    /// (n numbers each). A state that stops being finite stays as the step left it (NaN or
    /// ±∞): the caller decides what that means.
    pub fn step_all(&self, method: Method, t: f64, states: &mut [f64], dt: f64) {
        let n = self.dimension();
        assert_eq!(states.len() % n, 0, "states come in whole groups of {n}");
        let mut scratch = Scratch::new(n);
        for state in states.chunks_exact_mut(n) {
            self.step(method, t, state, dt, &mut scratch);
        }
    }

    fn step(&self, method: Method, t: f64, s: &mut [f64], dt: f64, w: &mut Scratch) {
        let n = s.len();
        let Scratch { args, k1, k2, k3, k4, tmp } = w;
        self.eval(t, s, args, k1);
        match method {
            Method::Euler => {
                for i in 0..n {
                    s[i] += dt * k1[i];
                }
            }
            Method::Rk2 => {
                for i in 0..n {
                    tmp[i] = s[i] + dt * k1[i];
                }
                self.eval(t + dt, tmp, args, k2);
                for i in 0..n {
                    s[i] += dt / 2.0 * (k1[i] + k2[i]);
                }
            }
            Method::Rk4 => {
                for i in 0..n {
                    tmp[i] = s[i] + dt / 2.0 * k1[i];
                }
                self.eval(t + dt / 2.0, tmp, args, k2);
                for i in 0..n {
                    tmp[i] = s[i] + dt / 2.0 * k2[i];
                }
                self.eval(t + dt / 2.0, tmp, args, k3);
                for i in 0..n {
                    tmp[i] = s[i] + dt * k3[i];
                }
                self.eval(t + dt, tmp, args, k4);
                for i in 0..n {
                    s[i] += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
                }
            }
        }
    }

    /// The solution from `start` at `t0` to `t1` in `steps` equal steps (t1 < t0 steps
    /// backwards): (t, state) for the start and each step, ending early at the last state
    /// that is finite. A blow-up like y′ = y² ends the curve a few steps past it, where the
    /// numbers overflow (empty for a start that isn't finite). Errors: a start of the
    /// wrong size, no steps, more than `MAX_STEPS`, or more work than `MAX_COST`.
    pub fn trajectory(
        &self,
        method: Method,
        t0: f64,
        start: &[f64],
        t1: f64,
        steps: usize,
    ) -> Result<Vec<(f64, Vec<f64>)>> {
        let n = self.dimension();
        if start.len() != n {
            return Err(MathError::new(format!(
                "a starting point here has {n} number(s), not {}",
                start.len()
            )));
        }
        if steps == 0 || steps > MAX_STEPS {
            return Err(MathError::new(format!("a solution takes from 1 to {MAX_STEPS} steps")));
        }
        let work = steps as f64 * method.stages() as f64 * self.cost();
        if work > MAX_COST {
            return Err(MathError::new("this solution is too slow to step: try fewer steps"));
        }
        let dt = (t1 - t0) / steps as f64;
        let mut scratch = Scratch::new(n);
        let mut s = start.to_vec();
        if !s.iter().all(|v| v.is_finite()) {
            return Ok(Vec::new());
        }
        let mut points = Vec::with_capacity(steps + 1);
        points.push((t0, s.clone()));
        for k in 0..steps {
            let t = t0 + dt * k as f64;
            self.step(method, t, &mut s, dt, &mut scratch);
            if !s.iter().all(|v| v.is_finite()) {
                break;
            }
            points.push((t0 + dt * (k + 1) as f64, s.clone()));
        }
        Ok(points)
    }
}

/// The working space of one step, allocated once per call.
struct Scratch {
    args: Vec<f64>,
    k1: Vec<f64>,
    k2: Vec<f64>,
    k3: Vec<f64>,
    k4: Vec<f64>,
    tmp: Vec<f64>,
}

impl Scratch {
    fn new(n: usize) -> Scratch {
        Scratch {
            args: vec![0.0; n + 1],
            k1: vec![0.0; n],
            k2: vec![0.0; n],
            k3: vec![0.0; n],
            k4: vec![0.0; n],
            tmp: vec![0.0; n],
        }
    }
}
