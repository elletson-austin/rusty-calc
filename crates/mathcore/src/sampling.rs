//! Equation → points in 3D space. Pure: same arguments, same points.
//!
//! Points that are undefined (sqrt(-1), 1/0) come back as NaN, so callers can
//! decide how to break the curve or surface there.

use crate::equation::{Axis, Equation};
use crate::error::{MathError, Result};
use crate::grid::{Grid, linspace};
use crate::parametric::Parametric;

/// A point as (x, y, z).
pub type Point = [f64; 3];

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
pub fn sample_parametric(curve: &Parametric, n: usize) -> Vec<Point> {
    linspace(curve.t_range.0, curve.t_range.1, n).into_iter().map(|t| curve.point(t)).collect()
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
