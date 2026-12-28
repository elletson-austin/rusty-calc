//! Solving (C4, docs/design/cas/c4-solving.md): exact roots of one equation in one unknown.
//! C4a, polynomials over ℝ; C4b, their non-real roots noted:
//!
//! ```text
//! x^2 = 2           x² − 2 = 0                     x = -sqrt(2) or x = sqrt(2)
//! x^3 - 2x = 0      x·(x² − 2)                     factor first: 0, ±√2
//! 1/x = 2           (1 − 2x)/x: the top is 0       x = 1/2, and x ≠ 0 holds there
//! x^2/x = 0         x, but x ≠ 0                   no solutions
//! x^3 = 1           (x − 1)(x² + x + 1)            x = 1; in ℂ also: (−1 ± √3·i)/2
//! ```
//!
//! Everything goes to one side, Canon puts it over one denominator, and the top is factored
//! over the rationals (`Poly::factor`): each linear factor gives a rational root, each
//! quadratic one two roots by the formula, with the square part of √|D| taken out
//! (√8 = 2√2), times i when D < 0 (the unknown ranges over ℝ: those are noted apart).
//! an irreducible cubic three by the cubic formula (C4m, `cubic.rs`). A factor of degree 4
//! and up is reported unsolved (no quartic formula). Each root must lie in the domain of
//! the equation as written (every denominator ≠ 0, every guard): a condition that fails
//! there drops the root; one that can't be decided stays on it in braces.
//!
//! C4d: what isn't a polynomial, and x^3 = 2 (no formula for the factor), is solved by
//! undoing when x occurs once (`isolate.rs`): `e^(2x + 1) = 5` gives `(ln(5) - 1)/2`,
//! `sin(x) = 1/2` two families in a whole number n.
//!
//! C4n: a polynomial in e^x, sin(x), cos(x) or sqrt(x + 1) is solved for that first
//! (`one_function.rs`).
//!
//! Never numeric (the CAS's rule): approximate numbers are refused, for Step 7c's numeric
//! roots to take later inside the same `solve` (decision 1).

use std::cmp::Ordering;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::composed::composed_roots;
use crate::cas::cubic::cubic_roots;
use crate::cas::decimals::with_decimals;
use crate::cas::factor::{over_one_denominator, without_never_zero};
use crate::cas::factored::by_factors;
use crate::cas::isolate::coefficients::{coefficients_of, is_zero, without_number};
use crate::cas::isolate::{Isolated, isolate};
use crate::cas::one_function::by_one_function;
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve_cases::{Case, equation_cases};
use crate::cas::solve_complex::complex_quadratic;
use crate::cas::solve_methods::{by_other_methods, zero_of_a_power};
use crate::cas::solve_parameters::high_degree;
use crate::exact::{Integer, Rational};
use crate::lang::cause::{Cause, SearchedRange};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel, Var, free_vars, size};
use crate::lang::number::Number;
use crate::lang::verdict::{Coverage, Exactness, Found, Methods, Proof, Stop, Stopped, Verdict};

/// What `solve` found: the exact real roots, or that every value solves, plus what it
/// couldn't solve and how many roots aren't real.
#[derive(Debug, Clone, PartialEq)]
pub struct Solutions {
    pub unknown: String,
    /// Exact, no two the same, smallest first. A root carries in braces the conditions of
    /// the equation's domain that couldn't be decided there.
    pub roots: Vec<Expr>,
    /// `Some(conditions)` when every value of the unknown where they hold solves (0 = 0,
    /// x/x = 1 with x ≠ 0); then `roots` is empty.
    pub everything: Option<Vec<Condition>>,
    /// Factors (each `= 0`) with no exact method yet: degree 3 and up without a rational root.
    pub unsolved: Vec<Expr>,
    /// The roots that aren't real (C4b, decision 6: the unknown ranges over ℝ, and these
    /// are noted): a + b·i from quadratic factors with D < 0, exact, no two the same, by
    /// real part and then imaginary part, each carrying its open conditions like `roots`.
    pub non_real: Vec<Expr>,
    /// Families of roots (C4d, decision 4), from undoing sin, cos or tan: each in a whole
    /// number n, `pi/6 + 2*pi*n {n in Z}`, its `{n in Z}` guard last.
    pub families: Vec<Expr>,
    /// Whether a case was dropped only because its root would have to be non-real
    /// (sin(x) = 2, e^x = −1; C4d): roots in ℂ weren't looked for, so the answer says
    /// "no real solutions" rather than "no solutions".
    pub not_real: bool,
    /// Whether the roots came from undoing a power u^k = t, |k| ≥ 3 (x^3 = 2): there are k
    /// roots in ℂ and undoing finds the real ones, so more exist, non-real and not listed
    /// (decision 4: an answer says when it found only some).
    pub unlisted_non_real: bool,
    /// The special values of one parameter (C4i): where a root's guard `{a ≠ 0}` fails,
    /// the equation with that value put in and solved again, one level only (the answer of
    /// a case has none of its own). Printed after the answer: `for a = 0: no solutions`.
    pub cases: Vec<Case<Verdict<Solutions>>>,
    /// Each root (real or not) printed with a decimal beside it, and that decimal
    /// (`decimals.rs`): worked out once, since a row is set again every frame. `solve_equation`
    /// fills it in; empty when no root is long.
    pub decimals: Vec<(Expr, String)>,
    /// The range written in the call, when the answer was cut to it (`solve_range.rs`):
    /// nothing listed is then nothing in it.
    pub within: Option<SearchedRange>,
    /// What must not be 0 for nothing listed to be none: a^x = 0 has no solutions {a ≠ 0},
    /// while 0^x is 0 for every x > 0, which is a case of its own.
    pub nonzero: Vec<Expr>,
}

