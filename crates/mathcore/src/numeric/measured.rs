//! A search's answers with their errors (analysis.md, "Numeric searches that know their
//! error"). A function with a numeric integral or an uncertain constant in it is searched as
//! any other, with the fixed rule and the constants' values; each point the search saw is then
//! worked out again by the adaptive rule with the errors (`numeric/bounded.rs`), and only the
//! digits that supports are given.
//!
//! The errors are estimates, as the integrals' are. A function without either is never brought
//! here, so it costs what it did.

use std::collections::BTreeMap;

use crate::cas::calculus::{diff, substitute_all};
use crate::lang::cause::{Cause, IntegralStop};
use crate::lang::error::Result;
use crate::lang::expr::{Expr, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;
use crate::numeric::bounded::{self, Known};
use crate::numeric::compile::{Compiled, compile};

/// The most entries `agreed` turns up and down: 2⁹ ways, a 3×3 matrix.
const MAX_ENTRIES: usize = 9;
/// Newton steps a point is polished by.
const POLISH_STEPS: usize = 4;

/// `x`, known to within `error`, to the most significant digits (at most `most`) that both
/// ends of the range round to; 0 when it is that within 1e-9; `None` when not even one digit
/// is known.
#[must_use]
pub fn supported_value(x: f64, error: f64, most: usize) -> Option<f64> {
    supported_digits(x, error, most).map(|(value, _)| value)
}

/// `supported_value`, and how many digits of it are known: 120 to two digits isn't 120 to
/// three, and only the count can say so when it's written.
#[must_use]
pub fn supported_digits(x: f64, error: f64, most: usize) -> Option<(f64, usize)> {
    if !(x.is_finite() && error.is_finite()) {
        return None;
    }
    let rounded = |v: f64, digits: usize| format!("{:.*e}", digits - 1, v);
    let shared = (1..=most.max(1)).rev().find_map(|digits| {
        let low = rounded(x - error, digits);
        (low == rounded(x + error, digits)).then(|| Some((low.parse::<f64>().ok()?, digits)))?
    });
    let (value, digits) = shared.or_else(|| (x.abs() <= error && error <= 1e-9).then_some((0.0, 1)))?;
    // −0 reads as 0
    Some((if value == 0.0 { 0.0 } else { value }, digits))
}

/// A point a search saw, on values with errors: each number to the digits they support,
/// `None` where they support none.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub at: Vec<Option<f64>>,
    pub value: Option<f64>,
    /// The multiplier of a constrained point.
    pub lambda: Option<f64>,
    /// (real, imaginary) parts of an equilibrium's eigenvalues.
    pub eigenvalues: Vec<(Option<f64>, Option<f64>)>,
    /// Whether what the plain search called the point holds whatever the errors are.
    pub kind_holds: bool,
}

impl Told {
    /// The point `root`, its coordinates to `digits` digits: nothing else said of it yet.
    pub(crate) fn at(root: &Polished, coordinates: usize, digits: usize) -> Told {
        let at = root.at.iter().zip(&root.off).take(coordinates);
        Told {
            at: at.map(|(&x, &off)| supported_value(x, off, digits)).collect(),
            value: None,
            lambda: None,
            eigenvalues: Vec::new(),
            kind_holds: true,
        }
    }
}

/// A search's points on values with errors, in the order of the plain ones: each, or why
/// there is nothing to say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToldPoints {
    pub points: Vec<std::result::Result<Told, Cause>>,
    /// The singular points of a constraint.
    pub singular: Vec<std::result::Result<Told, Cause>>,
    /// Whether a proof that these are all there are also holds with each constant moved by
    /// its error.
    pub all: bool,
}

/// The significant digits of a point in a list.
pub(crate) const LIST_DIGITS: usize = 6;

/// Equations and their partials in the variables, ready for `Measured::polish`.
#[derive(Debug, Clone)]
pub(crate) struct Equations {
    pub(crate) f: Vec<Compiled>,
    pub(crate) jacobian: Vec<Vec<Compiled>>,
}

