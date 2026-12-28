//! A definition's body as a grid (docs/design/maps.md): `c = grid(a, b, n)`, its corners and
//! count worked out. The points themselves are `definitions::grid`'s. And a body that uses a
//! grid's points, `w = c^2 + 1`: a value at each of them.

use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::definitions::grid::{PointGrid, arguments, mentions_grid};
use crate::definitions::set::{Constants, Definitions, Resolved, constant};
use crate::lang::components::split_tuple;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::free_vars;
use crate::lang::number::Number;
use crate::work_out::{parse_body, parse_with};

const USAGE: &str = "a grid is written c = grid(a, b, n): two corners, and how many points across";

/// A definition's body as a grid, its corners read against `defs`. `None` when it says
/// nothing about one; `grid(…)` anywhere but a constant's whole body is an error.
pub(crate) fn grid_value(body: &str, is_function: bool, defs: &Definitions) -> Result<Option<PointGrid>> {
    if !mentions_grid(body) {
        return Ok(None);
    }
    let Some(args) = arguments(body).filter(|args| !is_function && !mentions_grid(args)) else {
        return Err(MathError::new("grid(a, b, n) is a whole definition of its own: c = grid(a, b, n)"));
    };
    let (parts, _) = split_tuple(args).ok_or_else(|| MathError::new(USAGE))?;
    let [a, b, n] = parts[..] else {
        return Err(MathError::new(USAGE));
    };
    // a corner or the count: a number, real or complex
    let number = |text: &str| -> Result<([f64; 2], bool)> {
        let text = text.trim();
        let expr = parse_with(text, defs)?;
        let vars = free_vars(&expr);
        if !vars.is_empty() {
            let vars: Vec<String> = vars.into_iter().collect();
            return Err(MathError::new(format!("a grid is made of numbers, not {}", vars.join(", "))));
        }
        let value = |n: Number| n.to_f64();
        match constant(&expr, text)? {
            Resolved::Constant(re) => Ok(([value(re), 0.0], false)),
            Resolved::ComplexConstant { re, im } => Ok(([value(re), value(im)], true)),
            Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Shaped(_)
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => unreachable!("a constant is a number"),
        }
    };
    let ((a, a_complex), (b, b_complex), (n, n_complex)) = (number(a)?, number(b)?, number(n)?);
    if n_complex {
        return Err(MathError::new("a grid's count is a whole number"));
    }
    PointGrid::between(a, b, n[0], a_complex || b_complex).map(Some)
}

/// A constant's body that uses the points of a grid in ℂ: a value at each of them. `None`
/// for any other body, which is read as it always was (so what's wrong with one is said
/// there; a grid in ℝ has no coloring, and its name is no number).
pub(crate) fn values_on_grid(body: &str, params: &[String], defs: &Definitions) -> Result<Option<Resolved>> {
    let constants = defs.constant_names();
    let grids: Vec<&String> =
        constants.iter().filter(|name| defs.grid(name).is_some_and(PointGrid::is_complex)).collect();
    // values already worked out, which this one may be built from
    let values: Vec<&String> = constants.iter().filter(|name| defs.values_at(name).is_some()).collect();
    if !params.is_empty() || grids.is_empty() {
        return Ok(None);
    }
    let names: Vec<String> = grids.iter().chain(&values).map(|&name| name.clone()).collect();
    let Ok(read) = parse_body(body, defs, &names, Constants::Values) else { return Ok(None) };
    let used = free_vars(&read);
    if !used.iter().any(|name| names.contains(name)) {
        return Ok(None);
    }
    let naming = parse_body(body, defs, &names, Constants::Names)?;
    // the values it uses, written out
    let (mut bodies, mut namings, mut points) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
    for name in &used {
        if let Some((at, body, naming, _)) = defs.on_grid(name) {
            bodies.insert(name.clone(), body.clone());
            namings.insert(name.clone(), naming.clone());
            points.push(at.to_string());
        } else if grids.contains(&name) {
            points.push(name.clone());
        }
    }
    points.sort();
    points.dedup();
    let [points] = &points[..] else {
        return Err(MathError::new("which points go together? a value's formula takes one grid"));
    };
    let (body_of, naming) = (substitute_all(&read, &bodies)?, substitute_all(&naming, &namings)?);
    let stray: Vec<String> = free_vars(&body_of).into_iter().filter(|v| v != points).collect();
    if !stray.is_empty() {
        let stray = stray.join(", ");
        return Err(MathError::new(format!("a value at {points}'s points can't use variables ({stray})")));
    }
    Ok(Some(Resolved::OnGrid {
        points: points.clone(),
        body: body_of,
        naming_constants: naming,
        text: body.trim().to_string(),
    }))
}
