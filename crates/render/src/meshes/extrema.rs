//! Extrema on a constraint curve: the curve g = c, and a dot with a word (max, min, neither,
//! singular) at each point where Lagrange's condition holds (docs/design/
//! constrained-extrema.md). A mesh like the others, built when the plot or the region
//! changes (the frame's cache); in 2D the region is the sampling window.

use super::{Label, Mesh, Place, Region, Shape, lines, point_shown, search_ranges};
use document::{Plot, format_g};
use mathcore::{
    ConstrainedExtrema, ConstrainedPoint, ConstrainedSurface, MAX_CONSTRAINED_POINTS, Point, SingularPoint,
    Verdict, constrained_word, curve_of_extrema,
};

/// The constraint curve, on the surface in 3D (at (x, y, f(x, y))) and flat in the plane in
/// 2D, with a labelled dot at each extremum candidate. A note says when nothing was found
/// or the list was cut.
pub(super) fn extrema_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let search = plot.extrema_of().expect("a Plot with PlotKind::Extrema has a search");
    let [a, b] = search.inputs;
    let (x, y) = search_ranges(plot, search.inputs, region)?;
    // the exact points inside the window when the equations can be solved exactly (families
    // enumerated over it), none when it proves there are none, else the numeric search
    let exact = match search.exact() {
        Ok(Verdict::Found(found)) => search.exact_in_window(&found.value, x, y).ok(),
        Ok(Verdict::None(_)) => Some((Vec::new(), false)),
        Ok(Verdict::CantTell(_)) | Err(_) => None,
    };
    let found = match &exact {
        Some((points, cut)) => ConstrainedExtrema {
            curves: Vec::new(),
            points: points
                .iter()
                .filter_map(|p| {
                    p.verdict.clone().map(|verdict| ConstrainedPoint {
                        at: p.at,
                        value: p.value,
                        lambda: 0.0,
                        verdict,
                    })
                })
                .collect(),
            singular: points
                .iter()
                .filter(|p| p.verdict.is_none())
                .map(|p| SingularPoint { at: p.at, value: p.value })
                .collect(),
            truncated: *cut,
        },
        None => search.find(x, y).ok()?,
    };
    let place = |at: [f64; 2]| -> Point {
        let mut p: Point = [0.0; 3];
        p[a.index()] = at[0];
        p[b.index()] = at[1];
        if let Region::ThreeD(_) = region {
            p[search.surface.output.index()] = search.value(at); // on the surface; flat in a plane
        }
        p
    };
    let mut vertices: Vec<Point> = Vec::new();
    for [p, q] in search.curve(x, y) {
        let (p, q) = (place(p), place(q));
        if point_shown(p, region) && point_shown(q, region) {
            vertices.extend([p, q]);
        }
    }
    let mut mesh = lines(&vertices, plot.color()).unwrap_or_else(|| Mesh::new(Shape::Lines(Vec::new())));
    let mut dot = |at: [f64; 2], word: &str| {
        let anchor = place(at);
        if point_shown(anchor, region) {
            mesh.labels.push(Label { text: String::new(), anchor, color: plot.color(), place: Place::Dot });
            mesh.labels.push(Label {
                text: word.to_string(),
                anchor,
                color: plot.color(),
                place: Place::AboveLeft,
            });
        }
    };
    for point in &found.points {
        dot(point.at, constrained_word(&point.verdict));
    }
    for SingularPoint { at, .. } in &found.singular {
        dot(*at, "singular");
    }
    let approximate = if exact.is_some() { "" } else { ", approximate" };
    mesh.note = note(search, &found, (x, y), approximate);
    Some(mesh)
}

/// What to tell the user about the search: nothing found, or the list cut.
fn note(
    search: &ConstrainedSurface,
    found: &ConstrainedExtrema,
    (x, y): ((f64, f64), (f64, f64)),
    approximate: &str,
) -> Option<String> {
    let [a, b] = search.inputs;
    let none = found.points.is_empty() && found.singular.is_empty();
    if !found.curves.is_empty() {
        let name = search.surface.output.to_string();
        let why = curve_of_extrema(&name, &found.curves, "a curve", none);
        Some(format!("can't tell: {}", why.detail))
    } else if none {
        Some(format!(
            "no extrema found on {} in {} ≤ {a} ≤ {}, {} ≤ {b} ≤ {}{approximate}",
            search.constraint,
            format_g(x.0, 6),
            format_g(x.1, 6),
            format_g(y.0, 6),
            format_g(y.1, 6)
        ))
    } else {
        found.truncated.then(|| {
            format!(
                "more than {MAX_CONSTRAINED_POINTS} extrema: the first {MAX_CONSTRAINED_POINTS} are shown"
            )
        })
    }
}