/// The variables and uncertain constants a set of expressions is in.
#[derive(Debug, Clone)]
pub(crate) struct Measured {
    vars: Vec<String>,
    constants: Vec<(String, Known)>,
    /// The expressions themselves: a slow tail's proof reads them (`bounded.rs`).
    written: Vec<Expr>,
}

/// A point a system of equations is 0 at, and how far off each coordinate may be.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Polished {
    pub(crate) at: Vec<f64>,
    pub(crate) off: Vec<f64>,
}

impl Measured {
    /// For `exprs` in `vars`, read with the uncertain constants left as names
    /// (`Definitions::holding`), whose values and errors `uncertain` has: `None` when none uses one and none has a numeric integral,
    /// so every value is the plain one.
    pub(crate) fn of(
        exprs: &[&Expr],
        vars: &[&str],
        uncertain: &BTreeMap<String, Known>,
    ) -> Result<Option<Measured>> {
        let mut constants = BTreeMap::new();
        for expr in exprs {
            for name in free_vars(expr) {
                if let Some(known) = uncertain.get(name.as_str()) {
                    constants.insert(name.to_string(), *known);
                }
            }
        }
        let measured = Measured {
            vars: vars.iter().map(|v| v.to_string()).collect(),
            constants: constants.into_iter().collect(),
            written: exprs.iter().map(|&expr| expr.clone()).collect(),
        };
        if !measured.constants.is_empty() {
            return Ok(Some(measured));
        }
        for expr in exprs {
            if compile(expr, vars)?.integrates() {
                return Ok(Some(measured));
            }
        }
        Ok(None)
    }

    /// The equations `f` = 0 and their partials, compiled.
    pub(crate) fn equations(&self, f: &[Expr]) -> Result<Equations> {
        let partials = |e: &Expr| self.vars.iter().map(|v| self.compile(&diff(e, v)?)).collect();
        Ok(Equations {
            f: f.iter().map(|e| self.compile(e)).collect::<Result<_>>()?,
            jacobian: f.iter().map(partials).collect::<Result<_>>()?,
        })
    }

    /// Where `equations` are 0 near `start` (`polish`).
    pub(crate) fn solve(&self, equations: &Equations, start: &[f64]) -> std::result::Result<Polished, Cause> {
        self.polish(&equations.f, &equations.jacobian, start)
    }

    /// `expr` ready to be worked out by `at`.
    pub(crate) fn compile(&self, expr: &Expr) -> Result<Compiled> {
        // slot 0 is the evaluator's own (`bounded.rs`)
        let mut inputs = vec![""];
        inputs.extend(self.vars.iter().map(String::as_str));
        inputs.extend(self.constants.iter().map(|(name, _)| name.as_str()));
        compile(expr, &inputs)
    }

    /// The value and error of `f` (from `compile`) at `point`, each coordinate of which is
    /// only known to within `off`. A value that isn't a number is an error too.
    pub(crate) fn at(
        &self,
        f: &Compiled,
        point: &[f64],
        off: &[f64],
    ) -> std::result::Result<(f64, f64), Cause> {
        let inputs: Vec<Known> = point
            .iter()
            .zip(off)
            .map(|(&x, &error)| Known::real(x, error))
            .chain(self.constants.iter().map(|(_, known)| *known))
            .collect();
        match bounded::at_inputs(f, &self.written, &inputs) {
            Verdict::Found(found) if found.value.value.re.is_finite() => {
                Ok((found.value.value.re, found.value.error))
            }
            Verdict::CantTell(why) => Err(why.cause),
            Verdict::Found(_) | Verdict::None(_) => Err(Cause::NumericIntegral(IntegralStop::NoDigits)),
        }
    }

    /// `at` with the point taken as exact.
    pub(crate) fn value(&self, f: &Compiled, point: &[f64]) -> std::result::Result<(f64, f64), Cause> {
        self.at(f, point, &vec![0.0; point.len()])
    }

