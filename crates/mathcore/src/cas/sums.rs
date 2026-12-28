//! Closed forms for `Expr::Sum` (Step 7a, docs/design/analysis.md): turning a Σ with a
//! symbolic bound into an ordinary algebraic expression, so `sum(k, k, 1, n)` has a value
//! instead of staying an opaque atom. Products (`SumKind::Product`) are out of scope: this
//! file only looks inside `SumKind::Sum`.
//!
//! This file builds the formula (Gauss's `n*(n+1)/2` for Σk); what a line actually shows is
//! that formula put through `simplify`'s own canonical form after, which may expand or
//! factor it further (C2 decision 6, whichever has fewer nodes) — `simplify(parse(…))`,
//! what the user sees:
//!
//! ```text
//! (N is floor(n) here, to keep the lines short)
//! sum(k, k, 1, n)        {n < 1: 0, N^2/2 + N/2}
//! sum(k^2, k, 1, n)      {n < 1: 0, N^3/3 + N^2/2 + N/6}
//! sum(2^k, k, 0, n)      {n < 0: 0, 2^(N + 1) - 1}               (geometric, r = 2)
//! sum(r^k, k, 0, n)      {n < 0: 0, (r^(N + 1) - 1)/(r - 1)}     (geometric, r symbolic;
//!                                                                  r = 1 stays implicit in
//!                                                                  the division, as x/x's
//!                                                                  does before it cancels)
//! sum(3, k, 1, n)        {n < 1: 0, 3*N}                         (a body free of the index)
//! sum(k + k^2, k, 1, n)  {n < 1: 0, -N/3 + (N + 1)^3/3 - 1/3}    (a linear combination; the
//!                                                                  same value as Σk + Σk²,
//!                                                                  in whatever form has
//!                                                                  fewer nodes)
//! ```
//!
//! **What this finds a closed form for**, each a linear combination of:
//! - a body free of the index (`b - a + 1` times it),
//! - Σ kᵖ for a whole number p up to `MAX_POWER` (Faulhaber's formula, by the Bernoulli
//!   numbers' defining recurrence),
//! - Σ rᵏ for r free of the index (geometric; r = 1 is a separate case when r is a literal
//!   number, else the formula's own division by (r - 1) carries that restriction, visibly,
//!   the way `x/x`'s division does before it cancels — no explicit guard: round 28 found
//!   that an explicit one, once wrapped in the empty-range cut below, blocks Canon from
//!   simplifying the branch at all).
//!
//! - P(k)·rᵏ for a polynomial P, and rational functions of k that telescope
//!   (`sums/rational.rs`).
//!
//! **Out of scope**: repeated roots (1/k²), logarithms, hypergeometric terms and Gosper's
//! algorithm. A term this doesn't recognize (`sin(k)`, `1/k`, `k^k`) is can't tell, not `None`: not
//! finding a closed form here doesn't prove there isn't one (decision 4; a search that
//! found nothing is "none found", not "none").
//!
//! `rewrite` is the one entry point, called from `simplify.rs` only where a sum's bounds
//! are symbolic (contain a free variable): a sum with whole-number bounds keeps today's
//! counted answer (`numeric/compile.rs`), unchanged, so no regression answer churns.
//!
//! **The empty-range cut.** Every formula here is the usual telescoping identity
//! (Σ_{k=a}^{b} = F(b) - F(a - 1)), which equals the counted sum only for a ≤ b (7a: "a sum
//! of none is 0" for an empty range, b < a); below that it's the signed identity, a
//! different, wrong number (round 28, found in the combined tree: `sum(k, k, 1, n)` at
//! n = -3 gave 3, not 0). `closed_form` cuts every result at the range's own emptiness
//! (`empty_range_cut`): a `Piecewise`, `0` where `hi < lo`, the formula otherwise;
//! `simplify::decided_pieces` folds it away once `lo` and `hi` are both concrete (a
//! literal-bounded sum never reaches this file, so that's every evaluated or plotted
//! point once n is substituted).
//!
//! **The bounds' floors.** A sum's bounds are taken down to whole numbers at each point
//! (analysis.md, decision 1: a plot over x is a staircase), so the formula is in `floor(n)`,
//! not n (`whole`): n(n + 1)/2 at n = 2.5 is 4.375, where the sum counts 1 + 2 = 3.

mod rational;

use crate::exact::{Integer, Rational};
use crate::lang::cause::Cause;
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, MAX_DEPTH, Rel, SumKind, Var, children, depth, free_vars, size,
};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;

