//! Solving with parameters, degree 3 and up (C4h, docs/design/cas/c4-solving.md): one
//! equation whose coefficients in x are expressions in the other variables. There's no
//! formula past degree 2, so what is solved is what has a factor in x with rational
//! coefficients, the same for every value of the parameters:
//!
//! ```text
//! a*x^3 + x = 0         x·(a·x² + 1)       x = 0, then the quadratic's roots, as C4f writes them
//! a*x^3 - a*x = 0       a·(x³ − x)         x = -1, 0, 1, each {a ≠ 0}
//! (x - 1)*(x^2 - a) = 0                    x = 1, then ±√a {a ≥ 0}
//! a*x^3 + b*x + 1 = 0                      not solved exactly (no values for a, b: no numbers)
//! ```
//!
//! How: each term of the equation is a number times a monomial in the parameters (their
//! atoms) times a power of x. Group the terms by that monomial: each group is a polynomial
//! in x with rational coefficients. A factor in x common to all the groups, `g` (their gcd,
//! primitive, which holds every power of x the low coefficients lack), is a factor of the
//! whole whatever the parameters are; so p = g·h, with h's coefficients found by dividing
//! each group by g (no division of expressions). The roots of g are `rational_roots` (the
//! rational path: exact roots, quadratic formulas, ℂ noted). The roots of h are the formulas
//! of C4f where h has degree 1 or 2; h of degree 3 or more is unsolved.
//!
//! Guards keep C4f's convention: no case analysis where a leading coefficient is 0. h's
//! roots carry what their formula needs. The roots of g carry nothing, unless h has degree 0
//! (`a(x³ − x)`): then each irreducible factor of h's coefficient is `≠ 0`, as it's what
//! keeps the equation from being 0 = 0.

use std::collections::BTreeMap;

use crate::cas::canon::Canon;
use crate::cas::factor::factors_of;
use crate::cas::fraction_free::{canon_of, polynomials};
use crate::cas::isolate::coefficients::is_zero;
use crate::cas::mfactor::{MAX_VARS, low_degree_factors};
use crate::cas::mpoly::MPoly;
use crate::cas::poly::Poly;
use crate::cas::simplify::decided;
use crate::cas::solve::{Solutions, add_formula_roots, nonzero, rational_roots};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr};
use crate::lang::number::Number;

/// The most monomials in the parameters read: more is left to the formulas' limits (no
/// content in x is looked for, which can only leave more unsolved).
const MAX_MONOMIALS: usize = 64;

/// A product of atoms of the parameters, each to a power: what a term has besides its number
/// and its power of x.
type Monomial = Vec<(Canon, i64)>;

/// The roots of c₀ + c₁x + … + cₙxⁿ = 0, n ≥ 3, the cₖ canonical forms without x, the last
/// not 0, as far as they can be solved exactly (the module's text).
pub(crate) fn high_degree(
    c: &[Canon],
    unknown: &Canon,
    x: &str,
    conditions: &[Condition],
) -> Result<Solutions> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let mut solutions = Solutions::none(x);
    let groups = by_monomial(c).ok_or_else(too_big)?;
    // g, the gcd of the groups, and h = p/g by coefficients
    let (g, rest) = match groups.as_ref().and_then(|g| content_in_x(g, c.len())) {
        Some((g, h)) => (g, h),
        None => (Poly::constant(Rational::ONE), c.to_vec()),
    };
    // h of degree 0 is a factor of the whole, which is 0 where it is
    let mut extra = Vec::new();
    if let [constant] = rest.as_slice() {
        for factor in factors_of(constant).ok_or_else(too_big)? {
            if factor.exact_number().is_none() {
                let need = nonzero(&factor)?;
                if decided(&need) != Some(true) && !extra.contains(&need) {
                    extra.push(need);
                }
            }
        }
    }
    // h of degree 3 or more: factors in x with coefficients that depend on the parameters (C4l)
    let split = if rest.len() > 2 { parametric_split(&rest, unknown)? } else { None };
    if let Some(split) = &split {
        for need in &split.content_nonzero {
            if !extra.contains(need) {
                extra.push(need.clone());
            }
        }
    }
    if g.degree().is_some_and(|d| d >= 1) {
        rational_roots(&g, unknown, x, conditions, &extra, &mut solutions)?;
    }
    if let Some(split) = split {
        for coefficients in &split.low {
            let before = solutions.roots.len();
            add_formula_roots(coefficients, x, conditions, &mut solutions)?;
            for root in &mut solutions.roots[before..] {
                *root = Expr::guarded(root.clone(), split.content_nonzero.clone());
            }
        }
        if !split.rest.is_empty() {
            solutions.unsolved.push(written(&split.rest, x)?);
        }
    } else if rest.len() > 3 {
        solutions.unsolved.push(written(&rest, x)?);
    } else if rest.len() >= 2 {
        add_formula_roots(&rest, x, conditions, &mut solutions)?;
    }
    Ok(solutions)
}

