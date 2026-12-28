//! The legend of a view, as data. In 3D (`surface_legend`): a row per surface, with a
//! modulus surface's key of hues, and at the cursor's point on a surface a header and each
//! z = f(x, y)'s value. In 2D: a header at the cursor, then one row per plot (its
//! color, its formula, its value at the cursor). Pure: same arguments, same legend. The app
//! paints it as a panel in the top-right corner (docs/design/view-2d.md, decision 2); the
//! hover readout and the curves' names are this one panel.
//!
//! ```text
//! x = 1.60                 the cursor, rounded to what one pixel can show
//! ── 2 sin x       1.9994   a curve's y at the cursor's x
//! ── x² + y² = 25      —    an equation has no one value there
//! ```
//!
//! The formula is the plot's label as text. Typesetting it (decision 3) is the app's seam:
//! it paints `LegendRow::formula`, and can hand the same text to the `typeset` crate.

use document::{Color, MAX_PLOT_COST, ObjectId, Plane, Plot, PlotKind, format_g};
use mathcore::{Axis, Coloring, Ending};

use crate::meshes::curve_axis_in_plane;
use crate::meshes::orbit::complex_text;
use crate::meshes::region_test;
use crate::picking::SurfacePoint;
use crate::pictures::{PictureBar, domain_bar, modulus_bar, picture_bar};
use crate::readout::{PlanePoint, fixed, reading_at, round_to, significant};

/// A row's value when the plot has none at the cursor (an equation, or undefined there).
pub const NO_VALUE: &str = "—";

/// The most rows; the rest are summed up in one last row.
pub const MAX_LEGEND_ROWS: usize = 12;

/// The color of the "and n more" row (the text is grey).
const MORE_COLOR: Color = [0.6; 3];

#[derive(Debug, Clone, PartialEq)]
pub struct LegendRow {
    /// The plot's color: the short line before its formula.
    pub color: Color,
    /// What to show for the plot: its label (`y = x^2/4`, `contour z = x*y`).
    pub formula: String,
    /// Right-aligned. `Some("—")`: no value at the cursor. `None`: the cursor is off the view,
    /// so no value is shown at all.
    pub value: Option<String>,
    /// A point on the plot to mark with a dot (a curve at the cursor's x).
    pub marker: Option<PlanePoint>,
    /// Under the row, for a map's picture: what its colors mean.
    pub picture: Option<LegendPicture>,
}

/// A picture's part of the legend.
#[derive(Debug, Clone, PartialEq)]
pub struct LegendPicture {
    pub bar: PictureBar,
    /// The point of the cell under the cursor and how its run ends: `c = -0.75 + 0.1i:
    /// leaves after 12 steps`. `None` with the cursor off the points.
    pub at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Legend {
    /// `x = 1.60` (and `y = 0.75` when a plot's value depends on it): the cursor. `None` when
    /// the cursor is off the view.
    pub header: Option<String>,
    pub rows: Vec<LegendRow>,
}

/// The legend for `plots` in `plane`. `cursor` is the point under the mouse and `step`, the
/// size of one pixel in world units, or `None` when the mouse is off the view: then the
/// rows have their formulas and no values, and there is no header.
///
/// With a cursor, the point is first rounded to the digits that `step` can resolve, and every
/// value is computed at that rounded point, so the numbers shown agree with each other.
#[must_use]
pub fn legend<'a>(
    plots: impl IntoIterator<Item = &'a Plot>,
    plane: Plane,
    cursor: Option<(PlanePoint, f64)>,
) -> Legend {
    let (h_axis, v_axis, _) = plane.axes();
    let at = cursor.map(|((h, v), step)| {
        let decimals = (-step.log10() - 1e-9).ceil().max(0.0) as usize;
        (decimals, round_to(h, decimals), round_to(v, decimals))
    });

    let mut rows = Vec::new();
    let mut hidden = 0;
    let mut needs_v = false;
    for plot in plots {
        if rows.len() == MAX_LEGEND_ROWS {
            hidden += 1;
            continue;
        }
        let reading = at.and_then(|(_, h, v)| reading_at(plot, plane, h, v));
        needs_v |= reading.is_some() && depends_on_v(plot, plane, v_axis);
        let picture = picture_of(plot, plane, at.map(|(_, h, v)| [h, v]));
        needs_v |= picture.as_ref().is_some_and(|p| p.at.is_some());
        let value = at
            .filter(|_| picture.is_none())
            .map(|_| reading.as_ref().and_then(|r| r.value.clone()).unwrap_or_else(|| NO_VALUE.to_string()));
        rows.push(LegendRow {
            picture,
            color: plot.color(),
            formula: plot.label(),
            value,
            marker: reading.and_then(|r| r.marker),
        });
    }
    if hidden > 0 {
        rows.push(more(hidden));
    }

    let header = at.map(|(decimals, h, v)| {
        let mut header = format!("{h_axis} = {}", fixed(h, decimals));
        if needs_v {
            header.push_str(&format!(",  {v_axis} = {}", fixed(v, decimals)));
        }
        header
    });
    Legend { header, rows }
}

fn more(hidden: usize) -> LegendRow {
    LegendRow {
        color: MORE_COLOR,
        formula: format!("… and {hidden} more"),
        value: None,
        marker: None,
        picture: None,
    }
}

