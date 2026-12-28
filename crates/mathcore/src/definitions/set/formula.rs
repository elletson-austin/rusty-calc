//! A formula with variables left in it over an uncertain constant, as it is printed
//! (analysis.md, "Numeric searches that know their error"): each number in it that depends on
//! such a constant keeps the digits that constant's error supports.

use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::cas::simplify::{simplify, simplify_keeping_form};
use crate::definitions::set::Definitions;
use crate::definitions::set::uncertain::complex_expr;
use crate::lang::cause::{Cause, IntegralStop};
use crate::lang::error::Result;
use crate::lang::expr::{Constant, Expr, children, free_vars, mentions};
use crate::lang::number::Number;
use crate::lang::verdict::{CantTell, Verdict};
use crate::numeric::bounded::Known;
use crate::numeric::measured::supported_value;

/// The most constants whose errors are followed through a formula's coefficients one by one;
/// past it each constant is rounded where it stands.
const MAX_MOVED: usize = 8;

impl Definitions {
    /// `held` (read by `holding`, with variables left in it) as it is printed: simplified with
    /// the constants' values put in, every number that moves with one of them rounded to the
    /// digits its error supports, at most `most`. `None` when no number does. An error is
    /// "can't tell": some coefficient has no digit known. `keep_form` for a `factor`,
    /// `expand` or `apart` line.
    ///
    /// The numbers are followed by moving each constant up and down by its error. Where that
    /// changes the formula's shape (a coefficient's sign isn't known, or one that is 1 to
    /// within the error), each constant is rounded where it stands instead.
    pub fn rounded_formula(
        &self,
        held: &Expr,
        keep_form: bool,
        most: usize,
    ) -> Result<Option<std::result::Result<Expr, CantTell>>> {
        let names: Vec<(String, Known)> = free_vars(held)
            .iter()
            .filter_map(|n| self.uncertain.get(n.as_str()).map(|known| (n.to_string(), *known)))
            .collect();
        if names.is_empty() {
            return Ok(None);
        }
        let finish = |e: &Expr| if keep_form { simplify_keeping_form(e).expr } else { simplify(e).expr };
        let at = |moved: Option<(usize, f64, bool)>| -> Result<Expr> {
            let values: BTreeMap<String, Expr> = names
                .iter()
                .enumerate()
                .map(|(i, (name, known))| (name.clone(), value_of(*known, moved.filter(|m| m.0 == i))))
                .collect();
            Ok(finish(&substitute_all(held, &values)?))
        };
        if names.len() <= MAX_MOVED {
            let centre = at(None)?;
            let shape = blanked(&centre);
            let mut numbers = Vec::new();
            collect(&centre, &mut numbers);
            let mut off = vec![0.0_f64; numbers.len()];
            let mut same = true;
            for (i, (_, known)) in names.iter().enumerate() {
                let parts: &[bool] = if known.value.im == 0.0 { &[false] } else { &[false, true] };
                for &imaginary in parts {
                    let mut most_moved = vec![0.0_f64; numbers.len()];
                    for way in [-1.0, 1.0] {
                        let there = at(Some((i, way, imaginary)))?;
                        if blanked(&there) != shape {
                            same = false;
                            break;
                        }
                        let mut moved = Vec::new();
                        collect(&there, &mut moved);
                        for ((most, a), b) in most_moved.iter_mut().zip(&moved).zip(&numbers) {
                            *most = most.max((a - b).abs());
                        }
                    }
                    for (off, moved) in off.iter_mut().zip(most_moved) {
                        *off += moved;
                    }
                }
            }
            if same {
                if off.iter().all(|&off| off == 0.0) {
                    return Ok(None);
                }
                let mut index = 0;
                return Ok(Some(rounded(&centre, &numbers, &off, &mut index, most)));
            }
        }
        // a complex constant's letter would be simplified as a real number
        let tidied = if self.uses_complex_uncertain(held) { held.clone() } else { finish(held) };
        self.rounded_in_place(&tidied, most).map(Some)
    }