/// The terms of the cₖ as polynomials in x over the rationals, one for each monomial in the
/// parameters; the length is that of `c`. `None` on an approximate number or overflow;
/// `Some(None)` when there are more than `MAX_MONOMIALS`.
#[allow(clippy::option_option)]
fn by_monomial(c: &[Canon]) -> Option<Option<BTreeMap<Monomial, Vec<Rational>>>> {
    let mut groups: BTreeMap<Monomial, Vec<Rational>> = BTreeMap::new();
    for (power, coefficient) in c.iter().enumerate() {
        for (number, monomial) in coefficient.term_views() {
            let Number::Exact(q) = number else { return None };
            if q.is_zero() {
                continue;
            }
            if groups.len() >= MAX_MONOMIALS && !groups.contains_key(&monomial) {
                return Some(None);
            }
            let row = groups.entry(monomial).or_insert_with(|| vec![Rational::ZERO; c.len()]);
            row[power] = row[power].checked_add(&q)?;
        }
    }
    Some(Some(groups))
}

/// The gcd g of the groups (a polynomial in x, primitive) and h's coefficients, the
/// quotients put back in their monomials: p = g·h. `None` when g is a number (no content
/// in x), or on overflow.
fn content_in_x(groups: &BTreeMap<Monomial, Vec<Rational>>, len: usize) -> Option<(Poly, Vec<Canon>)> {
    let mut polys = Vec::new();
    for (monomial, row) in groups {
        polys.push((monomial, Poly::new(row.clone())?));
    }
    let mut g = polys.first()?.1.clone();
    for (_, p) in &polys[1..] {
        g = g.gcd(p)?;
    }
    if g.degree()? == 0 {
        return None;
    }
    let mut parts: Vec<Vec<Canon>> = vec![Vec::new(); len];
    for (monomial, p) in &polys {
        let quotient = p.exact_quotient(&g)?;
        for (k, q) in quotient.coeffs().iter().enumerate() {
            if !q.is_zero() {
                parts[k].push(Canon::product(Number::Exact(q.clone()), monomial)?);
            }
        }
    }
    let mut h = Vec::new();
    for part in &parts {
        h.push(Canon::sum(part)?);
    }
    while h.last().is_some_and(is_zero) {
        h.pop();
    }
    Some((g, h))
}

/// c₀ + c₁x + … as an expression, to say what's unsolved (`a*x^3 + b*x + 1`).
fn written(c: &[Canon], x: &str) -> Result<Expr> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let mut sum: Option<Expr> = None;
    for (power, coefficient) in c.iter().enumerate() {
        if is_zero(coefficient) {
            continue;
        }
        let shown = coefficient.to_expr().ok_or_else(too_big)?;
        let power = i64::try_from(power).map_err(|_| too_big())?;
        let term = if power == 0 {
            shown
        } else {
            let unknown =
                if power == 1 { Expr::var(x) } else { Expr::bin(BinOp::Pow, Expr::var(x), Expr::int(power)) };
            if shown == Expr::int(1) { unknown } else { Expr::bin(BinOp::Mul, shown, unknown) }
        };
        sum = Some(match sum {
            None => term,
            Some(so_far) => Expr::bin(BinOp::Add, so_far, term),
        });
    }
    sum.ok_or_else(too_big)
}

