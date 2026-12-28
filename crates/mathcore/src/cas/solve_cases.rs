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
//! the plain way. An equation's case may split again on the parameters its own answer
//! needs (C4j): `a*x = b` is `x = b/a {a ≠ 0}; for a = 0: (no solutions; for b = 0: every
//! x)`, a case nested in a case printing in parentheses. At most `MAX_LEVELS` deep and
//! `MAX_CASES` cases in all. A guard with several parameters (`a*d - b*c ≠ 0`) is a case
//! for one of them (`for a = b*c/d {d ≠ 0}`, with the guard of the value shown); when no
//! parameter can be solved for exactly, it stays the guard alone, and so does a case
//! whose solving fails. A system's cases nest the same way (C4k, `Depth`).

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::isolate::occurrences;
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve::{Solutions, judge, solve_plain};
use crate::cas::system::{SystemSolutions, solve_checked};
use crate::lang::error::MathError;
use crate::lang::expr::{BinOp, Condition, Expr, free_vars};
use crate::lang::verdict::{Stopped, Verdict};

/// The most special values one answer lists, all levels together: a guard of many factors
/// is a long answer.
pub(crate) const MAX_CASES: usize = 8;

/// How deep cases nest: `for a = 0: (…; for b = 0: (…; for c = 0: …))`, the quadratic's.
pub(crate) const MAX_LEVELS: usize = 3;

/// A special value of one parameter and what the problem has there: `for a = 0: x = 0`.
#[derive(Debug, Clone, PartialEq)]
pub struct Case<T> {
    pub parameter: String,
    pub value: Expr,
    pub answer: T,
}

/// An answer that may have cases of its own, so its case prints with parentheses.
pub trait Nested {
    fn has_cases(&self) -> bool;
}

impl Nested for SystemSolutions {
    fn has_cases(&self) -> bool {
        match self {
            SystemSolutions::Cases { .. } => true,
            SystemSolutions::Solved { .. } => false,
        }
    }
}

impl Nested for Solutions {
    fn has_cases(&self) -> bool {
        !self.cases.is_empty()
    }
}

/// A case's answer is a verdict (O9a): only a found one has cases.
impl<T: Nested> Nested for Verdict<T> {
    fn has_cases(&self) -> bool {
        self.found().is_some_and(Nested::has_cases)
    }
}

/// The values of one parameter that make one of `zeros` 0, and whether that is all of
/// them, with room for `limit` values: each expression with exactly one variable that isn't in
/// `unknowns` has its exact real roots found (`a + 1`: -1; `a^2 - 1`: -1 and 1); one with
/// several parameters, an unknown in it, or a root that isn't an exact number leaves the
/// answer incomplete, each (parameter, value) once, in the order found. With `several`, an
/// expression with several parameters is solved for the first one it can be (`a*d - b*c`:
/// `a = b*c/d {d ≠ 0}`,
/// kept guarded: the value of a case says where it holds). Such a root leaves the answer
/// incomplete: where its guard fails (`d = 0`) is no case.
#[must_use]
fn values_within(
    zeros: &[Expr],
    unknowns: &[String],
    limit: usize,
    several: bool,
) -> (Vec<(String, Expr)>, bool) {
    let mut found: Vec<(String, Expr)> = Vec::new();
    let mut complete = true;
    // a product is 0 where a factor is (`a*b`: a = 0, b = 0), each factor its own zero
    let split: Vec<Expr>;
    let zeros = if several {
        split = zeros.iter().flat_map(factors_of_product).collect();
        &split[..]
    } else {
        zeros
    };
    for zero in zeros {
        let vars = free_vars(zero);
        if vars.iter().any(|v| unknowns.contains(v)) {
            complete = false;
            continue;
        }
        if vars.len() > 1 {
            let solved = if several { solved_for_one(zero, &vars) } else { None };
            match solved {
                Some((p, root)) if found.len() < limit => {
                    complete &= !matches!(root, Expr::Guarded(..));
                    if !found.contains(&(p.clone(), root.clone())) {
                        found.push((p, root));
                    }
                }
                Some(_) | None => complete = false,
            }
            continue;
        }
        let mut parameters = vars.into_iter();
        let Some(p) = parameters.next() else {
            // a number is never 0 here
            continue;
        };
        if by_the_cubic_formula(zero, &p) {
            complete = false;
            continue;
        }
        let roots = match solve_plain(zero, &Expr::int(0), &p) {
            Ok(s) if s.unsolved.is_empty() && s.families.is_empty() && !has_a_set(&s) => s.roots,
            Ok(_) | Err(_) => {
                complete = false;
                continue;
            }
        };
        for root in roots {
            if matches!(root, Expr::Guarded(..)) || !free_vars(&root).is_empty() || found.len() >= limit {
                complete = false;
            } else if !found.contains(&(p.clone(), root.clone())) {
                found.push((p.clone(), root));
            }
        }
    }
    (found, complete)
}