    /// `expr` with each largest part that is in uncertain constants alone replaced by its
    /// value, to the digits supported.
    fn rounded_in_place(&self, expr: &Expr, most: usize) -> Result<std::result::Result<Expr, CantTell>> {
        let vars = free_vars(expr);
        if !vars.is_empty() && vars.iter().all(|v| self.uncertain.contains_key(v.as_str())) {
            let complex = mentions(expr, Constant::I)
                || vars.iter().any(|v| self.uncertain[v.as_str()].value.im != 0.0);
            let no_digits = || CantTell::from(Cause::NumericIntegral(IntegralStop::NoDigits));
            let found = self.estimate_constant(expr, complex)?;
            let value = match found {
                Some(Verdict::Found(found)) => found.value,
                Some(Verdict::CantTell(why)) => return Ok(Err(why)),
                Some(Verdict::None(_)) | None => return Ok(Err(no_digits())),
            };
            let part = |x: f64| if x == 0.0 { Some(0.0) } else { supported_value(x, value.error, most) };
            let (re, im) = (part(value.value.re), part(value.value.im));
            let (Some(re), Some(im)) = (re, im) else { return Ok(Err(no_digits())) };
            let number = |x: f64| Number::Approx(x);
            let written =
                if im == 0.0 { Expr::Num(number(re)) } else { complex_expr(&number(re), &number(im)) };
            return Ok(Ok(written));
        }
        let mut parts = Vec::new();
        for child in children(expr) {
            match self.rounded_in_place(child, most)? {
                Ok(part) => parts.push(part),
                Err(why) => return Ok(Err(why)),
            }
        }
        Ok(Ok(expr.with_children(parts)))
    }
}

/// A constant's value, moved by its error one way (along the real line or the imaginary one).
fn value_of(known: Known, moved: Option<(usize, f64, bool)>) -> Expr {
    let (mut re, mut im) = (known.value.re, known.value.im);
    if let Some((_, way, imaginary)) = moved {
        let part = if imaginary { &mut im } else { &mut re };
        // no less than a few ulps, or the move is lost
        *part += way * known.error.max(4.0 * f64::EPSILON * part.abs());
    }
    if im == 0.0 {
        Expr::Num(Number::Approx(re))
    } else {
        complex_expr(&Number::Approx(re), &Number::Approx(im))
    }
}

/// `expr` with every number 0: what two formulas that differ in their numbers share.
fn blanked(expr: &Expr) -> Expr {
    match expr {
        Expr::Num(_) => Expr::int(0),
        Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => expr.with_children(children(expr).into_iter().map(blanked).collect()),
    }
}

/// The numbers of `expr`, in the order `children` walks them.
fn collect(expr: &Expr, numbers: &mut Vec<f64>) {
    if let Expr::Num(n) = expr {
        numbers.push(n.to_f64());
    }
    for child in children(expr) {
        collect(child, numbers);
    }
}

/// `expr` with its `index`-th number onwards rounded by how far each moved.
fn rounded(
    expr: &Expr,
    numbers: &[f64],
    off: &[f64],
    index: &mut usize,
    most: usize,
) -> std::result::Result<Expr, CantTell> {
    if let Expr::Num(n) = expr {
        let (x, moved) = (numbers[*index], off[*index]);
        *index += 1;
        if moved == 0.0 {
            return Ok(Expr::Num(n.clone()));
        }
        let value = supported_value(x, moved + 4.0 * f64::EPSILON * x.abs(), most)
            .ok_or(Cause::NumericIntegral(IntegralStop::NoDigits))?;
        return Ok(Expr::Num(Number::Approx(value)));
    }
    let parts = children(expr)
        .into_iter()
        .map(|child| rounded(child, numbers, off, index, most))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(expr.with_children(parts))
}
