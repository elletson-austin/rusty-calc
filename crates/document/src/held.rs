//! Printing what uses a constant that is only known to within an error (mathcore's
//! analysis.md, "A constant defined by an integral"): which text has to be read again with
//! those constants left as names (`Definitions::holding`), so that their errors are carried
//! into the value. Plots and exact work don't come here.

use mathcore::{
    BinOp, CantTell, Cause, Constant, Definitions, Expr, IntegralStop, Matrix, Number, Refusal, Told,
    ToldPoints, Verdict, expand_calculus, free_vars, mentions, parse_with, simplify, substitute_all,
};

use crate::actions::{Supported, supported};
use crate::display::Worked;
use crate::format::format_g;

/// Two parts, each written as a number, as the expression `a + b*i`.
pub(crate) fn number(re: &str, im: &str) -> Option<Expr> {
    if im == "0" {
        return real(re);
    }
    let imaginary = Expr::bin(BinOp::Mul, real(im)?, Expr::Const(Constant::I));
    if re == "0" { Some(imaginary) } else { Some(Expr::bin(BinOp::Add, real(re)?, imaginary)) }
}

/// A number as written: `1.2e+02`, whose digits stop short of the units, as 1.2*10^2, since
/// the number alone would print as `120`, one digit more than is known.
fn real(text: &str) -> Option<Expr> {
    let approx = |text: &str| text.parse().ok().map(|x| Expr::Num(Number::Approx(x)));
    let whole = text.parse().ok().map(|x| format_g(x, 6))?;
    match text.split_once("e+") {
        Some((mantissa, power)) if !whole.contains('e') => {
            let ten = Expr::bin(BinOp::Pow, Expr::int(10), Expr::int(power.parse().ok()?));
            Some(Expr::bin(BinOp::Mul, approx(mantissa)?, ten))
        }
        Some(_) | None => approx(text),
    }
}

/// Whether `value`, worked out from the plain definitions, is exact: whatever constants it
/// came from, there is nothing to mark.
fn is_exact(value: &Expr) -> bool {
    matches!(value, Expr::Num(n) if n.is_exact())
}

/// Whether `expr`, read by `holding`, is a value that depends on an uncertain constant:
/// no variable in it but those.
fn is_held_value(expr: &Expr, defs: &Definitions) -> bool {
    defs.uses_uncertain(expr)
        && free_vars(expr).iter().all(|name| defs.uses_uncertain(&Expr::var(name.as_str())))
}

/// `text` as it has to be worked out for printing, when its value uses an uncertain constant:
/// `plain` is what it simplifies to with the values put in. `None` when the plain value is
/// the one to print (also a formula in variables, which is exact work and unchanged). An
/// error when it can't be read with the names: then there is no value to print.
pub(crate) fn held_expr(text: &str, defs: &Definitions, plain: &Expr) -> mathcore::Result<Option<Expr>> {
    let Some(held) = defs.holding() else { return Ok(None) };
    if is_exact(plain) {
        return Ok(None);
    }
    let expr = expand_calculus(&parse_with(text, held)?)?;
    // `a - a` is 0 whatever a is within its error
    if defs.uses_uncertain(&expr)
        && let Some(n) = defs.exactly(&expr)
    {
        return Ok(Some(Expr::Num(n)));
    }
    if is_held_value(&expr, defs) {
        return Ok(Some(expr));
    }
    // a variable that drops out (`a + x - x`) leaves a value too
    if !defs.uses_uncertain(&expr) || !free_vars(plain).is_empty() {
        return Ok(None);
    }
    if defs.uses_complex_uncertain(&expr) {
        // it can't be simplified by its name; the value is the same at every x, so at 1
        let ones = free_vars(&expr)
            .iter()
            .filter(|name| !defs.uses_uncertain(&Expr::var(name.as_str())))
            .map(|name| (name.to_string(), Expr::int(1)))
            .collect();
        return substitute_all(&expr, &ones).map(Some);
    }
    let expr = simplify(&expr).expr;
    Ok(is_held_value(&expr, defs).then_some(expr))
}

/// `text` as it is printed when it has variables left and its numbers depend on an
/// uncertain constant: each to the digits that constant's error supports, at most `most`
/// (mathcore's `rounded_formula`). `plain` is what it simplifies to with the values put in.
/// `None` when it is the one to print.
pub(crate) fn held_formula(
    text: &str,
    defs: &Definitions,
    plain: &Expr,
    keep_form: bool,
    most: usize,
) -> mathcore::Result<Option<Result<Expr, CantTell>>> {
    let Some(held) = defs.holding() else { return Ok(None) };
    if free_vars(plain).is_empty() {
        return Ok(None);
    }
    let expr = expand_calculus(&parse_with(text, held)?)?;
    defs.rounded_formula(&expr, keep_form, most)
}

/// A number of a point worked out with errors, as a list says it: to the digits that are
/// known (`1.2e+02`, not `120`, where they stop short of the units), or that it can't tell.
pub(crate) fn told_number(value: Option<(f64, usize)>) -> String {
    value.map_or_else(|| "can't tell".to_string(), |(v, digits)| format_g(v, digits))
}

/// What a point is: `word`, the plain search's, where the errors can't change it.
pub(crate) fn told_word(told: &Told, word: &str) -> String {
    if told.kind_holds { word.to_string() } else { format!("can't tell: {}", Cause::ErrorHidesKind) }
}

