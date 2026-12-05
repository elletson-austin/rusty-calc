//! Linear systems (C4e, docs/design/cas/c4-solving.md): several equations in several
//! unknowns, each linear with rational coefficients, solved exactly.
//!
//! ```text
//! x + y = 3, x - y = 1            [1 1 | 3], [1 -1 | 1]    x = 2, y = 1
//! x + y = 1, 2x + 2y = 2          [1 1 | 1], [0 0 | 0]     x = 1 - y; y free
//! x + y = 1, x + y = 2            [1 1 | 1], [0 0 | 1]     no solutions
//! ```
//!
//! Each equation goes to one side and into Canon, multiplied out (`expanded_on_top`); its
//! terms must each be a rational number times one unknown, or a rational number alone
//! (`row_of`). Anything else (x·y, 1/x, π·x, another variable) is refused: symbolic
//! coefficients are for later. A square system goes to `solve_linear` (modulo primes
//! first, then Gauss–Jordan over the fractions); one that isn't square, or has no single
//! solution, is reduced (`linear::reduce`): a row 0 = c ≠ 0 means no solutions, and each
//! unknown without a pivot is free, a parameter the others are written in. The domain of
//! the equations as written (x/x + y = 2 needs x ≠ 0) is checked at the answer, like a
//! single equation's (`solve::still_open`).

use std::fmt;

use crate::cas::canon::Canon;
use crate::cas::factor::factors_of;
use crate::cas::fraction_free::{MAX_COLUMNS, MAX_ROWS, reduce as eliminate};
use crate::cas::isolate::coefficients::is_zero;
use crate::cas::linear::{elimination_work, reduce, solve_linear};
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve::{quotient, shorter, still_open};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, free_vars, mentions};
use crate::lang::number::Number;

/// The most equations, and the most unknowns, a system may have: a system is typed by
/// hand, and its elimination takes about this many cubed steps.
pub const MAX_SYSTEM: usize = 32;

/// The most `linear::elimination_work` a system may take: a few seconds at most in a debug
/// build (measured: up to 3.5 ns a step; thirty-two unknowns with entries of a hundred
/// bits or so take a quarter of a second). A system typed by hand, small whole numbers,
/// takes thousands of times less.
pub const MAX_SYSTEM_WORK: usize = 1_000_000_000;

/// What `solve_system` found.
#[derive(Debug, Clone, PartialEq)]
pub enum SystemSolutions {
    /// The equations contradict each other (x + y = 1, x + y = 2), or a condition of their
    /// domain fails at every solution.
    NoSolution,
    /// Every solution: each unknown that isn't free with its value, in the order the
    /// unknowns were named, a number or linear in the free unknowns (`1 - y`); the free
    /// unknowns, in that order, which take any value; and the conditions of the domain
    /// that can't be decided there (`{x ≠ 0}`).
    Solved { values: Vec<(String, Expr)>, free: Vec<String>, conditions: Vec<Condition> },
}

/// The solutions of the equations lhs = rhs in `unknowns` (distinct variable names, the
/// only variables): see the module. An error for a system that isn't linear with rational
/// coefficients, has approximate numbers, more than `MAX_SYSTEM` equations or unknowns, or
/// numbers too big.
pub fn solve_system(equations: &[(Expr, Expr)], unknowns: &[String]) -> Result<SystemSolutions> {
    if equations.len() > MAX_SYSTEM || unknowns.len() > MAX_SYSTEM {
        return Err(MathError::new(format!(
            "solve takes at most {MAX_SYSTEM} equations and {MAX_SYSTEM} unknowns"
        )));
    }
    if equations.iter().any(|(lhs, rhs)| !parameters(lhs, rhs, unknowns).is_empty()) {
        return solve_symbolic(equations, unknowns);
    }
    let too_big = || MathError::new("solve: the numbers got too big");
    let atoms: Vec<Canon> =
        unknowns.iter().map(|x| Canon::of(&Expr::var(x)).expect("a variable has a canonical form")).collect();
    let n = unknowns.len();
    let mut conditions: Vec<Condition> = Vec::new();
    // one row per equation, its right-hand side last: [c₁ … cₙ | b]
    let mut augmented: Vec<Vec<Rational>> = Vec::with_capacity(equations.len());
    for (lhs, right) in equations {
        let difference = Expr::bin(BinOp::Sub, lhs.clone(), right.clone());
        add_domain(&difference, &mut conditions)?;
        let canon = Canon::of(&difference).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?;
        let (mut row, constant) = match row_of(&canon, &atoms) {
            Row::Linear(row, constant) => (row, constant),
            Row::Approximate => {
                return Err(MathError::new("solve needs exact numbers (numeric roots are for later)"));
            }
            Row::Other => {
                let shown = simplify(&difference).expr;
                return Err(MathError::new(format!(
                    "solve can't solve this system exactly yet: {shown} = 0 isn't linear in {} \
                     with rational coefficients",
                    unknowns.join(", ")
                )));
            }
        };
        row.push(-constant); // row·u + constant = 0
        augmented.push(row);
    }
    if elimination_work(&augmented) > MAX_SYSTEM_WORK {
        return Err(MathError::new("solve: the numbers are too big to solve this system exactly"));
    }
    let Some((values, free)) = solved(&augmented, n).ok_or_else(too_big)? else {
        return Ok(SystemSolutions::NoSolution);
    };
    let mut named = Vec::with_capacity(values.len());
    for (i, value) in values {
        let value = linear_expr(&value, unknowns).ok_or_else(too_big)?;
        match still_open(&conditions, &unknowns[i], &value, None)? {
            Some(open) => conditions = open,
            None => return Ok(SystemSolutions::NoSolution),
        }
        named.push((unknowns[i].clone(), value));
    }
    let free = free.into_iter().map(|i| unknowns[i].clone()).collect();
    Ok(SystemSolutions::Solved { values: named, free, conditions })
}

