//! The critical points of a function with a numeric integral or an uncertain constant in it,
//! as they are printed (analysis.md, "Numeric searches that know their error"): each point
//! the plain search saw, worked out again with the errors.

use crate::cas::calculus::diff;
use crate::critical::hessdet::Extremum;
use crate::critical::numeric::{CriticalPoints, CriticalSurface};
use crate::critical::proven::prove;
use crate::critical::space::{CriticalVolume, SpacePoints, classify_numbers};
use crate::definitions::set::Definitions;
use crate::lang::cause::Cause;
use crate::lang::error::Result;
use crate::lang::expr::Expr;
use crate::lang::verdict::Coverage;
use crate::numeric::measured::{
    Equations, LIST_DIGITS, Measured, Told, ToldPoints, agreed, supported_digits,
};

/// The second derivative test on (f_aa, f_ab, f_bb), with nothing called flat.
fn test(h: &[f64]) -> Option<Extremum> {
    let det = h[0] * h[2] - h[1] * h[1];
    if det < 0.0 {
        Some(Extremum::Saddle)
    } else if det > 0.0 && h[0] + h[2] > 0.0 {
        Some(Extremum::Min)
    } else if det > 0.0 && h[0] + h[2] < 0.0 {
        Some(Extremum::Max)
    } else {
        None
    }
}

/// The point near `start` where `gradient` is 0, f's value there, and in `entries` the
/// Hessian's upper half with its errors.
pub(crate) fn told_point(
    measured: &Measured,
    f: &crate::numeric::compile::Compiled,
    gradient: &Equations,
    start: &[f64],
) -> std::result::Result<(Told, Vec<(f64, f64)>), Cause> {
    let root = measured.solve(gradient, start)?;
    let mut told = Told::at(&root, start.len(), LIST_DIGITS);
    let value = measured.at(f, &root.at, &root.off);
    told.value = value.ok().and_then(|(v, e)| supported_digits(v, e, LIST_DIGITS));
    let mut entries = Vec::new();
    for (i, row) in gradient.jacobian.iter().enumerate() {
        for entry in &row[i..] {
            entries.push(measured.at(entry, &root.at, &root.off)?);
        }
    }
    Ok((told, entries))
}

impl CriticalSurface {
    /// The search's points `found` (in `x` × `y`) as they are printed, for `text` read
    /// against `defs`: `None` when the function has no numeric integral and no uncertain
    /// constant, and `found`'s own numbers are the ones to print.
    pub fn told(
        &self,
        text: &str,
        defs: &Definitions,
        found: &CriticalPoints,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<Option<ToldPoints>> {
        let names = self.inputs.map(|axis| axis.name());
        let held = defs.held_reading(text)?;
        let Some(measured) = Measured::of(&[&held], &names, &defs.uncertain)? else { return Ok(None) };
        let gradient = [diff(&held, names[0])?, diff(&held, names[1])?];
        let (f, equations) = (measured.compile(&held)?, measured.equations(&gradient)?);
        let points = found
            .points
            .iter()
            .map(|p| {
                let (mut told, entries) = told_point(&measured, &f, &equations, &p.at)?;
                told.kind_holds = p
                    .verdict
                    .found()
                    .is_none_or(|&kind| agreed(&entries, test).is_some_and(|said| said == Some(kind)));
                Ok(told)
            })
            .collect();
        let at: Vec<[f64; 2]> = found.points.iter().map(|p| p.at).collect();
        let mut all = found.coverage == Coverage::All;
        if all {
            for moved in measured.perturbed(&held)? {
                all &= proven_still(&moved, names, x, y, &at)?;
            }
        }
        Ok(Some(ToldPoints { points, singular: Vec::new(), all }))
    }
}

/// Whether `at` are still all the critical points of `f`, proven.
fn proven_still(f: &Expr, names: [&str; 2], x: (f64, f64), y: (f64, f64), at: &[[f64; 2]]) -> Result<bool> {
    let gradient = [diff(f, names[0])?, diff(f, names[1])?];
    let proven = prove([&gradient[0], &gradient[1]], names, Some(f), x, y, at);
    Ok(proven.coverage == Coverage::All && proven.missed.is_empty())
}

impl CriticalVolume {
    /// As `CriticalSurface::told`, in space, where nothing is proven.
    pub fn told(&self, text: &str, defs: &Definitions, found: &SpacePoints) -> Result<Option<ToldPoints>> {
        let names = ["x", "y", "z"];
        let held = defs.held_reading(text)?;
        let Some(measured) = Measured::of(&[&held], &names, &defs.uncertain)? else { return Ok(None) };
        let gradient = [diff(&held, "x")?, diff(&held, "y")?, diff(&held, "z")?];
        let (f, equations) = (measured.compile(&held)?, measured.equations(&gradient)?);
        let points = found
            .points
            .iter()
            .map(|p| {
                let (mut told, entries) = told_point(&measured, &f, &equations, &p.at)?;
                let kind = |h: &[f64]| {
                    let m = [[h[0], h[1], h[2]], [h[1], h[3], h[4]], [h[2], h[4], h[5]]];
                    classify_numbers(m, 0.0).found().copied()
                };
                told.kind_holds = p
                    .verdict
                    .found()
                    .is_none_or(|&was| agreed(&entries, kind).is_some_and(|said| said == Some(was)));
                Ok(told)
            })
            .collect();
        Ok(Some(ToldPoints { points, singular: Vec::new(), all: false }))
    }
}