/// The factors of a product, `a*b*(c + 1)`: `a`, `b`, `c + 1`; anything else is its own
/// (at most `MAX_CASES` of them: more would be cut off by the limit anyway).
fn factors_of_product(zero: &Expr) -> Vec<Expr> {
    let mut factors = Vec::new();
    let mut pending = vec![zero];
    while let Some(e) = pending.pop() {
        if let Expr::Bin(BinOp::Mul, a, b) = e
            && factors.len() + pending.len() < MAX_CASES
        {
            pending.push(b);
            pending.push(a);
        } else {
            factors.push(e.clone());
        }
    }
    factors
}

/// Whether solving `zero = 0` for `p` would give roots by the cubic formula (C4m). Such a
/// root is no case: put back in, nothing can see that it makes `zero` 0 (that takes the
/// identities of cosines and cube roots), so the case would divide by it. A cube undone
/// (`a^3 = 2`, p occurring once) is one: Canon reduces its power.
fn by_the_cubic_formula(zero: &Expr, p: &str) -> bool {
    let poly = Canon::of(zero).zip(Canon::of(&Expr::var(p))).and_then(|(zero, p)| Poly::of(&zero, &p));
    let Some(factors) = poly.and_then(|poly| poly.factor()) else { return false };
    let cubic = factors.factors.iter().any(|(f, _)| f.degree() == Some(3));
    let once = factors.factors.len() == 1 && occurrences(zero, p) == 1;
    cubic && !once
}

/// The first parameter (in name order) `zero = 0` has exactly one exact root for, and that
/// root: `a*d - b*c` gives `a`, `b*c/d {d ≠ 0}`. A root whose guard isn't only `≠ 0`, or
/// that still has the parameter in it, doesn't count.
fn solved_for_one(zero: &Expr, vars: &std::collections::BTreeSet<String>) -> Option<(String, Expr)> {
    for p in vars {
        if by_the_cubic_formula(zero, p) {
            continue;
        }
        let Ok(s) = solve_plain(zero, &Expr::int(0), p) else { continue };
        if !s.unsolved.is_empty() || !s.families.is_empty() || has_a_set(&s) || s.roots.len() != 1 {
            continue;
        }
        let root = s.roots.into_iter().next()?;
        let (value, guards) = match &root {
            Expr::Guarded(value, guards) => (value.as_ref(), guards.as_slice()),
            other => (other, &[][..]),
        };
        if free_vars(value).contains(p) || !guards.iter().all(|g| matches!(g, Condition::NonZero(_))) {
            continue;
        }
        return Some((p.clone(), root));
    }
    None
}

/// Whether whole stretches of x solve: "every x" or a span.
fn has_a_set(s: &Solutions) -> bool {
    s.everything.is_some() || !s.intervals.is_empty()
}

/// What a case's value puts in: the value, without the guard it is shown with.
fn put_in(value: &Expr) -> &Expr {
    match value {
        Expr::Guarded(inner, _) => inner,
        other => other,
    }
}

