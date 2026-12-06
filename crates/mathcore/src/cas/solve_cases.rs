//! The special cases of a solve with parameters (C4i, docs/design/cas/c4-solving.md): the
//! generic answer holds where its guards do (`x = 1/a {a ≠ 0}`); at the values of the
//! parameters that make a guard fail, the problem is another one, so the answer ends with
//! those, each solved on its own:
//!
//! ```text
//! a*x = 1             x = 1/a {a ≠ 0}; for a = 0: no solutions
//! a*x^2 + x = 0       x = 0 or x = -1/a {a ≠ 0}; for a = 0: x = 0
//! ```
//!
//! A case is the equation (or system) with one parameter's value put in and solved again,
//! the plain way. One level only: what a case's own parameters need isn't split again
//! (`for a = 0: x = -c/b {b ≠ 0}`). A guard whose roots can't be found exactly (it has
//! several parameters, or no exact root) stays the guard alone; so does a case whose
//! solving fails (`x` gone from the equation: `0 = b`).

use std::fmt;

use crate::cas::calculus::substitute;
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve::{Solutions, solve_plain};
use crate::cas::system::{SystemSolutions, solve_checked};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, free_vars};

/// The most special values one answer lists: a guard of many factors is a long answer.
pub(crate) const MAX_CASES: usize = 8;

/// A special value of one parameter and what the problem has there: `for a = 0: x = 0`.
#[derive(Debug, Clone, PartialEq)]
pub struct Case<T> {
    pub parameter: String,
    pub value: Expr,
    pub answer: T,
}

impl<T: fmt::Display> fmt::Display for Case<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "for {} = {}: {}", self.parameter, self.value, self.answer)
    }
}

/// The values of one parameter that make one of `zeros` 0, and whether that is all of
/// them: each expression with exactly one variable that isn't in `unknowns` has its exact
/// real roots found (`a + 1`: -1; `a^2 - 1`: -1 and 1); one with several parameters, an
/// unknown in it, or a root that isn't an exact number leaves the answer incomplete. At
/// most `MAX_CASES`, each (parameter, value) once, in the order found.
#[must_use]
pub(crate) fn special_values(zeros: &[Expr], unknowns: &[String]) -> (Vec<(String, Expr)>, bool) {
    let mut found: Vec<(String, Expr)> = Vec::new();
    let mut complete = true;
    for zero in zeros {
        let vars = free_vars(zero);
        if vars.iter().any(|v| unknowns.contains(v)) {
            complete = false;
            continue;
        }
        let mut parameters = vars.into_iter();
        let (Some(p), None) = (parameters.next(), parameters.next()) else {
            // a number is never 0 here, several parameters have no one value to put in
            complete &= free_vars(zero).is_empty();
            continue;
        };
        let roots = match solve_plain(zero, &Expr::int(0), &p) {
            Ok(s) if s.unsolved.is_empty() && s.families.is_empty() && s.everything.is_none() => s.roots,
            Ok(_) | Err(_) => {
                complete = false;
                continue;
            }
        };
        for root in roots {
            if matches!(root, Expr::Guarded(..)) || !free_vars(&root).is_empty() || found.len() >= MAX_CASES {
                complete = false;
            } else if !found.contains(&(p.clone(), root.clone())) {
                found.push((p.clone(), root));
            }
        }
    }
    (found, complete)
}

/// The expressions that the roots' guards say aren't 0, each once.
fn nonzero_guards(roots: &[Expr]) -> Vec<Expr> {
    let mut zeros: Vec<Expr> = Vec::new();
    for root in roots {
        let Expr::Guarded(_, conditions) = root else { continue };
        for condition in conditions {
            if let Condition::NonZero(e) = condition
                && !zeros.contains(e)
            {
                zeros.push(e.clone());
            }
        }
    }
    zeros
}

/// The special cases of the equation lhs = rhs in `x`, whose generic answer is `found`: for
/// each value of a parameter that makes a `≠ 0` guard of a root fail, the equation with it
/// put in, solved the plain way. A case that can't be solved (x gone: `0 = b`) is left out.
#[must_use]
pub(crate) fn equation_cases(lhs: &Expr, rhs: &Expr, x: &str, found: &Solutions) -> Vec<Case<Solutions>> {
    let zeros = nonzero_guards(&found.roots);
    let (values, _) = special_values(&zeros, &[x.to_string()]);
    let mut cases = Vec::new();
    for (parameter, value) in values {
        // a case that fails to solve is not an answer: the guard alone says what it says
        let solved = substitute(lhs, &parameter, &value)
            .and_then(|l| substitute(rhs, &parameter, &value).map(|r| (l, r)))
            .and_then(|(l, r)| {
                // x gone and parameters left (`0 = b`) is an equation among them: a case that
                // is "none unless b = 0" is not "no solutions", so it isn't stated
                let difference = Expr::bin(BinOp::Sub, l.clone(), r.clone());
                // x/0 = b: defined nowhere
                if domain(&difference).is_some_and(|d| d.iter().any(|c| decided(c) == Some(false))) {
                    return Ok(Solutions::none(x));
                }
                let left = free_vars(&simplify(&difference).expr);
                if !left.is_empty() && !left.contains(x) {
                    return Err(MathError::new("solve: a case that is an equation in the parameters"));
                }
                solve_plain(&l, &r, x)
            });
        if let Ok(answer) = solved {
            cases.push(Case { parameter, value, answer });
        }
    }
    cases
}

/// `main`, a system's generic answer, with the special cases of its parameters (C4i): each
/// value of one parameter that makes one of `zeros` 0 (the factors of the elimination's
/// determinant, and of a leftover row), the system with it put in solved the plain way. A
/// case that can't be solved (a parameter left in a leftover row) is left out, or an error
/// when `strict` (a "no solutions" main answer is exact only if every case is known); so is
/// a "no solutions" case under a main answer that says so already.
pub(crate) fn with_cases(
    main: SystemSolutions,
    strict: bool,
    zeros: &[Expr],
    equations: &[(Expr, Expr)],
    unknowns: &[String],
) -> Result<SystemSolutions> {
    let (values, _) = special_values(zeros, unknowns);
    let mut cases = Vec::new();
    for (parameter, value) in values {
        let put = |e: &Expr| substitute(e, &parameter, &value);
        let mut put_in = Vec::with_capacity(equations.len());
        for (lhs, rhs) in equations {
            put_in.push((put(lhs)?, put(rhs)?));
        }
        // a case that fails to solve is not an answer: the guard alone says what it says
        let Ok(answer) = solve_checked(&put_in, unknowns, false) else {
            if strict {
                return Err(MathError::new("solve: a special case of its parameters can't be solved"));
            }
            continue;
        };
        if main == SystemSolutions::NoSolution && answer == main {
            continue;
        }
        cases.push(Case { parameter, value, answer });
    }
    if cases.is_empty() {
        return Ok(main);
    }
    Ok(SystemSolutions::Cases { main: Box::new(main), cases })
}
