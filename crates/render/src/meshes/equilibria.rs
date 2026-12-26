//! Equilibria (docs/design/equilibria.md): a dot at each point where the system's field is
//! zero, colored by its type, with its type written beside it. A mesh like the others,
//! built when the plot or the region changes (the frame's cache); in 2D the region is the
//! sampling window, so panning inside it doesn't search again. A system in space is drawn
//! in the 3D box only.

use super::{Label, LineVertex, Mesh, Place, Range, Region, Shape, line_vertex, point_shown};
use document::{Color, Plane, Plot, Sought, format_g, nothing_in};
use mathcore::{
    Coverage, Equilibria, EquilibriumKind, FoundEquilibrium, MAX_CRITICAL_POINTS, MAX_SEPARATRIX_SADDLES,
    Point, Stability, UnstableDimension, Verdict, family_reaches_any_box,
};

/// The dot colors by type (the mockup's, decision 5): a saddle (and a saddle-focus) orange,
/// the stable ones green, the unstable ones red, the ones that can't be told grey.
pub const SADDLE_COLOR: Color = [240.0 / 255.0, 149.0 / 255.0, 75.0 / 255.0];
pub const STABLE_COLOR: Color = [79.0 / 255.0, 209.0 / 255.0, 165.0 / 255.0];
pub const UNSTABLE_COLOR: Color = [232.0 / 255.0, 97.0 / 255.0, 90.0 / 255.0];
pub const UNDECIDED_COLOR: Color = [170.0 / 255.0, 170.0 / 255.0, 180.0 / 255.0];

/// A kind's dot color.
#[must_use]
pub fn kind_color(kind: EquilibriumKind) -> Color {
    match kind {
        EquilibriumKind::Saddle
        | EquilibriumKind::SpaceSaddle(UnstableDimension::One | UnstableDimension::Two)
        | EquilibriumKind::SaddleFocus(UnstableDimension::One | UnstableDimension::Two) => SADDLE_COLOR,
        EquilibriumKind::Node(Stability::Stable)
        | EquilibriumKind::Spiral(Stability::Stable)
        | EquilibriumKind::FocusNode(Stability::Stable) => STABLE_COLOR,
        EquilibriumKind::Node(Stability::Unstable)
        | EquilibriumKind::Spiral(Stability::Unstable)
        | EquilibriumKind::FocusNode(Stability::Unstable) => UNSTABLE_COLOR,
        EquilibriumKind::LinearCenter | EquilibriumKind::ImaginaryPair | EquilibriumKind::Degenerate => {
            UNDECIDED_COLOR
        }
    }
}

/// The ranges of the system's state variables that `region` shows. In the plane: the xy
/// view's (the state is drawn on x and y, as its arrows are), or the 3D box's x and y (at
/// z = 0). In space: the 3D box only.
pub(super) fn state_ranges(equilibria: &Equilibria, region: Region) -> Option<Vec<Range>> {
    let in_plane = equilibria.dimension() == 2;
    match region {
        Region::ThreeD(bounds) => Some(bounds[..equilibria.dimension()].to_vec()),
        Region::Plane { plane: Plane::Xy, h_range, v_range } if in_plane => Some(vec![h_range, v_range]),
        Region::Plane { .. } => None,
    }
}

/// The equilibria of `plot`'s system in `ranges`: exact where F = 0 is solved (families enumerated), else the
/// search's; `true` when the list was cut, and how they were looked for.
pub(super) fn equilibria_in(
    plot: &Plot,
    equilibria: &Equilibria,
    ranges: &[Range],
) -> Option<(Vec<FoundEquilibrium>, bool, Sought)> {
    let verdict = plot.exact_equilibria()?;
    let far = matches!(&verdict, Verdict::Found(found)
        if found.value.points.iter().any(|p| !family_reaches_any_box(&p.at, &p.indices)));
    let sought = if far { Sought::Members } else { Sought::Exact };
    let exact = match verdict {
        Verdict::Found(found) => equilibria.exact_in_window(&found.value, ranges).ok(),
        Verdict::None(_) => Some((Vec::new(), false)),
        Verdict::CantTell(_) => None,
    };
    match exact {
        Some((points, cut)) => {
            // members left untried might be in the box
            let sought = if cut && points.is_empty() { Sought::Members } else { sought };
            Some((points, cut, sought))
        }
        None => {
            let found = equilibria.find(ranges).ok()?;
            let sought = match found.coverage {
                Coverage::All => Sought::Proven,
                Coverage::Some(_) => Sought::Search,
            };
            Some((found.points, found.truncated, sought))
        }
    }
}

/// Where a point of the state is drawn: (a, b, 0) in the plane, (a, b, c) in space.
pub(super) fn state_point(at: &[f64]) -> Point {
    std::array::from_fn(|i| at.get(i).copied().unwrap_or(0.0))
}