/// The highest whole-number power this finds a closed form for (Σ k^p, p up to this):
/// Faulhaber's formula grows a Bernoulli number and a binomial coefficient per power, and an
/// analysis course's sums (k, k², k³, k⁴) are far below it; past this a closed form (if one
/// is wanted) is Gosper's algorithm, out of scope here.
const MAX_POWER: u32 = 10;

/// The most additive terms (after splitting on `+`, `-` and unary minus) a sum's body may
/// have before this gives up: bounded, as every loop over user input must be.
const MAX_TERMS: usize = 32;

/// The most nodes a sum may have (body and bounds together) for its closed form to be built.
/// The formula writes each bound, and a geometric base, several times, so sums nested in
/// each other's bounds would multiply at every level: past this, a sum stays a sum.
const MAX_NODES: usize = 200;

// ---- building blocks, to keep the formulas readable --------------------------

fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}
fn sub(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}
fn mul(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}
fn div(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}
fn pow(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Pow, a, b)
}

/// `hi - lo + 1`: how many whole numbers a sum from `lo` to `hi` counts (7a: empty when
/// `hi` is `lo - 1`).
fn count(lo: &Expr, hi: &Expr) -> Expr {
    add(sub(hi.clone(), lo.clone()), Expr::int(1))
}

/// The terms added, left to right, or `0` for none.
fn sum_all(terms: Vec<Expr>) -> Expr {
    let mut terms = terms.into_iter();
    let Some(first) = terms.next() else { return Expr::int(0) };
    terms.fold(first, add)
}

/// Whether `e`'s value depends on `var`.
fn depends(e: &Expr, var: &Var) -> bool {
    free_vars(e).contains(var.as_str())
}

/// Whether `e` is written as the bare variable `var`.
fn is_var(e: &Expr, var: &Var) -> bool {
    matches!(e, Expr::Var(v) if v.as_str() == var.as_str())
}

/// `coef * body`, or `body` alone when `coef` is literally 1 (every term's coefficient
/// starts this way when the term had none written): Canon would fold it back anyway, but
/// building it clean keeps a piece's raw form (and a test on it) readable.
fn coefficient(coef: Expr, body: Expr) -> Expr {
    if coef == Expr::int(1) { body } else { mul(coef, body) }
}

// ---- Pascal's triangle and the Bernoulli numbers -----------------------------

/// Rows 0 to `rows - 1` of Pascal's triangle (row n has n + 1 entries, `C(n, k)` at index
/// k): small values (`rows` is at most `MAX_POWER + 2`), built by addition alone.
fn pascal(rows: usize) -> Vec<Vec<Integer>> {
    let mut table: Vec<Vec<Integer>> = Vec::with_capacity(rows);
    for n in 0..rows {
        let mut row = Vec::with_capacity(n + 1);
        for k in 0..=n {
            let value = if k == 0 || k == n {
                Integer::ONE
            } else {
                table[n - 1][k - 1]
                    .checked_add(&table[n - 1][k])
                    .expect("a binomial coefficient this small fits")
            };
            row.push(value);
        }
        table.push(row);
    }
    table
}

/// The Bernoulli numbers B₀ to B_p (the "−1/2" convention: B₁ = −1/2), by their defining
/// recurrence Σ_{j=0}^{m} C(m+1, j) B_j = 0 for m ≥ 1, B₀ = 1. `table` is Pascal's triangle
/// to at least row p + 1 (`pascal(p as usize + 2)`).
fn bernoulli(p: u32, table: &[Vec<Integer>]) -> Vec<Rational> {
    let mut b = vec![Rational::ONE];
    for m in 1..=p as usize {
        let mut total = Rational::ZERO;
        for (j, b_j) in b.iter().enumerate() {
            let coeff = Rational::from(table[m + 1][j].clone());
            let term = coeff.checked_mul(b_j).expect("bounded by MAX_POWER");
            total = total.checked_add(&term).expect("bounded by MAX_POWER");
        }
        let denom = Rational::from(Integer::from(
            i64::try_from(m + 1).expect("m + 1 fits an i64, bounded by MAX_POWER"),
        ));
        let next = total
            .checked_div(&denom)
            .expect("m + 1 is never zero")
            .checked_mul(&Rational::integer(-1))
            .expect("bounded by MAX_POWER");
        b.push(next);
    }
    b
}

