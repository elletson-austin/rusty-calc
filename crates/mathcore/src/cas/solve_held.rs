//! Undoing with an inverse held (docs/design/cas/c4-solving.md, "An inverse held"):
//!
//! ```text
//! sin(atan(x + x)) = 1      undoing needs x once; simplifying joins x + x, but writes the
//!                           sine as a root, 2x/√(4x² + 1), which has x twice
//! sin(v) - 1 = 0            so atan(2x) is a letter while the rest is simplified,
//! sin(atan(2*x)) - 1 = 0    then put back: x occurs once
//! ```

use crate::cas::calculus::{fresh_name, substitute};
use crate::cas::isolate::isolate;
use crate::cas::simplify::simplify;
use crate::cas::solve::{Solutions, undone};
use crate::lang::error::Result;
use crate::lang::expr::{Condition, Expr, Func, children, free_vars};

/// `difference` = 0 undone with its one inverse trig call of `x` held. `None` when there is
/// none, or two that differ, or undoing doesn't take what is left. `conditions` are the
/// domain's, all of them checked at each root.
pub(crate) fn by_held_inverse(
    difference: &Expr,
    x: &str,
    conditions: &[Condition],
) -> Result<Option<Solutions>> {
    let letter = fresh_name(&free_vars(difference))?;
    let mut call = None;
    let Some(held) = hold(difference, x, &Expr::Var(letter.clone()), &mut call) else { return Ok(None) };
    let Some(call) = call else { return Ok(None) };
    let left = substitute(&simplify(&held).expr, letter.as_str(), &call)?;
    let Some(mut found) = isolate(&left, &Expr::int(0), x)? else { return Ok(None) };
    found
        .guards
        .extend(conditions.iter().filter(|c| c.exprs().iter().any(|e| free_vars(e).contains(x))).cloned());
    undone(found, x, conditions)
}

/// `e` with `letter` for its inverse trig calls of `x`, which must all be `call` once their
/// arguments are simplified. `None` when two differ, or a variable is bound in `e` (the
/// letter would leave its range).
fn hold(e: &Expr, x: &str, letter: &Expr, call: &mut Option<Expr>) -> Option<Expr> {
    match e {
        Expr::Call(f @ (Func::Asin | Func::Acos | Func::Atan | Func::Acot | Func::Asec | Func::Acsc), u)
            if free_vars(u).contains(x) =>
        {
            let this = Expr::call(*f, simplify(u).expr);
            (*call.get_or_insert_with(|| this.clone()) == this).then(|| letter.clone())
        }
        Expr::Diff(..) | Expr::Integrate { .. } | Expr::Sum { .. } | Expr::RootSum { .. } => None,
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => Some(e.clone()),
        Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            let parts =
                children(e).into_iter().map(|c| hold(c, x, letter, call)).collect::<Option<Vec<_>>>()?;
            Some(e.with_children(parts))
        }
    }
}
