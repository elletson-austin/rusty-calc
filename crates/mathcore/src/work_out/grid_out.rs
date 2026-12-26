//! A definition's body as a grid (docs/design/maps.md): `c = grid(a, b, n)`, its corners and
//! count worked out. The points themselves are `definitions::grid`'s.

use crate::definitions::grid::{PointGrid, arguments, mentions_grid};
use crate::definitions::set::{Definitions, Resolved, constant};
use crate::lang::components::split_tuple;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::free_vars;
use crate::lang::number::Number;
use crate::work_out::parse_with;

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
            | Resolved::Grid(_) => unreachable!("a constant is a number"),
        }
    };
    let ((a, a_complex), (b, b_complex), (n, n_complex)) = (number(a)?, number(b)?, number(n)?);
    if n_complex {
        return Err(MathError::new("a grid's count is a whole number"));
    }
    PointGrid::between(a, b, n[0], a_complex || b_complex).map(Some)
}
