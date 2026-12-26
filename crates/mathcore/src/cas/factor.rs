//! Factoring over the rationals (docs/design/cas/c2-polynomials.md, C2c). `factor` is worked out while
//! parsing, like `expand`:
//!
//! ```text
//! factor(2*x^3 - 2*x)        2*x*(x - 1)*(x + 1)
//! factor(4*x^2 - 4*x + 1)    (2*x - 1)^2
//! factor(x^2 - y^2)          (x - y)*(x + y)
//! factor(x^2 - 2)            x^2 - 2                  (√2 isn't rational: C2 decision 1)
//! ```
//!
//! How, for a sum (each step on what the one before left):
//!
//! 1. **Over one denominator**: terms with denominators (1/x, 1/(x + 1)) are multiplied by
//!    their lowest common one, which becomes the denominator; numerator and denominator
//!    are factored separately.
//! 2. **The common factor**, in any number of atoms: the coefficients' content and the
//!    lowest power of each atom (`6*x^2*y + 4*x*y` is 2·x·y·(3x + 2)). The sign goes out
//!    front, so every factor starts with a positive term (decision 9).
//! 3. What's left, if it's a polynomial in **one atom** (a variable, or `sin(x)`: decision
//!    8): `Poly::factor`, its square-free parts, then each part's rational roots.
//! 4. In **two atoms, homogeneous** (every term the same total degree, x² − y²): y set to
//!    1, factored in x, and y put back into each factor.
//!
//! Anything else stays as it is: the answer always equals the input. A product is factored
//! factor by factor (`(x^2 - 1)/(x + 1)` factors x² − 1 and x + 1). Nothing cancels
//! (`(x - 1)*(x + 1)/(x + 1)`): that's `simplify`'s job, which keeps the hole as a guard.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::canon::{Canon, TermView, expand};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, Func, MAX_DEPTH, depth, free_vars};
use crate::lang::number::Number;

/// `expr` factored over the rationals (see the module's notes). A `MathError` when a
/// coefficient is approximate (factoring needs exact numbers) or the result is too big to
/// write out; anything that can't be factored stays as it is, never an error.
pub fn factor(expr: &Expr) -> Result<Expr> {
    let canon =
        Canon::of(expr).ok_or_else(|| MathError::new("factor: a number in it can't be worked out"))?;
    let too_long =
        || MathError::new(format!("factoring gives too much to write out (deeper than {MAX_DEPTH})"));
    let result = factored(&canon)?.to_expr().ok_or_else(too_long)?;
    // what Canon cancelled stays a hole: factor(x^3/x - x) is x*(x - 1) {x ≠ 0} (C2c′)
    let result = crate::cas::simplify::keeping_domain(expr, result);
    if depth(&result) > MAX_DEPTH {
        return Err(too_long());
    }
    Ok(result)
}

/// The different irreducible factors of `c` (each an atom alone or a primitive sum, no
/// numbers): where c is 0 is where one of them is. A number is itself (0 stays 0). `None`
/// when `c` can't be factored (an approximate coefficient). What `simplify` compares
/// nonzero pieces by (C2c′).
pub(crate) fn factors_of(c: &Canon) -> Option<Vec<Canon>> {
    let found = factored(c).ok()?;
    let mut factors: Vec<Canon> = Vec::new();
    for (f, _) in found.factors {
        if !factors.contains(&f) {
            factors.push(f);
        }
    }
    if factors.is_empty() {
        factors.push(c.clone());
    }
    Some(factors)
}

/// `c` as a number times irreducible factors with their powers (what `factor` finds): for
/// `rational.rs`, which needs each factor's multiplicity. `None` when `c` can't be factored.
pub(crate) fn irreducible_powers(c: &Canon) -> Option<(Rational, Vec<(Canon, i64)>)> {
    let found = factored(c).ok()?;
    Some((found.c, found.factors))
}

/// A product being built: c times each factor to its power. Every factor is an atom alone
/// or a sum with whole coprime coefficients whose first term is positive, so the same factor
/// found twice is the same canonical form.
#[derive(Debug, Clone)]
struct Factored {
    c: Rational,
    factors: Vec<(Canon, i64)>,
}

