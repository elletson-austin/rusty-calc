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
use crate::cas::fraction_free::{MAX_COLUMNS, MAX_ROWS, Reduced, reduce as eliminate};
use crate::cas::isolate::coefficients::is_zero;
use crate::cas::linear::{elimination_work, reduce, solve_linear};
use crate::cas::simplify::decided;
use crate::cas::simplify::{domain, simplify};
use crate::cas::solve::{quotient, shorter, still_open};
use crate::cas::solve_cases::{Case, Depth, MAX_CASES, system_values, with_cases};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Var, free_vars, mentions};
use crate::lang::number::Number;
use crate::lang::verdict::{CantTell, Proof, Stop, Stopped, Verdict};

/// The most equations, and the most unknowns, a system may have: a system is typed by
/// hand, and its elimination takes about this many cubed steps.
pub const MAX_SYSTEM: usize = 32;

/// The most `linear::elimination_work` a system may take: a few seconds at most in a debug
/// build (measured: up to 3.5 ns a step; thirty-two unknowns with entries of a hundred
/// bits or so take a quarter of a second). A system typed by hand, small whole numbers,
/// takes thousands of times less.
pub const MAX_SYSTEM_WORK: usize = 1_000_000_000;

/// What `solve_system` found (O9a: the value of a found verdict; "no solutions" is
/// `Verdict::None(Proof::Contradiction)`: the equations contradict each other, x + y = 1,
/// x + y = 2, or a condition of their domain fails at every solution).
#[derive(Debug, Clone, PartialEq)]
pub enum SystemSolutions {
    /// Every solution: each unknown that isn't free with its value, in the order the
    /// unknowns were named, a number or linear in the free unknowns (`1 - y`); the free
    /// unknowns, in that order, which take any value; and the conditions of the domain
    /// that can't be decided there (`{x ≠ 0}`).
    Solved { values: Vec<(String, Expr)>, free: Vec<String>, conditions: Vec<Condition> },
    /// A system with parameters (C4i): the generic answer (`main`, never itself `Cases`), and
    /// the special values of one parameter that make a guard fail or a leftover row vanish,
    /// each solved on its own: `x = 3/(a + 1) {a + 1 ≠ 0}; for a = -1: no solutions`. Each is a
    /// verdict, found or none (a case that can't be told is left out).
    Cases { main: Box<Verdict<SystemSolutions>>, cases: Vec<Case<Verdict<SystemSolutions>>> },
}

impl Verdict<SystemSolutions> {
    /// The generic answer: `self`, or the main answer of found `Cases`.
    #[must_use]
    pub fn main(&self) -> &Verdict<SystemSolutions> {
        match self.found() {
            Some(SystemSolutions::Cases { main, .. }) => main,
            Some(SystemSolutions::Solved { .. }) | None => self,
        }
    }

    /// The special cases, none for an answer without parameters.
    #[must_use]
    pub fn cases(&self) -> &[Case<Verdict<SystemSolutions>>] {
        match self.found() {
            Some(SystemSolutions::Cases { cases, .. }) => cases,
            Some(SystemSolutions::Solved { .. }) | None => &[],
        }
    }
}

/// The solutions of the equations lhs = rhs in `unknowns` (distinct variable names, the
/// only variables): see the module. An error for a system that isn't linear with rational
/// coefficients, approximate numbers or numbers too big is can't tell (O9a); an error for
/// unknowns that aren't names, or more than `MAX_SYSTEM` equations or unknowns.
pub fn solve_system(equations: &[(Expr, Expr)], unknowns: &[String]) -> Result<Verdict<SystemSolutions>> {
    let mut budget = MAX_CASES;
    Stop::into_verdict(
        solve_checked(equations, unknowns, Some(Depth { level: 0, budget: &mut budget })),
        |v| v,
    )
}

/// No solutions: the equations contradict each other, or the domain fails at the solution.
fn no_solutions() -> Verdict<SystemSolutions> {
    Verdict::None(Proof::Contradiction)
}