    /// `expr` with the values put in, once for each constant moved up and once down by its
    /// error: what a claim about the plain one has to hold for too.
    pub(crate) fn perturbed(&self, expr: &Expr) -> Result<Vec<Expr>> {
        let mut all = Vec::with_capacity(2 * self.constants.len());
        for i in 0..self.constants.len() {
            for way in [-1.0, 1.0] {
                all.push(self.moved(expr, Some((i, way)))?);
            }
        }
        Ok(all)
    }

    fn moved(&self, expr: &Expr, which: Option<(usize, f64)>) -> Result<Expr> {
        let values = self.constants.iter().enumerate().map(|(i, (name, known))| {
            let mut x = known.value.re;
            if let Some((_, way)) = which.filter(|(at, _)| *at == i) {
                // no less than a few ulps, or the move is lost
                x += way * known.error.max(4.0 * f64::EPSILON * x.abs());
            }
            (name.clone(), Expr::Num(Number::Approx(x)))
        });
        substitute_all(expr, &values.collect())
    }

    /// Where the equations `f` (with `jacobian`, their partials in the variables) are 0 near
    /// `start`, and how far off that is: Newton steps on the measured values, then
    /// |J⁻¹|·(|f| + its error). An error where J can't be told from a singular one, or where
    /// f doesn't come down to within its error.
    fn polish(
        &self,
        f: &[Compiled],
        jacobian: &[Vec<Compiled>],
        start: &[f64],
    ) -> std::result::Result<Polished, Cause> {
        let n = start.len();
        let values =
            |p: &[f64]| f.iter().map(|f| self.value(f, p)).collect::<std::result::Result<Vec<_>, _>>();
        let size = |v: &[(f64, f64)]| v.iter().map(|(v, _)| v.abs()).sum::<f64>();
        let mut p = start.to_vec();
        let mut v = values(&p)?;
        let mut partials = Vec::new();
        for step in 0..=POLISH_STEPS {
            partials = Vec::with_capacity(n);
            for row in jacobian {
                partials
                    .push(row.iter().map(|d| self.value(d, &p)).collect::<std::result::Result<Vec<_>, _>>()?);
            }
            set_apart(&p, &mut v, &mut partials);
            let exact = v.iter().all(|&(v, e)| v == 0.0 && e == 0.0);
            if exact {
                return Ok(Polished { off: vec![0.0; n], at: p });
            }
            let inverse = inverse(&partials).ok_or(Cause::ErrorHidesPoint)?;
            if step == POLISH_STEPS {
                break;
            }
            let next: Vec<f64> =
                (0..n).map(|i| p[i] - (0..n).map(|j| inverse[i][j] * v[j].0).sum::<f64>()).collect();
            if !next.iter().all(|x| x.is_finite()) || next == p {
                break;
            }
            let moved = values(&next)?;
            if size(&moved) >= size(&v) {
                break;
            }
            (p, v) = (next, moved);
        }
        let inverse = inverse(&partials).ok_or(Cause::ErrorHidesPoint)?;
        // how much of J⁻¹ the errors of J could undo
        let row_errors: Vec<f64> = partials.iter().map(|row| row.iter().map(|d| d.1).sum()).collect();
        for row in &inverse {
            let doubt: f64 = row.iter().zip(&row_errors).map(|(a, e)| a.abs() * e).sum();
            if doubt >= 0.5 {
                return Err(Cause::ErrorHidesPoint);
            }
        }
        for (row, &(value, error)) in partials.iter().zip(&v) {
            let reach: f64 = row.iter().zip(&p).map(|((d, _), x)| d.abs() * x.abs().max(1.0)).sum();
            if value.abs() > 8.0 * error + 1e-12 * reach {
                return Err(Cause::ErrorHidesPoint);
            }
        }
        let off = (0..n)
            .map(|i| {
                let carried: f64 = (0..n).map(|j| inverse[i][j].abs() * (v[j].0.abs() + v[j].1)).sum();
                2.0 * carried + 4.0 * f64::EPSILON * p[i].abs()
            })
            .collect();
        Ok(Polished { at: p, off })
    }
}

