//! The log part of ∫ a/d, d square-free in a tower's top symbol t (Bronstein, *Symbolic
//! Integration I*, §5.6, the residue criterion; I3e, docs/design/cas/i3-risch.md), shared
//! by the primitive case (t a ln or atan, `primitive.rs`) and the hyperexponential one (t an
//! exp, `exponential.rs`, I3f), where d has no factor t.
//!
//! ```text
//! r(z) = res_t(d, a − z·Dd)      its roots α must be constants, else ∫ a/d isn't elementary
//! ∫ a/d = Σ α·ln gα + ∫ (what's left in K),    gα = gcd(d, a − α·Dd), monic in t
//! ```
//!
//! What's left in K: D(g)/g for g monic of degree n is n·η plus a proper fraction, where η
//! is Dt's coefficient of t (`Levels::rate`): 0 for a ln or atan, Du for t = e^u (D(tⁿ) =
//! n·Du·tⁿ). So Σ α·D(gα)/gα = a/d + (Σ α·deg gα)·η, and that sum, `LogPart::degrees`, is for
//! the caller to take off the part of the integrand in K.

use std::collections::BTreeSet;

use crate::cas::calculus::fresh_name;
use crate::cas::integrate::{add, mul, poly_expr, rational, sqrt_of};
use crate::cas::poly::Poly;
use crate::cas::risch::convert::{Undecided, bounded, to_expr};
use crate::cas::risch::extension::Extended;
use crate::cas::risch::levels::Levels;
use crate::cas::risch::rational::{TRIAL_LIMIT, ln_abs, log_to_atan};
use crate::cas::risch::surd::Surd;
use crate::cas::risch::tower::{Tower, point};
use crate::exact::{Field, Rational};
use crate::lang::expr::{BinOp, Expr, Func, Var};

/// The log part of ∫ a/d: its terms, Σ α·ln gα written out, and Σ α·deg gα (the module's
/// comment), whose product with η is the part of Σ α·D(gα)/gα that isn't a/d.
pub struct LogPart {
    pub terms: Vec<Expr>,
    pub degrees: Rational,
}

/// ∫ a/d for d square-free and deg a < deg d, by the residue criterion (Bronstein §5.6):
/// the roots α of r(z) = res_t(d, a − z·Dd) are the residues; `Ok(None)` when they aren't
/// all constants (r isn't a number of K times a polynomial in ℚ[z], `residues`): not
/// elementary. Otherwise the log part, Σ α·ln gcd(d, a − α·Dd) over the roots, one factor
/// of r over ℚ at a time: a rational root's gcd made monic in t, so that D of its part is
/// exactly what it stands for up to K (D(g)/g of a monic g is deg(g)·η plus a proper
/// fraction with residue 1 at each root of g, and those roots are where a/d has residue α),
/// which is checked when every root is rational; a quadratic's two roots by `quadratic`.
/// A factor of degree 3 or more is a `rootsum` over its roots (`root_sum`, I3h).
///
/// r is first worked out at points of the tower (`at_points`), where its resultants are
/// over ℚ: r there differing from point to point proves the residues aren't constants (not
/// elementary). When it's the same at every point, its roots are taken as the candidates,
/// and the gcds gα show whether they're all the residues: d is square-free and normal, so
/// gcd(d, Dd) = 1 (what normal means, Bronstein ch. 3; over an exp, d has no factor t), and
/// the residue of a/d at a root β of d is a(β)/Dd(β); gα's roots are the β with residue
/// α, so the gα of different α share no root, and when their degrees add up to deg d every
/// root of d has one of these constants as its residue. Then the residues are constants,
/// r over K is c·P with the same roots (r = Π (a − z·Dd)(β) = c·Π (α_β − z)), and the log
/// part is the one r over K would give, term for term. Otherwise (degrees short of deg d,
/// at an unlucky point, or a factor of degree 3 or more) r is worked out over K
/// (`residues_over_k`), as it always was before 2026-12-03: for a d of degree 12 over
/// ℚ(x, ln x), its 13 resultants over K took 29 s (release; `cas/i3-risch.md`, "slow proofs
/// of none").
pub fn log_part(
    levels: &Levels,
    k: usize,
    a: &Poly<Tower>,
    d: &Poly<Tower>,
) -> Result<Option<LogPart>, Undecided> {
    let dd = bounded(levels.derivative_poly(k, d))?;
    match at_points(a, d, &dd)? {
        AtPoints::Differ => return Ok(None),
        AtPoints::Same(r) => {
            if let Some(found) = logs_from(levels, k, [a, d, &dd], &r)? {
                return Ok(Some(found));
            }
        }
        AtPoints::Unknown => {}
    }
    let Some(r) = residues_over_k(a, d, &dd)? else { return Ok(None) };
    // with r over K the roots' gα always add up to d: `None` would be a bug (not reached),
    // so not a wrong answer either
    bounded(logs_from(levels, k, [a, d, &dd], &r)?.map(Some))
}

