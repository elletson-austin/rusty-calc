//! A map's run (docs/design/maps.md): a dot at (k, x_k) for each value, k from 0, or at
//! (Re z_k, Im z_k) for complex values. In the xy view, and at z = 0 in 3D. A picture has
//! no mesh: the viewport runs it on the GPU.

use super::{Label, Mesh, Place, Region, Shape, fits_f32, point_shown};
use document::{Plane, Plot, format_g};
use mathcore::{Ending, Run};

pub(super) fn orbit_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let run = plot.orbit_of().expect("a Plot with PlotKind::Orbit has its run");
    if run.picture().is_some() || matches!(region, Region::Plane { plane: Plane::Xz | Plane::Yz, .. }) {
        return None;
    }
    let dots = run.dots();
    let labels = dots
        .iter()
        .map(|&[h, v]| [h, v, 0.0])
        .filter(|at| fits_f32(at) && point_shown(*at, region))
        .map(|anchor| Label { text: String::new(), anchor, color: plot.color(), place: Place::Dot })
        .collect();
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note: stopped(run, &dots) })
}

/// Why a run ended before its last step, for the line in the editor. Nothing for a run whose
/// condition fails at the start: the reading warns of that.
fn stopped(run: &Run, dots: &[[f64; 2]]) -> Option<String> {
    let count = dots.len() - 1;
    let ending = run.ending();
    if count == run.steps() || ending == Ending::Left(0) {
        return None;
    }
    // it left at the last value, or had no next one
    let why =
        if ending == Ending::Left(count) { "the condition no longer holds" } else { "there's no next value" };
    let [a, b] = dots[count];
    let last = if run.is_complex() { complex_text([a, b]) } else { format_g(b, 6) };
    let steps = if count == 1 { "step" } else { "steps" };
    Some(format!("stops after {count} {steps}, at {last}: {why}"))
}

/// `1.5 - 2i`, to six digits.
pub(crate) fn complex_text([re, im]: [f64; 2]) -> String {
    let sign = if im < 0.0 { "-" } else { "+" };
    format!("{} {sign} {}i", format_g(re, 6), format_g(im.abs(), 6))
}
