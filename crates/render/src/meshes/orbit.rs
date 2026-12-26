//! A map's run (docs/design/maps.md): a dot at (k, x_k) for each value, k from 0. In the xy
//! view, and at z = 0 in 3D.

use super::{Label, Mesh, Place, Region, Shape, fits_f32, point_shown};
use document::{Plane, Plot, format_g};

pub(super) fn orbit_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let run = plot.orbit_of().expect("a Plot with PlotKind::Orbit has its run");
    if matches!(region, Region::Plane { plane: Plane::Xz | Plane::Yz, .. }) {
        return None;
    }
    let values = run.orbit();
    let labels = values
        .iter()
        .enumerate()
        .map(|(k, &x)| [k as f64, x, 0.0])
        .filter(|at| fits_f32(at) && point_shown(*at, region))
        .map(|anchor| Label { text: String::new(), anchor, color: plot.color(), place: Place::Dot })
        .collect();
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note: stopped(run, &values) })
}

/// Why a run ended before its last step, for the line in the editor. Nothing for a run whose
/// condition fails at the start: the reading warns of that.
fn stopped(run: &mathcore::Run, values: &[f64]) -> Option<String> {
    let (count, map) = (values.len() - 1, run.map());
    if count == run.steps() || !map.holds(run.start()) {
        return None;
    }
    let last = values[count];
    let why = if map.holds(last) { "there's no next value" } else { "the condition no longer holds" };
    let steps = if count == 1 { "step" } else { "steps" };
    Some(format!("stops after {count} {steps}, at {}: {why}", format_g(last, 6)))
}