impl Factored {
    /// `f` itself, unfactored.
    fn alone(f: Canon) -> Factored {
        Factored { c: Rational::ONE, factors: vec![(f, 1)] }
    }

    /// self · other^k (`None` if the number overflows).
    fn times(&self, other: &Factored, k: i64) -> Option<Factored> {
        let power = other.c.pow(i32::try_from(k).ok()?)?;
        let mut factors = self.factors.clone();
        for (f, j) in &other.factors {
            factors.push((f.clone(), j.checked_mul(k)?));
        }
        Some(Factored { c: self.c.checked_mul(&power)?, factors })
    }

    /// As an expression: one product, unless a factor is both above and below the bar.
    /// Then the two are printed apart, since one product would cancel it and lose the
    /// points where it is 0 (`(x - 1)*(x + 1)/(x + 1)^2`).
    fn to_expr(&self) -> Option<Expr> {
        let (mut ups, mut downs) = (BTreeMap::<Canon, i64>::new(), BTreeMap::<Canon, i64>::new());
        for (f, k) in &self.factors {
            let side = if *k > 0 { &mut ups } else { &mut downs };
            let total = side.entry(f.clone()).or_insert(0);
            *total = total.checked_add(k.checked_abs()?)?;
        }
        downs.retain(|_, k| *k != 0);
        let whole = |n: &Integer| Some(Number::Exact(Rational::from(n.clone())));
        if !ups.keys().any(|f| downs.contains_key(f)) {
            let mut all: Vec<(Canon, i64)> = ups.into_iter().collect();
            all.extend(downs.into_iter().map(|(f, k)| (f, -k)));
            return Canon::product(Number::Exact(self.c.clone()), &all)?.to_expr();
        }
        let top = Canon::product(whole(self.c.numer())?, &ups.into_iter().collect::<Vec<_>>())?;
        let bottom = Canon::product(whole(self.c.denom())?, &downs.into_iter().collect::<Vec<_>>())?;
        let e = Expr::bin(BinOp::Div, top.to_expr()?, bottom.to_expr()?);
        (depth(&e) <= MAX_DEPTH).then_some(e)
    }
}

fn exact(n: &Number) -> Result<Rational> {
    match n {
        Number::Exact(q) => Ok(q.clone()),
        Number::Approx(_) => Err(MathError::new("factor needs exact numbers")),
    }
}

fn is_sum(c: &Canon) -> bool {
    c.term_views().len() > 1
}

/// A canonical form factored: a sum as a whole (`factored_sum`), a product factor by factor.
/// Recurses only into sums used as factors, so at most as deep as the expression.
fn factored(canon: &Canon) -> Result<Factored> {
    let mut views = canon.term_views();
    if views.len() > 1 {
        return factored_sum(canon, &views);
    }
    let (c, factors) = views.pop().expect("a canonical form has a term");
    let mut result = Factored { c: exact(&c)?, factors: Vec::new() };
    for (f, k) in factors {
        let inner = if is_sum(&f) { factored(&f)? } else { Factored::alone(f.clone()) };
        result = match result.times(&inner, k) {
            Some(r) => r,
            None => {
                result.factors.push((f, k)); // its factors' number overflows: unfactored
                result
            }
        };
    }
    Ok(result)
}

/// A sum factored: over one denominator (step 1), then its numerator (`polynomial`) and
/// each factor of the denominator.
fn factored_sum(s: &Canon, views: &[TermView]) -> Result<Factored> {
    for (c, _) in views {
        exact(c)?;
    }
    let denominators: Vec<(Canon, i64)> =
        lowest_powers(views).into_iter().filter(|&(_, k)| k < 0).map(|(f, k)| (f, -k)).collect();
    // too big to multiply out: stays as it is
    let Some(numerator) = cleared(views, &denominators) else { return Ok(Factored::alone(s.clone())) };
    let mut result = polynomial(&numerator);
    for (f, k) in denominators {
        let inner = if is_sum(&f) { factored(&f)? } else { Factored::alone(f) };
        match result.times(&inner, -k) {
            Some(r) => result = r,
            None => return Ok(Factored::alone(s.clone())),
        }
    }
    Ok(result)
}