/// The variables of lhs = rhs that aren't unknowns: its parameters.
fn parameters(lhs: &Expr, rhs: &Expr, unknowns: &[String]) -> Vec<String> {
    let difference = Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone());
    free_vars(&difference).into_iter().filter(|v| !unknowns.contains(v)).collect()
}

/// The conditions of `difference`'s domain, each once, added to `conditions`.
fn add_domain(difference: &Expr, conditions: &mut Vec<Condition>) -> Result<()> {
    for c in domain(difference).ok_or_else(|| MathError::new("solve: the numbers got too big"))? {
        if !conditions.contains(&c) {
            conditions.push(c);
        }
    }
    Ok(())
}

/// A system whose equations have parameters (C4g): `a*x + y = 1, x - y = b`. The matrix
/// [A | b] of canonical forms goes to the fraction-free elimination; where the determinant
/// D of its pivot columns isn't 0, every pivot unknown is (b − Σ a·free)/D, which the
/// answer's guards say (`{a + 1 ≠ 0}`, one for each irreducible factor of D). Where D is 0
/// the answer says nothing, as for a single equation (C4f): not a case analysis. Rows left
/// with 0 = c: c a nonzero number is "no solutions"; a c with parameters would be solutions
/// only where c = 0, an equation among the parameters the guards can't write, so an error.
fn solve_symbolic(equations: &[(Expr, Expr)], unknowns: &[String]) -> Result<SystemSolutions> {
    let too_big = || MathError::new("solve: the numbers got too big");
    if equations.len() > MAX_ROWS || unknowns.len() >= MAX_COLUMNS {
        return Err(MathError::new(format!(
            "solve takes at most {MAX_ROWS} equations and {} unknowns when they have parameters",
            MAX_COLUMNS - 1
        )));
    }
    let atoms: Vec<Canon> =
        unknowns.iter().map(|x| Canon::of(&Expr::var(x)).expect("a variable has a canonical form")).collect();
    let n = unknowns.len();
    let mut conditions: Vec<Condition> = Vec::new();
    let mut matrix: Vec<Vec<Canon>> = Vec::with_capacity(equations.len());
    for (lhs, right) in equations {
        let difference = Expr::bin(BinOp::Sub, lhs.clone(), right.clone());
        if mentions(&difference, Constant::I) {
            return Err(MathError::new("solve: parameters with i in a system aren't solved yet"));
        }
        add_domain(&difference, &mut conditions)?;
        let canon = Canon::of(&difference).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?;
        matrix.push(symbolic_row(&canon, &atoms, unknowns, &difference)?);
    }
    let reduced = eliminate(&matrix, n).map_err(|e| MathError::new(format!("solve: {e}")))?;
    let k = reduced.pivots.len();
    for row in &reduced.rows[k..] {
        match row[n].exact_number() {
            Some(q) if q.is_zero() => {}
            Some(_) => return Ok(SystemSolutions::NoSolution),
            None => {
                let c = row[n].to_expr().ok_or_else(too_big)?;
                return Err(MathError::new(format!(
                    "solve: this system has solutions only where {c} = 0, an equation in its \
                     parameters that solve can't state yet"
                )));
            }
        }
    }
    // where D isn't 0, the pivot unknowns are what the rows say
    let mut guards: Vec<Condition> = Vec::new();
    let determinant = reduced.determinant.to_expr().ok_or_else(too_big)?;
    if reduced.determinant.exact_number().is_none() {
        for f in factors_of(&reduced.determinant).ok_or_else(too_big)? {
            let guard = Condition::NonZero(f.to_expr().ok_or_else(too_big)?);
            if decided(&guard) != Some(true) && !guards.contains(&guard) {
                guards.push(guard);
            }
        }
    }
    let free: Vec<usize> = (0..n).filter(|c| !reduced.pivots.contains(c)).collect();
    let mut named = Vec::with_capacity(k);
    for (row, &col) in reduced.rows.iter().zip(&reduced.pivots) {
        // D·x_col + Σ row[f]·x_f = row[n]
        let mut top = if is_zero(&row[n]) { None } else { Some(row[n].to_expr().ok_or_else(too_big)?) };
        for &f in &free {
            if is_zero(&row[f]) {
                continue;
            }
            let term = Expr::bin(BinOp::Mul, row[f].to_expr().ok_or_else(too_big)?, Expr::var(&unknowns[f]));
            top = Some(match top {
                Some(t) => Expr::bin(BinOp::Sub, t, term),
                None => Expr::negate(term),
            });
        }
        let top = top.unwrap_or_else(|| Expr::int(0));
        let value = if reduced.determinant.exact_number() == Some(Rational::ONE) {
            shorter(top)
        } else {
            quotient(&top, &determinant)
        };
        match still_open(&conditions, &unknowns[col], &value, None)? {
            Some(open) => conditions = open,
            None => return Ok(SystemSolutions::NoSolution),
        }
        named.push((unknowns[col].clone(), value));
    }
    for c in conditions {
        if !guards.contains(&c) {
            guards.push(c);
        }
    }
    let free = free.into_iter().map(|i| unknowns[i].clone()).collect();
    Ok(SystemSolutions::Solved { values: named, free, conditions: guards })
}

