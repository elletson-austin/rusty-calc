//! Equation → points in 3D space, and its level curves. Pure: same arguments, same points.
//!
//! Points that are undefined (sqrt(-1), 1/0) come back as NaN, so callers can
//! decide how to break the curve or surface there.

use crate::lang::error::{MathError, Result};
use crate::numeric::contours::{MAX_LEVELS, contour_levels_within, including_level, marching_squares};
use crate::numeric::grid::{Grid, linspace};
use crate::plot::axis::{Axis, Point};
use crate::plot::equation::Equation;
use crate::plot::parametric::{Parametric, ParametricSurface};

/// Sample a 0- or 1-input equation at `n` points across `domain`.
///
/// A constant like `y = 3` has no input, so `along` says which axis to draw it
/// along. `None` means the first axis that isn't the output (x for `y = 3`).
pub fn sample_curve(eq: &Equation, domain: (f64, f64), n: usize, along: Option<Axis>) -> Result<Vec<Point>> {
    let input_axis = match eq.inputs[..] {
        [input] if along.is_none_or(|a| a == input) => input,
        [input] => {
            return Err(MathError::new(format!(
                "'{}' varies along {input}, not {}",
                eq.text,
                along.expect("checked above")
            )));
        }
        [] => along.unwrap_or_else(|| Axis::ALL.into_iter().find(|a| *a != eq.output).expect("3 axes")),
        _ => return Err(MathError::new(format!("'{}' is a surface, not a curve", eq.text))),
    };
    let constant = eq.inputs.is_empty();
    Ok(linspace(domain.0, domain.1, n)
        .into_iter()
        .map(|t| {
            let value = if constant { eq.eval(&[]) } else { eq.eval(&[t]) };
            place(&[(input_axis, t), (eq.output, value)])
        })
        .collect())
}

/// Sample a parametric curve at `n` values of t, evenly across its range.
#[must_use]
pub fn sample_parametric(curve: &Parametric, n: usize) -> Vec<Point> {
    linspace(curve.t_range.0, curve.t_range.1, n).into_iter().map(|t| curve.point(t)).collect()
}

/// Sample a parametric surface on an n×n grid over its uv square: u along the columns, v
/// along the rows (R3f).
#[must_use]
pub fn sample_parametric_surface(surface: &ParametricSurface, n: usize) -> Grid<Point> {
    let (u, v) = (
        linspace(surface.u_range.0, surface.u_range.1, n),
        linspace(surface.v_range.0, surface.v_range.1, n),
    );
    Grid::from_fn(n, n, |row, col| surface.point(u[col], v[row]))
}

/// Sample a 2-input equation on an n×n grid.
///
/// `range1` is for `eq.inputs[0]` (the grid's columns), `range2` for `eq.inputs[1]` (rows).
pub fn sample_surface(
    eq: &Equation,
    range1: (f64, f64),
    range2: (f64, f64),
    n: usize,
) -> Result<Grid<Point>> {
    let [a, b] = eq.inputs[..] else {
        return Err(MathError::new(format!("'{}' is not a surface", eq.text)));
    };
    let (u, v) = (linspace(range1.0, range1.1, n), linspace(range2.0, range2.1, n));
    Ok(Grid::from_fn(n, n, |row, col| {
        let (uu, vv) = (u[col], v[row]);
        place(&[(a, uu), (b, vv), (eq.output, eq.eval(&[uu, vv]))])
    }))
}

/// Put each value at its axis in an (x, y, z) point; missing axes are 0.
fn place(coords: &[(Axis, f64)]) -> Point {
    let mut point = [0.0; 3];
    for (axis, value) in coords {
        point[axis.index()] = *value;
    }
    point
}

/// A line segment in 3D: two (x, y, z) endpoints.
pub type Segment3 = [Point; 2];

/// The level curves at one level.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourLevel {
    pub level: f64,
    pub segments: Vec<Segment3>,
}

/// A 2-input equation's values on an n × n grid: `values.get(row, col)` is f(u[col], v[row]).
/// What the level curves are found in, and what filled bands are cut from.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldSamples {
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    pub values: Grid<f64>,
}

/// `eq` sampled on an n × n grid over `range1` (for `eq.inputs[0]`) and `range2`.
pub fn sample_field(eq: &Equation, range1: (f64, f64), range2: (f64, f64), n: usize) -> Result<FieldSamples> {
    if eq.inputs.len() != 2 {
        return Err(MathError::new(format!("'{}' needs 2 inputs to be sampled over a plane", eq.text)));
    }
    let (u, v) = (linspace(range1.0, range1.1, n), linspace(range2.0, range2.1, n));
    let values = Grid::from_fn(n, n, |row, col| eq.eval(&[u[col], v[row]]));
    Ok(FieldSamples { u, v, values })
}

/// Level curves of a 2-input equation, as 3D segments with the output axis set to the level.
///
/// One entry per multiple of `interval` within the values seen in this range, and within
/// `within` (see `contour_levels_within`; `ANY_VALUE` for no limit), and `bold` too if it
/// is reached (`including_level`). `range1` is for `eq.inputs[0]`, `range2` for
/// `eq.inputs[1]`.
pub fn sample_contours(
    eq: &Equation,
    (range1, range2): ((f64, f64), (f64, f64)),
    interval: Option<f64>,
    bold: Option<f64>,
    within: (f64, f64),
    n: usize,
) -> Result<Vec<ContourLevel>> {
    let [a, b] = eq.inputs[..] else {
        return Err(MathError::new(format!("'{}' needs 2 inputs to have level curves", eq.text)));
    };
    let FieldSamples { u, v, values } = sample_field(eq, range1, range2, n)?;

    let lift = |[p, q]: [f64; 2], level: f64| {
        let mut point = [0.0; 3];
        point[a.index()] = p;
        point[b.index()] = q;
        point[eq.output.index()] = level;
        point
    };
    let levels = contour_levels_within(values.values(), within, interval, MAX_LEVELS);
    Ok(including_level(levels, bold, values.values(), within)
        .into_iter()
        .map(|level| ContourLevel {
            level,
            segments: marching_squares(&values, &u, &v, level)
                .into_iter()
                .map(|[p, q]| [lift(p, level), lift(q, level)])
                .collect(),
        })
        .collect())
}
