//! Whether a numeric search's extrema form a curve (docs/design/constrained-extrema.md,
//! "Curves of extrema"): where f is constant along the constraint every point is as much an
//! extremum as the next, and a list of the ones the seeds landed on would say nothing. Such
//! points are taken off the list, and the answer is "can't tell" with that as its reason.
//!
//! A point counts only if f keeps its value at two steps away from it, 1% and 3% of the
//! range's side, along the constraint (in space: along the set where Lagrange's condition
//! holds). A degenerate extremum on its own, x⁴ say, rises over such a step far above the
//! rounding the test allows.

use crate::lang::cause::{Cause, CurveShape};
use crate::lang::expr::Var;
use crate::lang::verdict::CantTell;

/// The steps, as fractions of the range's longest side.
pub(crate) const STEPS: [f64; 2] = [0.01, 0.03];
/// The most different values of f on such curves that are told apart.
const MAX_VALUES: usize = 5;

/// Whether f is `value` again at a point `distance` away, to rounding: `value_there` is f
/// there and `slope` the size of ∇f at the first point.
#[must_use]
pub(crate) fn same_value(value: f64, value_there: f64, slope: f64, distance: f64) -> bool {
    (value_there - value).abs() <= 1e-12 * (1.0 + value.abs()) + 1e-9 * slope * distance
}

/// Whether `value` is one of `values`, to the accuracy curves are told apart by.
#[must_use]
pub(crate) fn is_known(values: &[f64], value: f64) -> bool {
    values.iter().any(|v| (v - value).abs() <= 1e-6 * (1.0 + value.abs()))
}

/// Adds f's value on a curve to `values`, if it isn't one of them.
pub(crate) fn add_value(values: &mut Vec<f64>, value: f64) {
    if !is_known(values, value) && values.len() < MAX_VALUES {
        values.push(value);
        values.sort_by(f64::total_cmp);
    }
}

/// Why the extrema can't be listed: `values` (not empty) are what `name`, f's value, is
/// along the curves of `shape`, `all` whether every point found is on one. `name` is one of
/// ours (`f`, or a surface's output), not the user's text.
#[must_use]
pub fn curve_of_extrema(name: &str, values: &[f64], shape: CurveShape, all: bool) -> CantTell {
    Cause::CurveOfExtrema { name: Box::new(Var::literal(name)), values: values.into(), shape, all }.into()
}

/// The same for critical points, which may also fill a `region`.
#[must_use]
pub(crate) fn curve_of_critical_points(name: &str, values: &[f64], region: bool, all: bool) -> CantTell {
    Cause::CurveOfCriticalPoints { name: Box::new(Var::literal(name)), values: values.into(), region, all }
        .into()
}