/// What `mfactor` found in h (C4l): the factors of degree 1 and 2 in x as coefficients
/// (lowest power first), the formula can use; what's left of degree 3 or more, each such
/// factor `mfactor` found (C4l's "as built") multiplied back in, since there's no formula
/// past degree 2 either way (empty if nothing is left); and the `≠ 0` conditions of h's
/// content in the parameters (where it is 0 the equation is 0 = 0, so every root holds only
/// where it isn't).
struct ParametricSplit {
    low: Vec<Vec<Canon>>,
    rest: Vec<Canon>,
    content_nonzero: Vec<Condition>,
}

/// h (coefficients without x, degree 3 or more) split by `mfactor::low_degree_factors`;
/// `None` when no factor is found, h can't be read as a polynomial in the atoms of the
/// parameters, or it is past the bounds (then h is left to be listed unsolved, as C4h did).
fn parametric_split(h: &[Canon], unknown: &Canon) -> Result<Option<ParametricSplit>> {
    let too_big = || MathError::new("solve: the numbers got too big");
    let Ok((atoms, entries)) = polynomials(&[h.to_vec()]) else { return Ok(None) };
    let vars = atoms.len() + 1;
    if vars > MAX_VARS || atoms.contains(unknown) {
        return Ok(None);
    }
    // h as a polynomial in the atoms, x last
    let mut p = MPoly::zero(vars);
    for (k, c) in entries[0].iter().enumerate() {
        let k = u32::try_from(k).map_err(|_| too_big())?;
        for (m, q) in c.terms() {
            let mut m = m.clone();
            m.push(k);
            p = p.checked_add(&MPoly::term(m, q.clone())).ok_or_else(too_big)?;
        }
    }
    if p.is_zero() {
        return Ok(None);
    }
    let Some(split) = low_degree_factors(&p, vars - 1) else { return Ok(None) };
    // `add_formula_roots` only has a formula to degree 2: a factor of degree 3 or more
    // (C4l's as built, found by Hensel's family of algorithms over the sample mod a prime)
    // joins `rest` instead, same as one the search never split
    let mut rest = split.rest;
    let mut low_factors = Vec::new();
    for (f, k) in split.factors {
        if f.degree_in(vars - 1) <= 2 {
            low_factors.push((f, k));
        } else {
            for _ in 0..k {
                rest = rest.checked_mul(&f).ok_or_else(too_big)?;
            }
        }
    }
    // h itself as its one factor (a quadratic nothing splits) is left to C4f's formulas
    let whole = low_factors.len() == 1 && rest.degree_in(vars - 1) == 0 && {
        low_factors[0].1 == 1 && low_factors[0].0.degree_in(vars - 1) as usize == h.len() - 1
    };
    if low_factors.is_empty() || whole {
        return Ok(None);
    }
    let coefficients = |f: &MPoly| -> Result<Vec<Canon>> {
        f.powers_of(vars - 1).iter().map(|c| canon_of(c, &atoms)).collect()
    };
    let mut low = Vec::new();
    for (f, _) in &low_factors {
        low.push(coefficients(f)?);
    }
    let rest = if rest.degree_in(vars - 1) == 0 { Vec::new() } else { coefficients(&rest)? };
    let mut content_nonzero = Vec::new();
    if !split.content.is_constant() {
        let content = canon_of(&split.content, &atoms)?;
        for factor in factors_of(&content).ok_or_else(too_big)? {
            if factor.exact_number().is_none() {
                let need = nonzero(&factor)?;
                if decided(&need) != Some(true) && !content_nonzero.contains(&need) {
                    content_nonzero.push(need);
                }
            }
        }
    }
    Ok(Some(ParametricSplit { low, rest, content_nonzero }))
}
