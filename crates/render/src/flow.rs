//! Flows of particles (Steps 5e2, 5e3 and 5e5, docs/design/odes.md; the GPU side is front G's,
//! docs/design/gpu-compute.md): what the viewport needs to run each flow, read from the
//! document. Pure: the viewport keeps the particles and steps them on the GPU.
//!
//! ```text
//! document, space → flows → Flow { rates, constants, method, dt, steps, color, speed,
//!                                  trails, within, seeds }
//!                           the viewport restarts a flow when its seeds change, rebuilds
//!                           its shader when its rates' text does, and writes its constants
//!                           when they change (a slider's drag: the text stays, G4)
//! ```
//!
//! Particles are only stepped inside their box (the user's, 2026-11-25): one that leaves
//! it, or stops being finite, goes back to where it started. So they start inside it, and
//! the box is part of the seeds: a new box restarts the flow. In 3D the box is the 3D box;
//! in the xy view it's the window contours are sampled over (wider than the view, kept
//! while panning stays inside it), so panning a little doesn't start the flow again.

use document::{Color, Document, ObjectId, Plane, PlotKind};
use mathcore::{Cloud, Method};

use crate::frame::SampleWindow;
use crate::meshes::Bounds;

/// A flow in the plane keeps z at 0; its box lets z be anything near it.
const FLAT: (f64, f64) = (-1.0, 1.0);

/// One flow: a system and the particles moving under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// The line it comes from.
    pub id: ObjectId,
    /// mathcore's WGSL for its rates (`ParticleFlow::wgsl_rates`).
    pub rates: String,
    /// The values its rates read as constants (`ParticleFlow::constants`, G4): a slider's
    /// drag changes these, not `rates`.
    pub constants: Vec<f64>,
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

/// Every flow the document has that's shown in `space`: each
/// `particles` line (Step 5e3), a flow of 3 variables in 3D only, one in the plane in 3D
/// (at z = 0, where its solutions lie) and in the xy view.
#[must_use]
pub fn flows(doc: &Document, space: Space) -> Vec<Flow> {
    let mut flows = Vec::new();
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
            constants: particles.flow.constants().to_vec(),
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
