//! Three equations no other method takes (docs/design/cas/c4-solving.md, "Logs, absolute
//! values and monotone sums"):
//!
//! ```text
//! ln(x) + ln(x + 1) = 0     where both logs exist, x(x + 1) = e⁰          x = (-1 + sqrt(5))/2
//! abs(x) = x^2              |x| is x where x ≥ 0, −x where x < 0         x = -1, 0 or 1
//! 2^x + 3^x = 5             every term rises, so at most one root,       x = 1
//!                           and 1 is one
//! ```
//!
//! Each lists every root or says nothing: `None` when any part isn't covered or decided.

use std::cmp::Ordering;

use crate::cas::calculus::substitute;
use crate::cas::canon::Canon;
use crate::cas::isolate::coefficients::coefficients_of;
use crate::cas::join::in_order;
use crate::cas::one_function::{Atom, Term, read};
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve::{Solutions, solve_plain, still_open, unguarded};
use crate::cas::solve_spans::span_of;
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, children, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::{Stop, Stopped};

/// The most absolute values split: 2 to this many equations.
const MAX_ABS: usize = 3;
/// The most logs gathered into one, and the largest whole power of one's argument there.
const MAX_LOGS: usize = 8;
const MAX_LOG_POWER: i64 = 16;

/// `top` = 0 by the first of the three that covers it. `conditions` are the domain's.
pub(crate) fn by_other_methods(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    if let Some(found) = by_logs(top, x, conditions)? {
        return Ok(Some(found));
    }
    if let Some(found) = by_signs(top, x, conditions)? {
        return Ok(Some(found));
    }
    Ok(by_monotony(top, x, conditions)?)
}

/// c·b^w = 0, x in w only (c and b free of it): nowhere when b isn't 0, everywhere
/// w > 0 when it is (0^w). With a parameter in b: none under {b ≠ 0}, and its values where b
/// is 0 are cases. `None` for a b known not to be 0, which undoing answers, and for any other
/// shape.
pub(crate) fn zero_of_a_power(top: &Canon, x: &str, conditions: &[Condition]) -> Result<Option<Solutions>> {
    let views = top.term_views();
    let [(coefficient, factors)] = views.as_slice() else { return Ok(None) };
    let (mut power, mut others) = (None, Vec::new());
    for (factor, k) in factors {
        let Some(e) = factor.to_expr() else { return Ok(None) };
        if !free_vars(&e).contains(x) {
            others.push(e);
        } else if let Expr::Bin(BinOp::Pow, base, exponent) = e
            && *k >= 1
            && power.is_none()
        {
            power = Some((base, exponent));
        } else {
            return Ok(None);
        }
    }
    let Some((base, exponent)) = power else { return Ok(None) };
    if !coefficient.is_exact() || free_vars(&base).contains(x) || !free_vars(&exponent).contains(x) {
        return Ok(None);
    }
    let mut solutions = Solutions::none(x);
    let nonzero = |e: &Expr| decided(&Condition::NonZero(e.clone())) == Some(true);
    match decided(&Condition::NonZero((*base).clone())) {
        // |b^w| = |b|^w > 0 wherever it has a value, so never 0. A base above 0 is left to
        // undoing, which can't take one below 0 (`(-2)^x = 0`)
        Some(true) => {
            let below = decided(&compare(&base, Rel::Less)) == Some(true);
            return Ok((below && others.iter().all(nonzero)).then_some(solutions));
        }
        Some(false) if others.is_empty() => {
            // 0^w has a value, 0, where w > 0: that says all the domain does of it
            let mut where_zero = vec![compare(&exponent, Rel::Greater)];
            let power = Expr::Bin(BinOp::Pow, base, exponent);
            let of_the_power = domain(&power).unwrap_or_default();
            where_zero.extend(conditions.iter().filter(|c| !of_the_power.contains(c)).cloned());
            solutions.every(where_zero);
        }
        Some(false) => return Ok(None),
        None => {
            if free_vars(&base).is_empty() {
                return Ok(None);
            }
            solutions.not_real = true;
            solutions.nonzero.push(*base);
            // a factor without x that may be 0 makes every x a root there
            for other in others {
                if decided(&Condition::NonZero(other.clone())) != Some(true) {
                    solutions.nonzero.push(other);
                }
            }
        }
    }
    Ok(Some(solutions))
}