/// What an answer says after the real roots of a power u^k = t it undid (`unlisted_non_real`).
pub use crate::lang::cause::UNLISTED_NON_REAL;

/// The roots of lhs = rhs in `x`, which must be the only variable (O9a): found, exact; none,
/// proven; or can't tell, when no exact method solves it or it has approximate numbers (a
/// numeric search may still answer, 7c). An error for bad input. See the module.
pub fn solve_equation(lhs: &Expr, rhs: &Expr, x: &str) -> Result<Verdict<Solutions>> {
    Stop::into_verdict(equation_solutions(lhs, rhs, x).map(with_decimals), judge)
}

/// `solve_equation`, before it is a verdict: what a method that goes on with the roots
/// (`stationary.rs`) reads, where none is an empty list.
pub(crate) fn equation_solutions(lhs: &Expr, rhs: &Expr, x: &str) -> Stopped<Solutions> {
    with_cases(lhs, rhs, x, Higher::Solved)
}

/// Whether an irreducible factor of degree 3 and up is solved where there is a way (the
/// cubic formula, C4m; a polynomial in x^k, `composed.rs`) or listed unsolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Higher {
    Solved,
    Unsolved,
}

/// `solve_equation` with a factor of degree 3 and up among others left unsolved, as before
/// C4m: for `eigen` of a matrix with letters or roots in it, whose eigenvectors come from
/// the roots put back into A − λI, where nothing sees that a cosine or a cube root from the
/// formula makes an entry 0 (a matrix of fractions goes by `eigen/vectors.rs`), and for
/// `equilibria`, which shows such eigenvalues as numbers.
pub(crate) fn solve_without_cubic_formula(lhs: &Expr, rhs: &Expr, x: &str) -> Result<Verdict<Solutions>> {
    Stop::into_verdict(with_cases(lhs, rhs, x, Higher::Unsolved), judge)
}

fn with_cases(lhs: &Expr, rhs: &Expr, x: &str, higher: Higher) -> Stopped<Solutions> {
    let mut found = solve_with(lhs, rhs, x, higher)?;
    found.cases = equation_cases(lhs, rhs, x, &found)?;
    Ok(found)
}

/// An equation's answer as a verdict: none, proven, when it lists nothing (no roots, no
/// families, nothing in ℂ, no factor left unsolved and no special cases); else found, exact,
/// all of them unless a factor was left unsolved or a power's non-real roots weren't listed.
#[must_use]
pub(crate) fn judge(s: Solutions) -> Verdict<Solutions> {
    let listed =
        !s.roots.is_empty() || !s.non_real.is_empty() || !s.families.is_empty() || s.everything.is_some();
    if !listed && s.unsolved.is_empty() && s.cases.is_empty() && s.nonzero.is_empty() {
        return Verdict::None(if s.not_real { Proof::NotReal } else { Proof::Exhausted(Methods::default()) });
    }
    let coverage = if !s.unsolved.is_empty() {
        Coverage::Some(Cause::NotSolvedExactly(s.unsolved.as_slice().into()).into())
    } else if s.unlisted_non_real {
        Coverage::Some(Cause::UnlistedNonReal.into())
    } else {
        Coverage::All
    };
    Verdict::Found(Found { value: s, exactness: Exactness::Exact, coverage })
}

/// `solve_equation` without the special cases of its parameters (C4i): the generic answer.
pub(crate) fn solve_plain(lhs: &Expr, rhs: &Expr, x: &str) -> Stopped<Solutions> {
    solve_with(lhs, rhs, x, Higher::Solved)
}

/// `solve_plain` of factor = 0 for `factored.rs`, which doesn't take it apart again.
pub(crate) fn solve_unsplit(factor: &Expr, x: &str) -> Stopped<Solutions> {
    solve_as(factor, &Expr::int(0), x, Higher::Solved, false)
}

fn solve_with(lhs: &Expr, rhs: &Expr, x: &str, higher: Higher) -> Stopped<Solutions> {
    solve_as(lhs, rhs, x, higher, true)
}