/// The log part from r's roots (`log_part`'s comment), or `Ok(None)` when the roots' gα
/// don't add up to d (r from points: candidates that weren't all the residues).
fn logs_from(
    levels: &Levels,
    k: usize,
    [a, d, dd]: [&Poly<Tower>; 3],
    r: &Poly,
) -> Result<Option<LogPart>, Undecided> {
    let gcd_at = |alpha: &Rational| -> Result<Poly<Tower>, Undecided> {
        let alpha_dd = bounded(dd.checked_scale(&Tower::Number(alpha.clone())))?;
        bounded(d.monic_gcd(&bounded(a.checked_sub(&alpha_dd))?))
    };
    let mut logs = Vec::new(); // (α, g) for the rational roots
    let mut terms = Vec::new();
    let mut degrees = Rational::ZERO;
    let mut covered = 0; // Σ deg gα: how many of d's roots have one of these residues
    for (factor, _) in bounded(r.factor_trying(TRIAL_LIMIT))?.factors {
        let roots = match factor.degree() {
            Some(1) => vec![root_of_linear(&factor)?],
            Some(2) => match rational_roots(&factor)? {
                Some(roots) => roots,
                None => {
                    let Pair { terms: pair, degrees: pair_degrees, n } =
                        quadratic(levels, k, [a, d, dd], &factor)?;
                    terms.extend(pair);
                    degrees = bounded(degrees.checked_add(&pair_degrees))?;
                    covered += 2 * n;
                    continue;
                }
            },
            _ => {
                let Pair { terms: sum, degrees: sum_degrees, n } = root_sum(levels, k, [a, d, dd], &factor)?;
                terms.extend(sum);
                degrees = bounded(degrees.checked_add(&sum_degrees))?;
                covered += factor.degree().map_or(0, |m| m * n);
                continue;
            }
        };
        for alpha in roots {
            let g = gcd_at(&alpha)?;
            let n = bounded(g.degree())?;
            covered += n;
            let n = Rational::integer(bounded(i128::try_from(n).ok())?);
            degrees = bounded(degrees.checked_add(&bounded(alpha.checked_mul(&n))?))?;
            logs.push((alpha, g));
        }
    }
    if Some(covered) != d.degree() {
        return Ok(None);
    }
    if terms.is_empty() {
        // the sum of α·Dg/g is a/d + degrees·η (see above): a check that the theory and the
        // code agree
        let mut sum = Tower::Number(Rational::ZERO);
        for (alpha, g) in &logs {
            let g = bounded(Tower::poly(k, g.clone()))?;
            let dg = bounded(levels.derivative(&g))?;
            let term = bounded(bounded(dg.checked_div(&g))?.checked_mul(&Tower::Number(alpha.clone())))?;
            sum = bounded(sum.checked_add(&term))?;
        }
        let rest = bounded(levels.rate(k).checked_mul(&Tower::Number(degrees.clone())))?;
        if sum != bounded(bounded(Tower::of(k, a.clone(), d.clone()))?.checked_add(&rest))? {
            return Err(Undecided::TooBig); // not reached: a bug, so not a wrong answer either
        }
    }
    for (alpha, g) in logs {
        let g = to_expr(levels, &bounded(Tower::poly(k, g))?);
        terms.push(mul(rational(alpha), ln_abs(g)));
    }
    Ok(Some(LogPart { terms, degrees }))
}

/// How many points `at_points` compares r at.
const POINTS: usize = 3;

/// What r(z) = res_t(d, a − z·Dd) is at the first `POINTS` points of the tower.
enum AtPoints {
    /// Two points where it isn't 0 and its monic forms differ: proved not c·P, P ∈ ℚ[z].
    Differ,
    /// The same monic polynomial wherever it isn't 0 (at one point at least).
    Same(Poly),
    /// 0, or not worked out (a pole), at every point.
    Unknown,
}