/// `left` = `right` solved for a part of another method, its roots that hold `checks` added
/// to `into`, or `checks` to `everywhere` when every x solves it; false when that isn't all
/// of them as plain values (or a whole set), so nothing can be claimed. With a parameter in it, a part with no root left, or one dropped, may
/// have some at special values (ln(x) = ln(a*x) at a = 1), which nothing would list.
fn part(
    left: &Expr,
    right: &Expr,
    x: &str,
    checks: &[Condition],
    into: &mut Solutions,
    everywhere: &mut Vec<Vec<Condition>>,
) -> Stopped<bool> {
    let difference = simplify(&Expr::bin(BinOp::Sub, left.clone(), right.clone())).expr;
    let vars = free_vars(&difference);
    let parameters = vars.iter().any(|v| v != x);
    // x gone and a parameter left: an equation in the parameter, which no list of x says
    if parameters && !vars.contains(x) {
        return Ok(false);
    }
    let found = match solve_plain(left, right, x) {
        Ok(found) => found,
        Err(Stop::CantTell(_)) => return Ok(false),
        Err(error @ Stop::Error(_)) => return Err(error),
    };
    if !(found.unsolved.is_empty() && found.families.is_empty() && found.nonzero.is_empty()) {
        return Ok(false);
    }
    // every x where the part is defined, as "every x" or as the span that says
    let all_of_its_domain = !found.intervals.is_empty()
        && found.roots.is_empty()
        && domain(&difference)
            .and_then(|d| span_of(&d, x))
            .is_some_and(|span| found.intervals.iter().eq(span.iter()));
    if found.everything.is_some() || all_of_its_domain {
        everywhere.push(checks.to_vec());
        return Ok(true);
    }
    if !found.intervals.is_empty() {
        return Ok(false);
    }
    let listed = found.roots.len();
    let dropped = keep(found, x, checks, into)?;
    Ok(!(parameters && (listed == 0 || dropped)))
}

/// The roots of `found` that are real and lie where `checks` hold, added to `into`; whether
/// some root didn't.
fn keep(found: Solutions, x: &str, checks: &[Condition], into: &mut Solutions) -> Result<bool> {
    let mut dropped = false;
    // a root that isn't real has no log and no sign: not one of these
    into.not_real |= found.not_real || !found.non_real.is_empty() || found.unlisted_non_real;
    for root in found.roots {
        let (value, mut own) = unguarded(root);
        let Some(open) = still_open(checks, x, &value, None)? else {
            into.not_real = true;
            dropped = true;
            continue;
        };
        for condition in open {
            if !own.contains(&condition) {
                own.push(condition);
            }
        }
        let root = Expr::guarded(value, own);
        if !into.roots.contains(&root) {
            into.roots.push(root);
        }
    }
    Ok(dropped)
}

fn compare(a: &Expr, rel: Rel) -> Condition {
    Condition::Compare { sides: vec![a.clone(), Expr::int(0)], ops: vec![rel] }
}