/// The equation solved by the first method that takes it; `split` allows taking a product
/// apart.
fn solve_as(lhs: &Expr, rhs: &Expr, x: &str, higher: Higher, split: bool) -> Stopped<Solutions> {
    Var::new(x)?;
    let difference = Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone());
    let too_big = || MathError::new("solve: the numbers got too big");
    let conditions = domain(&difference).ok_or_else(too_big)?;
    let canon = Canon::of(&difference).ok_or_else(too_big)?;
    let (top, _) = over_one_denominator(&canon).ok_or_else(too_big)?;
    // x/e^x is x·e^(-x), 0 where x is
    let top = without_never_zero(top).ok_or_else(too_big)?;
    if top.term_views().iter().any(|(n, _)| !n.is_exact()) {
        return Err(Cause::NumbersNotExact.into());
    }
    let unknown = Canon::of(&Expr::var(x)).expect("a variable has a canonical form");
    let Some(p) = Poly::of(&top, &unknown) else {
        // b^w = 0 for a base that is, or may be, 0
        if let Some(found) = zero_of_a_power(&top, x, &conditions)? {
            return Ok(found);
        }
        // a quadratic with complex numbers for coefficients has its roots in ℂ listed
        if let Some(found) = complex_quadratic(&top, &unknown, x, &conditions)? {
            return Ok(found);
        }
        if let Some(undone) = by_undoing(lhs, rhs, x, &difference, &conditions)? {
            return Ok(undone);
        }
        // a polynomial in one function of x (C4n)
        if let Some(found) = by_one_function(&top, x, &conditions)? {
            return Ok(found);
        }
        // x more than once, with parameters in the coefficients (C4f)
        if let Some(found) = by_coefficients(&top, &unknown, x, &conditions)? {
            return Ok(found);
        }
        // logs gathered into one, |u| split by sign, or a monotone sum's one root
        if let Some(found) = by_other_methods(&top, x, &conditions)? {
            return Ok(found);
        }
        // a product of parts in different functions of x
        if split && let Some(found) = by_factors(&top, x, &conditions)? {
            return Ok(found);
        }
        let shown = simplify(&difference).expr;
        return Err(Cause::NoExactMethod(Box::new(shown)).into());
    };
    let mut solutions = Solutions::none(x);
    if p.is_zero() {
        // every x where the domain holds: nowhere when a condition is decided false (`x/0`)
        if conditions.iter().any(|c| decided_simplified(c) == Some(false)) {
            return Ok(solutions);
        }
        solutions.everything = Some(conditions);
        return Ok(solutions);
    }
    // only factors of degree 3 and up, x^3 = 2 or (2x + 1)^5 = 3: undoing, where x occurs
    // once, says it more simply (2^(1/3), C4d) than any formula
    let factors = p.factor().ok_or_else(too_big)?;
    if !factors.factors.is_empty()
        && factors.factors.iter().all(|(f, _)| f.degree() >= Some(3))
        && let Some(undone) = by_undoing(lhs, rhs, x, &difference, &conditions)?
    {
        return Ok(undone);
    }
    add_roots(&p, &unknown, x, &conditions, &[], higher, &mut solutions)?;
    Ok(solutions)
}

/// The roots of `p`, a polynomial with rational coefficients, added to `solutions`: factored
/// over the rationals, linear and quadratic factors solved, the rest listed as unsolved.
/// Each root carries `extra` (what the rest of the equation needs, C4h) and the domain's
/// conditions still open at it.
pub(crate) fn rational_roots(
    p: &Poly,
    unknown: &Canon,
    x: &str,
    conditions: &[Condition],
    extra: &[Condition],
    solutions: &mut Solutions,
) -> Result<()> {
    add_roots(p, unknown, x, conditions, extra, Higher::Solved, solutions)
}

