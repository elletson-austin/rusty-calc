//! The points of a `critical(…)` or `extrema(…)` row in x, y and z: a dot with its word at
//! each, inside the 3D box. A 2D view shows none (as for equilibria in space).

use super::{Label, Mesh, Place, Region, Shape};
use document::{Color, SpacePlot};

pub(super) fn space_mesh(space: &SpacePlot, color: Color, region: Region) -> Option<Mesh> {
    let Region::ThreeD(bounds) = region else { return None };
    let found = space.dots(bounds);
    let mut labels = Vec::new();
    for (at, word) in found.dots {
        labels.push(Label { text: String::new(), anchor: at, color, place: Place::Dot });
        labels.push(Label { text: word.to_string(), anchor: at, color, place: Place::AboveLeft });
    }
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note: found.note })
}
