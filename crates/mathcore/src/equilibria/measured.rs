//! The equilibria of a system with a numeric integral or an uncertain constant in it, as
//! they are printed (analysis.md, "Numeric searches that know their error"): each point the
//! plain search saw, with its kind and eigenvalues, worked out again with the errors.

use crate::critical::proven::prove;
use crate::definitions::set::Definitions;
use crate::equilibria::{Equilibria, FoundEquilibria, eigenvalues_of, kind_of_numbers};
use crate::lang::error::Result;
use crate::lang::expr::Expr;
use crate::lang::verdict::Coverage;
use crate::numeric::measured::{Digits, LIST_DIGITS, Measured, Told, ToldPoints, agreed, supported_digits};
use crate::ode::system_of;

impl Equilibria {
    /// The search's points `found` (in `ranges`) as they are printed, for the system `text`
    /// read against `defs`: `None` when no rate has a numeric integral or an uncertain
    /// constant.
    pub fn told(
        &self,
        text: &str,
        defs: &Definitions,
        found: &FoundEquilibria,
        ranges: &[(f64, f64)],
    ) -> Result<Option<ToldPoints>> {
        let held = system_of(text, defs.holding().unwrap_or(defs))?;
        let rates: Vec<&Expr> = held.rates().iter().collect();
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let Some(measured) = Measured::of(&rates, &names, &defs.uncertain)? else { return Ok(None) };
        let equations = measured.equations(held.rates())?;
        let n = names.len();
        let points = found
            .points
            .iter()
            .map(|p| {
                let root = measured.solve(&equations, &p.at)?;
                let mut told = Told::at(&root, n, LIST_DIGITS);
                let mut entries = Vec::with_capacity(n * n);
                for d in equations.jacobian.iter().flatten() {
                    entries.push(measured.at(d, &root.at, &root.off)?);
                }
                let square = |v: &[f64]| v.chunks(n).map(<[f64]>::to_vec).collect::<Vec<_>>();
                told.kind_holds =
                    agreed(&entries, |v| kind_of_numbers(&square(v), 0.0)).is_some_and(|k| k == p.kind);
                told.eigenvalues = eigenvalues(&entries, n);
                Ok(told)
            })
            .collect();
        let mut all = found.coverage == Coverage::All;
        if all && n == 2 {
            let at: Vec<[f64; 2]> = found.points.iter().map(|p| [p.at[0], p.at[1]]).collect();
            let [p, q] = [measured.perturbed(rates[0])?, measured.perturbed(rates[1])?];
            for (p, q) in p.iter().zip(&q) {
                let &[x, y] = ranges else { break };
                let proven = prove([p, q], [names[0], names[1]], None, x, y, &at);
                all &= proven.coverage == Coverage::All && proven.missed.is_empty();
            }
        }
        Ok(Some(ToldPoints { points, singular: Vec::new(), all }))
    }
}

/// J's eigenvalues to the digits the entries' errors support: how far each part moves as the
/// entries are turned up and down.
fn eigenvalues(entries: &[(f64, f64)], n: usize) -> Vec<(Digits, Digits)> {
    let mut values: Vec<f64> = entries.iter().map(|&(v, _)| v).collect();
    let square = |v: &[f64]| v.chunks(n).map(<[f64]>::to_vec).collect::<Vec<_>>();
    let said = eigenvalues_of(&square(&values));
    let mut off = vec![(0.0_f64, 0.0_f64); said.len()];
    let unsure: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].1 > 0.0).collect();
    for ways in 0..1_usize << unsure.len().min(9) {
        for (bit, &i) in unsure.iter().enumerate().take(9) {
            let way = if ways >> bit & 1 == 1 { 1.0 } else { -1.0 };
            values[i] = entries[i].0 + way * entries[i].1;
        }
        for (off, (there, here)) in off.iter_mut().zip(eigenvalues_of(&square(&values)).iter().zip(&said)) {
            off.0 = off.0.max((there.0 - here.0).abs());
            off.1 = off.1.max((there.1 - here.1).abs());
        }
    }
    said.iter()
        .zip(off)
        .map(|(&(re, im), (r, i))| {
            // the arithmetic of the formula has its own rounding
            let rounding = 8.0 * f64::EPSILON * re.hypot(im);
            (
                supported_digits(re, r + rounding, LIST_DIGITS),
                supported_digits(im, i + rounding * f64::from(u8::from(im != 0.0)), LIST_DIGITS),
            )
        })
        .collect()
}