fn add_roots(
    p: &Poly,
    unknown: &Canon,
    x: &str,
    conditions: &[Condition],
    extra: &[Condition],
    higher: Higher,
    solutions: &mut Solutions,
) -> Result<()> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let factors = p.factor().ok_or_else(too_big)?;
    let mut roots: Vec<Listed> = Vec::new();
    for (f, _) in &factors.factors {
        match f.degree() {
            Some(1) => roots.push(linear_root(f).and_then(|r| r.listed()).ok_or_else(too_big)?),
            Some(2) => {
                for root in quadratic_roots(f).ok_or_else(too_big)? {
                    roots.push(root.listed().ok_or_else(too_big)?);
                }
            }
            degree => {
                let found = match higher {
                    Higher::Unsolved => None,
                    Higher::Solved if degree == Some(3) => Some((cubic_roots(f).ok_or_else(too_big)?, false)),
                    Higher::Solved => composed_roots(f).map(|c| (c.roots, c.unlisted_non_real)),
                };
                let Some((found, unlisted)) = found else {
                    let shown = f.to_canon(unknown).and_then(|c| c.to_expr()).ok_or_else(too_big)?;
                    solutions.unsolved.push(shown);
                    continue;
                };
                // a condition p(x) ≠ 0 is decided by dividing: it is 0 at a root of the
                // irreducible f only when f divides it (and then at all of them)
                let mut open = Vec::new();
                let mut fails = false;
                for condition in conditions {
                    match nonzero_at_roots(condition, unknown, f) {
                        Some(true) => {}
                        Some(false) => fails = true,
                        None => open.push(condition.clone()),
                    }
                }
                if fails {
                    continue;
                }
                // nothing listed is then "none real", as for x^4 = -1
                solutions.not_real |= unlisted;
                solutions.unlisted_non_real |= unlisted;
                for mut root in found {
                    root.conditions = Some(open.clone());
                    roots.push(root);
                }
            }
        }
    }
    roots.sort_by(|a, b| a.key.0.total_cmp(&b.key.0).then(a.key.1.total_cmp(&b.key.1)));
    for root in roots {
        let conditions = root.conditions.as_deref().unwrap_or(conditions);
        if let Some(mut kept) = still_open(conditions, x, &root.value, None)? {
            for condition in extra {
                if !kept.contains(condition) {
                    kept.push(condition.clone());
                }
            }
            let found = if root.imaginary { &mut solutions.non_real } else { &mut solutions.roots };
            found.push(Expr::guarded(root.value, kept));
        }
    }
    Ok(())
}

/// A root as it will be listed: what is printed, and where it goes among the others.
pub(crate) struct Listed {
    /// The real and imaginary parts, in f64, only to put roots in order.
    pub(crate) key: (f64, f64),
    pub(crate) imaginary: bool,
    pub(crate) value: Expr,
    /// The domain's conditions still to check here, when not all of them (a cubic's).
    pub(crate) conditions: Option<Vec<Condition>>,
}

/// Whether `condition`, when it is p(x) ≠ 0 for a polynomial p with rational coefficients,
/// holds at the roots of the irreducible `f`; `None` for any other condition.
fn nonzero_at_roots(condition: &Condition, unknown: &Canon, f: &Poly) -> Option<bool> {
    let Condition::NonZero(e) = condition else { return None };
    let p = Poly::of(&Canon::of(e)?, unknown)?;
    let (_, remainder) = p.div_rem(f)?;
    Some(!remainder.is_zero())
}

impl Solutions {
    /// Nothing found yet.
    pub(crate) fn none(x: &str) -> Solutions {
        Solutions {
            unknown: x.to_string(),
            roots: Vec::new(),
            everything: None,
            unsolved: Vec::new(),
            non_real: Vec::new(),
            families: Vec::new(),
            not_real: false,
            unlisted_non_real: false,
            cases: Vec::new(),
            decimals: Vec::new(),
            within: None,
            nonzero: Vec::new(),
        }
    }
}

/// An equation solved by undoing (C4d, `isolate.rs`), when x occurs once: in the sides as
/// written, or else in the simplified difference (sin(x) + x − x = 1/2); `None` when it
/// doesn't, or an operation on the way can't be undone. The way to x is defined at each
/// root by construction, so of the domain (`conditions`) only what has no x in it is
/// checked here (`sqrt(x) = ln(-1)` has no solutions), and the guards on the way.
fn by_undoing(
    lhs: &Expr,
    rhs: &Expr,
    x: &str,
    difference: &Expr,
    conditions: &[Condition],
) -> Result<Option<Solutions>> {
    let mut solutions = Solutions::none(x);
    let found = match isolate(lhs, rhs, x)? {
        Some(found) => found,
        None => {
            let simplified = simplify(difference);
            let Some(mut found) = isolate(&simplified.expr, &Expr::int(0), x)? else { return Ok(None) };
            // what simplifying cancelled is checked like a guard: sin(x) + x/x needs x ≠ 0
            found.guards.extend(simplified.guards);
            found
        }
    };
    let mut constant = Vec::new();
    for condition in conditions {
        if condition.exprs().iter().any(|e| free_vars(e).contains(x)) {
            continue;
        }
        match decided(condition) {
            Some(true) => {}
            Some(false) => return Ok(Some(solutions)), // defined nowhere
            None => constant.push(condition.clone()),
        }
    }
    solutions.not_real = found.not_real;
    solutions.unlisted_non_real = found.unlisted_non_real;
    let guards = found.guards.clone();
    let dropped = take_cases(found, x, &guards, &constant, &mut solutions)?;
    // every root fell to a guard that is 0 ≠ 0: the equation is not what undoing read; leave it
    // to the other ways, which say what is left (`0 = e`)
    if dropped && solutions.roots.is_empty() && solutions.families.is_empty() && solutions.non_real.is_empty()
    {
        return Ok(None);
    }
    Ok(Some(solutions))
}

