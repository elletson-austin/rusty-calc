//! Picking in the 3D view: what's under the cursor. Pure, like the rest of `render`.
//!
//! ```text
//! ray_at(frame, cursor)               the line of sight under the cursor
//! dot_at(doc, frame, cursor)          the tangent plane whose dot is under it, if any
//! dragged_point(tangent, ray, box)    where its point goes: on its surface under the
//!                                     cursor, or else level with where it is
//! surface_hit(ray, box, height)       where the ray first meets z = height(x, y)
//! value_under(plots, frame, cursor)   the nearest surface's point under the cursor
//! round_for_view(value, span)         rounded to what one pixel shows
//! ```

use document::{Document, MAX_PLOT_COST, ObjectId, Plot, PlotKind};
use glam::{DVec3, DVec4};
use mathcore::{Axis, Equation, Tangent};

use crate::meshes::curve_axis_in_plane;

use crate::frame::Frame;
use crate::meshes::{Bounds, Range, Region, point_shown, region_test, sampled_rect};
use crate::readout::plane_point;

/// How near (in points) the pointer must be to a dot to grab it.
pub const DOT_GRAB_RADIUS: f64 = 8.0;

/// Steps along the ray when looking for the surface (then bisection finds it exactly).
const SURFACE_STEPS: usize = 400;
/// Steps along the ray under the cursor over a surface (a modulus surface's poles are thin):
/// at most this many, and fewer for a slow value.
const PICK_STEPS: u64 = 1000;
/// With fewer steps than this the value is too slow to read at the cursor, which is looked
/// for again on every frame: a tenth of what drawing may take.
const LEAST_PICK_STEPS: u64 = 100;
/// Halvings when narrowing in on the surface: far below any pixel.
const BISECTIONS: usize = 60;
/// How far off a graph a crossing may be, as a part of the box's side: farther, the ray passed
/// between two sheets of a jump or a pole, where there's no surface.
const ON_SURFACE: f64 = 1e-6;

/// A ray: where it starts (on the near plane), and its direction (not normalized).
pub type Ray = (DVec3, DVec3);

/// The line of sight under `screen` (points from the view's top left), from the near
/// plane away from the camera. Works for both projections.
#[must_use]
pub fn ray_at(frame: &Frame, screen: (f64, f64)) -> Option<Ray> {
    let (width, height) = frame.size;
    let (x, y) = (2.0 * screen.0 / width - 1.0, 1.0 - 2.0 * screen.1 / height);
    let inverse = frame.view_proj.inverse();
    let unproject = |depth: f64| {
        let p = inverse * DVec4::new(x, y, depth, 1.0);
        (p.w.abs() > 1e-300).then(|| p.truncate() / p.w)
    };
    let (near, far) = (unproject(0.0)?, unproject(1.0)?);
    let direction = far - near;
    (near.is_finite() && direction.is_finite() && direction.length() > 0.0).then_some((near, direction))
}