/// The line for a point the search saw that nothing can be said of.
pub(crate) fn untold(why: &Cause) -> String {
    format!("can't tell: {why}, at a point the search saw")
}

/// Whether every point is told in full and a proof that they are all holds up.
pub(crate) fn whole(told: &ToldPoints) -> bool {
    told.all
        && told
            .points
            .iter()
            .chain(&told.singular)
            .all(|point| point.as_ref().is_ok_and(|p| p.at.iter().all(Option::is_some) && p.kind_holds))
}

/// `why` a curve of points can't be listed, without the values along it: the fixed rule's
/// and the constants' own digits aren't to be trusted.
pub(crate) fn unvalued(mut why: CantTell) -> CantTell {
    if let Cause::CurveOfCriticalPoints { values, .. } | Cause::CurveOfExtrema { values, .. } = &mut why.cause
    {
        *values = Box::default();
    }
    why
}

/// Of one coordinate or entry, `plain` as printed otherwise and `held` as the held reading
/// has it: the held one when its errors are to be carried.
pub(crate) fn held_part<'a>(plain: &Expr, held: Option<&'a Expr>, defs: &Definitions) -> Option<&'a Expr> {
    held.filter(|expr| !is_exact(plain) && is_held_value(expr, defs))
}

/// `plain`'s parts with those that use an uncertain constant rounded to the digits their
/// error supports, as the display column has them: `None` when none does.
fn rounded_parts<'a>(
    parts: impl Iterator<Item = (&'a Expr, Option<&'a Expr>)>,
    defs: &Definitions,
) -> Option<Result<Vec<Expr>, Refusal>> {
    let mut any = false;
    let mut rounded = Vec::new();
    for (plain, held) in parts {
        // an entry with variables: its coefficients are rounded where they stand
        if let Some(held) = held.filter(|_| !is_exact(plain) && !free_vars(plain).is_empty())
            && defs.uses_uncertain(held)
        {
            match defs.rounded_formula(held, false, 6) {
                Ok(Some(Ok(value))) => {
                    any = true;
                    rounded.push(value);
                    continue;
                }
                Ok(Some(Err(why))) => return Some(Err(Refusal::CantTell(why))),
                Ok(None) => {}
                Err(_) => return Some(Err(cant_tell(IntegralStop::NoDigits))),
            }
        }
        let Some(held) = held_part(plain, held, defs) else {
            rounded.push(plain.clone());
            continue;
        };
        any = true;
        match rounded_value(held, mentions(plain, mathcore::Constant::I), defs) {
            Ok(value) => rounded.push(value.unwrap_or_else(|| plain.clone())),
            Err(why) => return Some(Err(why)),
        }
    }
    any.then_some(Ok(rounded))
}

/// `held` to the column's six digits, or why it can't be told. `Ok(None)` for a value that
/// isn't a number, which prints as it did.
fn rounded_value(held: &Expr, complex: bool, defs: &Definitions) -> Result<Option<Expr>, Refusal> {
    if let Some(n) = defs.exactly(held) {
        return Ok(Some(Expr::Num(n)));
    }
    let found = match defs.estimate_constant(held, complex) {
        Ok(Some(found)) => found,
        // it read and compiled with the values put in, so it does with the names
        Ok(None) | Err(_) => return Err(cant_tell(IntegralStop::NoDigits)),
    };
    match found {
        Verdict::Found(found) => match supported(found.value, 6) {
            Some(Supported::Digits(re, im)) => Ok(number(&re, &im)),
            Some(Supported::Number(_)) => Ok(None),
            None => Err(cant_tell(IntegralStop::NoDigits)),
        },
        Verdict::None(proof) => Err(Refusal::None(proof.to_string())),
        Verdict::CantTell(why) => Err(Refusal::CantTell(why)),
    }
}

fn cant_tell(stop: IntegralStop) -> Refusal {
    Refusal::CantTell(Cause::NumericIntegral(stop).into())
}

/// The point or vector `name`'s coordinates as a result after `≈`, when one of them is only
/// known to within an error.
pub(crate) fn rounded_shaped(
    name: &str,
    defs: &Definitions,
    worked: fn(Vec<Expr>) -> Worked,
) -> Option<Worked> {
    let held = defs.holding()?.shaped(name)?;
    let plain = defs.shaped(name)?;
    let parts = plain.parts().iter().enumerate().map(|(i, part)| (part, held.parts().get(i)));
    Some(match rounded_parts(parts, defs)? {
        Ok(parts) => Worked::Rounded(Box::new(worked(parts))),
        Err(why) => Worked::Unanswered(why),
    })
}

/// `plain`, a matrix, as a result after `≈`, when an entry of `held` (the same matrix from
/// the held reading) is only known to within an error.
pub(crate) fn rounded_matrix(plain: &Matrix, held: &Matrix, defs: &Definitions) -> Option<Worked> {
    let entries = plain.rows().iter().enumerate().flat_map(|(r, row)| {
        row.iter().enumerate().map(move |(c, entry)| (entry, held.rows().get(r).and_then(|row| row.get(c))))
    });
    let columns = plain.column_count().max(1);
    Some(match rounded_parts(entries, defs)? {
        Ok(entries) => {
            let rows = entries.chunks(columns).map(<[Expr]>::to_vec).collect();
            Worked::Rounded(Box::new(Worked::Matrix(plain.with_rows(rows))))
        }
        Err(why) => Worked::Unanswered(why),
    })
}