/// Σ_{k=1}^{n} k^p, from Faulhaber's formula: 1/(p+1) · Σ_{j=0}^{p} C(p+1, j) B_j (n+1)^{p+1-j}.
/// Zero Bernoulli numbers (every odd one past B₁) are left out of the built expression.
fn faulhaber_at(p: u32, n: &Expr, table: &[Vec<Integer>], b: &[Rational]) -> Expr {
    let n_plus_1 = add(n.clone(), Expr::int(1));
    let p_plus_1 = p as usize + 1;
    let mut terms = Vec::with_capacity(p_plus_1);
    for (j, b_j) in b.iter().enumerate().take(p as usize + 1) {
        if b_j.is_zero() {
            continue;
        }
        let binom = Rational::from(table[p_plus_1][j].clone());
        let coeff = binom
            .checked_mul(b_j)
            .expect("bounded by MAX_POWER")
            .checked_div(&Rational::from(Integer::from(
                i64::try_from(p_plus_1).expect("p + 1 fits, bounded by MAX_POWER"),
            )))
            .expect("p + 1 is never zero");
        let exponent = p_plus_1 - j; // ranges p+1 (j=0) down to 1 (j=p): never 0
        let power = if exponent == 1 {
            n_plus_1.clone()
        } else {
            pow(n_plus_1.clone(), Expr::int(i64::try_from(exponent).expect("bounded by MAX_POWER")))
        };
        terms.push(if coeff == Rational::ONE { power } else { mul(Expr::Num(Number::Exact(coeff)), power) });
    }
    sum_all(terms)
}

/// Σ_{k=lo}^{hi} k^p = F(hi) - F(lo - 1), F from `faulhaber_at`.
fn power_sum(p: u32, lo: &Expr, hi: &Expr) -> Expr {
    let table = pascal(p as usize + 2);
    let b = bernoulli(p, &table);
    sub(faulhaber_at(p, hi, &table, &b), faulhaber_at(p, &sub(lo.clone(), Expr::int(1)), &table, &b))
}

// ---- the geometric sum --------------------------------------------------------

/// r^lo · (r^(hi−lo+1) − 1)/(r − 1): the geometric sum, undefined at r = 1 (that case is the
/// caller's).
fn geometric_formula(r: &Expr, lo: &Expr, hi: &Expr) -> Expr {
    let ratio_to_count = pow(r.clone(), count(lo, hi));
    div(mul(pow(r.clone(), lo.clone()), sub(ratio_to_count, Expr::int(1))), sub(r.clone(), Expr::int(1)))
}

/// Σ_{k=lo}^{hi} r^k, times `coef`: `hi - lo + 1` terms when r is literally 1; the formula
/// otherwise (symbolic r). No explicit guard is added for r ≠ 1 here: the formula's own
/// `/(r - 1)` already carries that restriction visibly (as `x/x`'s division does before it
/// cancels), and wrapping it in an explicit `Expr::Guarded` turned out to block Canon from
/// simplifying it at all once `closed_form` also wraps the whole thing in the empty-range
/// cut's `Piecewise` (round 28: found by `cargo test`, not reasoned out — a `Guarded` value
/// nested in an undecided `Piecewise` branch doesn't get simplified, even where the same
/// value alone, or reached through a decided cancellation like `x/x`, does). Filed as a
/// Canon limitation outside this file's boundary, not fixed here.
fn geometric_sum(coef: Expr, r: Expr, lo: &Expr, hi: &Expr) -> Expr {
    if let Expr::Num(n) = &r {
        return coefficient(coef, if n.is_int(1) { count(lo, hi) } else { geometric_formula(&r, lo, hi) });
    }
    coefficient(coef, geometric_formula(&r, lo, hi))
}

// ---- classifying one additive term of the body ---------------------------------

/// What one additive term of a sum's body is, once its index-free coefficient is pulled out.
enum TermShape {
    /// Free of the index: `coef` alone, `b - a + 1` times it.
    Constant,
    /// `coef * var^p`.
    Power(u32),
    /// `coef * r^var`.
    Geometric(Expr),
}