/// `c` as one fraction: its numerator and denominator, both multiplied out on top (`x + 1/x`
/// is (x² + 1, x)). The denominator is the lowest common one of the terms. `None` when that
/// is too big to multiply out. What `apart` reads a fraction with (C2e).
pub(crate) fn over_one_denominator(c: &Canon) -> Option<(Canon, Canon)> {
    let views = c.term_views();
    let denominators: Vec<(Canon, i64)> =
        lowest_powers(&views).into_iter().filter(|&(_, k)| k < 0).map(|(f, k)| (f, -k)).collect();
    let numerator = cleared(&views, &denominators)?;
    let denominator = Canon::product(Number::int(1), &denominators)?.expanded_on_top().ok()?;
    Some((numerator, denominator))
}

/// The sum of the terms times the common denominator, multiplied out on top. Term by term,
/// so that a denominator meets its own factor and cancels in the product
/// (1/(x + 1) · (x + 1)(x − 1) is x − 1), before anything is multiplied out (which would
/// spread x + 1 into terms that can't meet it). `None` when that's too big.
pub(crate) fn cleared(views: &[TermView], denominators: &[(Canon, i64)]) -> Option<Canon> {
    let mut parts = Vec::new();
    for (c, factors) in views {
        let mut all = factors.clone();
        all.extend(denominators.iter().cloned());
        parts.push(Canon::product(c.clone(), &all)?.expanded_on_top().ok()?);
    }
    Canon::sum(&parts)
}

/// `n` without the factors all its terms share that are 0 nowhere (`Canon::is_never_zero`):
/// 0 exactly where `n` is, and `x²·e^(-x)` is a polynomial in x. Then without a power bᵘ
/// that every term has behind different constants, `(e - x)·e^(-x)` written as
/// `e^(1-x) - x·e^(-x)`. `None` when that's too big.
pub(crate) fn without_never_zero(n: Canon) -> Option<Canon> {
    let views = n.term_views();
    let shared: Vec<(Canon, i64)> =
        lowest_powers(&views).into_iter().filter(|(f, _)| f.is_never_zero()).map(|(f, k)| (f, -k)).collect();
    let n = if shared.iter().all(|&(_, k)| k == 0) { n } else { cleared(&views, &shared)? };
    without_shared_power(n)
}

/// `n` divided by bᵘ when the exponent of the known positive base b in every term is u plus a
/// number's worth of constant (no variables), u the same in all.
fn without_shared_power(n: Canon) -> Option<Canon> {
    let views = n.term_views();
    if views.len() < 2 {
        return Some(n);
    }
    // each term's (base, the part of its exponent with variables)
    let mut common: Option<(Expr, Canon)> = None;
    for (_, factors) in &views {
        let powers: Vec<(Expr, Canon)> = factors
            .iter()
            .filter(|(f, k)| *k == 1 && f.is_never_zero())
            .filter_map(|(f, _)| split(f))
            .collect();
        let Some(found) = powers.into_iter().find(|p| common.as_ref().is_none_or(|c| c == p)) else {
            return Some(n);
        };
        common = Some(found);
    }
    let Some((base, varying)) = common else { return Some(n) };
    let inverse = Expr::bin(BinOp::Pow, base, Expr::negate(varying.to_expr()?));
    cleared(&views, &[(Canon::of(&inverse)?, 1)])
}

