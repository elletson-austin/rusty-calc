//! Flows of particles (Step 5e2, docs/design/odes.md; the GPU side is front G's,
//! docs/design/gpu-compute.md): what the viewport needs to run each flow, read from the
//! document. Pure: the viewport keeps the particles and steps them on the GPU.
//!
//! ```text
//! document → flows(doc, bounds) → Flow { system, method, dt, steps, color, seeds }
//!                                  the viewport restarts a flow when its seeds change,
//!                                  and rebuilds its shader when its system's text does
//! ```
//!
//! Particles are only stepped inside the 3D box (the user's, 2026-11-25): one that leaves
//! it, or stops being finite, goes back to where it started. So they start inside the box,
//! and the box is part of the seeds: a new box restarts the flow.

use document::{Color, Document, LorenzAttractor, ObjectId};
use mathcore::{Cloud, Method};

use crate::meshes::Bounds;

/// Python's Lorenz cloud: normal about the origin with this spread.
pub const LORENZ_SPREAD: f64 = 8.0;

/// One flow: a system and the particles moving under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// The line it comes from.
    pub id: ObjectId,
    /// The system in prime notation (`mathcore::parse_ode_with` reads it).
    pub system: String,
    pub method: Method,
    /// The time one step moves.
    pub dt: f64,
    /// Steps per frame.
    pub steps: u32,
    pub color: Color,
    pub seeds: Seeds,
}

/// Where a flow's particles start: when these change, it starts again.
#[derive(Debug, Clone, PartialEq)]
pub struct Seeds {
    pub seed: u64,
    pub count: usize,
    pub cloud: Cloud,
}

impl Flow {
    /// The Lorenz demo's flow (decision 4): its panel's settings, stepped by RK4 like every
    /// typed system's particles, starting from Python's cloud inside the box.
    pub fn lorenz(id: ObjectId, lorenz: &LorenzAttractor, color: Color, bounds: Bounds) -> Flow {
        Flow {
            id,
            system: lorenz.system_text(),
            method: Method::Rk4,
            dt: lorenz.dt,
            steps: lorenz.steps,
            color,
            seeds: Seeds {
                seed: lorenz.seed,
                count: lorenz.num_points as usize,
                cloud: Cloud::Normal { sigma: LORENZ_SPREAD, within: bounds.to_vec() },
            },
        }
    }
}

/// Every flow the document has that's shown, in a box of `bounds`.
pub fn flows(doc: &Document, bounds: Bounds) -> Vec<Flow> {
    let mut flows = Vec::new();
    if let Some((id, lorenz)) = doc.lorenz()
        && let Some(line) = doc.line(id)
        && !line.hidden
    {
        flows.push(Flow::lorenz(id, lorenz, line.color, bounds));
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
