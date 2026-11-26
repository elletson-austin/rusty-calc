//! Flows of particles (Steps 5e2 and 5e3, docs/design/odes.md; the GPU side is front G's,
//! docs/design/gpu-compute.md): what the viewport needs to run each flow, read from the
//! document. Pure: the viewport keeps the particles and steps them on the GPU.
//!
//! ```text
//! document, space → flows → Flow { rates, method, dt, steps, color, speed, trails,
//!                                  within, seeds }
//!                           the viewport restarts a flow when its seeds change, and
//!                           rebuilds its shader when its rates' text does
//! ```
//!
//! Particles are only stepped inside their box (the user's, 2026-11-25): one that leaves
//! it, or stops being finite, goes back to where it started. So they start inside it, and
//! the box is part of the seeds: a new box restarts the flow. In 3D the box is the 3D box;
//! in the xy view it's the window contours are sampled over (wider than the view, kept
//! while panning stays inside it), so panning a little doesn't start the flow again.

use document::{Color, Document, LorenzAttractor, ObjectId, Plane, PlotKind};
use mathcore::{Cloud, Definitions, Method, parse_ode_with};

use crate::frame::SampleWindow;
use crate::meshes::Bounds;

/// Python's Lorenz cloud: normal about the origin with this spread.
pub const LORENZ_SPREAD: f64 = 8.0;

/// A flow in the plane keeps z at 0; its box lets z be anything near it.
const FLAT: (f64, f64) = (-1.0, 1.0);

/// One flow: a system and the particles moving under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// The line it comes from.
    pub id: ObjectId,
    /// mathcore's WGSL for its rates (`ParticleFlow::wgsl_rates`).
    pub rates: String,
    pub method: Method,
    /// The time one step moves.
    pub dt: f64,
    /// Steps per frame.
    pub steps: u32,
    pub color: Color,
    /// Colored by speed (decision 8).
    pub speed: bool,
    /// Positions in each particle's trail; 0: none (decision 8).
    pub trails: u32,
    /// Where particles are stepped: x, y and z ranges.
    pub within: Bounds,
    pub seeds: Seeds,
}

/// Where a flow's particles start: when these change, it starts again.
#[derive(Debug, Clone, PartialEq)]
pub struct Seeds {
    pub seed: u64,
    pub count: usize,
    pub cloud: Cloud,
}

/// Where flows run this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Space {
    /// The 3D box.
    ThreeD(Bounds),
    /// A 2D view's sampling window: flows in the plane run in the xy view only.
    Plane(SampleWindow),
}

impl Flow {
    /// The Lorenz demo's flow (decision 4): its panel's settings, stepped by RK4 like every
    /// typed system's particles, starting from Python's cloud inside the box.
    pub fn lorenz(id: ObjectId, lorenz: &LorenzAttractor, color: Color, bounds: Bounds) -> Flow {
        let rates = parse_ode_with(&lorenz.system_text(), &Definitions::default())
            .and_then(|system| system.wgsl_rates())
            .expect("the Lorenz system reads, and uses nothing the GPU lacks");
        Flow {
            id,
            rates,
            method: Method::Rk4,
            dt: lorenz.dt,
            steps: lorenz.steps,
            color,
            speed: false,
            trails: 0,
            within: bounds,
            seeds: Seeds {
                seed: lorenz.seed,
                count: lorenz.num_points as usize,
                cloud: Cloud::Normal { sigma: LORENZ_SPREAD, within: bounds.to_vec() },
            },
        }
    }
}

/// Every flow the document has that's shown in `space`: the `lorenz` line in 3D, and each
/// `particles` line (Step 5e3), a flow of 3 variables in 3D only, one in the plane in 3D
/// (at z = 0, where its solutions lie) and in the xy view.
pub fn flows(doc: &Document, space: Space) -> Vec<Flow> {
    let mut flows = Vec::new();
    if let (Some((id, lorenz)), Space::ThreeD(bounds)) = (doc.lorenz(), space)
        && !doc.is_hidden(id)
        && let Some(line) = doc.line(id)
    {
        flows.push(Flow::lorenz(id, lorenz, line.color, bounds));
    }
    for (id, plot) in doc.visible_plots() {
        let (PlotKind::Particles, Some(particles)) = (plot.kind(), plot.particles_of()) else { continue };
        let dimension = particles.flow.dimension();
        let within: Bounds = match (space, dimension) {
            (Space::ThreeD(bounds), 3) => bounds,
            (Space::ThreeD([x, y, _]), _) => [x, y, FLAT],
            (Space::Plane(window), 2) if window.plane == Plane::Xy => [window.h_range, window.v_range, FLAT],
            (Space::Plane(_), _) => continue,
        };
        let options = particles.options;
        flows.push(Flow {
            id,
            rates: particles.flow.wgsl_rates(),
            method: options.method,
            dt: options.step,
            steps: 1,
            color: plot.color(),
            speed: options.speed,
            trails: options.trails,
            within,
            seeds: Seeds {
                seed: options.seed,
                count: options.count as usize,
                cloud: Cloud::Uniform(within[..dimension].to_vec()),
            },
        });
    }
    flows
}

/// The note under the 3D view when the box cuts the Lorenz attractor off: particles that
/// leave the box start again, and the range commands that would show all of it. The range
/// never changes by itself (5e2; the Lorenz preset to come sets it once: odes.md,
/// decision 4 revised). `None` when the box holds it (`LorenzAttractor::reach`).
pub fn lorenz_note(lorenz: &LorenzAttractor, bounds: Bounds) -> Option<String> {
    let reach = lorenz.reach();
    let holds = bounds.iter().zip(&reach).all(|((lo, hi), (r_lo, r_hi))| lo <= r_lo && r_hi <= hi);
    if holds {
        return None;
    }
    let [(x0, x1), (y0, y1), (z0, z1)] = reach;
    Some(format!(
        "The box cuts the Lorenz attractor off: particles that leave it start again. To see it all: \
         range x {x0} {x1}, range y {y0} {y1}, range z {z0} {z1}"
    ))
}