/// A power bᵘ⁺ᶜ (or eᵘ⁺ᶜ) as b and u, its exponent's terms that have variables.
fn split(power: &Canon) -> Option<(Expr, Canon)> {
    let (base, exponent) = match power.to_expr()? {
        Expr::Bin(BinOp::Pow, base, exponent) => (*base, *exponent),
        Expr::Call(Func::Exp, exponent) => (Expr::Const(Constant::E), *exponent),
        _other => return None,
    };
    if !free_vars(&base).is_empty() {
        return None;
    }
    let mut varying = Vec::new();
    for (c, factors) in Canon::of(&expand(&exponent).ok()?)?.term_views() {
        let part = Canon::product(c, &factors)?;
        if !free_vars(&part.to_expr()?).is_empty() {
            varying.push(part);
        }
    }
    if varying.is_empty() { None } else { Some((base, Canon::sum(&varying)?)) }
}

/// Each factor that appears in any term, with its lowest power over all terms (0 where a
/// term doesn't have it).
pub(crate) fn lowest_powers(views: &[TermView]) -> BTreeMap<Canon, i64> {
    let mut lows = BTreeMap::new();
    for (_, factors) in views {
        for (f, _) in factors {
            lows.entry(f.clone()).or_insert(i64::MAX); // lowered below: every f is in a term
        }
    }
    for (_, factors) in views {
        let powers: BTreeMap<&Canon, i64> = factors.iter().map(|(f, k)| (f, *k)).collect();
        for (f, low) in lows.iter_mut() {
            *low = (*low).min(powers.get(f).copied().unwrap_or(0));
        }
    }
    lows
}

/// A sum with no denominators left, factored: the common factor (step 2), then what's left
/// in one atom (step 3) or two, homogeneous (step 4). Never fails: what can't be done (an
/// approximate coefficient from an overflow, a number too big) stays as it is.
fn polynomial(n: &Canon) -> Factored {
    let views = n.term_views();
    let Some(coefficients) = views
        .iter()
        .map(|(c, _)| match c {
            Number::Exact(q) => Some(q.clone()),
            Number::Approx(_) => None,
        })
        .collect::<Option<Vec<Rational>>>()
    else {
        return Factored::alone(n.clone());
    };
    if views.len() == 1 {
        return Factored { c: coefficients[0].clone(), factors: views[0].1.clone() };
    }
    common_factor(&views, &coefficients).unwrap_or_else(|| Factored::alone(n.clone()))
}

/// Steps 2–4 (see `polynomial`); `None` if a number overflows.
fn common_factor(views: &[TermView], coefficients: &[Rational]) -> Option<Factored> {
    // the first term printed positive (decision 9): the content takes the sign
    let size = Rational::content(coefficients).unwrap_or(Rational::ONE);
    let content = if coefficients[0].signum() < 0 { -size } else { size };
    let lows = lowest_powers(views);
    let mut rest = Vec::new();
    for ((_, factors), c) in views.iter().zip(coefficients) {
        let mut powers: BTreeMap<Canon, i64> = factors.iter().cloned().collect();
        for (f, &low) in &lows {
            let k = powers.entry(f.clone()).or_insert(0);
            *k = k.checked_sub(low)?;
        }
        let powers: Vec<(Canon, i64)> = powers.into_iter().filter(|&(_, k)| k != 0).collect();
        rest.push(Canon::product(Number::Exact(c.checked_div(&content)?), &powers)?);
    }
    let rest = Canon::sum(&rest)?;
    let (c, parts) = factor_rest(&rest);
    let mut factors: Vec<(Canon, i64)> = lows.into_iter().filter(|&(_, k)| k != 0).collect();
    factors.extend(parts);
    Some(Factored { c: content.checked_mul(&c)?, factors })
}

/// A sum with nothing in common factored, steps 3 and 4: a number and the factors.
fn factor_rest(rest: &Canon) -> (Rational, Vec<(Canon, i64)>) {
    let views = rest.term_views();
    let atoms: BTreeSet<&Canon> = views.iter().flat_map(|(_, fs)| fs.iter().map(|(f, _)| f)).collect();
    // a number kept as written (2^1000) is no variable to read a polynomial in
    let readable = atoms.iter().all(|a| a.is_polynomial_atom());
    let mut atoms = atoms.into_iter();
    let factored = match (readable, atoms.next(), atoms.next(), atoms.next()) {
        (true, Some(x), None, _) => one_atom(rest, x),
        (true, Some(x), Some(y), None) => homogeneous(&views, x, y),
        _ => None,
    };
    factored.unwrap_or_else(|| (Rational::ONE, vec![(rest.clone(), 1)]))
}

