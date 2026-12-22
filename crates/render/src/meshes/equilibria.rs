//! Equilibria (docs/design/equilibria.md): a dot at each point where the system's field is
//! zero, colored by its type, with its type written beside it. A mesh like the others,
//! built when the plot or the region changes (the frame's cache); in 2D the region is the
//! sampling window, so panning inside it doesn't search again.

use super::{Label, Mesh, Place, Range, Region, Shape, point_shown};
use document::{Color, Plane, Plot, format_g};
use mathcore::{Equilibria, EquilibriumKind, FoundEquilibrium, MAX_CRITICAL_POINTS, Point, Stability};

/// The dot colors by type (the mockup's, decision 5): a saddle orange, the stable ones
/// green, the unstable ones red, the ones that can't be told grey.
pub const SADDLE_COLOR: Color = [240.0 / 255.0, 149.0 / 255.0, 75.0 / 255.0];
pub const STABLE_COLOR: Color = [79.0 / 255.0, 209.0 / 255.0, 165.0 / 255.0];
pub const UNSTABLE_COLOR: Color = [232.0 / 255.0, 97.0 / 255.0, 90.0 / 255.0];
pub const UNDECIDED_COLOR: Color = [170.0 / 255.0, 170.0 / 255.0, 180.0 / 255.0];

/// A kind's dot color.
#[must_use]
pub fn kind_color(kind: EquilibriumKind) -> Color {
    match kind {
        EquilibriumKind::Saddle => SADDLE_COLOR,
        EquilibriumKind::Node(Stability::Stable) | EquilibriumKind::Spiral(Stability::Stable) => STABLE_COLOR,
        EquilibriumKind::Node(Stability::Unstable) | EquilibriumKind::Spiral(Stability::Unstable) => {
            UNSTABLE_COLOR
        }
        EquilibriumKind::LinearCenter | EquilibriumKind::Degenerate => UNDECIDED_COLOR,
    }
}

/// The ranges of the system's two state variables that `region` shows: the xy view's (the
/// state is drawn on x and y, as its arrows are), or the 3D box's x and y (at z = 0).
pub(super) fn state_ranges(region: Region) -> Option<(Range, Range)> {
    match region {
        Region::ThreeD(bounds) => Some((bounds[0], bounds[1])),
        Region::Plane { plane: Plane::Xy, h_range, v_range } => Some((h_range, v_range)),
        Region::Plane { .. } => None,
    }
}

/// The equilibria in `x` × `y`: exact where F = 0 is solved (families enumerated), else
/// the search's; `true` when the list was cut, and `true` when it's approximate.
pub(super) fn equilibria_in(
    equilibria: &Equilibria,
    x: Range,
    y: Range,
) -> Option<(Vec<FoundEquilibrium>, bool, bool)> {
    match equilibria.exact().ok().and_then(|e| equilibria.exact_in_window(&e, x, y).ok()) {
        Some((points, cut)) => Some((points, cut, false)),
        None => {
            let found = equilibria.find(x, y).ok()?;
            Some((found.points, found.truncated, true))
        }
    }
}

/// Where a point of the state plane is drawn: (a, b, 0).
pub(super) fn flat(at: [f64; 2]) -> Point {
    [at[0], at[1], 0.0]
}

/// A dot at each equilibrium in the region, colored by its type, and its type above it.
/// With nothing to show, the note says so (and that it's approximate, for a search).
pub(super) fn equilibria_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Equilibria has its system");
    let (x, y) = state_ranges(region)?;
    let (points, cut, approximate) = equilibria_in(equilibria, x, y)?;
    let mut labels = Vec::new();
    for point in &points {
        let at = flat(point.at);
        if !point_shown(at, region) {
            continue;
        }
        labels.push(Label {
            text: String::new(),
            anchor: at,
            color: kind_color(point.kind),
            place: Place::Dot,
        });
        let text = point.kind.label().to_string();
        labels.push(Label { text, anchor: at, color: plot.color(), place: Place::AboveLeft });
    }
    let [a, b] = &equilibria.names;
    let note = if points.is_empty() {
        // an exact answer's "none here" is proven; a search's is only "none found"
        let (found, approximate) = if approximate { (" found", ", approximate") } else { ("", ", exact") };
        Some(format!(
            "no equilibria{found} in {} ≤ {a} ≤ {}, {} ≤ {b} ≤ {}{approximate}",
            format_g(x.0, 6),
            format_g(x.1, 6),
            format_g(y.0, 6),
            format_g(y.1, 6)
        ))
    } else {
        cut.then(|| {
            format!("more than {MAX_CRITICAL_POINTS} equilibria: the first {MAX_CRITICAL_POINTS} are shown")
        })
    };
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note })
}
