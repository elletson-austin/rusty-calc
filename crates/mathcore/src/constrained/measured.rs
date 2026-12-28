//! The constrained extrema of a function with a numeric integral or an uncertain constant in
//! it, as they are printed (analysis.md, "Numeric searches that know their error"): each
//! point the plain search saw, with its multiplier, worked out again with the errors.

use std::cmp::Ordering;

use crate::cas::calculus::diff;
use crate::constrained::exact::{CurveExtremum, constraint_expr};
use crate::constrained::numeric::{ConstrainedExtrema, ConstrainedPoint, ConstrainedSurface, NEIGHBOUR};
use crate::constrained::space::{ConstrainedVolume, SpaceExtrema, surface_kind};
use crate::definitions::set::Definitions;
use crate::lang::cause::Cause;
use crate::lang::error::Result;
use crate::lang::expr::{BinOp, Expr, Var};
use crate::numeric::compile::Compiled;
use crate::numeric::measured::{
    Equations, LIST_DIGITS, Measured, Told, ToldPoints, agreed, supported_digits,
};

/// The multiplier's name among the unknowns: letters no one types.
const LAMBDA: &str = "λʰ";

/// Values with their errors, row by row.
type Partials = Vec<Vec<(f64, f64)>>;

/// A point worked out: what is told of it, the partials of Lagrange's equations there, and
/// its coordinates and how far off each is.
struct Worked {
    told: Told,
    partials: Partials,
    at: Vec<f64>,
    off: Vec<f64>,
}

/// f, g and Lagrange's equations ∇f − λ∇g = 0, g = 0, ready.
struct Lagrange {
    f: Compiled,
    /// The unknowns are the variables, then λ.
    equations: Equations,
    /// ∇g = 0, for the singular points.
    flat: Equations,
    g: Compiled,
}

impl Lagrange {
    /// `None` when neither f nor g has a numeric integral or an uncertain constant.
    fn read<const N: usize>(
        f_text: &str,
        constraint: &str,
        names: [&str; N],
        defs: &Definitions,
    ) -> Result<Option<(Measured, Measured, Lagrange)>> {
        let held = defs.held_reading(f_text)?;
        let g = constraint_expr(constraint, defs.holding().unwrap_or(defs), "not an equation")?;
        let mut unknowns = names.to_vec();
        let Some(plain) = Measured::of(&[&held, &g], &unknowns, &defs.uncertain)? else {
            return Ok(None);
        };
        unknowns.push(LAMBDA);
        let measured = Measured::of(&[&held, &g], &unknowns, &defs.uncertain)?;
        let measured = measured.expect("the same expressions have the same errors");
        let lambda = Expr::Var(Var::new(LAMBDA)?);
        let mut equations = Vec::with_capacity(N + 1);
        let mut flat = Vec::with_capacity(N);
        for name in names {
            let (fk, gk) = (diff(&held, name)?, diff(&g, name)?);
            let times = Expr::bin(BinOp::Mul, lambda.clone(), gk.clone());
            equations.push(Expr::bin(BinOp::Sub, fk, times));
            flat.push(gk);
        }
        equations.push(g.clone());
        let lagrange = Lagrange {
            f: plain.compile(&held)?,
            equations: measured.equations(&equations)?,
            // as many equations as there are unknowns
            flat: plain.equations(&flat)?,
            g: plain.compile(&g)?,
        };
        Ok(Some((plain, measured, lagrange)))
    }

    /// The point near `start` with multiplier near `lambda`, f's value there, and the partials
    /// of Lagrange's equations with their errors.
    fn point(
        &self,
        plain: &Measured,
        measured: &Measured,
        start: &[f64],
        lambda: f64,
    ) -> std::result::Result<Worked, Cause> {
        let n = start.len();
        let unknowns: Vec<f64> = start.iter().copied().chain([lambda]).collect();
        let root = measured.solve(&self.equations, &unknowns)?;
        let mut told = Told::at(&root, n, LIST_DIGITS);
        told.lambda = supported_digits(root.at[n], root.off[n], LIST_DIGITS);
        let (at, off) = (root.at[..n].to_vec(), root.off[..n].to_vec());
        told.value = plain.at(&self.f, &at, &off).ok().and_then(|(v, e)| supported_digits(v, e, LIST_DIGITS));
        let mut partials = Vec::with_capacity(n + 1);
        for row in &self.equations.jacobian {
            let entries = row.iter().map(|d| measured.at(d, &root.at, &root.off));
            partials.push(entries.collect::<std::result::Result<Vec<_>, _>>()?);
        }
        Ok(Worked { told, partials, at, off })
    }

    /// A singular point of the constraint near `start`: ∇g = 0, and g = 0 to within its
    /// error.
    fn singular(&self, plain: &Measured, start: &[f64]) -> std::result::Result<Told, Cause> {
        let root = plain.solve(&self.flat, start)?;
        let (g, error) = plain.at(&self.g, &root.at, &root.off)?;
        if g.abs() > error + 1e-9 {
            return Err(Cause::ErrorHidesPoint);
        }
        let mut told = Told::at(&root, start.len(), LIST_DIGITS);
        let value = plain.at(&self.f, &root.at, &root.off);
        told.value = value.ok().and_then(|(v, e)| supported_digits(v, e, LIST_DIGITS));
        Ok(told)
    }
}