/// r at points (`residues_at`), for d monic. If r = c·P with c ∈ K and P ∈ ℚ[z], then at any
/// point p where c isn't 0, r there is c(p)·P: so two points where it isn't 0 and the monic
/// r there differ prove that r isn't c·P, a proof, not a guess.
fn at_points(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>) -> Result<AtPoints, Undecided> {
    let mut seen: Option<Poly> = None;
    for i in 0..POINTS {
        let Some(here) = residues_at(a, d, dd, i).filter(|r| !r.is_zero()) else { continue };
        let here = bounded(here.monic())?;
        match &seen {
            Some(before) if *before != here => return Ok(AtPoints::Differ),
            Some(_) => {}
            None => seen = Some(here),
        }
    }
    Ok(seen.map_or(AtPoints::Unknown, AtPoints::Same))
}

/// r(z) = res_t(d, a − z·Dd) up to a number of K, as a polynomial in ℚ[z] when it is one
/// (its roots then all constants), or `Ok(None)` when it isn't (a root isn't constant). d is
/// monic (Hermite's d is). At points first (`at_points`): a difference there is `Ok(None)`
/// at once; otherwise over K (`residues_over_k`).
pub fn residues(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>) -> Result<Option<Poly>, Undecided> {
    match at_points(a, d, dd)? {
        AtPoints::Differ => Ok(None),
        AtPoints::Same(_) | AtPoints::Unknown => residues_over_k(a, d, dd),
    }
}

/// `residues`, worked out over K, from r's values at z = 0, 1, …, n (n = deg d, and r's
/// degree is at most n: d is monic, so r = Π (a − z·Dd)(β) over d's roots β): r = c·P with
/// P ∈ ℚ[z] exactly when every value is a rational multiple of one that isn't 0, and P is
/// then those multiples interpolated. Each value is a resultant over K; with z a symbol over
/// K instead, the arithmetic is one level higher, and took 0.6 s of a 0.6 s integral (I3e2,
/// measured).
fn residues_over_k(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>) -> Result<Option<Poly>, Undecided> {
    let n = bounded(d.degree())?;
    let mut values = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let z = Rational::integer(bounded(i128::try_from(i).ok())?);
        let g = bounded(a.checked_sub(&bounded(dd.checked_scale(&Tower::Number(z.clone())))?))?;
        let value = if g.is_zero() { Tower::Number(Rational::ZERO) } else { bounded(d.resultant(&g))? };
        values.push((z, value));
    }
    // r isn't 0 (d and a are coprime, so a − z·Dd and d are for all but n values of z), so
    // with degree at most n it isn't 0 at all n + 1 points
    let pivot = bounded(values.iter().map(|(_, v)| v.clone()).find(|v| !v.is_zero()))?;
    let mut points = Vec::with_capacity(values.len());
    for (z, value) in values {
        match bounded(value.checked_div(&pivot))? {
            Tower::Number(ratio) => points.push((z, ratio)),
            Tower::Fraction(_) => return Ok(None),
        }
    }
    Ok(Some(bounded(Poly::interpolate(&points))?))
}

/// r(z) = res_t(d, a − z·Dd) at the i-th point of the tower (`tower::point`: the symbols
/// below t given rational values), for d monic: a, d and Dd taken there first, so that
/// each value r(0), …, r(n) is a resultant over ℚ, then interpolated. That is r's value
/// there: with d monic, res(d, g) = Π g(β) over d's roots, the determinant of
/// multiplication by g modulo d, a polynomial in the coefficients of d and g (whatever g's
/// degree), so taking values commutes with it. `None` at a pole of a coefficient, where d's
/// lead isn't 1, or past a bound: no answer at this point.
pub fn residues_at(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>, i: usize) -> Option<Poly> {
    let below = [a, d, dd].into_iter().flat_map(Poly::coeffs).map(Tower::level).max().unwrap_or(0);
    let p = point(i, below)?;
    let at = |q: &Poly<Tower>| -> Option<Poly> {
        Poly::new(q.coeffs().iter().map(|c| c.value_at(&p)).collect::<Option<_>>()?)
    };
    let (a, d, dd) = (at(a)?, at(d)?, at(dd)?);
    if d.lead()? != Rational::ONE {
        return None;
    }
    let n = d.degree()?;
    let mut values = Vec::with_capacity(n + 1);
    for j in 0..=n {
        let z = Rational::integer(i128::try_from(j).ok()?);
        let g = a.checked_sub(&dd.checked_scale(&z)?)?;
        let value = if g.is_zero() { Rational::ZERO } else { d.resultant(&g)? };
        values.push((z, value));
    }
    Poly::interpolate(&values)
}