/// `expr` split on `+`, `-` and unary minus into its additive terms (the sign folded into
/// each with `Neg`), bounded by `MAX_TERMS` by the caller.
fn additive_terms(expr: &Expr) -> Vec<Expr> {
    if let Expr::Bin(BinOp::Add, l, r) = expr {
        let mut terms = additive_terms(l);
        terms.extend(additive_terms(r));
        return terms;
    }
    if let Expr::Bin(BinOp::Sub, l, r) = expr {
        let mut terms = additive_terms(l);
        terms.extend(additive_terms(r).into_iter().map(Expr::negate));
        return terms;
    }
    if let Expr::Neg(inner) = expr {
        return additive_terms(inner).into_iter().map(Expr::negate).collect();
    }
    vec![expr.clone()]
}

/// `expr`, if it's a literal exact whole number from 0 to `MAX_POWER`: an exponent Σ kᵖ's
/// formula is built for.
fn whole_exponent(expr: &Expr) -> Option<u32> {
    let Expr::Num(n) = expr else { return None };
    let value = n.exact_integer()?.to_i64()?;
    u32::try_from(value).ok().filter(|p| *p <= MAX_POWER)
}

/// One additive term, as an index-free coefficient and what the rest of it is: `None` for a
/// term this doesn't recognize (a function of the index, two factors that both use it, a
/// rational function of it, a non-whole or too-high power, the index as an exponent's base
/// and not its whole self).
fn split_term(term: &Expr, var: &Var) -> Option<(Expr, TermShape)> {
    if !depends(term, var) {
        return Some((term.clone(), TermShape::Constant));
    }
    if let Expr::Neg(inner) = term {
        let (coef, shape) = split_term(inner, var)?;
        return Some((Expr::negate(coef), shape));
    }
    if matches!(term, Expr::Var(_)) {
        return Some((Expr::int(1), TermShape::Power(1)));
    }
    if let Expr::Bin(BinOp::Mul, l, r) = term {
        let (l_has, r_has) = (depends(l, var), depends(r, var));
        if l_has && !r_has {
            return split_term(l, var).map(|(c, s)| (mul(c, r.as_ref().clone()), s));
        }
        if !l_has && r_has {
            return split_term(r, var).map(|(c, s)| (mul(l.as_ref().clone(), c), s));
        }
        return None;
    }
    if let Expr::Bin(BinOp::Div, l, r) = term {
        return if depends(r, var) {
            None
        } else {
            split_term(l, var).map(|(c, s)| (div(c, r.as_ref().clone()), s))
        };
    }
    if let Expr::Bin(BinOp::Pow, base, exponent) = term {
        if !depends(base, var) && is_var(exponent, var) {
            return Some((Expr::int(1), TermShape::Geometric(base.as_ref().clone())));
        }
        if is_var(base, var) && !depends(exponent, var) {
            return whole_exponent(exponent).map(|p| (Expr::int(1), TermShape::Power(p)));
        }
        return None;
    }
    None
}

/// Whether `e` is written as an exact whole number.
fn is_whole(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.exact_integer().is_some())
}

/// A bound taken down to a whole number, as counting takes it (this file's header).
fn whole(bound: &Expr) -> Expr {
    if is_whole(bound) { bound.clone() } else { Expr::call(Func::Floor, bound.clone()) }
}

/// `formula`, the closed form assuming `hi ≥ lo - 1` (every one here telescopes from that
/// identity), cut at an empty range: `0` where `hi < lo` (7a: "a sum of none is 0"), so a
/// sum emptier than that (`hi` further below `lo - 1`, where the telescoping identity is
/// the signed one, not 0) doesn't silently give the wrong answer (round 28's finding).
/// `simplify::decided_pieces` folds this away once `lo` and `hi` are both concrete (a
/// literal-bounded sum never reaches this file at all, 1 and 10 both already numbers).
/// `lo` and `hi` are the bounds as written; `formula` is in their floors.
fn empty_range_cut(lo: &Expr, hi: &Expr, formula: Expr) -> Expr {
    // ⌊hi⌋ < lo is hi < lo for a whole lo: the plainer condition, where it's the same one
    let hi = if is_whole(lo) { hi.clone() } else { whole(hi) };
    let empty = Condition::Compare { sides: vec![hi, whole(lo)], ops: vec![Rel::Less] };
    Expr::Piecewise { pieces: vec![(empty, Expr::int(0))], otherwise: Some(Box::new(formula)) }
}