/// One equation's row as canonical forms, [c₁ … cₙ | b] with c₁x₁ + … + cₙxₙ = b: each term
/// of `canon` (multiplied out) is a number times one unknown to the first power times
/// anything without the unknowns (a parameter's expression), or without an unknown at all
/// (it goes to b, its sign changed).
fn symbolic_row(
    canon: &Canon,
    atoms: &[Canon],
    unknowns: &[String],
    difference: &Expr,
) -> Result<Vec<Canon>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let not_linear = || {
        let shown = simplify(difference).expr;
        MathError::new(format!(
            "solve can't solve this system exactly yet: {shown} = 0 isn't linear in {}",
            unknowns.join(", ")
        ))
    };
    let n = unknowns.len();
    let mut columns: Vec<Vec<Canon>> = vec![Vec::new(); n + 1];
    for (c, factors) in canon.term_views() {
        let Number::Exact(q) = c else {
            return Err(MathError::new("solve needs exact numbers (numeric roots are for later)"));
        };
        let mut column = n;
        let mut rest = Vec::new();
        for (f, k) in factors {
            let unknown = atoms.iter().position(|a| *a == f);
            if let Some(i) = unknown
                && k == 1
                && column == n
            {
                column = i;
            } else if unknown.is_some()
                || free_vars(&f.to_expr().ok_or_else(too_big)?).iter().any(|v| unknowns.contains(v))
            {
                return Err(not_linear());
            } else {
                rest.push((f, k));
            }
        }
        // the constant moves to the right-hand side
        let q = if column == n { -&q } else { q };
        columns[column].push(Canon::product(Number::Exact(q), &rest).ok_or_else(too_big)?);
    }
    columns.iter().map(|parts| Canon::sum(parts).ok_or_else(too_big)).collect()
}

/// One equation's row: c₁x₁ + … + cₙxₙ + c₀ as ([c₁, …, cₙ], c₀).
enum Row {
    Linear(Vec<Rational>, Rational),
    /// A term with an approximate number.
    Approximate,
    /// A term that isn't a rational number times one unknown, or a number.
    Other,
}