/// Q, the Hessian of f − λg on the tangent, from (L_xx, L_xy, L_yy, g_x, g_y); `None` when
/// it is 0 next to its terms.
fn q_sign(v: &[f64]) -> Option<Ordering> {
    let [xx, xy, yy, gx, gy] = [v[0], v[1], v[2], v[3], v[4]];
    let q = xx * gy * gy - 2.0 * xy * gx * gy + yy * gx * gx;
    let own = (xx.abs() + 2.0 * xy.abs() + yy.abs()) * (gx * gx + gy * gy);
    (q.is_finite() && q.abs() > 1e-8 * own).then(|| q.total_cmp(&0.0))
}

impl ConstrainedSurface {
    /// The search's points `found` as they are printed, for f's row `text` read against
    /// `defs`: `None` when neither f nor the constraint has a numeric integral or an
    /// uncertain constant.
    pub fn told(
        &self,
        text: &str,
        defs: &Definitions,
        found: &ConstrainedExtrema,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<Option<ToldPoints>> {
        let names = self.inputs.map(|axis| axis.name());
        let Some((plain, measured, lagrange)) = Lagrange::read(text, &self.constraint, names, defs)? else {
            return Ok(None);
        };
        let side = (x.1 - x.0).max(y.1 - y.0);
        let points = found
            .points
            .iter()
            .map(|p| {
                let Worked { mut told, partials: j, at, off } =
                    lagrange.point(&plain, &measured, &p.at, p.lambda)?;
                let entries = [j[0][0], j[0][1], j[1][1], j[2][0], j[2][1]];
                told.kind_holds = self.holds(p, &entries, &plain, &lagrange.f, [&at, &off], side);
                Ok(told)
            })
            .collect();
        let singular = found.singular.iter().map(|p| lagrange.singular(&plain, &p.at)).collect();
        Ok(Some(ToldPoints { points, singular, all: false }))
    }

    /// Whether the plain verdict on `p` holds whatever the errors are: by Q's sign, or where
    /// Q is 0 by f at the two neighbours along the curve.
    fn holds(
        &self,
        p: &ConstrainedPoint,
        entries: &[(f64, f64)],
        measured: &Measured,
        f: &Compiled,
        [at, off]: [&[f64]; 2],
        side: f64,
    ) -> bool {
        let Some(&was) = p.verdict.found() else { return true };
        match agreed(entries, q_sign) {
            Some(Some(Ordering::Greater)) => return was == CurveExtremum::Min,
            Some(Some(Ordering::Less)) => return was == CurveExtremum::Max,
            Some(Some(Ordering::Equal) | None) | None => {}
        }
        let (gx, gy) = (entries[3].0, entries[4].0);
        let along = |sign: f64| {
            let step = sign * NEIGHBOUR * side / gx.hypot(gy);
            let near = self.problem().onto_curve([at[0] - step * gy, at[1] + step * gx], 1e-9)?;
            let ((a, ea), (b, eb)) = (measured.value(f, &near).ok()?, measured.at(f, at, off).ok()?);
            ((a - b).abs() > ea + eb).then_some(a > b)
        };
        match (along(1.0), along(-1.0)) {
            (Some(true), Some(true)) => was == CurveExtremum::Min,
            (Some(false), Some(false)) => was == CurveExtremum::Max,
            (Some(_), Some(_)) => was == CurveExtremum::Neither,
            (None, _) | (_, None) => false,
        }
    }
}

impl ConstrainedVolume {
    /// As `ConstrainedSurface::told`, in space.
    pub fn told(&self, text: &str, defs: &Definitions, found: &SpaceExtrema) -> Result<Option<ToldPoints>> {
        let names = ["x", "y", "z"];
        let Some((plain, measured, lagrange)) = Lagrange::read(text, &self.constraint, names, defs)? else {
            return Ok(None);
        };
        let points = found
            .points
            .iter()
            .map(|p| {
                let Worked { mut told, partials: j, .. } =
                    lagrange.point(&plain, &measured, &p.at, p.lambda)?;
                let mut entries = vec![j[0][0], j[0][1], j[0][2], j[1][1], j[1][2], j[2][2]];
                entries.extend([j[3][0], j[3][1], j[3][2]]);
                let kind = |v: &[f64]| {
                    let l = [[v[0], v[1], v[2]], [v[1], v[3], v[4]], [v[2], v[4], v[5]]];
                    surface_kind(&l, [v[6], v[7], v[8]]).found().copied()
                };
                told.kind_holds = p
                    .verdict
                    .found()
                    .is_none_or(|&was| agreed(&entries, kind).is_some_and(|said| said == Some(was)));
                Ok(told)
            })
            .collect();
        let singular = found.singular.iter().map(|(at, _)| lagrange.singular(&plain, at)).collect();
        Ok(Some(ToldPoints { points, singular, all: false }))
    }
}