/// The closed form of `sum(f, var, lo, hi)` (`Expr::Sum` with `kind: SumKind::Sum`), as a
/// linear combination of a body free of the index, Σ var^p and Σ r^var (this file's header),
/// cut to 0 on an empty range (`empty_range_cut`). Can't tell
/// for a body this doesn't recognize; never `None` (not finding one here
/// doesn't prove there isn't one, decision 4).
pub(crate) fn closed_form(f: &Expr, var: &Var, lo: &Expr, hi: &Expr) -> Verdict<Expr> {
    let nodes = size(f) + size(lo) + size(hi);
    if nodes > MAX_NODES {
        return Verdict::CantTell(Cause::SumTooLarge { nodes, most: MAX_NODES }.into());
    }
    let (first, last) = (&whole(lo), &whole(hi));
    if !depends(f, var) {
        return Verdict::exact(empty_range_cut(lo, hi, mul(f.clone(), count(first, last))));
    }
    let terms = additive_terms(f);
    if terms.len() > MAX_TERMS {
        return Verdict::CantTell(Cause::SumTooManyTerms { terms: terms.len(), most: MAX_TERMS }.into());
    }
    let mut pieces = Vec::with_capacity(terms.len());
    // the terms of no shape above: they may telescope together
    let mut others = Vec::new();
    for term in &terms {
        let Some((coef, shape)) = split_term(term, var) else {
            match rational::weighted_sum(term, var, first, last) {
                Some(found) => pieces.push(found),
                None => others.push(term.clone()),
            }
            continue;
        };
        pieces.push(match shape {
            TermShape::Constant => coefficient(coef, count(first, last)),
            TermShape::Power(p) => coefficient(coef, power_sum(p, first, last)),
            TermShape::Geometric(r) => geometric_sum(coef, r, first, last),
        });
    }
    if let Some(term) = others.first().cloned() {
        let Some(found) = rational::telescoping(&sum_all(others), var, first, last) else {
            let term = Box::new(term);
            return Verdict::CantTell(Cause::SumNoClosedForm { term, max_power: MAX_POWER }.into());
        };
        pieces.push(found);
    }
    Verdict::exact(empty_range_cut(lo, hi, sum_all(pieces)))
}

// ---- where it's applied: a sum whose bounds are symbolic -----------------------

/// Whether `expr` has a `Sum` or `Product` node anywhere in it: a quick refusal for the
/// common case of simplifying something with no sum in it at all, before walking the whole
/// tree to rebuild it.
fn has_sum(expr: &Expr) -> bool {
    matches!(expr, Expr::Sum { .. }) || children(expr).into_iter().any(has_sum)
}

/// `expr` with every `sum(f, var, lo, hi)` whose bounds are symbolic (either has a free
/// variable, so it can't be counted) replaced by its closed form, where `closed_form` finds
/// one; a sum with whole-number bounds, or one this can't find a closed form for, is left as
/// it is. `product(...)` is left alone everywhere (out of scope, SumKind::Product). Called
/// from `simplify.rs`, before canonicalizing, so the result is simplified like anything
/// else.
pub(crate) fn rewrite(expr: &Expr) -> Expr {
    if !has_sum(expr) {
        return expr.clone();
    }
    let rewritten = rewrite_sums(expr);
    // a formula is deeper than its sum: never past what every later step can walk
    if depth(&rewritten) > MAX_DEPTH { expr.clone() } else { rewritten }
}