/// The `≠ 0` expressions a guarded value is under.
fn guard_zeros(value: &Expr) -> Vec<Expr> {
    nonzero_guards(std::slice::from_ref(value))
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
/// put in, solved the plain way, and that answer's own cases in turn (C4j: at most
/// `MAX_LEVELS` deep, `MAX_CASES` cases in all). A case that can't be solved is left out.
///
/// An equation with no `x` in it and parameters (`a + b = 2`) holds for every x where they
/// say so and has no solutions elsewhere: its cases are the values that make it hold, and
/// when they can't all be found it is an error ("can't tell"), not "no solutions".
pub(crate) fn equation_cases(
    lhs: &Expr,
    rhs: &Expr,
    x: &str,
    found: &Solutions,
) -> Stopped<Vec<Case<Verdict<Solutions>>>> {
    let mut budget = MAX_CASES;
    let residual = simplify(&Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone())).expr;
    let left = free_vars(&residual);
    if !left.is_empty() && !left.contains(x) && found.roots.is_empty() && !has_a_set(found) {
        let (values, complete) =
            values_within(std::slice::from_ref(&residual), &[x.to_string()], budget, true);
        if !complete || values.is_empty() {
            return Err(MathError::new(format!(
                "solve: {residual} = 0 is an equation among the parameters, which solve can't state yet"
            ))
            .into());
        }
        let mut cases = Vec::new();
        for (parameter, value) in values {
            let answer = case_answer(lhs, rhs, x, (&parameter, &value), &[], 1, &mut budget)?;
            cases.push(Case { parameter, value, answer: judge(answer) });
        }
        return Ok(cases);
    }
    let mut zeros = nonzero_guards(&found.roots);
    zeros.extend(found.nonzero.iter().cloned());
    Ok(cases_for(lhs, rhs, x, &zeros, &[], 1, &mut budget))
}

/// The cases, at nesting `level`, of the values that make one of `zeros` 0, except those
/// the value of an enclosing case already excludes (`assumed`: that case holds only where
/// they aren't 0, so a case at 0 there would contradict it).
fn cases_for(
    lhs: &Expr,
    rhs: &Expr,
    x: &str,
    zeros: &[Expr],
    assumed: &[Expr],
    level: usize,
    budget: &mut usize,
) -> Vec<Case<Verdict<Solutions>>> {
    let zeros: Vec<Expr> = zeros.iter().filter(|z| !assumed.contains(z)).cloned().collect();
    let (values, _) = values_within(&zeros, &[x.to_string()], *budget, true);
    let mut cases = Vec::new();
    for (parameter, value) in values {
        // a case that fails to solve is not an answer: the guard alone says what it says
        if let Ok(answer) = case_answer(lhs, rhs, x, (&parameter, &value), assumed, level, budget) {
            cases.push(Case { parameter, value, answer: judge(answer) });
        }
    }
    cases
}

/// The answer of lhs = rhs with `case` (a parameter and its value) put in, one case of the
/// level `level`. When `x` is gone and parameters are left (`0 = b`) the equation is among
/// them: no solutions, except where they hold, which are its cases (`for b = 0: every x`)
/// when every such value can be found; else an error, the guard alone.
fn case_answer(
    lhs: &Expr,
    rhs: &Expr,
    x: &str,
    case: (&str, &Expr),
    assumed: &[Expr],
    level: usize,
    budget: &mut usize,
) -> Stopped<Solutions> {
    if *budget == 0 {
        return Err(MathError::new("solve: too many special cases").into());
    }
    *budget -= 1;
    let (parameter, value) = case;
    let mut l = substitute(lhs, parameter, put_in(value))?;
    let mut r = substitute(rhs, parameter, put_in(value))?;
    if !free_vars(put_in(value)).is_empty() {
        // a value with parameters leaves sums that cancel (`b*c/d*d - b*c`): simplified,
        // so a coefficient that is 0 is seen as 0
        l = simplify(&l).expr;
        r = simplify(&r).expr;
    }
    let difference = Expr::bin(BinOp::Sub, l.clone(), r.clone());
    // x/0 = b: defined nowhere
    if domain(&difference).is_some_and(|d| d.iter().any(|c| decided(c) == Some(false))) {
        return Ok(Solutions::none(x));
    }
    let mut assumed = assumed.to_vec();
    assumed.extend(guard_zeros(value));
    let residual = simplify(&difference).expr;
    let left = free_vars(&residual);
    if !left.is_empty() && !left.contains(x) {
        if level >= MAX_LEVELS {
            return Err(MathError::new("solve: a case that is an equation in the parameters").into());
        }
        // an equation among the parameters: it holds where they say, and nowhere else is
        // "no solutions" only if every such value is a case
        let (values, complete) = values_within(&[residual], &[x.to_string()], *budget, true);
        if !complete || values.is_empty() {
            return Err(MathError::new("solve: a case that is an equation in the parameters").into());
        }
        let mut answer = Solutions::none(x);
        for (p, v) in values {
            let inner = case_answer(&l, &r, x, (&p, &v), &assumed, level + 1, budget)?;
            answer.cases.push(Case { parameter: p, value: v, answer: judge(inner) });
        }
        return Ok(answer);
    }
    let mut answer = solve_plain(&l, &r, x)?;
    if level < MAX_LEVELS {
        let mut zeros = nonzero_guards(&answer.roots);
        zeros.extend(answer.nonzero.iter().cloned());
        answer.cases = cases_for(&l, &r, x, &zeros, &assumed, level + 1, budget);
    }
    Ok(answer)
}