/// Step 3: a polynomial in the one atom `x`, factored by `Poly::factor`.
fn one_atom(rest: &Canon, x: &Canon) -> Option<(Rational, Vec<(Canon, i64)>)> {
    let found = Poly::of(rest, x)?.factor()?;
    let mut factors = Vec::new();
    for (f, k) in found.factors {
        factors.push((f.to_canon(x)?, i64::from(k)));
    }
    Some((found.content, factors))
}

/// Step 4: every term cₖ·xⁱ·yʲ with the same i + j = d. Then it is y^d · p(x/y) with p the
/// polynomial in one variable with those coefficients; each factor f of p, of degree e,
/// becomes y^e · f(x/y).
fn homogeneous(views: &[TermView], x: &Canon, y: &Canon) -> Option<(Rational, Vec<(Canon, i64)>)> {
    let mut d = None;
    let mut coefficients = BTreeMap::new();
    for (c, factors) in views {
        let Number::Exact(c) = c else { return None };
        let (mut i, mut j) = (0i64, 0i64);
        for (f, k) in factors {
            if *k < 0 {
                return None;
            }
            if f == x { i = *k } else { j = *k }
        }
        let total = i.checked_add(j)?;
        if *d.get_or_insert(total) != total {
            return None;
        }
        coefficients.insert(usize::try_from(i).ok()?, c.clone());
    }
    let d = usize::try_from(d?).ok().filter(|&d| (1..=MAX_POLY_DEGREE).contains(&d))?;
    let mut dense = vec![Rational::ZERO; d + 1];
    for (i, c) in coefficients {
        dense[i] = c; // i ≤ d: i + j = d with j ≥ 0
    }
    let p = Poly::new(dense)?;
    let found = p.factor()?;
    let mut factors = Vec::new();
    for (f, k) in found.factors {
        let e = f.degree().expect("a factor has degree at least 1");
        let mut terms = Vec::new();
        for (i, c) in f.coeffs().iter().enumerate() {
            if !c.is_zero() {
                let powers = [(x.clone(), i64::try_from(i).ok()?), (y.clone(), i64::try_from(e - i).ok()?)];
                terms.push(Canon::product(Number::Exact(c.clone()), &powers)?);
            }
        }
        factors.push((Canon::sum(&terms)?, i64::from(k)));
    }
    // p's degree is below d when y divides every term (not after step 2, but cheap to keep)
    let missing = d - p.degree().expect("p isn't 0: a term has a coefficient");
    if missing > 0 {
        factors.push((y.clone(), i64::try_from(missing).ok()?));
    }
    Some((found.content, factors))
}

// ---- polynomials in one variable ---------------------------------------------

/// A factoring over the rationals: p = content · f₁^k₁ · f₂^k₂ ⋯, each fᵢ primitive (whole
/// coprime coefficients, positive lead) of degree at least 1, no two the same. A factor of
/// degree 2 or more has no rational root; quadratic factors are split off too (x⁴ + 4 is
/// (x² + 2x + 2)(x² − 2x + 2), C4), so one of degree 4 or more has no factor of degree
/// ≤ 2, but may still split into cubics and up (finding those is Hensel's, not built).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyFactors {
    pub content: Rational,
    pub factors: Vec<(Poly, u32)>,
}

/// How much work the search for rational roots may do, all candidates together: one unit
/// per candidate looked at, plus deg + 1 for each one tested by evaluating, for
/// coefficients the size of an i128; bigger ones count as many units as i128s they take
/// (`Poly::size` and `Poly::work`, I3a). Past it, the rest stays unfactored.
const MAX_ROOT_WORK: usize = 100_000;
/// Divisors are found by trial division up to this.
const TRIAL_LIMIT: i64 = 1_000_000;

