//! Equilibria (docs/design/equilibria.md): a dot at each point where the system's field is
//! zero, colored by its type, with its type written beside it. A mesh like the others,
//! built when the plot or the region changes (the frame's cache); in 2D the region is the
//! sampling window, so panning inside it doesn't search again.

use super::{Label, LineVertex, Mesh, Place, Range, Region, Shape, line_vertex, point_shown};
use document::{Color, Plane, Plot, format_g};
use mathcore::{
    Equilibria, EquilibriumKind, FoundEquilibrium, MAX_CRITICAL_POINTS, MAX_SEPARATRIX_SADDLES, Point,
    Stability, Verdict,
};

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
    let exact = match equilibria.exact() {
        Ok(Verdict::Found(found)) => equilibria.exact_in_window(&found.value, x, y).ok(),
        Ok(Verdict::None(_)) => Some((Vec::new(), false)),
        Ok(Verdict::CantTell(_)) | Err(_) => None,
    };
    match exact {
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

/// An unstable direction's color (solid) and a stable one's (dashed): the mockup's (B, C).
pub const UNSTABLE_DIRECTION: Color = SADDLE_COLOR;
pub const STABLE_DIRECTION: Color = [90.0 / 255.0, 168.0 / 255.0, 1.0];

/// Dashes along a stable line: this many pieces, every other one drawn.
const DASHES: usize = 14;

/// A segment from `a` to `b` in the state plane, solid or dashed, as line vertices.
pub(super) fn segment(vertices: &mut Vec<LineVertex>, a: [f64; 2], b: [f64; 2], stable: bool) {
    let color = if stable { STABLE_DIRECTION } else { UNSTABLE_DIRECTION };
    let at = |s: f64| flat([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]);
    if stable {
        for k in (0..DASHES).step_by(2) {
            let (s0, s1) = (k as f64 / DASHES as f64, (k + 1) as f64 / DASHES as f64);
            vertices.extend([at(s0), at(s1)].map(|p| line_vertex(p, color)));
        }
    } else {
        vertices.extend([at(0.0), at(1.0)].map(|p| line_vertex(p, color)));
    }
}

/// `eigenvectors` under an `equilibria` line: through each equilibrium with real
/// eigenvalues, a line along each eigenvector, unstable (λ > 0) solid orange, stable
/// (λ < 0) dashed blue, reaching a sixth of the view's smaller side each way. A spiral or a
/// center has none.
pub(super) fn eigenvectors_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Eigenvectors has its system");
    let (x, y) = state_ranges(region)?;
    let (points, _, _) = equilibria_in(equilibria, x, y)?;
    let reach = (x.1 - x.0).min(y.1 - y.0) / 6.0;
    let mut vertices = Vec::new();
    for point in &points {
        if !point_shown(flat(point.at), region) {
            continue;
        }
        for direction in equilibria.directions(point.at) {
            let [u, v] = direction.vector;
            let length = u.hypot(v);
            if !(length > 0.0 && length.is_finite()) || direction.value == 0.0 {
                continue;
            }
            let (du, dv) = (reach * u / length, reach * v / length);
            let [a, b] = point.at;
            segment(&mut vertices, [a - du, b - dv], [a + du, b + dv], direction.value < 0.0);
        }
    }
    Some(Mesh { shape: Shape::Lines(vertices), labels: Vec::new(), note: None })
}

/// Steps of a stable separatrix per dash (and per gap): its steps are all about the same
/// length, a 300th of the window's side.
const STEPS_PER_DASH: usize = 6;

/// `separatrices` under an `equilibria` line: each saddle's four branches in the region,
/// unstable solid orange, stable dashed blue (the mockup's C). At most
/// `MAX_SEPARATRIX_SADDLES` saddles are traced.
pub(super) fn separatrices_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Separatrices has its system");
    let (x, y) = state_ranges(region)?;
    let (points, _, _) = equilibria_in(equilibria, x, y)?;
    let at: Vec<[f64; 2]> = points.iter().map(|p| p.at).collect();
    let saddles =
        points.iter().filter(|p| p.kind == EquilibriumKind::Saddle && point_shown(flat(p.at), region));
    let mut vertices = Vec::new();
    for saddle in saddles.take(MAX_SEPARATRIX_SADDLES) {
        let others: Vec<[f64; 2]> = at.iter().copied().filter(|&p| p != saddle.at).collect();
        for branch in equilibria.separatrices(saddle.at, &others, x, y) {
            let color = if branch.stable { STABLE_DIRECTION } else { UNSTABLE_DIRECTION };
            for (k, pair) in branch.points.windows(2).enumerate() {
                if branch.stable && (k / STEPS_PER_DASH) % 2 == 1 {
                    continue;
                }
                vertices.extend([flat(pair[0]), flat(pair[1])].map(|p| line_vertex(p, color)));
            }
        }
    }
    Some(Mesh { shape: Shape::Lines(vertices), labels: Vec::new(), note: None })
}
