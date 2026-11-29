//! The flows of particles the viewport runs (Steps 5e2 and 5e3, docs/design/odes.md; the GPU
//! side is front G's G2): the CPU side of them. Time is the one thing that changes by
//! itself, so it lives here, not in the document (decision 4).
//!
//! Each frame `render::flow::flows` says which flows the document has where the view is;
//! this keeps one `Running` per flow, keyed by its line's id, and follows the changes:
//!
//! ```text
//! a new flow, new seeds (count, seed,   → starting points from mathcore's seed_points,
//!   box), a new trail length, Restart     the particles back at them, the time back to 0
//! new rates, the same seeds             → new rates on the GPU, particles where they are
//! new constants (a slider's drag)       → written to the flow's buffer: no new shader (G4)
//! a flow that's gone                    → dropped, with its GPU buffers
//! ```

use std::collections::{BTreeMap, BTreeSet};

use document::ObjectId;
use mathcore::seed_points;
use render::flow::{Flow, Seeds};

use crate::viewport::gpu::{FlowFrame, Gpu, GpuFlow, Look, StepParams, method_index, shift_of};

/// Each particle's side, in points.
const PARTICLE_SIZE: f32 = 1.5;

/// One flow as it runs.
struct Running {
    /// What it was last frame: compared with this frame's to see what changed.
    flow: Flow,
    /// Why it can't run (its starting cloud was refused); then `gpu` is `None`. A system the
    /// GPU can't step is an error on its line already (mathcore's `particle_flow`).
    problem: Option<String>,
    gpu: Option<GpuFlow>,
    /// The time of the next frame's first step.
    t: f64,
    /// Frames stepped: the newest trail slot is this modulo the trail's length.
    frames: u64,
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
/// before, refilled when their sizes are the same.
fn launch(gpu: &Gpu, flow: &Flow, reuse: Option<GpuFlow>) -> Running {
    let (gpu_flow, problem) = match starts(&flow.seeds) {
        Ok(starts) => {
            let gpu_flow = match reuse {
                Some(mut old) => {
                    gpu.set_rates(&mut old, &flow.rates);
                    let restarted = gpu.restart(old, &starts, flow.trails);
                    gpu.set_constants(&restarted, &flow.constants);
                    restarted
                }
                None => gpu.flow(&flow.rates, &flow.constants, &starts, flow.trails),
            };
            (Some(gpu_flow), None)
        }
        Err(problem) => (None, Some(problem)),
    };
    Running { flow: flow.clone(), problem, gpu: gpu_flow, t: 0.0, frames: 0 }
}

/// The box's corners as flow.wgsl takes them.
fn corners(bounds: render::Bounds) -> ([f32; 4], [f32; 4]) {
    let corner = |pick: fn((f64, f64)) -> f64| {
        [pick(bounds[0]) as f32, pick(bounds[1]) as f32, pick(bounds[2]) as f32, 0.0]
    };
    (corner(|(lo, _)| lo), corner(|(_, hi)| hi))
}

/// A typical speed for `speed`'s colors: the box's diagonal per unit of time, over 10.
fn typical_speed(bounds: render::Bounds) -> f32 {
    let diagonal = bounds.iter().map(|(lo, hi)| (hi - lo).powi(2)).sum::<f64>().sqrt();
    (diagonal / 10.0).max(1e-9) as f32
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

    /// Why flows can't run: a starting cloud refused.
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
                // the same particles: only the rates, their constants or how they look can
                // have changed
                Some(mut old)
                    if old.flow.seeds == flow.seeds && old.flow.trails == flow.trails && !restart =>
                {
                    if let Some(gpu_flow) = old.gpu.as_mut() {
                        if old.flow.rates != flow.rates {
                            gpu.set_rates(gpu_flow, &flow.rates);
                        }
                        if old.flow.constants != flow.constants {
                            gpu.set_constants(gpu_flow, &flow.constants);
                        }
                    }
                    Running { flow: flow.clone(), ..old }
                }
                old => launch(gpu, flow, old.and_then(|o| o.gpu)),
            };
            self.running.insert(flow.id, running);
        }
    }

    /// This frame's flows for the GPU: each stepped unless paused, its time moved on.
    pub fn frame(&mut self, pixels_per_point: f32) -> Vec<FlowFrame<'_>> {
        let paused = &self.paused;
        self.running
            .iter_mut()
            .filter_map(|(id, running)| {
                let gpu = running.gpu.as_ref()?;
                let flow = &running.flow;
                let (lo, hi) = corners(flow.within);
                // a trail of k positions: this frame writes the slot after the newest
                let trail = u64::from(flow.trails.max(1));
                let step = (!paused.contains(id)).then(|| {
                    running.frames += 1;
                    let step = StepParams {
                        lo,
                        hi,
                        t: running.t as f32,
                        dt: flow.dt as f32,
                        steps: flow.steps,
                        count: 0, // the GPU code fills it in
                        method: method_index(flow.method),
                        head: (running.frames % trail) as u32,
                        trail: 0, // the GPU code fills it in
                        speed: u32::from(flow.speed),
                        shift: shift_of(running.frames),
                        _pad: [0; 3],
                    };
                    running.t += flow.dt * f64::from(flow.steps);
                    step
                });
                let [r, g, b] = flow.color;
                let look = Look {
                    color: [r, g, b, 1.0],
                    size: PARTICLE_SIZE * pixels_per_point,
                    speed: u32::from(flow.speed),
                    trail: 0, // the GPU code fills it in
                    head: (running.frames % trail) as u32,
                    scale: typical_speed(flow.within),
                    _pad: [0.0; 3],
                };
                Some(FlowFrame { flow: gpu, step, look })
            })
            .collect()
    }
}