impl Poly {
    /// This factored over the rationals (see `PolyFactors`): square-free parts, then each
    /// part's rational roots. A root p/q of a polynomial with whole coefficients has p
    /// dividing the constant term and q the lead (the rational root theorem), so there are
    /// finitely many to try; each one found divides out (q·x − p). Bounded: divisors only
    /// up to `TRIAL_LIMIT` for a number past its square, and `MAX_ROOT_WORK`. What can't be
    /// worked out stays unfactored; `None` only when the content overflows.
    #[must_use]
    pub fn factor(&self) -> Option<PolyFactors> {
        self.factor_trying(TRIAL_LIMIT.unsigned_abs())
    }

    /// `factor` with divisors found by trial division up to `trial` only (and fewer past 128
    /// bits): the Risch algorithm's, where a root not found still ends up in a `rootsum`,
    /// right, only less plainly written (I3c2: its resultants' coefficients reach 10¹⁸, and
    /// 10⁶ divisions each took 0.3 s).
    pub(crate) fn factor_trying(&self, trial: u64) -> Option<PolyFactors> {
        let (content, p) = self.primitive()?;
        if p.degree().is_none_or(|d| d == 0) {
            return Some(PolyFactors { content, factors: Vec::new() });
        }
        let mut work = MAX_ROOT_WORK;
        // the square-free parts can overflow where the roots don't (a gcd with p′ multiplies
        // big coefficients): then the roots are looked for in p itself
        let parts = match p.square_free() {
            Some(square_free) => square_free.parts,
            None => vec![p],
        };
        let mut factors = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if part.degree() == Some(0) {
                continue; // no root has this multiplicity
            }
            let k = u32::try_from(i + 1).expect("at most MAX_POLY_DEGREE parts");
            let (linear, rest) = split_off_roots(part, &mut work, trial);
            for (f, j) in linear {
                factors.push((f, k.checked_mul(j).expect("multiplicities are at most MAX_POLY_DEGREE")));
            }
            // a square-free part: each quadratic factor divides it once
            let (quadratics, rest) = split_off_quadratics(&rest, &mut work, trial);
            factors.extend(quadratics.into_iter().map(|q| (q, k)));
            if rest.degree().is_some_and(|d| d > 0) {
                factors.push((rest, k));
            }
        }
        Some(PolyFactors { content, factors })
    }
}

/// The linear factors (q·x − p) of `part` (primitive) for its rational roots p/q, each with
/// how many times it divides, and what's left.
fn split_off_roots(part: &Poly, work: &mut usize, trial: u64) -> (Vec<(Poly, u32)>, Poly) {
    let mut rest = part.clone();
    let mut found = Vec::new();
    let low = |p: &Poly| p.degree().is_none_or(|d| d <= 1);
    if low(&rest) {
        return (found, rest);
    }
    let whole = |c: &Rational| c.numer().clone(); // primitive: every coefficient is whole
    let zeros = rest.coeffs().iter().take_while(|c| c.is_zero()).count();
    if zeros > 0 {
        // a root 0: never after factor's common factor, but `Poly::factor` is public
        rest = Poly::new(rest.coeffs()[zeros..].to_vec()).expect("lower degree");
        let x = Poly::new(vec![Rational::ZERO, Rational::ONE]).expect("degree 1");
        found.push((x, u32::try_from(zeros).expect("at most MAX_POLY_DEGREE")));
        if low(&rest) {
            return (found, rest);
        }
    }
    let tops = divisors(whole(&rest.coeffs()[0]), trial);
    let bottoms = divisors(whole(&rest.lead().expect("degree at least 1")), trial);
    let mut ends = Ends::of(&rest);
    'search: for q in &bottoms {
        for top in &tops {
            for p in [top.clone(), -top] {
                if low(&rest) || *work == 0 {
                    break 'search;
                }
                *work = work.saturating_sub(rest.size()); // the checks below work on numbers that size
                if p.gcd(q) != Integer::ONE || !ends.allow(&p, q) {
                    continue;
                }
                let cost = rest.work();
                if *work < cost {
                    break 'search;
                }
                *work -= cost;
                if !is_root(&rest, &p, q) {
                    continue;
                }
                // divides out as many times as it goes (once, in a square-free part)
                let linear =
                    Poly::new(vec![Rational::from(-p), Rational::from(q.clone())]).expect("degree 1");
                let mut times = 0;
                while rest.degree().is_some_and(|d| d >= 1)
                    && let Some((quotient, remainder)) = rest.div_rem(&linear)
                    && remainder.is_zero()
                {
                    rest = quotient;
                    times += 1;
                }
                if times > 0 {
                    ends = Ends::of(&rest);
                    found.push((linear, times));
                }
            }
        }
    }
    (found, rest)
}