/// `solve_system`; `depth` says whether a system with parameters gets its special cases
/// (C4i), and where it is in their nesting (C4k): `None` for an answer that has none (a case
/// at the deepest level). Found or none; can't tell is a `Stop`.
pub(crate) fn solve_checked(
    equations: &[(Expr, Expr)],
    unknowns: &[String],
    depth: Option<Depth<'_>>,
) -> Stopped<Verdict<SystemSolutions>> {
    for unknown in unknowns {
        Var::new(unknown)?;
    }
    if equations.len() > MAX_SYSTEM || unknowns.len() > MAX_SYSTEM {
        return Err(MathError::new(format!(
            "solve takes at most {MAX_SYSTEM} equations and {MAX_SYSTEM} unknowns"
        ))
        .into());
    }
    if equations.iter().any(|(lhs, rhs)| !parameters(lhs, rhs, unknowns).is_empty()) {
        return solve_symbolic(equations, unknowns, depth);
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
        // an equation defined nowhere (`x/0 + y = 1`, a case of `x/a + y = 1`) has no solutions
        if conditions.iter().any(|c| decided(c) == Some(false)) {
            return Ok(no_solutions());
        }
        let canon = Canon::of(&difference).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?;
        let (mut row, constant) = match row_of(&canon, &atoms) {
            Row::Linear(row, constant) => (row, constant),
            Row::Approximate => {
                return Err(CantTell::outside_scope(
                    "solve needs exact numbers (numeric roots are for later)",
                )
                .into());
            }
            Row::Other => {
                let shown = simplify(&difference).expr;
                return Err(CantTell::outside_scope(format!(
                    "solve can't solve this system exactly yet: {shown} = 0 isn't linear in {} \
                     with rational coefficients",
                    unknowns.join(", ")
                ))
                .into());
            }
        };
        row.push(-constant); // row·u + constant = 0
        augmented.push(row);
    }
    if elimination_work(&augmented) > MAX_SYSTEM_WORK {
        return Err(
            CantTell::too_costly("solve: the numbers are too big to solve this system exactly").into()
        );
    }
    let Some((values, free)) = solved(&augmented, n).ok_or_else(too_big)? else {
        return Ok(no_solutions());
    };
    let mut named = Vec::with_capacity(values.len());
    for (i, value) in values {
        let value = linear_expr(&value, unknowns).ok_or_else(too_big)?;
        match still_open(&conditions, &unknowns[i], &value, None)? {
            Some(open) => conditions = open,
            None => return Ok(no_solutions()),
        }
        named.push((unknowns[i].clone(), value));
    }
    let free = free.into_iter().map(|i| unknowns[i].clone()).collect();
    Ok(Verdict::exact(SystemSolutions::Solved { values: named, free, conditions }))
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
/// the generic answer says nothing, and (C4i, `depth`) the special values of one parameter
/// follow it as cases (`solve_cases.rs`). Rows left with 0 = c: c a nonzero number is "no
/// solutions"; a c with parameters gives solutions only where a factor of c that D lacks is
/// 0: those values are cases, and the generic answer is "no solutions"; an error where a
/// factor can't be solved for, or in a case at the deepest level (no `depth`).
fn solve_symbolic(
    equations: &[(Expr, Expr)],
    unknowns: &[String],
    depth: Option<Depth<'_>>,
) -> Stopped<Verdict<SystemSolutions>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    if equations.len() > MAX_ROWS || unknowns.len() >= MAX_COLUMNS {
        return Err(MathError::new(format!(
            "solve takes at most {MAX_ROWS} equations and {} unknowns when they have parameters",
            MAX_COLUMNS - 1
        ))
        .into());
    }
    let atoms: Vec<Canon> =
        unknowns.iter().map(|x| Canon::of(&Expr::var(x)).expect("a variable has a canonical form")).collect();
    let n = unknowns.len();
    let mut conditions: Vec<Condition> = Vec::new();
    let mut matrix: Vec<Vec<Canon>> = Vec::with_capacity(equations.len());
    let mut denominators: Vec<Canon> = Vec::new();
    for (lhs, right) in equations {
        let difference = Expr::bin(BinOp::Sub, lhs.clone(), right.clone());
        if mentions(&difference, Constant::I) {
            return Err(
                CantTell::outside_scope("solve: parameters with i in a system aren't solved yet").into()
            );
        }
        add_domain(&difference, &mut conditions)?;
        let canon = Canon::of(&difference).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?;
        matrix.push(symbolic_row(&canon, &atoms, unknowns, &difference, &mut denominators)?);
    }
    let reduced = eliminate(&matrix, n).map_err(|e| MathError::new(format!("solve: {e}")))?;
    let k = reduced.pivots.len();
    // the values of the parameters that make the generic answer fail: the factors of D, and
    // the factors of a leftover row 0 = c that D doesn't have (where D ≠ 0, c = 0 is a
    // factor of c being 0)
    let determinant_factors = parameter_factors(&reduced.determinant)?;
    let mut zeros: Vec<Expr> =
        determinant_factors.iter().map(|f| f.to_expr().ok_or_else(too_big)).collect::<Result<_>>()?;
    // a parameter cleared from a denominator is a special value too: the system is defined
    // nowhere there (`{a ≠ 0}` in the answer, `for a = 0: no solutions` after it)
    for d in &denominators {
        let d = d.to_expr().ok_or_else(too_big)?;
        if !zeros.contains(&d) {
            zeros.push(d);
        }
    }
    let mut leftover: Option<Expr> = None;
    // the factors of the leftover rows: the system has solutions only where one is 0
    let mut leftover_zeros: Vec<Expr> = Vec::new();
    for row in &reduced.rows[k..] {
        match row[n].exact_number() {
            Some(q) if q.is_zero() => {}
            Some(_) => return Ok(no_solutions()),
            None => {
                leftover.get_or_insert(row[n].to_expr().ok_or_else(too_big)?);
                for f in parameter_factors(&row[n])? {
                    let f = f.to_expr().ok_or_else(too_big)?;
                    if !leftover_zeros.contains(&f) {
                        leftover_zeros.push(f);
                    }
                }
            }
        }
    }
    let Some(c) = leftover else {
        let main = pivot_answer(&reduced, unknowns, conditions, n)?;
        return match depth {
            Some(depth) => with_cases(main, false, (&zeros, &[]), equations, unknowns, depth),
            None => Ok(main),
        };
    };
    // solutions only where some factor of c is 0 (and the pivots' D isn't): each such value
    // is a case, solved with it put in; every other value has none
    let unstated = || -> Stop {
        CantTell::outside_scope(format!(
            "solve: this system has solutions only where {c} = 0, an equation in its \
             parameters that solve can't state yet"
        ))
        .into()
    };
    let Some(depth) = depth else { return Err(unstated()) };
    let (_, complete) = system_values(&zeros, &leftover_zeros, unknowns);
    if !complete {
        return Err(unstated());
    }
    // the generic "no solutions" is exact only if every value that could differ is a case
    with_cases(no_solutions(), true, (&zeros, &leftover_zeros), equations, unknowns, depth)
        .map_err(|_| unstated())
}

