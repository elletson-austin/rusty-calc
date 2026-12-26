//! Critical points: a dot where ∇f = 0 with its verdict beside it (docs/design/
//! critical-points.md). A mesh like the others, so it is built when the plot or the region
//! changes (the frame's cache), never every frame; in 2D the region is the sampling window,
//! so panning inside it doesn't search again.

use super::{Label, Mesh, Place, Region, Shape, point_shown, search_ranges};
use document::{Plot, format_g};
use mathcore::{
    Coverage, CriticalCurves, CriticalPoint, CriticalPoints, CriticalSurface, MAX_CRITICAL_POINTS, Point,
    Verdict, verdict_word,
};

/// Dots on the surface (3D, at (x, y, f(x, y))) or on the contours (2D, flat in the plane),
/// each labelled `max`, `min`, `saddle` or `test fails`. The search covers the line's guards
/// (`search_ranges`), else the region's range of each input. With nothing to show, the note says so.
pub(super) fn critical_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let surface = plot.equation().expect("a Plot with PlotKind::Critical has an equation");
    // a surface the partials can't be worked out for is refused when the plot is made
    let search = CriticalSurface::new(surface).ok()?;
    let [a, b] = search.inputs;
    let (x, y) = search_ranges(plot, search.inputs, region)?;
    // the exact points inside the window when ∇f = 0 can be solved exactly (families
    // enumerated over it), none when it proves there are none, else the numeric search
    let exact = match plot.exact_critical()? {
        Verdict::Found(found) => search.exact_in_window(&found.value, x, y).ok(),
        Verdict::None(_) => Some((Vec::new(), false)),
        Verdict::CantTell(_) => None,
    };
    let found = match &exact {
        Some((points, cut)) => CriticalPoints {
            points: points
                .iter()
                .map(|p| CriticalPoint { at: p.at, value: p.value, verdict: p.verdict.clone() })
                .collect(),
            truncated: *cut,
            curves: CriticalCurves::default(),
            coverage: Coverage::All,
        },
        None => search.find(x, y).ok()?,
    };
    let approximate = if exact.is_some() { "" } else { ", approximate" };
    let mut labels = Vec::new();
    for point in &found.points {
        let mut at: Point = [0.0; 3];
        at[a.index()] = point.at[0];
        at[b.index()] = point.at[1];
        if let Region::ThreeD(_) = region {
            at[surface.output.index()] = point.value; // on the surface; flat in a plane
        }
        if !point_shown(at, region) {
            continue;
        }
        labels.push(Label { text: String::new(), anchor: at, color: plot.color(), place: Place::Dot });
        let text = verdict_word(&point.verdict).to_string();
        labels.push(Label { text, anchor: at, color: plot.color(), place: Place::AboveLeft });
    }
    let curve = found.curves.reason(&surface.output.to_string(), found.points.is_empty());
    let note = if let Some(why) = curve {
        Some(format!("can't tell: {why}"))
    } else if found.points.is_empty() {
        let range = format!(
            "{} ≤ {a} ≤ {}, {} ≤ {b} ≤ {}",
            format_g(x.0, 6),
            format_g(x.1, 6),
            format_g(y.0, 6),
            format_g(y.1, 6)
        );
        // the exact points are listed as they always were; a search's words say whether it
        // proved there are none, and if not, why
        Some(match (&exact, &found.coverage) {
            (Some(_), _) => format!("no critical points found in {range}"),
            (None, Coverage::All) => format!("no critical points in {range}"),
            (None, Coverage::Some(why)) => {
                format!("no critical points found in {range}{approximate}: {why}")
            }
        })
    } else {
        found.truncated.then(|| {
            format!(
                "more than {MAX_CRITICAL_POINTS} critical points: the first {MAX_CRITICAL_POINTS} are shown"
            )
        })
    };
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels, note })
}