/// The row of `canon` (multiplied out) in the unknowns `atoms`.
fn row_of(canon: &Canon, atoms: &[Canon]) -> Row {
    let mut row = vec![Rational::ZERO; atoms.len()];
    let mut constant = Rational::ZERO;
    for (c, factors) in canon.term_views() {
        let c = match c {
            Number::Exact(c) => c,
            Number::Approx(_) => return Row::Approximate,
        };
        let entry = match factors.as_slice() {
            [] => &mut constant,
            [(f, 1)] => match atoms.iter().position(|a| a == f) {
                Some(i) => &mut row[i],
                None => return Row::Other,
            },
            // one factor to another power (x², 1/x), or a product (x·y)
            [(_, _)] | [_, _, ..] => return Row::Other,
        };
        // Canon collects like terms, so each entry is set once
        *entry = c;
    }
    Row::Linear(row, constant)
}

/// A value as each unknown's coefficients and then the constant: the unknown is the
/// constant plus the sum of coefficient·(free unknown).
type Value = Vec<Rational>;

/// The values of the unknowns with a pivot, by index, and the indices of the free ones.
type Found = (Vec<(usize, Value)>, Vec<usize>);

/// The values of the unknowns with a pivot (by index, each a `Value` in the free unknowns)
/// and the free unknowns' indices, for the `augmented` rows [A | b] in `n` unknowns;
/// `Some(None)` when nothing solves it, `None` on overflow. Square: `solve_linear` first;
/// otherwise, or when it finds no single solution, the reduced rows.
fn solved(augmented: &[Vec<Rational>], n: usize) -> Option<Option<Found>> {
    let constant = |q: Rational| {
        let mut value = vec![Rational::ZERO; n + 1];
        value[n] = q;
        value
    };
    let (rows, rhs): (Vec<Vec<Rational>>, Vec<Rational>) =
        augmented.iter().map(|row| (row[..n].to_vec(), row[n].clone())).unzip();
    if rows.len() == n
        && n > 0
        && let Some(u) = solve_linear(&rows, &rhs)
    {
        return Some(Some((u.into_iter().map(constant).enumerate().collect(), Vec::new())));
    }
    let (m, pivots) = reduce(augmented, n)?;
    if m.iter().skip(pivots.len()).any(|row| !row[n].is_zero()) {
        return Some(None); // 0 = c ≠ 0
    }
    let free: Vec<usize> = (0..n).filter(|c| !pivots.contains(c)).collect();
    let values = pivots
        .iter()
        .zip(&m)
        .map(|(&col, row)| {
            // x_col + Σ row[f]·x_f = row[n]
            let mut value = constant(row[n].clone());
            for &f in &free {
                value[f] = -&row[f];
            }
            (col, value)
        })
        .collect();
    Some(Some((values, free)))
}

/// A value as a textbook writes it: the number first, then each free unknown with its
/// coefficient, `1 - y`, `-2*y + 3*z`, `0.5`; `None` on overflow (never: the numbers are
/// only copied).
fn linear_expr(value: &[Rational], unknowns: &[String]) -> Option<Expr> {
    let number = |q: &Rational| Expr::Num(Number::Exact(q.clone()));
    let constant = value.last()?;
    let mut sum = (!constant.is_zero()).then(|| number(constant));
    for (c, x) in value.iter().zip(unknowns) {
        if c.is_zero() {
            continue;
        }
        let negative = c.signum() < 0;
        sum = Some(match sum {
            None if negative && *c == -&Rational::ONE => Expr::negate(Expr::var(x)),
            None => times(number(c), x),
            Some(s) => {
                let size = if negative { -c } else { c.clone() };
                Expr::bin(if negative { BinOp::Sub } else { BinOp::Add }, s, times(number(&size), x))
            }
        });
    }
    Some(sum.unwrap_or_else(|| Expr::int(0)))
}

/// c·x, or x when c is 1.
fn times(c: Expr, x: &str) -> Expr {
    if c == Expr::int(1) { Expr::var(x) } else { Expr::bin(BinOp::Mul, c, Expr::var(x)) }
}

/// `x = 2, y = 1`; `x = 1 - y; y free`; `y = 1; x free {x ≠ 0}`; `no solutions`.
impl fmt::Display for SystemSolutions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SystemSolutions::NoSolution => f.write_str("no solutions"),
            SystemSolutions::Solved { values, free, conditions } => {
                let mut parts: Vec<String> = Vec::new();
                if !values.is_empty() {
                    parts.push(
                        values.iter().map(|(x, v)| format!("{x} = {v}")).collect::<Vec<_>>().join(", "),
                    );
                }
                if !free.is_empty() {
                    parts.push(format!("{} free", free.join(", ")));
                }
                let braces: String = conditions.iter().map(Condition::to_string).collect();
                let text = parts.join("; ");
                if braces.is_empty() { f.write_str(&text) } else { write!(f, "{text} {braces}") }
            }
        }
    }
}