/// Where a system's answer sits in the nesting of cases (C4k): its level (0 is the main
/// answer) and the cases left to spend, `MAX_CASES` in all levels together, as an
/// equation's (C4j). A system solved without one is a case at the deepest level, or one the
/// caller wants without cases.
pub(crate) struct Depth<'a> {
    pub level: usize,
    pub budget: &'a mut usize,
}

/// The special values of a system's parameters, and whether that is all of them: those that
/// make one of `zeros` 0 (the determinant's factors, a denominator), each of one parameter
/// as `special_values`; and those of the factors of a leftover row 0 = c (`leftover`), which
/// may have several parameters, solved for the first they can be (`a - b`: `a = b`), since
/// the system has solutions exactly where such a factor is 0. At most `MAX_CASES`.
#[must_use]
pub(crate) fn system_values(
    zeros: &[Expr],
    leftover: &[Expr],
    unknowns: &[String],
) -> (Vec<(String, Expr)>, bool) {
    let (mut found, mut complete) = values_within(zeros, unknowns, MAX_CASES, false);
    let (more, all) = values_within(leftover, unknowns, MAX_CASES, true);
    complete &= all;
    for value in more {
        if found.len() >= MAX_CASES {
            complete = false;
        } else if !found.contains(&value) {
            found.push(value);
        }
    }
    (found, complete)
}

/// `main`, a system's generic answer, with the special cases of its parameters (C4i): each
/// value of one parameter that makes one of `zeros` or `leftover` 0 (`system_values`: the
/// factors of the elimination's determinant, and of a leftover row), the system with it put
/// in solved again, and its own cases in turn (C4k: at most `MAX_LEVELS` deep, the budget
/// of `depth` in all). A case that can't be solved (a parameter left in a leftover row that
/// can't be stated) is left out, or an error when `strict` (a "no solutions" main answer is
/// exact only if every case is known); so is a "no solutions" case under a main answer that
/// says so already.
pub(crate) fn with_cases(
    main: Verdict<SystemSolutions>,
    strict: bool,
    (zeros, leftover): (&[Expr], &[Expr]),
    equations: &[(Expr, Expr)],
    unknowns: &[String],
    depth: Depth<'_>,
) -> Stopped<Verdict<SystemSolutions>> {
    let (values, _) = system_values(zeros, leftover, unknowns);
    let Depth { level, budget } = depth;
    let mut cases = Vec::new();
    for (parameter, value) in values {
        if *budget == 0 {
            if strict {
                return Err(MathError::new("solve: too many special cases").into());
            }
            break;
        }
        *budget -= 1;
        let put = |e: &Expr| substitute(e, &parameter, put_in(&value));
        let mut put_in = Vec::with_capacity(equations.len());
        for (lhs, rhs) in equations {
            put_in.push((put(lhs)?, put(rhs)?));
        }
        let inner = (level + 1 < MAX_LEVELS).then(|| Depth { level: level + 1, budget: &mut *budget });
        // a case that fails to solve is not an answer: the guard alone says what it says
        let Ok(answer) = solve_checked(&put_in, unknowns, inner) else {
            if strict {
                return Err(MathError::new("solve: a special case of its parameters can't be solved").into());
            }
            continue;
        };
        if matches!(main, Verdict::None(_)) && matches!(answer, Verdict::None(_)) {
            continue;
        }
        cases.push(Case { parameter, value, answer });
    }
    if cases.is_empty() {
        return Ok(main);
    }
    Ok(Verdict::exact(SystemSolutions::Cases { main: Box::new(main), cases }))
}