/// A dot at each equilibrium in the region, colored by its type, and its type above it.
/// With nothing to show, the note says so (and that it's approximate, for a search).
pub(super) fn equilibria_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Equilibria has its system");
    let ranges = state_ranges(equilibria, region)?;
    let (points, cut, sought) = equilibria_in(plot, equilibria, &ranges)?;
    let mut labels = Vec::new();
    for point in &points {
        let at = state_point(&point.at);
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
    let note = if points.is_empty() {
        let ranges: Vec<String> = equilibria
            .names
            .iter()
            .zip(&ranges)
            .map(|(name, r)| format!("{} ≤ {name} ≤ {}", format_g(r.0, 6), format_g(r.1, 6)))
            .collect();
        Some(nothing_in("equilibria", &ranges.join(", "), sought))
    } else if points.len() >= MAX_CRITICAL_POINTS && cut {
        Some(format!("more than {MAX_CRITICAL_POINTS} equilibria: the first {MAX_CRITICAL_POINTS} are shown"))
    } else {
        cut.then(|| "a family of equilibria: not every one in the box may be shown".to_string())
    };
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note })
}

/// How far a stable line's color is from its row's toward white.
const LIGHTER: f32 = 0.5;

/// The color of a stable line (dashed) on a row of color `row`: a lighter shade of it. An
/// unstable line is the row's color itself, solid (the user, 2026-12-22).
#[must_use]
pub fn stable_shade(row: Color) -> Color {
    row.map(|c| c + (1.0 - c) * LIGHTER)
}

/// Dashes along a stable line: this many pieces, every other one drawn.
const DASHES: usize = 14;

/// A segment from `a` to `b`, as line vertices: an unstable direction solid in `color`, a
/// stable one dashed in its lighter shade.
fn segment(vertices: &mut Vec<LineVertex>, a: Point, b: Point, stable: bool, color: Color) {
    let at = |s: f64| -> Point { std::array::from_fn(|i| a[i] + s * (b[i] - a[i])) };
    if stable {
        let shade = stable_shade(color);
        for k in (0..DASHES).step_by(2) {
            let (s0, s1) = (k as f64 / DASHES as f64, (k + 1) as f64 / DASHES as f64);
            vertices.extend([at(s0), at(s1)].map(|p| line_vertex(p, shade)));
        }
    } else {
        vertices.extend([at(0.0), at(1.0)].map(|p| line_vertex(p, color)));
    }
}

/// `eigenvectors` under an `equilibria` line: through each equilibrium with real
/// eigenvalues, a line along each eigenvector, unstable (λ > 0) solid in the row's color,
/// stable (λ < 0) dashed and lighter, reaching a sixth of the view's smallest side each way.
/// A complex pair has none.
pub(super) fn eigenvectors_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Eigenvectors has its system");
    let ranges = state_ranges(equilibria, region)?;
    let (points, _, _) = equilibria_in(plot, equilibria, &ranges)?;
    let reach = ranges.iter().fold(f64::INFINITY, |side, r| side.min(r.1 - r.0)) / 6.0;
    let mut vertices = Vec::new();
    for point in &points {
        let middle = state_point(&point.at);
        if !point_shown(middle, region) {
            continue;
        }
        for direction in equilibria.directions(&point.at) {
            let v = state_point(&direction.vector);
            let length = v.iter().fold(0.0f64, |l, c| l.hypot(*c));
            if !(length > 0.0 && length.is_finite()) || direction.value == 0.0 {
                continue;
            }
            let half = v.map(|c| reach * c / length);
            let a = std::array::from_fn(|i| middle[i] - half[i]);
            let b = std::array::from_fn(|i| middle[i] + half[i]);
            segment(&mut vertices, a, b, direction.value < 0.0, plot.color());
        }
    }
    Some(Mesh { shape: Shape::Lines(vertices), labels: Vec::new(), note: None })
}

/// Steps of a stable separatrix per dash (and per gap): its steps are all about the same
/// length, a 300th of the window's side.
const STEPS_PER_DASH: usize = 6;

/// `separatrices` under an `equilibria` line: each saddle's one-dimensional manifolds in
/// the region (both of a planar saddle's; in space the one that is a curve), unstable solid
/// in the row's color, stable dashed and lighter (the mockup's C). At most
/// `MAX_SEPARATRIX_SADDLES` saddles are traced.
pub(super) fn separatrices_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let equilibria = plot.equilibria_of().expect("a Plot with PlotKind::Separatrices has its system");
    let ranges = state_ranges(equilibria, region)?;
    let (points, _, _) = equilibria_in(plot, equilibria, &ranges)?;
    let at: Vec<Vec<f64>> = points.iter().map(|p| p.at.clone()).collect();
    let saddles =
        points.iter().filter(|p| p.kind.has_separatrices() && point_shown(state_point(&p.at), region));
    let mut vertices = Vec::new();
    for saddle in saddles.take(MAX_SEPARATRIX_SADDLES) {
        let others: Vec<Vec<f64>> = at.iter().filter(|&p| *p != saddle.at).cloned().collect();
        for branch in equilibria.separatrices(&saddle.at, &others, &ranges) {
            let color = if branch.stable { stable_shade(plot.color()) } else { plot.color() };
            for (k, pair) in branch.points.windows(2).enumerate() {
                if branch.stable && (k / STEPS_PER_DASH) % 2 == 1 {
                    continue;
                }
                vertices.extend([&pair[0], &pair[1]].map(|p| line_vertex(state_point(p), color)));
            }
        }
    }
    Some(Mesh { shape: Shape::Lines(vertices), labels: Vec::new(), note: None })
}