/// The quadratic factors of `rest` (primitive, no rational root, degree 4 or more), each
/// primitive with a positive lead, and what's left; Kronecker's method (C4: so any
/// polynomial whose factors have degree ≤ 2 solves exactly). A factor q = ax² + bx + c
/// with whole coefficients (Gauss's lemma) has q(0) | p(0), q(1) | p(1), q(−1) | p(−1),
/// and those three values give q back: c = q(0), b = (q(1) − q(−1))/2,
/// a = (q(1) + q(−1))/2 − c. So each choice of divisors (with signs) is one candidate, kept
/// if it divides. None of the three values is 0 (no rational root). Bounded by `work`,
/// shared with the root search: one unit per candidate, plus deg + 1 per division tried.
fn split_off_quadratics(rest: &Poly, work: &mut usize, trial: u64) -> (Vec<Poly>, Poly) {
    let mut rest = rest.clone();
    let mut found = Vec::new();
    'search: while rest.degree().is_some_and(|d| d >= 4) {
        let whole = |v: Option<Rational>| v.and_then(|q| q.to_integer());
        let (Some(at_0), Some(at_1), Some(at_minus_1)) = (
            whole(rest.eval(&Rational::ZERO)),
            whole(rest.eval(&Rational::ONE)),
            whole(rest.eval(&-Rational::ONE)),
        ) else {
            break;
        };
        let lead = rest.lead().expect("degree at least 4").numer().clone();
        let signed = |n: Integer| -> Vec<Integer> {
            divisors(n, trial).into_iter().flat_map(|d| [d.clone(), -d]).collect()
        };
        let (zeros, ones, minus_ones) = (divisors(at_0, trial), signed(at_1), signed(at_minus_1));
        for c in &zeros {
            for u in &ones {
                for v in &minus_ones {
                    if *work == 0 {
                        break 'search;
                    }
                    *work = work.saturating_sub(rest.size());
                    let Some(q) = quadratic_through(c, u, v).filter(|q| {
                        q.lead().is_some_and(|a| lead.checked_rem(a.numer()).is_some_and(|r| r.is_zero()))
                    }) else {
                        continue;
                    };
                    let cost = rest.work();
                    if *work < cost {
                        break 'search;
                    }
                    *work -= cost;
                    if let Some((quotient, remainder)) = rest.div_rem(&q)
                        && remainder.is_zero()
                    {
                        rest = quotient;
                        found.push(q);
                        continue 'search; // the values change with rest
                    }
                }
            }
        }
        break; // no quadratic factor
    }
    (found, rest)
}

/// Whether p/q (q > 0) is a root of `f`, whose coefficients are whole: whether
/// Σ cᵢ·pⁱ·qⁿ⁻ⁱ = qⁿ·f(p/q) is 0, by Horner's rule on whole numbers (I3a: evaluating
/// over fractions reduced every step by a gcd, the slow part for big coefficients). A sum
/// past the bound isn't 0 for sure, so it counts as no root, as an overflow did.
fn is_root(f: &Poly, p: &Integer, q: &Integer) -> bool {
    let whole = |c: &Rational| c.to_integer().expect("rational roots are tried on whole coefficients");
    let mut coefficients = f.coeffs().iter().rev();
    let Some(lead) = coefficients.next() else { return true };
    let (mut sum, mut q_power) = (whole(lead), Integer::ONE);
    for c in coefficients {
        let step = q_power.checked_mul(q).and_then(|qk| {
            let next = sum.checked_mul(p)?.checked_add(&whole(c).checked_mul(&qk)?)?;
            Some((next, qk))
        });
        let Some((next, qk)) = step else { return false };
        (sum, q_power) = (next, qk);
    }
    sum.is_zero()
}

