//! A map's run (docs/design/maps.md): a dot at (k, x_k) for each value, k from 0 (or from
//! `skip`), or at (Re z_k, Im z_k) for complex values; over a real grid, small dots at
//! (point, x_k), the bifurcation diagram. In the xy view, and at z = 0 in 3D. A picture has
//! no mesh: the viewport runs it on the GPU.

use super::{Label, LineVertex, Mesh, Place, Region, Shape, fits_f32, point_shown};
use document::{Plane, Plot, format_g};
use mathcore::{Diagram, Ending, Run};

/// A diagram's dot across, in line widths: small, so the chaotic parts show their density.
pub const DIAGRAM_DOT: f32 = 0.75;

pub(super) fn orbit_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let run = plot.orbit_of().expect("a Plot with PlotKind::Orbit has its run");
    if run.picture().is_some() || matches!(region, Region::Plane { plane: Plane::Xz | Plane::Yz, .. }) {
        return None;
    }
    if let Some(diagram) = run.diagram() {
        return Some(diagram_mesh(diagram, plot.color()));
    }
    let dots = run.dots();
    let labels = dots
        .iter()
        .map(|&[h, v]| [h, v, 0.0])
        .filter(|at| fits_f32(at) && point_shown(*at, region))
        .map(|anchor| Label { text: String::new(), anchor, color: plot.color(), place: Place::Dot })
        .collect();
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note: stopped(run) })
}

/// All of a diagram's dots, whatever the view shows (the GPU cuts them off), so panning
/// doesn't run the map again (`frame` gives it one region for good).
fn diagram_mesh(diagram: &Diagram, color: [f32; 3]) -> Mesh {
    let mut vertices = Vec::with_capacity(diagram.most_dots());
    let early = diagram.walk(|p, x| {
        if fits_f32(&[p, x, 0.0]) {
            vertices.push(LineVertex { position: [p as f32, x as f32, 0.0], color, width: DIAGRAM_DOT });
        }
    });
    let runs = diagram.grid().count();
    let note = (early > 0).then(|| {
        format!("{early} of {runs} runs end early: the condition no longer holds, or there's no next value")
    });
    Mesh { shape: Shape::Dots(vertices), labels: Vec::new(), note }
}

/// Why a run ended before its last step, for the line in the editor. Nothing for a run whose
/// condition fails at the start: the reading warns of that.
fn stopped(run: &Run) -> Option<String> {
    let (count, value) = run.last()?;
    let ending = run.ending();
    if count == run.steps() || ending == Ending::Left(0) {
        return None;
    }
    // it left at the last value, or had no next one
    let why =
        if ending == Ending::Left(count) { "the condition no longer holds" } else { "there's no next value" };
    let last = if run.is_complex() { complex_text([value.re, value.im]) } else { format_g(value.re, 6) };
    let steps = if count == 1 { "step" } else { "steps" };
    let skip = run.skip();
    let nothing = if skip > count { format!("; skip {skip} leaves nothing to draw") } else { String::new() };
    Some(format!("stops after {count} {steps}, at {last}: {why}{nothing}"))
}

/// `1.5 - 2i`, to six digits.
pub(crate) fn complex_text([re, im]: [f64; 2]) -> String {
    let sign = if im < 0.0 { "-" } else { "+" };
    format!("{} {sign} {}i", format_g(re, 6), format_g(im.abs(), 6))
}