/// The irreducible factors of `c` that aren't numbers: where c is 0 is where one is.
fn parameter_factors(c: &Canon) -> Result<Vec<Canon>> {
    let all = factors_of(c).ok_or_else(|| MathError::new("solve: the numbers got too big"))?;
    Ok(all.into_iter().filter(|f| f.exact_number().is_none()).collect())
}

/// The generic answer of a reduced system with parameters (C4g): where the determinant D of
/// the pivot columns isn't 0, the pivot unknowns are what the rows say.
fn pivot_answer(
    reduced: &Reduced,
    unknowns: &[String],
    mut conditions: Vec<Condition>,
    n: usize,
) -> Stopped<Verdict<SystemSolutions>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let k = reduced.pivots.len();
    let mut guards = reduced.guards()?;
    let determinant = reduced.determinant.to_expr().ok_or_else(too_big)?;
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
            None => return Ok(no_solutions()),
        }
        named.push((unknowns[col].clone(), value));
    }
    for c in conditions {
        if !guards.contains(&c) {
            guards.push(c);
        }
    }
    let free = free.into_iter().map(|i| unknowns[i].clone()).collect();
    Ok(Verdict::exact(SystemSolutions::Solved { values: named, free, conditions: guards }))
}

/// One equation's row as canonical forms, [c₁ … cₙ | b] with c₁x₁ + … + cₙxₙ = b: each term
/// of `canon` (multiplied out) is a number times one unknown to the first power times
/// anything without the unknowns (a parameter's expression), or without an unknown at all
/// (it goes to b, its sign changed). The parameters cleared from denominators are added to
/// `denominators`.
fn symbolic_row(
    canon: &Canon,
    atoms: &[Canon],
    unknowns: &[String],
    difference: &Expr,
    denominators: &mut Vec<Canon>,
) -> Stopped<Vec<Canon>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let not_linear = || -> Stop {
        let shown = simplify(difference).expr;
        CantTell::outside_scope(format!(
            "solve can't solve this system exactly yet: {shown} = 0 isn't linear in {}",
            unknowns.join(", ")
        ))
        .into()
    };
    let n = unknowns.len();
    let mut columns: Vec<Vec<Canon>> = vec![Vec::new(); n + 1];
    let views = canon.term_views();
    // a parameter in a denominator (`x/a`) is cleared: the row is multiplied by it to the
    // highest negative power it has in any term, so every entry is a polynomial (C4k). An
    // unknown in a denominator stays "not linear".
    let mut clear: Vec<(Canon, i64)> = Vec::new();
    for (_, factors) in &views {
        for (f, k) in factors.iter().filter(|(f, k)| *k < 0 && !atoms.contains(f)) {
            match clear.iter_mut().find(|(g, _)| g == f) {
                Some((_, m)) => *m = (*m).max(-k),
                None => clear.push((f.clone(), -k)),
            }
        }
    }
    for (f, _) in &clear {
        if !denominators.contains(f) {
            denominators.push(f.clone());
        }
    }
    for (c, factors) in views {
        let Number::Exact(q) = c else {
            return Err(
                CantTell::outside_scope("solve needs exact numbers (numeric roots are for later)").into()
            );
        };
        let mut column = n;
        let mut rest: Vec<(Canon, i64)> = clear.clone();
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
    Ok(columns.iter().map(|parts| Canon::sum(parts).ok_or_else(too_big)).collect::<Result<_>>()?)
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
            SystemSolutions::Cases { main, cases } => {
                write!(f, "{main}")?;
                cases.iter().try_for_each(|case| write!(f, "; {case}"))
            }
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