/// Σ qₖ·ln(uₖ) + d = 0 with fractions qₖ and a number d: where every uₖ > 0 this is
/// Π uₖ^(M·qₖ) = e^(−M·d), for M the denominators' common multiple.
fn by_logs(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let Some(terms) = read(top, x) else { return Ok(None) };
    let mut logs: Vec<(Expr, Rational)> = Vec::new();
    let mut numbers: Vec<(Expr, Rational)> = Vec::new();
    let mut constant = Expr::int(0);
    for Term { coefficient, atoms } in terms {
        match atoms.as_slice() {
            // ln(2) among the numbers is gathered with the others: x(x − 1) = 2
            [] => match number_log(&coefficient) {
                Some(log) => numbers.push(log),
                None => constant = Expr::bin(BinOp::Add, constant, coefficient),
            },
            [(Atom::Ln(u), 1)] => {
                let Expr::Num(Number::Exact(q)) = coefficient else { return Ok(None) };
                // one level of logs: ln(ln(x)) would gather forever
                if holds(u, &[Func::Ln, Func::Log]) || logs.len() >= MAX_LOGS {
                    return Ok(None);
                }
                logs.push((u.clone(), q));
            }
            [_, ..] => return Ok(None),
        }
    }
    if logs.len() < 2 || !free_vars(&constant).is_empty() {
        return Ok(None);
    }
    if logs.len() + numbers.len() > MAX_LOGS {
        return Ok(None);
    }
    let arguments: Vec<Expr> = logs.iter().map(|(u, _)| u.clone()).collect();
    logs.append(&mut numbers);
    let Some(multiple) = logs.iter().try_fold(Integer::ONE, |m, (_, q)| m.checked_lcm(q.denom())) else {
        return Ok(None);
    };
    let multiple = Rational::from(multiple);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (u, q) in &logs {
        let power = q.checked_mul(&multiple).and_then(|n| n.to_integer()).and_then(|n| n.to_i64());
        let Some(n) = power.filter(|n| n.unsigned_abs() <= MAX_LOG_POWER.unsigned_abs()) else {
            return Ok(None);
        };
        let size = n.abs();
        let factor = if size == 1 { u.clone() } else { Expr::bin(BinOp::Pow, u.clone(), Expr::int(size)) };
        if n > 0 { left.push(factor) } else { right.push(factor) }
    }
    let exponent = Expr::negate(Expr::bin(BinOp::Mul, Expr::Num(Number::Exact(multiple)), constant));
    let exponent = unguarded(simplify(&exponent).expr).0;
    if exponent != Expr::int(0) {
        let power = Expr::bin(BinOp::Pow, Expr::Const(Constant::E), exponent);
        right.insert(0, unguarded(simplify(&power).expr).0);
    }
    let product = |factors: Vec<Expr>| {
        factors.into_iter().reduce(|a, b| Expr::bin(BinOp::Mul, a, b)).unwrap_or_else(|| Expr::int(1))
    };
    let mut checks = conditions.to_vec();
    for u in &arguments {
        let positive = compare(u, Rel::Greater);
        if !checks.contains(&positive) {
            checks.push(positive);
        }
    }
    let mut solutions = Solutions::none(x);
    let mut everywhere = Vec::new();
    let all = part(&product(left), &product(right), x, &checks, &mut solutions, &mut everywhere)?;
    if let Some(checks) = everywhere.pop() {
        solutions.every(checks);
    }
    Ok(all.then_some(solutions))
}

/// q·ln(r) for a fraction q and a fraction r > 0, as (r, q).
fn number_log(term: &Expr) -> Option<(Expr, Rational)> {
    let (q, log) = if let Expr::Bin(BinOp::Mul, q, log) = term
        && let Expr::Num(Number::Exact(q)) = &**q
    {
        (q.clone(), &**log)
    } else {
        (Rational::ONE, term)
    };
    let Expr::Call(Func::Ln | Func::Log, r) = log else { return None };
    let Expr::Num(Number::Exact(value)) = &**r else { return None };
    (value.signum() > 0).then(|| ((**r).clone(), q))
}

/// Whether one of `functions` is called anywhere in `e`; trees are at most `MAX_DEPTH` deep.
fn holds(e: &Expr, functions: &[Func]) -> bool {
    matches!(e, Expr::Call(f, _) if functions.contains(f))
        || children(e).into_iter().any(|c| holds(c, functions))
}