/// Whether every root of r (from `residues`) is rational: the residues of a ℚ-combination of
/// logarithmic derivatives Dz/z are whole multiples summed with rational weights (a root of
/// z has the order of z there), so a residue like ±i/2 (1/(1 + x²): an atan's) is in no
/// such combination, though it's a constant (I3g).
pub fn all_rational(r: &Poly) -> Result<bool, Undecided> {
    let factors = bounded(r.factor_trying(TRIAL_LIMIT))?.factors;
    Ok(factors.iter().all(|(factor, _)| factor.degree() == Some(1)))
}

/// The root −c/b of b·z + c.
fn root_of_linear(p: &Poly) -> Result<Rational, Undecided> {
    let [c, b] = p.coeffs() else { unreachable!("degree 1") };
    bounded((-c).checked_div(b))
}

/// A quadratic a·z² + b·z + c's roots u ± √w, u = −b/2a, w = (b² − 4ac)/4a², as (u, w).
fn roots_of_quadratic(p: &Poly) -> Result<(Rational, Rational), Undecided> {
    let [c, b, a] = p.coeffs() else { unreachable!("degree 2") };
    let two_a = bounded(a.times(2))?;
    let u = bounded((-b).checked_div(&two_a))?;
    let discriminant =
        bounded(bounded(b.checked_mul(b))?.checked_sub(&bounded(bounded(a.times(4))?.checked_mul(c))?))?;
    Ok((u, bounded(discriminant.checked_div(&bounded(two_a.checked_mul(&two_a))?))?))
}

/// A quadratic's two roots when they're rational (`factor_trying` may leave such a
/// quadratic whole), else `None`.
fn rational_roots(p: &Poly) -> Result<Option<Vec<Rational>>, Undecided> {
    let (u, w) = roots_of_quadratic(p)?;
    let Some(v) = w.sqrt_exact() else { return Ok(None) };
    Ok(Some(vec![bounded(u.checked_add(&v))?, bounded(u.checked_sub(&v))?]))
}

/// `quadratic`'s answer: the two roots' terms, Σ α·deg G over them, and n = deg G (each
/// root's G has it).
struct Pair {
    terms: Vec<Expr>,
    degrees: Rational,
    n: usize,
}