/// The primitive quadratic (positive lead) with q(0) = c, q(1) = u, q(−1) = v, when its
/// coefficients are whole and it has degree 2.
fn quadratic_through(c: &Integer, u: &Integer, v: &Integer) -> Option<Poly> {
    let (sum, difference) = (u.checked_add(v)?, u.checked_sub(v)?);
    if !sum.is_even() || !difference.is_even() {
        return None;
    }
    let half = |n: Integer| n.checked_div_rem(&Integer::from(2i64)).map(|(q, _)| q);
    let a = half(sum)?.checked_sub(c)?;
    let b = half(difference)?;
    if a.is_zero() {
        return None;
    }
    let q = Poly::new(vec![Rational::from(c.clone()), Rational::from(b), Rational::from(a)])?;
    let (_, q) = q.primitive()?;
    Some(q)
}

/// The values at 1 and −1 of a polynomial with whole coefficients (`None` on overflow), a
/// quick test before evaluating: if p/q is a root, p(x) = (q·x − p)·t(x) with t whole
/// (Gauss's lemma), so q − p divides p(1) and q + p divides p(−1).
struct Ends {
    at_one: Option<Integer>,
    at_minus_one: Option<Integer>,
}

impl Ends {
    fn of(p: &Poly) -> Ends {
        let (mut at_one, mut at_minus_one) = (Some(Integer::ZERO), Some(Integer::ZERO));
        for (k, c) in p.coeffs().iter().enumerate() {
            let c = c.numer();
            at_one = at_one.and_then(|v| v.checked_add(c));
            at_minus_one =
                at_minus_one.and_then(|v| if k % 2 == 0 { v.checked_add(c) } else { v.checked_sub(c) });
        }
        Ends { at_one, at_minus_one }
    }

    /// Whether p/q may be a root.
    fn allow(&self, p: &Integer, q: &Integer) -> bool {
        let divides = |d: Option<Integer>, v: &Option<Integer>| match (d, v) {
            (Some(d), Some(v)) if !d.is_zero() => v.checked_rem(&d).is_none_or(|r| r.is_zero()),
            _ => true, // 0 (the root ±1 itself) or an overflow: no test
        };
        divides(q.checked_sub(p), &self.at_one) && divides(q.checked_add(p), &self.at_minus_one)
    }
}

/// The positive divisors of n ≠ 0, smallest first: all of them for |n| up to
/// `TRIAL_LIMIT`², and only those up to `TRIAL_LIMIT` past it (fewer past 128 bits, whose
/// divisions take longer: `Integer::trial_limit`).
pub(crate) fn divisors(n: Integer, trial: u64) -> Vec<Integer> {
    let n = n.abs();
    let limit = n.trial_limit(trial);
    // the divisors are small, so they're plain numbers (I3a: an Integer per step was most
    // of the time); n's size only matters below 2^127, where d² ≤ n can stop the search
    let below = n.to_i128().map(|v| v.unsigned_abs());
    let complete = below.is_some_and(|v| v <= u128::from(limit) * u128::from(limit));
    let (mut small, mut large) = (Vec::new(), Vec::new());
    let mut d = 1u64;
    while d <= limit && below.is_none_or(|v| u128::from(d) * u128::from(d) <= v) {
        if n.magnitude_rem(d) == 0 {
            let divisor = Integer::from(d as i64); // d ≤ TRIAL_LIMIT fits
            if complete && below != Some(u128::from(d) * u128::from(d)) {
                large.push(n.checked_div_rem(&divisor).expect("d is at least 1").0);
            }
            small.push(divisor);
        }
        d += 1;
    }
    small.extend(large.into_iter().rev());
    small
}
