//! The integral of a restricted plot over its region, inside the 3D box (M6d-4): what the
//! editor shows under a `plot … {…}` line.
//!
//! ```text
//! a curve y = f(x) {…}     ∫ f dx over the runs of x inside: ends by bisection,
//!                           each run by 64-node Gauss–Legendre
//! a surface z = f(x,y) {…}  ∫∫ f dA: a 60×60 grid over the box; whole cells by a 3×3
//!                           Gauss rule; cells the edge crosses split in four, up to 6
//!                           times, then cut along each comparison (each g linear across
//!                           a triangle, so where two meet, a corner, is exact)
//! ```
//!
//! Pure; every loop is bounded (`MAX_LEAVES` caps the splitting).

use document::{Plot, PlotKind, format_g};
use mathcore::{CompiledRestriction, Equation, MAX_COMPARISONS, Point, Rule, gauss_legendre};

use crate::meshes::{Bounds, Range, region_test};

/// The grid over the box's floor a surface's integral starts from.
const CELLS: usize = 60;
/// The most times a cell the region's edge crosses is split in four (fewer for a big
/// region: see `surface`).
const DEPTH: u32 = 8;
/// The most cells split down to the end, in all: past it, cells are cut where they are.
const MAX_LEAVES: usize = 50_000;
/// Samples along a curve's input, to find where its region starts and ends.
const CURVE_SAMPLES: usize = 4000;

/// What the integral note says for `plot`, to 4 significant digits (`∫ = 2.667`,
/// `∫∫ = 0.04167 (inside the box)`),
/// or `None` for a plot that isn't a restricted curve or surface.
#[must_use]
pub fn integral_note(plot: &Plot, bounds: Bounds) -> Option<String> {
    if !plot.restriction().has_region() {
        return None;
    }
    let eq = plot.equation()?;
    let m = region_test(plot)?;
    let (sign, found) = match (plot.kind(), &eq.inputs[..]) {
        (PlotKind::Curve, [a]) => ("∫", curve(eq, &m, bounds[a.index()], a.index())),
        (PlotKind::Surface { .. }, [a, b]) => ("∫∫", surface(eq, plot, bounds[a.index()], bounds[b.index()])),
        _ => return None,
    };
    Some(match found {
        Found::Nothing => "the region isn't inside the box".to_string(),
        Found::Undefined => format!("{sign} isn't defined: the function isn't, somewhere in the region"),
        Found::Value { sum, size, at_wall } => {
            // noise around an exact 0 (an odd function over a symmetric region): far below
            // the method's own accuracy
            let value = if sum.abs() <= 1e-6 * size { 0.0 } else { sum };
            let wall = if at_wall { " (inside the box)" } else { "" };
            format!("{sign} = {}{wall}", format_g(value + 0.0, 4))
        }
    })
}

/// What integrating found.
enum Found {
    /// No part of the region inside the box.
    Nothing,
    /// The function isn't a number somewhere inside.
    Undefined,
    /// The integral; ∫|f| (to tell float noise from a value); whether the region reaches
    /// the box's walls.
    Value { sum: f64, size: f64, at_wall: bool },
}

/// A world point with `values` at the given coordinate indices.
fn point(values: &[(usize, f64)]) -> Point {
    let mut p = [0.0; 3];
    for &(i, v) in values {
        p[i] = v;
    }
    p
}