/// The 3D view's legend: a row for each surface among `plots` (those drawn), a modulus
/// surface's with its hues' key. With the cursor on a surface (`picked`): a header with its
/// (x, y), each z = f(x, y)'s row its z there, and the hovered modulus surface its value.
#[must_use]
pub fn surface_legend<'a>(
    plots: impl IntoIterator<Item = (ObjectId, &'a Plot)>,
    picked: Option<SurfacePoint>,
) -> Legend {
    let mut surfaces = plots
        .into_iter()
        .filter(|(_, plot)| matches!(plot.kind(), PlotKind::Surface { .. }) || plot.coloring_of().is_some());
    let rows = surfaces.by_ref().take(MAX_LEGEND_ROWS).map(|(id, plot)| {
        let picture = plot.coloring_of().map(|coloring| {
            let at = picked.filter(|p| p.id == id).map(|p| value_at(coloring, p.at));
            LegendPicture { bar: modulus_bar(coloring.name()), at }
        });
        let value = picked.and_then(|p| height_at(plot, p.at));
        LegendRow { color: plot.color(), formula: plot.label(), value, marker: None, picture }
    });
    let mut rows: Vec<LegendRow> = rows.collect();
    let hidden = surfaces.count();
    if hidden > 0 {
        rows.push(more(hidden));
    }
    let header = picked.map(|p| {
        let [x, y] = [0, 1].map(|i| fixed(p.at[i], p.decimals[i]));
        format!("x = {x},  y = {y}")
    });
    Legend { header, rows }
}

/// The z of a graph z = f(x, y) over `at`, as the 2D legend writes a surface's value; its
/// sign for no value where the graph is undefined or outside its restriction. `None` for
/// every other plot: it has no one z there.
fn height_at(plot: &Plot, at: [f64; 2]) -> Option<String> {
    if !matches!(plot.kind(), PlotKind::Surface { .. }) {
        return None;
    }
    let eq = plot.function().filter(|eq| eq.output == Axis::Z)?;
    let args: Vec<f64> = eq.inputs.iter().map(|a| at[a.index()]).collect();
    let z = eq.eval(&args);
    let outside = region_test(plot).is_some_and(|m| m([at[0], at[1], z]) > 0.0);
    Some(if z.is_finite() && !outside { significant(z) } else { NO_VALUE.to_string() })
}

/// The bar of a map's picture, which only the xy view draws, and what the cursor's point
/// does, worked out here on the CPU. Never "in the set": no number of steps proves that.
fn picture_of(plot: &Plot, plane: Plane, cursor: Option<[f64; 2]>) -> Option<LegendPicture> {
    if let Some(coloring) = plot.coloring_of() {
        return values_of(coloring, plane, cursor);
    }
    let run = plot.orbit_of()?;
    let picture = run.picture()?;
    if !matches!(plane, Plane::Xy) || picture.shader().is_err() || !picture.grid().resolvable() {
        return None;
    }
    let steps = picture.steps() as u32;
    let at = cursor.and_then(|cursor| {
        let grid = picture.grid();
        let (i, j) = grid.cell(cursor)?;
        let point = grid.point(i, j);
        let written = format!("{} = {}", picture.name(), complex_text(point));
        // followed again on every frame the cursor moves: within a drawing's cost only
        if picture.steps() as f64 * run.map().cost() > MAX_PLOT_COST {
            return Some(format!("{written}: too many steps of this map to follow here"));
        }
        let ends = match picture.ending_at(point) {
            Ending::Left(k) => format!("leaves after {k} step{}", if k == 1 { "" } else { "s" }),
            Ending::GoesOn(n) => format!("still inside after {n} step{}", if n == 1 { "" } else { "s" }),
        };
        Some(format!("{written}: {ends}"))
    });
    Some(LegendPicture { bar: picture_bar(steps), at })
}

/// The key of a domain coloring, and at the cursor's cell its point and value:
/// `c = 1 + 1i: w = 1 + 2i, |w| = 2.23607, arg = 1.10715`.
fn values_of(coloring: &Coloring, plane: Plane, cursor: Option<[f64; 2]>) -> Option<LegendPicture> {
    if !matches!(plane, Plane::Xy) || coloring.shader().is_err() || !coloring.grid().resolvable() {
        return None;
    }
    let at = cursor.and_then(|cursor| {
        let grid = coloring.grid();
        let (i, j) = grid.cell(cursor)?;
        Some(value_at(coloring, grid.point(i, j)))
    });
    Some(LegendPicture { bar: domain_bar(), at })
}

/// A coloring's value at a point of the plane, as the legend says it.
fn value_at(coloring: &Coloring, point: [f64; 2]) -> String {
    let written = format!("{} = {}", coloring.points(), complex_text(point));
    let [re, im] = coloring.at(point);
    let name = coloring.name();
    if !(re.is_finite() && im.is_finite()) {
        return format!("{written}: {name} has no value");
    }
    format!(
        "{written}: {name} = {}, |{name}| = {}, arg = {}",
        complex_text([re, im]),
        format_g(re.hypot(im), 6),
        format_g(im.atan2(re), 6)
    )
}

/// Whether the plot's reading at the cursor depends on the cursor's vertical coordinate.
fn depends_on_v(plot: &Plot, plane: Plane, v_axis: Axis) -> bool {
    match plot.kind() {
        PlotKind::Curve => {
            plot.function().and_then(|eq| curve_axis_in_plane(eq, plane)).is_some_and(|axis| axis == v_axis)
        }
        PlotKind::Surface { .. } | PlotKind::Contour { .. } | PlotKind::Arrows { .. } | PlotKind::Slopes => {
            true
        }
        PlotKind::Parametric
        | PlotKind::Point
        | PlotKind::Arrow
        | PlotKind::Critical
        | PlotKind::Extrema
        | PlotKind::Solution
        | PlotKind::Orbit
        | PlotKind::Domain
        | PlotKind::Particles
        | PlotKind::Grid
        | PlotKind::Morph
        | PlotKind::Eigen
        | PlotKind::Equilibria
        | PlotKind::Eigenvectors
        | PlotKind::Separatrices
        | PlotKind::Roots => false,
    }
}