/// Each |u| with x in it is u where u ≥ 0 and −u where u < 0: the equation solved under
/// every choice of signs, each root kept where its choice holds.
fn by_signs(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    // the arguments, each |u| a factor of a term
    let mut arguments: Vec<Expr> = Vec::new();
    let views = top.term_views();
    for (_, factors) in &views {
        for (factor, _) in factors {
            let Some(e) = factor.to_expr() else { return Ok(None) };
            match e {
                Expr::Call(Func::Abs, u) if free_vars(&u).contains(x) && !holds(&u, &[Func::Abs]) => {
                    if !arguments.contains(&u) {
                        arguments.push(*u);
                    }
                }
                // an |…| with x in it anywhere else isn't split
                other => {
                    if free_vars(&other).contains(x) && holds(&other, &[Func::Abs]) {
                        return Ok(None);
                    }
                }
            }
        }
    }
    if arguments.is_empty() || arguments.len() > MAX_ABS {
        return Ok(None);
    }
    let mut solutions = Solutions::none(x);
    // the checks of each choice of signs where every x solves
    let mut everywhere = Vec::new();
    let choices = 1usize << arguments.len();
    for choice in 0..choices {
        let negative = |i: usize| choice & (1 << i) != 0;
        let mut terms = Vec::with_capacity(views.len());
        for (number, factors) in &views {
            let mut replaced = Vec::with_capacity(factors.len());
            for (factor, k) in factors {
                let at = match factor.to_expr() {
                    Some(Expr::Call(Func::Abs, u)) => arguments.iter().position(|a| *a == *u),
                    Some(_) | None => None,
                };
                let factor = match at {
                    Some(i) => {
                        let u = arguments[i].clone();
                        let u = if negative(i) { Expr::negate(u) } else { u };
                        let Some(u) = Canon::of(&u) else { return Ok(None) };
                        u
                    }
                    None => factor.clone(),
                };
                replaced.push((factor, *k));
            }
            let Some(term) = Canon::product(number.clone(), &replaced) else { return Ok(None) };
            terms.push(term);
        }
        let Some(equation) = Canon::sum(&terms).and_then(|sum| sum.to_expr()) else { return Ok(None) };
        let mut checks = conditions.to_vec();
        for (i, u) in arguments.iter().enumerate() {
            checks.push(compare(u, if negative(i) { Rel::Less } else { Rel::GreaterEq }));
        }
        // a choice where every x solves leaves its signs as the condition on them
        if !part(&equation, &Expr::int(0), x, &checks, &mut solutions, &mut everywhere)? {
            return Ok(None);
        }
    }
    solutions.roots = in_order(std::mem::take(&mut solutions.roots));
    if everywhere.len() == choices {
        solutions.roots.clear();
        solutions.every(conditions.to_vec());
    } else if !everywhere.is_empty() {
        // each such choice is the span where its signs hold, when those are lines
        let lines = arguments.iter().all(|u| is_line(u, x));
        let spans: Option<Vec<_>> =
            everywhere.iter().map(|checks| if lines { span_of(checks, x) } else { None }).collect();
        match spans {
            Some(spans) => {
                solutions.intervals = spans.into_iter().flatten().collect();
                return Ok(solutions.settle().map(|()| solutions));
            }
            // else one such choice alone is "every x" under its signs
            None if everywhere.len() == 1 && solutions.roots.is_empty() => {
                solutions.everything = everywhere.pop();
            }
            None => return Ok(None),
        }
    }
    Ok(Some(solutions))
}

/// Whether u is a·x + b with fractions a ≠ 0 and b.
fn is_line(u: &Expr, x: &str) -> bool {
    let line = Canon::of(&Expr::var(x))
        .zip(Canon::of(u))
        .and_then(|(unknown, u)| coefficients_of(&u, &unknown, x).ok().flatten());
    line.is_some_and(|c| c.len() == 2 && c.iter().all(|c| c.exact_number().is_some()))
}