/// What undoing found, added to `solutions`: each root (or family) where the conditions
/// `checked` hold at it, carrying `constant` (conditions without x) beside its own. Says
/// whether some root fell to a condition of its own that turned out false.
pub(crate) fn take_cases(
    found: Isolated,
    x: &str,
    checked: &[Condition],
    constant: &[Condition],
    solutions: &mut Solutions,
) -> Result<bool> {
    let integer = found.integer.as_deref();
    let mut dropped = false;
    for case in found.cases {
        let (value, flipped) = finished(&case.root, integer)?;
        let Some(kept) = still_open(checked, x, &value, integer)? else { continue };
        // the case's conditions speak of the n before a flip: n there is −n now
        let own = |e: &Expr| -> Result<Expr> {
            let e = match integer {
                Some(n) if flipped => substitute(e, n, &Expr::negate(Expr::var(n)))?,
                Some(_) | None => e.clone(),
            };
            Ok(simplify(&e).expr)
        };
        let mut all: Vec<Condition> = Vec::new();
        for c in &case.conditions {
            let exprs: Vec<Expr> = c.exprs().into_iter().map(own).collect::<Result<_>>()?;
            all.push(tidy(c.rebuilt(exprs.into_iter())));
        }
        for c in constant.iter().cloned().chain(kept) {
            if !all.contains(&c) {
                all.push(c);
            }
        }
        // the case's own conditions, simplified, may now be decided: `0 ≠ 0` (a coefficient
        // that is 0 given the domain, `(b*c/d*d - b*c)*x = e`) leaves no root at all
        if all.iter().any(|c| decided_simplified(c) == Some(false)) {
            dropped = true;
            continue;
        }
        let (list, all) = match integer {
            Some(n) => {
                all.push(Condition::Integer(Expr::var(n)));
                (&mut solutions.families, all)
            }
            None => (&mut solutions.roots, all),
        };
        let root = Expr::guarded(value, all);
        if !list.contains(&root) {
            list.push(root);
        }
    }
    // the non-real roots of undone cubes (`isolate` keeps them only when no guard is on the
    // way and there's no family, so they're plain, each under its own open conditions)
    for case in found.non_real {
        let (value, _) = finished(&case.root, None)?;
        let mut all: Vec<Condition> = case.conditions.iter().cloned().map(tidy).collect();
        for c in constant {
            if !all.contains(c) {
                all.push(c.clone());
            }
        }
        let root = Expr::guarded(value, all);
        if !solutions.non_real.contains(&root) {
            solutions.non_real.push(root);
        }
    }
    Ok(dropped)
}

/// The roots of c₀ + c₁x + c₂x² = 0 (the top of the equation over one denominator) when
/// the coefficients are expressions in the other variables, the parameters (C4f); `None`
/// when it isn't that shape. The formulas are the ones for numbers, each with what they
/// need as guards in braces, so what's printed reads back to the same tree:
///
/// ```text
/// a*x + b*x = c           x = c/(a + b) {a + b ≠ 0}
/// a*x^2 + b*x + c = 0     x = (-b - sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0} or …
/// a*x^2 + b*x = 0         x = 0 or x = -b/a {a ≠ 0}
/// ```
///
/// Where the leading coefficient is 0 the equation is of a lower degree, which the guard
/// leaves out; so does a negative discriminant (ℝ, decision 6: roots in ℂ are noted only
/// where they're exact numbers, as `isolate`'s `x^2 = a` doesn't note them either).
fn by_coefficients(
    top: &Canon,
    unknown: &Canon,
    x: &str,
    conditions: &[Condition],
) -> Result<Option<Solutions>> {
    let Some(c) = coefficients_of(top, unknown, x)? else { return Ok(None) };
    if c.len() > 3 {
        // degree 3 and up (C4h)
        return high_degree(&c, unknown, x, conditions).map(Some);
    }
    let mut solutions = Solutions::none(x);
    add_formula_roots(&c, x, conditions, &mut solutions)?;
    Ok(Some(solutions))
}