/// Σ α·ln G(α) over the two roots α = u ± √w of p (irreducible over ℚ), where G(α) =
/// gcd(d, a − α·Dd), worked out over K(√w) (`Surd<Tower>`) and monic, so G = A + √w·B with
/// A, B ∈ K[t], A monic and deg B < deg A; the other root's G is the conjugate A − √w·B.
/// Real roots (w > 0): (u ± √w)·ln|A ± √w·B|. Complex ones (w = −v², α = u ± iv,
/// G = A ± i·vB): Rioboo's conversion, u·ln(A² + v²B²) + v·LogToAtan(A, vB), as I3c does
/// over ℚ(x) (Bronstein §2.8; the identity is algebraic, so it holds for any derivation).
fn quadratic(levels: &Levels, k: usize, [a, d, dd]: [&Poly<Tower>; 3], p: &Poly) -> Result<Pair, Undecided> {
    let (u, w) = roots_of_quadratic(p)?;
    let one = Tower::Number(Rational::ONE);
    let alpha = bounded(Surd::over_tower(Tower::Number(u.clone()), one, &w))?;
    let lift =
        |q: &Poly<Tower>| bounded(Poly::new(q.coeffs().iter().map(|c| alpha.lift(c.clone())).collect()));
    let a_minus = bounded(lift(a)?.checked_sub(&bounded(lift(dd)?.checked_scale(&alpha))?))?;
    let g = bounded(lift(d)?.monic_gcd(&a_minus))?;
    // Σ α·deg G over the two roots: (u + √w)·n + (u − √w)·n
    let n = bounded(g.degree())?;
    let degrees =
        bounded(bounded(u.times(2))?.checked_mul(&Rational::integer(bounded(i128::try_from(n).ok())?)))?;
    let big_a = bounded(Poly::new(g.coeffs().iter().map(|s| s.a.clone()).collect()))?;
    let big_b = bounded(Poly::new(g.coeffs().iter().map(|s| s.b.clone()).collect()))?;
    let show = |q: &Poly<Tower>| Tower::poly(k, q.clone()).map(|t| to_expr(levels, &t));
    let (show_a, show_b) = (bounded(show(&big_a))?, bounded(show(&big_b))?);
    if w.signum() > 0 {
        let mut terms = Vec::new();
        for sign in [Rational::ONE, -Rational::ONE] {
            let root = mul(rational(sign), sqrt_of(w.clone()));
            let alpha = add(rational(u.clone()), root.clone());
            terms.push(mul(alpha, ln_abs(add(show_a.clone(), mul(root, show_b.clone())))));
        }
        return Ok(Pair { terms, degrees, n });
    }
    let v_squared = -w;
    // A² + v²B², monic (A is, and deg B < deg A)
    let norm = bounded(bounded(big_a.checked_mul(&big_a))?.checked_add(&bounded(
        bounded(big_b.checked_mul(&big_b))?.checked_scale(&Tower::Number(v_squared.clone())),
    )?))?;
    let mut terms = Vec::new();
    if !u.is_zero() {
        terms.push(mul(rational(u), ln_abs(bounded(show(&norm))?)));
    }
    let atan = match v_squared.sqrt_exact() {
        Some(v) => {
            let vb = bounded(big_b.checked_scale(&Tower::Number(v.clone())))?;
            mul(rational(v), bounded(log_to_atan(big_a, vb, &show))?)
        }
        None => {
            // v = √(v²) irrational: A and vB over K(√(v²))
            let zero = Tower::Number(Rational::ZERO);
            let unit = bounded(Surd::over_tower(zero, Tower::Number(Rational::ONE), &v_squared))?;
            let a_s = bounded(Poly::new(big_a.coeffs().iter().map(|c| unit.lift(c.clone())).collect()))?;
            let b_s = bounded(
                big_b
                    .coeffs()
                    .iter()
                    .map(|c| unit.lift(c.clone()).checked_mul(&unit))
                    .collect::<Option<Vec<_>>>(),
            )?;
            let show_surd = |q: &Poly<Surd<Tower>>| -> Option<Expr> {
                let real = show(&Poly::new(q.coeffs().iter().map(|s| s.a.clone()).collect())?)?;
                let root = show(&Poly::new(q.coeffs().iter().map(|s| s.b.clone()).collect())?)?;
                Some(add(real, mul(sqrt_of(v_squared.clone()), root)))
            };
            mul(sqrt_of(v_squared.clone()), bounded(log_to_atan(a_s, bounded(Poly::new(b_s))?, &show_surd))?)
        }
    };
    terms.push(atan);
    Ok(Pair { terms, degrees, n })
}

