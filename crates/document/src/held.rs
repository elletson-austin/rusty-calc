//! Printing what uses a constant that is only known to within an error (mathcore's
//! analysis.md, "A constant defined by an integral"): which text has to be read again with
//! those constants left as names (`Definitions::holding`), so that their errors are carried
//! into the value. Plots and exact work don't come here.

use mathcore::{
    Cause, Definitions, Expr, IntegralStop, Matrix, Refusal, Verdict, expand_calculus, free_vars, mentions,
    parse_with, simplify,
};

use crate::actions::{Supported, supported};
use crate::display::{Worked, number};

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
    let expr = simplify(&expr).expr;
    Ok(is_held_value(&expr, defs).then_some(expr))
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