/// The formula roots of c₀ + c₁x + c₂x² (degree at most 2: `c` is shorter than 4), added to
/// `solutions` with their guards and the domain's conditions still open (C4f).
pub(crate) fn add_formula_roots(
    c: &[Canon],
    x: &str,
    conditions: &[Condition],
    solutions: &mut Solutions,
) -> Result<()> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let shown = |q: &Canon| q.to_expr().ok_or_else(too_big);
    let number = |n: i64| Expr::int(n);
    // each root with what it needs of the parameters
    let mut cases: Vec<(Expr, Vec<Condition>)> = Vec::new();
    match c {
        [] | [_] => {
            let at = c.first().map(shown).transpose()?.unwrap_or_else(|| number(0));
            // x is gone, and what's left is a constant decided not 0 (`x - x = e`): a
            // contradiction, proven, so "none" (decision 4's second kind), as `0*x = e`
            // is. A constant not decided (it may be 0) is "can't tell", the error.
            if decided(&Condition::NonZero(at.clone())) == Some(true) {
                return Ok(());
            }
            return Err(MathError::new(format!(
                "solve: {x} doesn't occur in {at} = 0: it holds for every {x} when {at} is 0, for none otherwise"
            )));
        }
        [c0, c1] => {
            let value = quotient(&Expr::negate(shown(c0)?), &shown(c1)?);
            cases.push((value, vec![nonzero(c1)?]));
        }
        [c0, c1, c2] if is_zero(c0) => {
            // x·(c₂x + c₁): 0 whatever c₂ is
            cases.push((number(0), Vec::new()));
            cases.push((quotient(&Expr::negate(shown(c1)?), &shown(c2)?), vec![nonzero(c2)?]));
        }
        [c0, c1, c2] if is_zero(c1) => {
            // c₂x² + c₀: ±√(−c₀/c₂), as `x^2 = a` is solved, not the formula with b = 0
            let ratio = quotient(&Expr::negate(shown(c0)?), &shown(c2)?);
            let guards = vec![
                nonzero(c2)?,
                Condition::Compare { sides: vec![ratio.clone(), number(0)], ops: vec![Rel::GreaterEq] },
            ];
            let root = Expr::call(Func::Sqrt, ratio);
            cases.push((Expr::negate(root.clone()), guards.clone()));
            cases.push((root, guards));
        }
        [c0, c1, c2] => {
            let (a, b, c) = (shown(c2)?, shown(c1)?, shown(c0)?);
            let square = Expr::bin(BinOp::Pow, b.clone(), number(2));
            let four_ac = Expr::bin(BinOp::Mul, Expr::bin(BinOp::Mul, number(4), a.clone()), c);
            // as a textbook writes it, b^2 - 4*a*c, unless simplifying makes it smaller
            let d = shorter(Expr::bin(BinOp::Sub, square, four_ac));
            let guards = vec![
                nonzero(c2)?,
                Condition::Compare { sides: vec![d.clone(), number(0)], ops: vec![Rel::GreaterEq] },
            ];
            let minus_b = shorter(Expr::negate(b));
            let root = Expr::call(Func::Sqrt, d);
            let two_a = Expr::bin(BinOp::Mul, number(2), a);
            for op in [BinOp::Sub, BinOp::Add] {
                let top = Expr::bin(op, minus_b.clone(), root.clone());
                cases.push((shorter(Expr::bin(BinOp::Div, top, two_a.clone())), guards.clone()));
            }
        }
        [_, _, _, _, ..] => unreachable!("add_formula_roots is called with at most 3 coefficients"),
    }
    for (value, needs) in cases {
        let (value, mut all) = unguarded(value);
        let mut decided_out = false;
        for need in needs {
            match decided_simplified(&need) {
                Some(true) => {}
                Some(false) => decided_out = true,
                None if !all.contains(&need) => all.push(need),
                None => {}
            }
        }
        if decided_out {
            continue;
        }
        let Some(kept) = still_open(conditions, x, &value, None)? else { continue };
        for condition in kept {
            if !all.contains(&condition) {
                all.push(condition);
            }
        }
        let root = Expr::guarded(value, all);
        if !solutions.roots.contains(&root) {
            solutions.roots.push(root);
        }
    }
    Ok(())
}

/// `top/bottom`, cancelled as far as simplifying does it (what that cancels becomes a
/// condition on the result: `a*b/a` is `b {a ≠ 0}`).
pub(crate) fn quotient(top: &Expr, bottom: &Expr) -> Expr {
    shorter(Expr::bin(BinOp::Div, shorter(top.clone()), bottom.clone()))
}

/// `plain`, or what simplifying makes of it when that's smaller. The conditions simplifying
/// adds (a cancelled factor ≠ 0) are left off: they are factors of the leading coefficient,
/// whose `{… ≠ 0}` the root carries. A value with no simplification to speak of
/// stays as it was built: `b^2 - 4*a*c`, not Canon's `-4*a*c + b^2`.
pub(crate) fn shorter(plain: Expr) -> Expr {
    let (simplified, _) = unguarded(simplify(&plain).expr);
    if size(&simplified) < size(&plain) { simplified } else { plain }
}

/// The value and the conditions written on `e` (a `Guarded` at the top), or `e` and none.
pub(crate) fn unguarded(e: Expr) -> (Expr, Vec<Condition>) {
    match e {
        Expr::Guarded(value, conditions) => (*value, conditions),
        other => (other, Vec::new()),
    }
}

/// `{c ≠ 0}`, with c's numeric factor left out (`2*a ≠ 0` is `a ≠ 0`).
pub(crate) fn nonzero(c: &Canon) -> Result<Condition> {
    let c = without_number(c).unwrap_or_else(|| c.clone());
    Ok(Condition::NonZero(c.to_expr().ok_or_else(|| MathError::new("solve: the numbers got too big"))?))
}