/// A variable that its own equation alone holds, and which that equation already puts at 0
/// to rounding (z in the gradient of y² + z⁴): the search's value stands, as for any function
/// without errors, though J is singular there. Its row is made the identity's.
fn set_apart(p: &[f64], v: &mut [(f64, f64)], partials: &mut [Vec<(f64, f64)>]) {
    for i in 0..p.len() {
        let alone = (0..p.len()).all(|k| k == i || (partials[i][k].0 == 0.0 && partials[k][i].0 == 0.0));
        let (value, error) = v[i];
        let settled = value.abs() <= 1e-12 && error <= 16.0 * f64::EPSILON * value.abs();
        if alone && settled && partials[i][i].0.abs() <= 1e-6 {
            (v[i], partials[i][i]) = ((0.0, 0.0), (1.0, 0.0));
        }
    }
}

/// What `classify` says of `entries`, each known to within its error, when it says the same
/// with every one of them turned up or down by it; `None` when the error could change it.
pub(crate) fn agreed<K: PartialEq>(entries: &[(f64, f64)], classify: impl Fn(&[f64]) -> K) -> Option<K> {
    let mut values: Vec<f64> = entries.iter().map(|&(v, _)| v).collect();
    let said = classify(&values);
    let unsure: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].1 > 0.0).collect();
    if unsure.len() > MAX_ENTRIES {
        return None;
    }
    for ways in 0..1_usize << unsure.len() {
        for (bit, &i) in unsure.iter().enumerate() {
            let way = if ways >> bit & 1 == 1 { 1.0 } else { -1.0 };
            values[i] = entries[i].0 + way * entries[i].1;
        }
        if classify(&values) != said {
            return None;
        }
    }
    Some(said)
}

/// The inverse of a small matrix of values (their errors left aside), by Gauss–Jordan with
/// the largest pivot; `None` for a singular one.
fn inverse(a: &[Vec<(f64, f64)>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..2 * n).map(|j| if j < n { a[i][j].0 } else { f64::from(u8::from(j - n == i)) }).collect()
        })
        .collect();
    for column in 0..n {
        let pivot = (column..n).max_by(|&i, &j| m[i][column].abs().total_cmp(&m[j][column].abs()))?;
        m.swap(column, pivot);
        let lead = m[column][column];
        if !(lead.is_finite() && lead != 0.0) {
            return None;
        }
        for x in &mut m[column] {
            *x /= lead;
        }
        let row = m[column].clone();
        for (i, other) in m.iter_mut().enumerate() {
            if i != column {
                let factor = other[column];
                for (x, r) in other.iter_mut().zip(&row) {
                    *x -= factor * r;
                }
            }
        }
    }
    let found: Vec<Vec<f64>> = m.into_iter().map(|row| row[n..].to_vec()).collect();
    found.iter().flatten().all(|x| x.is_finite()).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_digits_both_ends_share() {
        assert_eq!(supported_value(1.234_567_89, 1e-4, 10), Some(1.23), "1.234 or 1.235 at four digits");
        assert_eq!(supported_value(1.234_567_89, 0.0, 6), Some(1.234_57));
        assert_eq!(supported_value(-0.0, 0.0, 10), Some(0.0));
        assert_eq!(supported_value(1e-12, 1e-11, 10), Some(0.0));
        assert_eq!(supported_value(0.5, 2.0, 10), None);
        assert_eq!(supported_value(f64::NAN, 0.0, 10), None);
    }

    #[test]
    fn a_small_inverse() {
        let exact = |x: f64| (x, 0.0);
        let m = vec![vec![exact(0.0), exact(2.0)], vec![exact(4.0), exact(0.0)]];
        assert_eq!(inverse(&m), Some(vec![vec![0.0, 0.25], vec![0.5, 0.0]]));
        assert_eq!(inverse(&[vec![exact(1.0), exact(2.0)], vec![exact(2.0), exact(4.0)]]), None);
    }

    #[test]
    fn an_error_that_could_change_the_answer() {
        let positive = |v: &[f64]| v[0] * v[1] > 0.0;
        assert_eq!(agreed(&[(1.0, 0.5), (2.0, 0.0)], positive), Some(true));
        assert_eq!(agreed(&[(1.0, 2.0), (2.0, 0.0)], positive), None);
    }
}
