//! The flows of particles the viewport runs (Step 5e2, docs/design/odes.md; the GPU side is
//! front G's G2): the CPU side of them. Time is the one thing that changes by itself, so it
//! lives here, not in the document (decision 4).
//!
//! Each frame, in 3D, `render::flow::flows` says which flows the document has; this keeps
//! one `Running` per flow, keyed by its line's id, and follows the changes:
//!
//! ```text
//! a new flow, new seeds, or Restart   → starting points from mathcore's seed_points,
//!                                        the particles back at them, the time back to 0
//! a new system text, the same seeds   → new rates on the GPU, particles where they are
//! a flow that's gone                  → dropped, with its GPU buffers
//! ```

use std::collections::{BTreeMap, BTreeSet};

use document::ObjectId;
use mathcore::{Definitions, parse_ode_with, seed_points};
use render::flow::{Flow, Seeds};

use crate::viewport::gpu::{FlowFrame, Gpu, GpuFlow, Look, StepParams, method_index};

/// Each particle's side, in points.
const PARTICLE_SIZE: f32 = 1.5;

/// One flow as it runs.
struct Running {
    /// What it was last frame: compared with this frame's to see what changed.
    flow: Flow,
    /// Why it can't run (a function the GPU doesn't have, a cloud refused); then `gpu` is
    /// `None`.
    problem: Option<String>,
    gpu: Option<GpuFlow>,
    /// The time of the next frame's first step.
    t: f64,
}

/// The rates of `system` as WGSL for the GPU.
fn rates(system: &str) -> Result<String, String> {
    parse_ode_with(system, &Definitions::default()).and_then(|s| s.wgsl_rates()).map_err(|e| e.to_string())
}

/// Where the particles start, as the GPU takes them: (x, y, z, 1), padded with zeros.
fn starts(seeds: &Seeds) -> Result<Vec<[f32; 4]>, String> {
    let points = seed_points(seeds.seed, seeds.count, &seeds.cloud).map_err(|e| e.to_string())?;
    let n = points.len().checked_div(seeds.count).unwrap_or(3).max(1);
    Ok(points
        .chunks_exact(n)
        .map(|p| {
            let at = |i: usize| p.get(i).map_or(0.0, |v| *v as f32);
            [at(0), at(1), at(2), 1.0]
        })
        .collect())
}

/// `flow` from its starting points, at time 0. `reuse` is the flow's GPU buffers from
/// before, refilled when the count is the same.
fn launch(gpu: &Gpu, flow: &Flow, reuse: Option<GpuFlow>) -> Running {
    let prepared = rates(&flow.system).and_then(|rates| Ok((rates, starts(&flow.seeds)?)));
    let (gpu_flow, problem) = match prepared {
        Ok((rates, starts)) => {
            let gpu_flow = match reuse {
                Some(mut old) => {
                    gpu.set_rates(&mut old, &rates);
                    gpu.restart(old, &starts)
                }
                None => gpu.flow(&rates, &starts),
            };
            (Some(gpu_flow), None)
        }
        Err(problem) => (None, Some(problem)),
    };
    Running { flow: flow.clone(), problem, gpu: gpu_flow, t: 0.0 }
}

/// The box's corners as flow.wgsl takes them.
fn corners(bounds: render::Bounds) -> ([f32; 4], [f32; 4]) {
    let corner = |pick: fn((f64, f64)) -> f64| {
        [pick(bounds[0]) as f32, pick(bounds[1]) as f32, pick(bounds[2]) as f32, 0.0]
    };
    (corner(|(lo, _)| lo), corner(|(_, hi)| hi))
}

#[derive(Default)]
pub struct Flows {
    running: BTreeMap<ObjectId, Running>,
    paused: BTreeSet<ObjectId>,
    /// Asked to start again (the panel's Restart), done at the next frame.
    restarts: BTreeSet<ObjectId>,
}

impl Flows {
    pub fn is_paused(&self, id: ObjectId) -> bool {
        self.paused.contains(&id)
    }

    /// Play ↔ pause.
    pub fn toggle_pause(&mut self, id: ObjectId) {
        if !self.paused.remove(&id) {
            self.paused.insert(id);
        }
    }

    /// Back to the starting points at the next frame.
    pub fn restart(&mut self, id: ObjectId) {
        self.restarts.insert(id);
    }

    /// Whether any flow moves by itself (so the view keeps repainting).
    pub fn moving(&self) -> bool {
        self.running.iter().any(|(id, r)| r.gpu.is_some() && !self.paused.contains(id))
    }

    /// Why flows can't run: a function the GPU doesn't have, or a cloud refused.
    pub fn problems(&self) -> Vec<String> {
        self.running.values().filter_map(|r| r.problem.clone()).collect()
    }

    /// Follow this frame's flows: start, restart, rebuild or drop each one.
    pub fn sync(&mut self, gpu: &Gpu, flows: &[Flow]) {
        let ids: BTreeSet<ObjectId> = flows.iter().map(|f| f.id).collect();
        self.running.retain(|id, _| ids.contains(id));
        self.paused.retain(|id| ids.contains(id));
        self.restarts.retain(|id| ids.contains(id));
        for flow in flows {
            let restart = self.restarts.remove(&flow.id);
            let running = match self.running.remove(&flow.id) {
                // the same seeds, and running: only the system can have changed
                Some(mut old) if old.flow.seeds == flow.seeds && !restart && old.gpu.is_some() => {
                    if old.flow.system != flow.system {
                        match (rates(&flow.system), old.gpu.as_mut()) {
                            (Ok(rates), Some(gpu_flow)) => gpu.set_rates(gpu_flow, &rates),
                            (Ok(_), None) => unreachable!("matched only a running flow"),
                            (Err(problem), _) => {
                                old.gpu = None;
                                old.problem = Some(problem);
                            }
                        }
                    }
                    Running { flow: flow.clone(), ..old }
                }
                // a problem stays until the system or the seeds change
                Some(old) if old.flow == *flow && !restart && old.problem.is_some() => old,
                old => launch(gpu, flow, old.and_then(|o| o.gpu)),
            };
            self.running.insert(flow.id, running);
        }
    }

    /// This frame's flows for the GPU: each stepped unless paused, its time moved on.
    pub fn frame(&mut self, bounds: render::Bounds, pixels_per_point: f32) -> Vec<FlowFrame<'_>> {
        let (lo, hi) = corners(bounds);
        let paused = &self.paused;
        self.running
            .iter_mut()
            .filter_map(|(id, running)| {
                let gpu = running.gpu.as_ref()?;
                let step = (!paused.contains(id)).then(|| {
                    let step = StepParams {
                        lo,
                        hi,
                        t: running.t as f32,
                        dt: running.flow.dt as f32,
                        steps: running.flow.steps,
                        count: 0, // the GPU code fills it in
                        method: method_index(running.flow.method),
                        _pad: [0; 3],
                    };
                    running.t += running.flow.dt * f64::from(running.flow.steps);
                    step
                });
                let [r, g, b] = running.flow.color;
                let look =
                    Look { color: [r, g, b, 1.0], size: PARTICLE_SIZE * pixels_per_point, _pad: [0.0; 3] };
                Some(FlowFrame { flow: gpu, step, look })
            })
            .collect()
    }
}