/// The plot whose dot is under `screen`: the nearest within `DOT_GRAB_RADIUS`, among dots
/// that are drawn here. Those are a point's dot (see `point_shown`), and a tangent plane's
/// point of contact in 3D, inside the box.
#[must_use]
pub fn dot_at(doc: &Document, frame: &Frame, screen: (f64, f64)) -> Option<ObjectId> {
    doc.visible_plots()
        .filter_map(|(id, plot)| {
            let dot = handle_position(plot, frame.region)?;
            let (x, y) = frame.world_to_screen(dot)?;
            let distance = (x - screen.0).hypot(y - screen.1);
            (distance <= DOT_GRAB_RADIUS).then_some((id, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Where a plot's draggable dot is drawn in `region`, if it has one there.
fn handle_position(plot: &document::Plot, region: Region) -> Option<[f64; 3]> {
    if let Some(p) = plot.position() {
        return point_shown(p, region).then_some(p);
    }
    let tangent = plot.tangent_plane()?;
    let contact = tangent.contact();
    match (&tangent.surface.inputs[..], region) {
        // a tangent plane: in 3D only
        (&[_, _], Region::ThreeD(_)) => point_shown(contact, region).then_some(contact),
        (&[_, _], Region::Plane { .. }) => None,
        // a tangent line: wherever its curve is drawn
        (&[a], Region::Plane { plane, .. }) => {
            let curve_here = curve_axis_in_plane(&tangent.surface, plane) == Some(a);
            (curve_here && point_shown(contact, region)).then_some(contact)
        }
        (&[_], Region::ThreeD(_)) => point_shown(contact, region).then_some(contact),
        _ => unreachable!("a tangent's graph has 1 or 2 inputs"),
    }
}

/// Where a tangent plane's point goes when its dot is dragged under `ray`, in its surface's
/// input axes: where the ray first meets the surface inside the box; or, if it doesn't,
/// where it meets the level plane through the point (so the dot can still be dragged
/// across empty space); kept inside the box. `None` if neither works (the ray looks away).
#[must_use]
pub fn dragged_point(tangent: &Tangent, ray: Ray, bounds: Bounds) -> Option<[f64; 2]> {
    let [a, b] = tangent.surface.inputs[..] else { unreachable!("a tangent plane's surface has 2 inputs") };
    let (ai, bi, out) = (a.index(), b.index(), tangent.surface.output.index());
    let (origin, direction) = ray;
    let at = |t: f64| origin + direction * t;
    // how far above the surface the ray is at t (NaN where the surface is undefined)
    let above = |t: f64| {
        let p = at(t);
        p[out] - tangent.surface.eval(&[p[ai], p[bi]])
    };
    let clamp = |p: DVec3| [p[ai].clamp(bounds[ai].0, bounds[ai].1), p[bi].clamp(bounds[bi].0, bounds[bi].1)];

    if let Some(span) = clip_to_box(ray, bounds) {
        let finite = |t: f64| Some(above(t)).filter(|h| h.is_finite()).unwrap_or(f64::NAN);
        if let Some(t) = first_crossing(finite, span, SURFACE_STEPS, |_| true) {
            return Some(clamp(at(t)));
        }
    }
    // the level plane through the point: out = height
    if direction[out].abs() < 1e-12 {
        return None;
    }
    let t = (tangent.height - origin[out]) / direction[out];
    (t > 0.0 && t.is_finite()).then(|| clamp(at(t)))
}

/// Where `above` first changes side of 0 between t0 and t1, looked for in `steps` steps and
/// then halved down; NaN is no side. A change `accept` refuses is passed over.
fn first_crossing(
    above: impl Fn(f64) -> f64,
    (t0, t1): (f64, f64),
    steps: usize,
    accept: impl Fn(f64) -> bool,
) -> Option<f64> {
    let step = (t1 - t0) / steps as f64;
    let mut previous = (t0, above(t0));
    for i in 1..=steps {
        let t = t0 + step * i as f64;
        let here = above(t);
        if !previous.1.is_nan() && !here.is_nan() && (previous.1 <= 0.0) != (here <= 0.0) {
            let (mut lo, mut hi) = (previous.0, t);
            for _ in 0..BISECTIONS {
                let mid = (lo + hi) / 2.0;
                if (above(mid) <= 0.0) == (previous.1 <= 0.0) { lo = mid } else { hi = mid }
            }
            let found = (lo + hi) / 2.0;
            if accept(found) {
                return Some(found);
            }
        }
        previous = (t, here);
    }
    None
}

/// Where `ray` first meets the surface z = `height`(x, y) over the rectangle `over`, inside
/// the box: how far along the ray, and (x, y). No surface where `height` is NaN; an infinite
/// height is above every point.
#[must_use]
pub fn surface_hit(
    ray: Ray,
    bounds: Bounds,
    over: [Range; 2],
    height: impl Fn(f64, f64) -> f64,
    steps: usize,
) -> Option<(f64, [f64; 2])> {
    let span = clip_to_box(ray, [over[0], over[1], bounds[2]])?;
    let (origin, direction) = ray;
    let above = |t: f64| {
        let p = origin + direction * t;
        p.z - height(p.x, p.y)
    };
    let t = first_crossing(above, span, steps, |_| true)?;
    let p = origin + direction * t;
    Some((t, [p.x, p.y]))
}

/// The point of a surface under the cursor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfacePoint {
    pub id: ObjectId,
    /// (x, y) of the point ((Re, Im) over a modulus surface), rounded to what a pixel shows:
    /// values are worked out here.
    pub at: [f64; 2],
    /// The decimals a pixel shows of x and of y: how `at` is written.
    pub decimals: [usize; 2],
    /// Where it is on the surface, unrounded.
    pub on: [f64; 3],
}

/// The point under `screen` of the nearest surface among `plots`, in 3D: a graph z = f(x, y),
/// a tangent plane or a modulus surface. Other surfaces aren't found by the cursor.
#[must_use]
pub fn value_under<'a>(
    plots: impl IntoIterator<Item = (ObjectId, &'a Plot)>,
    frame: &Frame,
    screen: (f64, f64),
) -> Option<SurfacePoint> {
    let Region::ThreeD(bounds) = frame.region else {
        return None;
    };
    let ray = ray_at(frame, screen)?;
    plots
        .into_iter()
        .filter_map(|(id, plot)| {
            let (t, on) = if plot.coloring_of().is_some() {
                modulus_hit(plot, ray, bounds)?
            } else {
                graph_hit(plot, ray, bounds)?
            };
            let decimals = [0, 1].map(|i| decimals_for(bounds[i].1 - bounds[i].0));
            let at = [0, 1].map(|i| round_for_view(on[i], bounds[i].1 - bounds[i].0));
            Some((t, SurfacePoint { id, at, decimals, on }))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, point)| point)
}

/// How many steps along the ray a value this costly gets; `None` if too few to read it.
fn pick_steps(cost_per_point: f64) -> Option<usize> {
    let steps = ((MAX_PLOT_COST / 10.0 / cost_per_point.max(1.0)) as u64).min(PICK_STEPS);
    (steps >= LEAST_PICK_STEPS).then_some(steps as usize)
}

/// Where `ray` first meets a modulus surface: how far along, and the point.
fn modulus_hit(plot: &Plot, ray: Ray, bounds: Bounds) -> Option<(f64, [f64; 3])> {
    let coloring = plot.coloring_of()?;
    let steps = pick_steps(coloring.cost())?;
    let height = |x, y| {
        let [re, im] = coloring.at([x, y]);
        re.hypot(im)
    };
    let over = sampled_rect(coloring, bounds)?;
    let (t, [x, y]) = surface_hit(ray, bounds, over, height, steps)?;
    Some((t, [x, y, height(x, y)]))
}

/// The graph the cursor finds on this plot: z = f(x, y), or a tangent plane. `None` for
/// every other plot.
fn picked_graph(plot: &Plot) -> Option<&Equation> {
    if !matches!(plot.kind(), PlotKind::Surface { .. }) {
        return None;
    }
    plot.function().filter(|eq| eq.output == Axis::Z || plot.tangent_plane().is_some())
}

/// Where `ray` first meets a graph inside the box and the plot's restriction.
fn graph_hit(plot: &Plot, ray: Ray, bounds: Bounds) -> Option<(f64, [f64; 3])> {
    let eq = picked_graph(plot)?;
    let steps = pick_steps(eq.cost_per_point())?;
    let [a, b] = eq.inputs[..] else { unreachable!("a surface's graph has 2 inputs") };
    let (a, b, out) = (a.index(), b.index(), eq.output.index());
    let outside = region_test(plot);
    let (origin, direction) = ray;
    let at = |t: f64| origin + direction * t;
    // the graph's point over the ray's, NaN where the surface isn't
    let on_graph = |t: f64| {
        let mut p = at(t).to_array();
        p[out] = eq.eval(&[p[a], p[b]]);
        if outside.as_ref().is_some_and(|m| m(p) > 0.0) {
            p[out] = f64::NAN;
        }
        p
    };
    let above = |t: f64| at(t)[out] - on_graph(t)[out];
    let close = ON_SURFACE * (bounds[out].1 - bounds[out].0);
    let span = clip_to_box(ray, bounds)?;
    let t = first_crossing(above, span, steps, |t| above(t).abs() <= close)?;
    Some((t, on_graph(t)))
}

/// The part of the ray inside the box, as (t at entry, t at exit), if it passes through.
fn clip_to_box((origin, direction): Ray, bounds: Bounds) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for i in 0..3 {
        let (lo, hi) = bounds[i];
        if direction[i].abs() < 1e-300 {
            if !(lo..=hi).contains(&origin[i]) {
                return None;
            }
            continue;
        }
        let (ta, tb) = ((lo - origin[i]) / direction[i], (hi - origin[i]) / direction[i]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    (t0 < t1 && t1.is_finite()).then_some((t0, t1))
}

/// What dragging a handle to the cursor does to its plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// A tangent plane's point, in its surface's input axes.
    TangentPoint([f64; 2]),
    /// A tangent line's point, along its curve's input axis.
    TangentLine(f64),
    /// A point's new position.
    Point([f64; 3]),
}

/// Where dragging plot `id`'s handle to `screen` moves it, rounded to what a pixel shows.
/// `None` if `id` has no handle here, or the cursor gives no answer.
///
/// - A tangent plane's point follows its surface under the cursor (3D).
/// - A point in a 2D view goes under the cursor: its two in-plane coordinates change.
/// - A point in 3D slides on the level plane through it: x and y change, z stays (the
///   viewport moves z with the scroll wheel; see `lifted`).
pub fn drag_to(doc: &Document, frame: &Frame, id: ObjectId, screen: (f64, f64)) -> Option<Move> {
    let plot = doc.plot(id)?;
    if let Some(p) = plot.position() {
        return match frame.region {
            Region::Plane { plane, h_range, v_range } => {
                let (h, v) = plane_point(screen, frame.size, h_range, v_range);
                let (h_axis, v_axis, _) = plane.axes();
                let mut moved = p;
                moved[h_axis.index()] = round_for_view(h, h_range.1 - h_range.0);
                moved[v_axis.index()] = round_for_view(v, v_range.1 - v_range.0);
                Some(Move::Point(moved))
            }
            Region::ThreeD(bounds) => {
                let (origin, direction) = ray_at(frame, screen)?;
                if direction.z.abs() < 1e-12 {
                    return None; // looking level: the plane is edge-on
                }
                let t = (p[2] - origin.z) / direction.z;
                let hit = origin + direction * t;
                if !(t > 0.0 && hit.is_finite()) {
                    return None;
                }
                let along = |i: usize, value: f64| {
                    let (lo, hi) = bounds[i];
                    round_for_view(value.clamp(lo, hi), hi - lo)
                };
                Some(Move::Point([along(0, hit.x), along(1, hit.y), p[2]]))
            }
        };
    }
    let tangent = plot.tangent_plane()?;
    if let [a] = tangent.surface.inputs[..] {
        return along_curve(tangent, a, frame, screen).map(Move::TangentLine);
    }
    let Region::ThreeD(bounds) = frame.region else {
        return None;
    };
    let [u, v] = dragged_point(tangent, ray_at(frame, screen)?, bounds)?;
    let [a, b] = tangent.surface.inputs[..] else { unreachable!("a tangent plane's surface has 2 inputs") };
    let span = |axis: mathcore::Axis| bounds[axis.index()].1 - bounds[axis.index()].0;
    Some(Move::TangentPoint([round_for_view(u, span(a)), round_for_view(v, span(b))]))
}

/// Samples along a curve when looking for the point nearest the cursor, then the best two
/// are narrowed down to well below a pixel.
const CURVE_PICK_SAMPLES: usize = 400;
const CURVE_PICK_REFINES: usize = 40;

/// Where a tangent line's point goes when dragged to `screen`: the input (along `axis`)
/// whose point on the curve lands nearest the cursor on screen, over the part of the curve
/// that's drawn (the box in 3D, the visible range in 2D). Rounded to what a pixel shows.
fn along_curve(tangent: &Tangent, axis: mathcore::Axis, frame: &Frame, screen: (f64, f64)) -> Option<f64> {
    let (lo, hi) = match frame.region {
        Region::ThreeD(bounds) => bounds[axis.index()],
        Region::Plane { plane, h_range, v_range } => {
            if curve_axis_in_plane(&tangent.surface, plane) != Some(axis) {
                return None;
            }
            if axis == plane.axes().0 { h_range } else { v_range }
        }
    };
    let curve = &tangent.surface;
    let distance = |u: f64| {
        let mut p = [0.0; 3];
        p[axis.index()] = u;
        p[curve.output.index()] = curve.eval(&[u]);
        frame.world_to_screen(p).map_or(f64::INFINITY, |(x, y)| (x - screen.0).hypot(y - screen.1))
    };
    let step = (hi - lo) / CURVE_PICK_SAMPLES as f64;
    let (best, best_distance) = (0..=CURVE_PICK_SAMPLES)
        .map(|i| lo + step * i as f64)
        .map(|u| (u, distance(u)))
        .filter(|(_, d)| d.is_finite())
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    // golden-section search between the best sample's neighbours
    let (mut a, mut b) = ((best - step).max(lo), (best + step).min(hi));
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..CURVE_PICK_REFINES {
        let (c, d) = (b - ratio * (b - a), a + ratio * (b - a));
        if distance(c) < distance(d) { b = d } else { a = c }
    }
    let refined = (a + b) / 2.0;
    let u = if distance(refined) <= best_distance { refined } else { best };
    Some(round_for_view(u, hi - lo))
}

/// A held point in 3D raised by `notches` of the scroll wheel (negative lowers it): a
/// fiftieth of the box's height per notch, kept inside the box, rounded like a drag.
#[must_use]
pub fn lifted(p: [f64; 3], notches: f64, bounds: Bounds) -> [f64; 3] {
    let (lo, hi) = bounds[2];
    let z = (p[2] + notches * (hi - lo) / 50.0).clamp(lo, hi);
    [p[0], p[1], round_for_view(z, hi - lo)]
}

/// `value` rounded to what a pixel resolves in a box `span` wide (about a thousandth of
/// it), so a dragged point reads `(1.23, 4.5)` rather than `(1.2283746..., ...)`.
#[must_use]
pub fn round_for_view(value: f64, span: f64) -> f64 {
    let decimals = decimals_for(span);
    let rounded: f64 = format!("{value:.decimals$}").parse().unwrap_or(value);
    rounded + 0.0 // no -0
}

/// The decimals `round_for_view` keeps in a box `span` wide.
fn decimals_for(span: f64) -> usize {
    (-(span / 1000.0).log10()).ceil().clamp(0.0, 15.0) as usize
}