/// `rewrite`, on a tree that may hold sums.
fn rewrite_sums(expr: &Expr) -> Expr {
    if let Expr::Sum { kind: SumKind::Sum, f, var, lo, hi } = expr {
        let f = rewrite_sums(f);
        let lo = rewrite_sums(lo);
        let hi = rewrite_sums(hi);
        if (!free_vars(&lo).is_empty() || !free_vars(&hi).is_empty())
            && let Verdict::Found(found) = closed_form(&f, var, &lo, &hi)
        {
            return found.value;
        }
        return Expr::Sum {
            kind: SumKind::Sum,
            f: Box::new(f),
            var: var.clone(),
            lo: Box::new(lo),
            hi: Box::new(hi),
        };
    }
    let parts: Vec<Expr> = children(expr).into_iter().map(rewrite_sums).collect();
    expr.with_children(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::calculus::substitute;
    use crate::cas::simplify::simplify;

    // No text parsing: `work_out::parse` is the top, and `cas/` may use only `exact` and
    // `lang` (tests/layers.rs), so these build `Expr` trees directly, as other `cas/` test
    // modules do (`cas/mpoly.rs`).

    fn k() -> Expr {
        Expr::var("k")
    }
    fn n() -> Expr {
        Expr::var("n")
    }
    fn var() -> Var {
        Var::literal("k")
    }

    /// `expr`, simplified down to one exact number (every case here reduces to one).
    fn exact_value(expr: &Expr) -> Rational {
        match simplify(expr).expr {
            Expr::Num(Number::Exact(q)) => q,
            other => panic!("expected an exact number, got {other}"),
        }
    }

    /// The closed form of `sum(body, k, lo, n)`, with `n` substituted by `hi`, as a number.
    fn closed_form_value(body: &Expr, lo: i64, hi: i64) -> Rational {
        let Verdict::Found(found) = closed_form(body, &var(), &Expr::int(lo), &n()) else {
            panic!("expected a closed form for {body}")
        };
        let at_hi = substitute(&found.value, "n", &Expr::int(hi)).expect("n is free, not bound");
        exact_value(&at_hi)
    }

    /// The same sum, by adding up each term: what the closed form must match.
    fn counted_value(body: &Expr, lo: i64, hi: i64) -> Rational {
        let mut total = Rational::ZERO;
        for i in lo..=hi {
            let term = substitute(body, "k", &Expr::int(i)).expect("k is free, not bound");
            total = total.checked_add(&exact_value(&term)).expect("small exact numbers");
        }
        total
    }

    #[test]
    fn sum_of_k_is_gauss() {
        for hi in 1..6 {
            assert_eq!(closed_form_value(&k(), 1, hi), counted_value(&k(), 1, hi));
        }
    }

    #[test]
    fn sum_of_k_squared() {
        let body = pow(k(), Expr::int(2));
        for hi in 1..6 {
            assert_eq!(closed_form_value(&body, 1, hi), counted_value(&body, 1, hi));
        }
    }

    #[test]
    fn sum_of_k_cubed() {
        let body = pow(k(), Expr::int(3));
        for hi in 1..6 {
            assert_eq!(closed_form_value(&body, 1, hi), counted_value(&body, 1, hi));
        }
    }

    #[test]
    fn geometric_sum_matches_counting() {
        let body = pow(Expr::int(2), k());
        for hi in 0..6 {
            assert_eq!(closed_form_value(&body, 0, hi), counted_value(&body, 0, hi));
        }
    }

    #[test]
    fn linear_combination_matches_counting() {
        let body = add(k(), mul(Expr::int(3), pow(k(), Expr::int(2))));
        for hi in 1..5 {
            assert_eq!(closed_form_value(&body, 1, hi), counted_value(&body, 1, hi));
        }
    }

    #[test]
    fn constant_body_matches_counting() {
        let body = Expr::int(5);
        for hi in 1..5 {
            assert_eq!(closed_form_value(&body, 1, hi), counted_value(&body, 1, hi));
        }
    }

    #[test]
    fn unrecognized_term_is_cant_tell_not_none() {
        let body = Expr::call(Func::Sin, k());
        let verdict = closed_form(&body, &var(), &Expr::int(1), &n());
        assert!(matches!(verdict, Verdict::CantTell(_)), "sin(k) should be CantTell, got {verdict:?}");
    }

    #[test]
    fn geometric_with_symbolic_ratio_divides_by_r_minus_one() {
        let body = pow(Expr::var("r"), k());
        let Verdict::Found(found) = closed_form(&body, &var(), &Expr::int(0), &n()) else {
            panic!("expected a closed form")
        };
        // wrapped in the empty-range cut (a `Piecewise`, round 28); the formula itself, in
        // `otherwise`, is a bare division by (r - 1) — no explicit guard (round 28: one
        // broke Canon's simplifying of a `Piecewise` branch entirely; the division already
        // carries r ≠ 1 visibly, same as `x/x`'s does before it cancels).
        let Expr::Piecewise { otherwise: Some(formula), .. } = &found.value else {
            panic!("expected the empty-range cut, got {}", found.value)
        };
        assert!(!matches!(**formula, Expr::Guarded(..)), "expected no explicit guard, got {formula}");
        assert!(formula.to_string().contains("/(r - 1)"), "expected a division by (r - 1), got {formula}");
    }

    #[test]
    fn rewrite_leaves_whole_number_bounds_alone() {
        let expr = Expr::Sum {
            kind: SumKind::Sum,
            f: Box::new(k()),
            var: var(),
            lo: Box::new(Expr::int(1)),
            hi: Box::new(Expr::int(10)),
        };
        assert_eq!(rewrite(&expr), expr, "whole-number bounds keep today's counted answer");
    }
}