/// A sum whose terms with x all rise, or all fall, crosses 0 once at most; a root found
/// among the simple numbers is then the only one. `None` when a term goes neither way (or
/// isn't known to), or none of the numbers tried is a root: a search has to find it.
fn by_monotony(top: &Canon, x: &str, conditions: &[Condition]) -> Result<Option<Solutions>> {
    let Some(terms) = read(top, x) else { return Ok(None) };
    let mut direction = None;
    for Term { coefficient, atoms } in &terms {
        let [(atom, k)] = atoms.as_slice() else {
            if atoms.is_empty() {
                continue;
            }
            return Ok(None);
        };
        let Some(own) = rises(atom, *k, x).zip(sign(coefficient)).map(|(a, c)| a == c) else {
            return Ok(None);
        };
        if direction.is_some_and(|d| d != own) {
            return Ok(None);
        }
        direction = Some(own);
    }
    if direction.is_none() {
        return Ok(None);
    }
    let sum = top.to_expr().ok_or_else(|| MathError::new("solve: the numbers got too big"))?;
    for candidate in candidates() {
        let value = substitute(&sum, x, &candidate)?;
        // told apart from 0 by an interval, or else worked out to 0 exactly
        if decided(&Condition::NonZero(value.clone())) == Some(true)
            || unguarded(simplify(&value).expr).0 != Expr::int(0)
        {
            continue;
        }
        let Some(open) = still_open(conditions, x, &candidate, None)? else { continue };
        if !open.is_empty() {
            continue;
        }
        let mut solutions = Solutions::none(x);
        solutions.roots.push(candidate);
        return Ok(Some(solutions));
    }
    Ok(None)
}

/// The numbers tried as the one root: whole numbers to 10, a few fractions, e and 1/e.
fn candidates() -> impl Iterator<Item = Expr> {
    let whole = (0..=10i64).flat_map(|n| if n == 0 { vec![0] } else { vec![n, -n] }).map(Expr::int);
    let fractions = [(1, 2), (-1, 2), (1, 4), (-1, 4), (3, 2), (-3, 2), (1, 3), (-1, 3)]
        .into_iter()
        .filter_map(|(p, q)| Some(Expr::Num(Number::Exact(Rational::new(p, q)?))));
    let e = Expr::Const(Constant::E);
    let inverse = Expr::bin(BinOp::Div, Expr::int(1), e.clone());
    whole.chain(fractions).chain([e, inverse])
}

/// Whether the number `c` is positive or negative, when that's decided.
fn sign(c: &Expr) -> Option<Ordering> {
    if decided(&compare(c, Rel::Greater))? {
        Some(Ordering::Greater)
    } else {
        decided(&compare(c, Rel::Less))?.then_some(Ordering::Less)
    }
}

/// Which way atom^k goes as x grows, everywhere it is defined (`Greater`: it rises), when it
/// goes one way only.
fn rises(atom: &Atom, k: i64, x: &str) -> Option<Ordering> {
    // the sign of a in a·x + b
    let slope = |u: &Expr| {
        let unknown = Canon::of(&Expr::var(x))?;
        let line = coefficients_of(&Canon::of(u)?, &unknown, x).ok()??;
        let [_, a] = line.as_slice() else { return None };
        sign(&a.to_expr()?)
    };
    let turned = |by: Ordering, way: Ordering| if by == Ordering::Less { way.reverse() } else { way };
    let odd = k > 0 && k % 2 == 1;
    match atom {
        Atom::Unknown => odd.then_some(Ordering::Greater),
        Atom::Ln(u) if odd => slope(u),
        // sqrt(u) ≥ 0, so every power of it goes as u does
        Atom::Sqrt(u) if k > 0 => slope(u),
        // b^(a·x + s) rises when a and b − 1 have one sign; its powers below 0 fall
        Atom::Power { base, exponent } => {
            let above_1 = sign(&Expr::bin(BinOp::Sub, base.clone(), Expr::int(1)))?;
            Some(turned(k.cmp(&0), turned(above_1, slope(exponent)?)))
        }
        Atom::Ln(_) | Atom::Sqrt(_) | Atom::Sin(_) | Atom::Cos(_) | Atom::Tan(_) => None,
    }
}