/// `{2*a ≠ 0}` as `{a ≠ 0}`: the same condition, without the numeric factor.
fn tidy(condition: Condition) -> Condition {
    if let Condition::NonZero(e) = &condition
        && let Some(plain) = Canon::of(e).and_then(|c| without_number(&c)).and_then(|c| c.to_expr())
    {
        return Condition::NonZero(plain);
    }
    condition
}

/// A root found by undoing, as it's shown: simplified when that's no bigger; a family
/// linear in n as offset + period·n with the period > 0 (n ranges over ℤ, so −2πn is 2πn):
/// `pi/6 + 2*pi*n`, where Canon would write `2*pi*n + pi/6`. True when n became −n.
fn finished(root: &Expr, integer: Option<&str>) -> Result<(Expr, bool)> {
    let simplified = simplify(root).expr;
    let shown = if size(&simplified) <= size(root) { simplified } else { root.clone() };
    let Some(n) = integer else { return Ok((shown, false)) };
    let Ok(period) = diff(root, n) else { return Ok((shown, false)) };
    if !free_vars(&period).is_empty() {
        return Ok((shown, false));
    }
    let (period, flipped) = match Canon::of(&period).and_then(|c| c.exact_sign()) {
        Some(Ordering::Greater) => (period, false),
        Some(Ordering::Less) => (simplify(&Expr::negate(period)).expr, true),
        Some(Ordering::Equal) | None => return Ok((shown, false)),
    };
    let offset = simplify(&substitute(root, n, &Expr::int(0))?).expr;
    let step = simplify(&Expr::bin(BinOp::Mul, period, Expr::var(n))).expr;
    Ok((if offset == Expr::int(0) { step } else { Expr::bin(BinOp::Add, offset, step) }, flipped))
}

/// Whether `condition` is that tan, cot, sec or csc has a value at a number known not to be
/// real: their poles are all real (tan(i) = i·tanh(1)), so it does.
fn holds_off_the_line(condition: &Condition) -> bool {
    let Condition::Defined(Expr::Call(Func::Tan | Func::Cot | Func::Sec | Func::Csc, u)) = condition else {
        return false;
    };
    Canon::of(u).is_some_and(|c| c.is_non_real())
}

/// `decided`, and when that can't tell, `decided` of the condition simplified. Canon leaves
/// some zeros unreduced (`b*c/d*d - b*c` is 0 only after simplifying: the answer printed
/// `e/0 {0 ≠ 0}`, C4j's "found, not fixed"), and a guard that is 0 ≠ 0 is false, so its
/// root is dropped. The condition is kept as it was written; only the decision uses the
/// simplified form (the `d ≠ 0` simplifying adds is the domain's, already a condition).
pub(crate) fn decided_simplified(condition: &Condition) -> Option<bool> {
    if holds_off_the_line(condition) {
        return Some(true);
    }
    decided(condition).or_else(|| {
        let simple = condition.rebuilt(condition.exprs().into_iter().map(|e| unguarded(simplify(e).expr).0));
        decided(&simple)
    })
}

/// The conditions not known to hold at x = value; `None` when one is known to fail. With
/// `integer`, the value is a family in that whole number, and each condition is simplified
/// knowing it's whole first (tan(π/4 + π·n) is tan(π/4)).
pub(crate) fn still_open(
    conditions: &[Condition],
    x: &str,
    value: &Expr,
    integer: Option<&str>,
) -> Result<Option<Vec<Condition>>> {
    let mut open = Vec::new();
    for condition in conditions {
        let exprs: Vec<Expr> =
            condition.exprs().into_iter().map(|e| substitute(e, x, value)).collect::<Result<_>>()?;
        let exprs = match integer {
            Some(n) => exprs
                .into_iter()
                .map(|e| simplify(&Expr::guarded(e, vec![Condition::Integer(Expr::var(n))])).expr)
                .collect(),
            None => exprs,
        };
        let there = condition.rebuilt(exprs.into_iter());
        match decided_simplified(&there) {
            Some(true) => {}
            Some(false) => return Ok(None),
            None => open.push(there),
        }
    }
    Ok(Some(open))
}

/// A root r + s·√m, or r + s·√m·i when `imaginary` (C4b): rational r and s, whole m ≥ 1
/// with no square factor (m = 1 and s = 0 for a rational root).
pub(crate) struct Root {
    pub(crate) r: Rational,
    pub(crate) s: Rational,
    pub(crate) m: Rational,
    pub(crate) imaginary: bool,
}

impl Root {
    fn rational(r: Rational) -> Root {
        Root { r, s: Rational::ZERO, m: Rational::ONE, imaginary: false }
    }