fn curve(eq: &Equation, m: &impl Fn(Point) -> f64, (lo, hi): Range, axis: usize) -> Found {
    let inside = |x: f64| m(point(&[(axis, x)])) <= 0.0;
    let xs: Vec<f64> =
        (0..=CURVE_SAMPLES).map(|i| lo + (hi - lo) * i as f64 / CURVE_SAMPLES as f64).collect();
    // where inside changes, narrowed down by bisection
    let edge = |mut a: f64, mut b: f64| {
        let a_in = inside(a);
        for _ in 0..60 {
            let mid = (a + b) / 2.0;
            if inside(mid) == a_in { a = mid } else { b = mid }
        }
        (a + b) / 2.0
    };
    let rule = gauss_legendre(64);
    let (mut sum, mut size, mut any, mut at_wall) = (0.0, 0.0, false, false);
    let mut start: Option<f64> = None;
    for i in 0..xs.len() {
        let now = inside(xs[i]);
        let before = i > 0 && inside(xs[i - 1]);
        match (before, now) {
            (false, true) => {
                start = Some(if i == 0 {
                    at_wall = true;
                    lo
                } else {
                    edge(xs[i - 1], xs[i])
                })
            }
            (true, false) => {
                let end = edge(xs[i - 1], xs[i]);
                if let Some(s) = start.take() {
                    match gauss(&rule, eq, s, end) {
                        Some((v, a)) => (sum, size, any) = (sum + v, size + a, true),
                        None => return Found::Undefined,
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        at_wall = true;
        match gauss(&rule, eq, s, hi) {
            Some((v, a)) => (sum, size, any) = (sum + v, size + a, true),
            None => return Found::Undefined,
        }
    }
    if any { Found::Value { sum, size, at_wall } } else { Found::Nothing }
}

/// ∫ₐᵇ f and ∫ₐᵇ |f| by `rule`; `None` if f isn't a number at some node.
fn gauss(rule: &Rule, eq: &Equation, a: f64, b: f64) -> Option<(f64, f64)> {
    let (mid, half) = ((a + b) / 2.0, (b - a) / 2.0);
    let (mut sum, mut size) = (0.0, 0.0);
    for (node, weight) in rule.nodes.iter().zip(&rule.weights) {
        let f = eq.eval(&[mid + half * node]);
        if !f.is_finite() {
            return None;
        }
        sum += weight * f * half;
        size += weight * f.abs() * half;
    }
    Some((sum, size))
}

/// A surface's region over its two inputs (u, v): each comparison g at a point, with the
/// output worked out there when a comparison uses it (`{z >= 0}`).
struct Region2<'a> {
    eq: &'a Equation,
    compiled: CompiledRestriction,
    uses_output: bool,
}

impl Region2<'_> {
    fn args(&self, u: f64, v: f64) -> [f64; 3] {
        [u, v, if self.uses_output { self.eq.eval(&[u, v]) } else { 0.0 }]
    }

    /// The largest g: inside when ≤ 0.
    fn m(&self, u: f64, v: f64) -> f64 {
        let args = self.args(u, v);
        (0..self.compiled.count()).map(|i| self.compiled.g(i, &args)).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Every g at (u, v).
    fn gs(&self, u: f64, v: f64) -> Gs {
        let args = self.args(u, v);
        let mut gs = [0.0; MAX_COMPARISONS];
        for (i, g) in gs.iter_mut().enumerate().take(self.compiled.count()) {
            *g = self.compiled.g(i, &args);
        }
        gs
    }
}

type Gs = [f64; MAX_COMPARISONS];

/// Running totals for a surface's integral.
struct Totals {
    sum: f64,
    size: f64,
    area: f64,
    undefined: bool,
    leaves: usize,
}

fn surface(eq: &Equation, plot: &Plot, ur: Range, vr: Range) -> Found {
    let Some(vars) = plot.restriction_vars() else { return Found::Nothing };
    let Ok(compiled) = plot.restriction().compile(&vars) else { return Found::Nothing };
    let uses_output = plot.restriction().uses().iter().any(|v| v == eq.output.name());
    let region = Region2 { eq, compiled, uses_output };
    let (du, dv) = ((ur.1 - ur.0) / CELLS as f64, (vr.1 - vr.0) / CELLS as f64);
    // How finely the edge is followed depends on the region's size: the error of cutting a
    // curved edge straight is about (cell / size)² of the integral, so the smallest cells
    // are about 1/300 of the region across, found from a quick coarse pass for its area.
    let coarse = pass(&region, ur, vr, (du, dv), 2);
    let depth = match coarse {
        Ok((_, totals)) if totals.area > 0.0 => {
            let target = totals.area.sqrt() / 300.0;
            ((du.max(dv) / target).log2().ceil().max(2.0) as u32).min(DEPTH)
        }
        _ => DEPTH,
    };
    match pass(&region, ur, vr, (du, dv), depth) {
        Err(()) => Found::Undefined,
        Ok((at_wall, totals)) if totals.area > 0.0 => {
            Found::Value { sum: totals.sum, size: totals.size, at_wall }
        }
        Ok(_) => Found::Nothing,
    }
}

/// One pass over the grid, splitting cut cells `depth` times: whether the region reaches
/// the box's walls, and the totals; `Err` if the function isn't defined somewhere inside.
fn pass(
    region: &Region2,
    ur: Range,
    vr: Range,
    (du, dv): (f64, f64),
    depth: u32,
) -> Result<(bool, Totals), ()> {
    let mut totals = Totals { sum: 0.0, size: 0.0, area: 0.0, undefined: false, leaves: 0 };
    let mut at_wall = false;
    for row in 0..CELLS {
        for col in 0..CELLS {
            let (u0, v0) = (ur.0 + du * col as f64, vr.0 + dv * row as f64);
            let before = totals.area;
            cell(region, (u0, v0, du, dv), depth, &mut totals);
            let on_edge = row == 0 || col == 0 || row == CELLS - 1 || col == CELLS - 1;
            at_wall |= on_edge && totals.area > before;
            if totals.undefined {
                return Err(());
            }
        }
    }
    Ok((at_wall, totals))
}

/// Adds the part of the cell at (u, v), du × dv, that's inside.
fn cell(region: &Region2, (u, v, du, dv): (f64, f64, f64, f64), depth: u32, totals: &mut Totals) {
    let corners = [(u, v), (u + du, v), (u + du, v + dv), (u, v + dv)];
    let samples = [
        region.m(u, v),
        region.m(u + du, v),
        region.m(u + du, v + dv),
        region.m(u, v + dv),
        region.m(u + du / 2.0, v + dv / 2.0),
    ];
    // Five samples can miss a thin part of the region (or a thin gap in it) crossing the
    // cell, so a cell counts as wholly in or out only when m is so by a margin: at least
    // how much m varies across it. Otherwise it's split and looked at closer.
    let (lo, hi) =
        samples.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    // (Only while cells are coarse: a small cell sees m as near enough linear, and splitting
    // every cell beside the edge down to the end would triple the work.)
    let spread = if (hi - lo).is_finite() && depth > 3 { hi - lo } else { 0.0 };
    let last = depth == 0 || totals.leaves >= MAX_LEAVES;
    if lo > 0.0 && (lo > spread || last) {
        return;
    }
    if hi <= 0.0 && (hi < -spread || last) {
        whole_cell(region.eq, (u, v, du, dv), totals);
        return;
    }
    if !last {
        let (hu, hv) = (du / 2.0, dv / 2.0);
        for (a, b) in [(u, v), (u + hu, v), (u, v + hv), (u + hu, v + hv)] {
            cell(region, (a, b, hu, hv), depth - 1, totals);
        }
        return;
    }
    // the smallest cells: two triangles, each cut along every comparison in turn (each g
    // linear across it), so where two comparisons meet (a corner of the region) is exact
    totals.leaves += 1;
    let gs = corners.map(|(a, b)| region.gs(a, b));
    for tri in [[0, 1, 2], [0, 2, 3]] {
        let polygon: Vec<Vertex> = tri.iter().map(|&i| Vertex { at: corners[i], gs: gs[i] }).collect();
        let polygon = (0..region.compiled.count()).fold(polygon, |p, i| clip(&p, i));
        let (area, centroid) = area_and_centroid(&polygon);
        if area > 0.0 {
            add(region.eq.eval(&[centroid.0, centroid.1]), area, totals);
        }
    }
}

/// A corner of a polygon being cut, with every g there.
#[derive(Clone, Copy)]
struct Vertex {
    at: (f64, f64),
    gs: Gs,
}

/// The part of `polygon` where comparison `i` holds (g ≤ 0), taking every g as linear
/// along each edge.
fn clip(polygon: &[Vertex], i: usize) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for k in 0..polygon.len() {
        let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
        let (ga, gb) = (a.gs[i], b.gs[i]);
        if ga <= 0.0 {
            out.push(a);
        }
        if (ga <= 0.0) != (gb <= 0.0) {
            let t = ga / (ga - gb);
            if t.is_finite() {
                let mut gs = [0.0; MAX_COMPARISONS];
                for (j, g) in gs.iter_mut().enumerate() {
                    *g = a.gs[j] + (b.gs[j] - a.gs[j]) * t;
                }
                out.push(Vertex { at: (a.at.0 + (b.at.0 - a.at.0) * t, a.at.1 + (b.at.1 - a.at.1) * t), gs });
            }
        }
    }
    out
}

/// A whole cell by the 3×3 Gauss rule.
fn whole_cell(eq: &Equation, (u, v, du, dv): (f64, f64, f64, f64), totals: &mut Totals) {
    const NODES: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
    const WEIGHTS: [f64; 3] = [5.0 / 9.0, 8.0 / 9.0, 5.0 / 9.0];
    for (i, a) in NODES.iter().enumerate() {
        for (j, b) in NODES.iter().enumerate() {
            let f = eq.eval(&[u + du * (1.0 + a) / 2.0, v + dv * (1.0 + b) / 2.0]);
            add(f, WEIGHTS[i] * WEIGHTS[j] * du * dv / 4.0, totals);
        }
    }
}

fn add(f: f64, area: f64, totals: &mut Totals) {
    if !f.is_finite() {
        totals.undefined = true;
        return;
    }
    totals.sum += f * area;
    totals.size += f.abs() * area;
    totals.area += area;
}

/// A polygon's area and centroid (the shoelace formula); zero area for fewer than three
/// corners.
fn area_and_centroid(polygon: &[Vertex]) -> (f64, (f64, f64)) {
    if polygon.len() < 3 {
        return (0.0, (0.0, 0.0));
    }
    let (mut twice_area, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for k in 0..polygon.len() {
        let ((x0, y0), (x1, y1)) = (polygon[k].at, polygon[(k + 1) % polygon.len()].at);
        let cross = x0 * y1 - x1 * y0;
        twice_area += cross;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
    }
    if twice_area.abs() < 1e-300 {
        return (0.0, (0.0, 0.0));
    }
    (twice_area.abs() / 2.0, (cx / (3.0 * twice_area), cy / (3.0 * twice_area)))
}
