//! `dots` under a solve row: a plain dot at each root, in the xy view (docs/design/
//! display.md). Like `critical points`, a mesh of labels only, built when the plot or the
//! sampling window changes, never every frame: the roots are worked out here
//! (`Plot::dots_over`), over the window.

use super::{Label, Mesh, Place, Region, Shape, point_shown};
use document::{Plane, Plot};

pub(super) fn roots_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let Region::Plane { plane: Plane::Xy, h_range, .. } = region else {
        return None;
    };
    let dots = plot.dots_over(h_range)?;
    let labels = dots
        .at
        .into_iter()
        .map(|[x, y]| [x, y, 0.0])
        .filter(|at| point_shown(*at, region))
        .map(|anchor| Label { text: String::new(), anchor, color: plot.color(), place: Place::Dot })
        .collect();
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note: dots.note })
}