    /// As a textbook writes it: `3`, `-sqrt(2)`, `sqrt(2)/2`, `(3 - sqrt(5))/2`,
    /// `1 + 2*sqrt(3)` (one fraction bar over whole numbers); and the same with i after the
    /// radical (C4b): `-i`, `2*i`, `sqrt(2)*i/2`, `(-1 + sqrt(3)*i)/2`. Canon would print
    /// `-sqrt(5)/2 + 1.5`, so this is built as it reads, not simplified. `None` on overflow.
    pub(crate) fn to_expr(&self) -> Option<Expr> {
        let number = |q: Rational| Expr::Num(Number::Exact(q));
        // √m, √m·i or i, left to right
        let mut unit: Vec<Expr> = Vec::new();
        if self.m != Rational::ONE {
            unit.push(Expr::call(Func::Sqrt, number(self.m.clone())));
        }
        if self.imaginary {
            unit.push(Expr::Const(Constant::I));
        }
        let times = |factors: Vec<Expr>| factors.into_iter().reduce(|a, b| Expr::bin(BinOp::Mul, a, b));
        if self.s.is_zero() {
            return Some(number(self.r.clone()));
        }
        // (p ± q·√m)/d with whole p, q > 0, d > 0; ±q·√m/d when p is 0
        let d = Rational::from(self.r.denom().checked_lcm(self.s.denom())?);
        let p = self.r.checked_mul(&d)?;
        let q = self.s.checked_mul(&d)?;
        let negative = q.signum() < 0;
        let size = if negative { -&q } else { q.clone() };
        let mut factors = if size == Rational::ONE { vec![] } else { vec![number(size)] };
        factors.extend(unit);
        if p.is_zero() && negative {
            // the sign on the first factor: -2*sqrt(2), -sqrt(2)*i, not -(2*sqrt(2))
            factors[0] = match &factors[0] {
                Expr::Num(n) => Expr::Num(-n.clone()),
                first => Expr::negate(first.clone()),
            };
        }
        let radical = times(factors)?;
        let top = if p.is_zero() {
            radical
        } else {
            Expr::bin(if negative { BinOp::Sub } else { BinOp::Add }, number(p), radical)
        };
        Some(if d == Rational::ONE { top } else { Expr::bin(BinOp::Div, top, number(d)) })
    }

    /// The root with the other sign.
    pub(crate) fn negated(&self) -> Root {
        Root { r: -&self.r, s: -&self.s, m: self.m.clone(), imaginary: self.imaginary }
    }

    pub(crate) fn listed(&self) -> Option<Listed> {
        let (key, value) = (self.approximately(), self.to_expr()?);
        Some(Listed { key, imaginary: self.imaginary, value, conditions: None })
    }

    /// The real and imaginary parts, only to put roots in order for printing: f64 is close
    /// enough there (the CAS never evaluates to decide anything).
    fn approximately(&self) -> (f64, f64) {
        let radical = self.s.to_f64() * self.m.to_f64().sqrt();
        if self.imaginary { (self.r.to_f64(), radical) } else { (self.r.to_f64() + radical, 0.0) }
    }
}

/// The root of c₀ + c₁x.
pub(crate) fn linear_root(f: &Poly) -> Option<Root> {
    let c = f.coeffs();
    Some(Root::rational((-&c[0]).checked_div(&c[1])?))
}

/// The roots of c₀ + c₁x + c₂x² (primitive: whole coefficients, c₂ > 0), smaller first, by
/// x = (−c₁ ± √D)/(2c₂), D = c₁² − 4c₂c₀; when D < 0, √D = √(−D)·i and the two roots are
/// non-real, the one below the real axis first (C4b). `None` on overflow. f is
/// square-free, so D ≠ 0 and its two roots differ.
pub(crate) fn quadratic_roots(f: &Poly) -> Option<Vec<Root>> {
    let c = f.coeffs();
    let two_a = c[2].checked_add(&c[2])?;
    let four_ac = Rational::integer(4).checked_mul(&c[2])?.checked_mul(&c[0])?;
    let d = c[1].checked_mul(&c[1])?.checked_sub(&four_ac)?;
    let r = (-&c[1]).checked_div(&two_a)?;
    if d.is_zero() {
        return Some(vec![Root::rational(r)]); // never from a square-free factor
    }
    let imaginary = d.signum() < 0;
    let d = if imaginary { -&d } else { d };
    // |D| is whole (the coefficients are), and √|D| = k√m
    let (k, m) = d.to_integer()?.square_part()?;
    let s = Rational::from(k).checked_div(&two_a)?;
    if m == Integer::ONE && !imaginary {
        // rational roots: `factor` splits these off first, unless its search stopped early
        return Some(vec![Root::rational(r.checked_sub(&s)?), Root::rational(r.checked_add(&s)?)]);
    }
    let m = Rational::from(m);
    Some(vec![Root { r: r.clone(), s: -&s, m: m.clone(), imaginary }, Root { r, s, m, imaginary }])
}