/// Σ c·ln G(c) over the roots c of p (irreducible over ℚ, degree 3 or more) as a `rootsum`
/// (decision 6, I3h): G(c) = gcd(d, a − c·Dd) worked out over K(c) (`Extended`), monic, its
/// coefficients polynomials in c over K, reduced modulo p. Σ c·deg G is (the sum of p's
/// roots)·n, and G has the same degree n at every root (they're conjugate). An n of 0
/// (none of p's roots is a residue: only candidates from points) gives no term.
fn root_sum(levels: &Levels, k: usize, [a, d, dd]: [&Poly<Tower>; 3], p: &Poly) -> Result<Pair, Undecided> {
    let p = bounded(p.monic())?;
    let m = bounded(p.degree())?;
    let c = bounded(Extended::root_of(&p))?;
    let lift = |q: &Poly<Tower>| bounded(Poly::new(q.coeffs().iter().map(|e| c.lift(e.clone())).collect()));
    let a_minus = bounded(lift(a)?.checked_sub(&bounded(lift(dd)?.checked_scale(&c))?))?;
    let g = bounded(lift(d)?.monic_gcd(&a_minus))?;
    let n = bounded(g.degree())?;
    if n == 0 {
        return Ok(Pair { terms: Vec::new(), degrees: Rational::ZERO, n });
    }
    // the roots add up to −(p's second coefficient)
    let degrees =
        bounded((-&p.coeffs()[m - 1]).checked_mul(&Rational::integer(bounded(i128::try_from(n).ok())?)))?;
    // G = Σ_j c^j·G_j, each G_j a polynomial in t over K
    let z = if levels.x() == "z" {
        bounded(fresh_name(&BTreeSet::from([levels.x().to_string()])).ok())?
    } else {
        Var::literal("z")
    };
    let mut inside: Option<Expr> = None;
    for j in 0..m {
        let part = bounded(Poly::new(
            g.coeffs()
                .iter()
                .map(|e| e.v.coeffs().get(j).cloned().unwrap_or(Tower::Number(Rational::ZERO)))
                .collect(),
        ))?;
        if part.is_zero() {
            continue;
        }
        let shown = to_expr(levels, &bounded(Tower::poly(k, part))?);
        let power = Expr::bin(BinOp::Pow, Expr::Var(z.clone()), Expr::int(bounded(i64::try_from(j).ok())?));
        let term = if j == 0 { shown } else { mul(power, shown) };
        inside = Some(match inside {
            None => term,
            Some(sum) => add(sum, term),
        });
    }
    let body = mul(Expr::Var(z.clone()), Expr::call(Func::Ln, bounded(inside)?));
    let poly = bounded(poly_expr(&p, z.as_str()))?;
    let term = Expr::RootSum { poly: Box::new(poly), var: z, body: Box::new(body) };
    Ok(Pair { terms: vec![term], degrees, n })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::risch::hermite::{Split, split};
    use crate::cas::risch::levels::Monomial;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    fn mul(a: &Tower, b: &Tower) -> Tower {
        a.checked_mul(b).unwrap()
    }

    fn add(a: &Tower, b: &Tower) -> Tower {
        a.checked_add(b).unwrap()
    }

    /// The tower ℚ(x, ln x, eˣ): x, ln x and t = eˣ.
    fn tower() -> (Levels, Tower, Tower, Tower) {
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let l = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let t = levels.push(Monomial::Exp(x.clone())).unwrap();
        (levels, x, Tower::symbol(l), Tower::symbol(t))
    }

    /// D(g)/g, a log derivative: its residues are constants.
    fn log_derivative(levels: &Levels, g: &Tower) -> Tower {
        levels.derivative(g).unwrap().checked_div(g).unwrap()
    }

    /// What r at points says about f's simple part, and whether the log part from there is
    /// the one from r over K (as it was always worked out before 2026-12-03), term for term.
    fn points_and_over_k(levels: &Levels, f: &Tower) -> (bool, Option<(Vec<Expr>, Rational)>) {
        let k = f.level();
        let Split { a, d, .. } = split(levels, k, f).unwrap();
        let dd = levels.derivative_poly(k, &d).unwrap();
        let differ = matches!(at_points(&a, &d, &dd).unwrap(), AtPoints::Differ);
        let found = log_part(levels, k, &a, &d).unwrap().map(|l| (l.terms, l.degrees));
        let over_k = match residues_over_k(&a, &d, &dd).unwrap() {
            Some(r) => logs_from(levels, k, [&a, &d, &dd], &r).unwrap(),
            None => None,
        };
        assert_eq!(found, over_k.map(|l| (l.terms, l.degrees)), "points and over K differ");
        (differ, found)
    }

    #[test]
    fn residues_that_are_not_constants_differ_at_points() {
        let (levels, x, l, t) = tower();
        // x·ln x/(t² + x·t + 1) and 1/(t + x): residues that depend on x, proved at points
        let d = add(&add(&mul(&t, &t), &mul(&x, &t)), &q(1));
        for f in [mul(&x, &l).checked_div(&d).unwrap(), q(1).checked_div(&add(&t, &x)).unwrap()] {
            assert_eq!(points_and_over_k(&levels, &f), (true, None));
        }
    }

    #[test]
    fn constant_residues_give_the_log_part_over_k_would() {
        let (levels, x, l, t) = tower();
        let xl = mul(&x, &l);
        // one rational residue (ln of t² + x·ln x·t + 1), two (2·ln g + 3·ln h), and a
        // quadratic's (atan(t + x·ln x), residues ±i/2)
        let g = add(&add(&mul(&t, &t), &mul(&xl, &t)), &q(1));
        let h = add(&t, &x);
        let two_logs =
            add(&mul(&q(2), &log_derivative(&levels, &g)), &mul(&q(3), &log_derivative(&levels, &h)));
        let u = add(&t, &xl);
        let atan = levels.derivative(&u).unwrap().checked_div(&add(&q(1), &mul(&u, &u))).unwrap();
        for f in [log_derivative(&levels, &g), two_logs, atan] {
            let (differ, found) = points_and_over_k(&levels, &f);
            assert!(!differ && found.is_some(), "{}", to_expr(&levels, &f));
        }
    }
}
