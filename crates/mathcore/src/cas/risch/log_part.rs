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

use crate::cas::integrate::{add, mul, rational, sqrt_of};
use crate::cas::poly::Poly;
use crate::cas::risch::convert::{Undecided, bounded, to_expr};
use crate::cas::risch::levels::Levels;
use crate::cas::risch::rational::{TRIAL_LIMIT, ln_abs, log_to_atan};
use crate::cas::risch::surd::Surd;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::Expr;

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
/// `Err(Residues)` for a factor of degree 3 or more.
pub fn log_part(
    levels: &Levels,
    k: usize,
    a: &Poly<Tower>,
    d: &Poly<Tower>,
) -> Result<Option<LogPart>, Undecided> {
    let dd = bounded(levels.derivative_poly(k, d))?;
    let Some(r) = residues(a, d, &dd)? else { return Ok(None) };
    let gcd_at = |alpha: &Rational| -> Result<Poly<Tower>, Undecided> {
        let alpha_dd = bounded(dd.checked_scale(&Tower::Number(alpha.clone())))?;
        bounded(d.monic_gcd(&bounded(a.checked_sub(&alpha_dd))?))
    };
    let mut logs = Vec::new(); // (α, g) for the rational roots
    let mut terms = Vec::new();
    let mut degrees = Rational::ZERO;
    for (factor, _) in bounded(r.factor_trying(TRIAL_LIMIT))?.factors {
        let roots = match factor.degree() {
            Some(1) => vec![root_of_linear(&factor)?],
            Some(2) => match rational_roots(&factor)? {
                Some(roots) => roots,
                None => {
                    let (pair, pair_degrees) = quadratic(levels, k, [a, d, &dd], &factor)?;
                    terms.extend(pair);
                    degrees = bounded(degrees.checked_add(&pair_degrees))?;
                    continue;
                }
            },
            _ => return Err(Undecided::Residues),
        };
        for alpha in roots {
            let g = gcd_at(&alpha)?;
            let n = Rational::integer(bounded(g.degree().and_then(|n| i128::try_from(n).ok()))?);
            degrees = bounded(degrees.checked_add(&bounded(alpha.checked_mul(&n))?))?;
            logs.push((alpha, g));
        }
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

/// r(z) = res_t(d, a − z·Dd) up to a number of K, as a polynomial in ℚ[z] when it is one
/// (its roots then all constants), or `Ok(None)` when it isn't (a root isn't constant).
/// From its values at z = 0, 1, …, n (n = deg d, and r's degree is at most n: d is monic,
/// so r = Π (a − z·Dd)(β) over d's roots β): r = c·P with P ∈ ℚ[z] exactly when every
/// value is a rational multiple of one that isn't 0, and P is then those multiples
/// interpolated. Each value is a resultant over K; with z a symbol over K instead, the
/// arithmetic is one level higher, and took 0.6 s of a 0.6 s integral (I3e2, measured).
pub fn residues(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>) -> Result<Option<Poly>, Undecided> {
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

/// Σ α·ln G(α) over the two roots α = u ± √w of p (irreducible over ℚ), where G(α) =
/// gcd(d, a − α·Dd), worked out over K(√w) (`Surd<Tower>`) and monic, so G = A + √w·B with
/// A, B ∈ K[t], A monic and deg B < deg A; the other root's G is the conjugate A − √w·B.
/// Real roots (w > 0): (u ± √w)·ln|A ± √w·B|. Complex ones (w = −v², α = u ± iv,
/// G = A ± i·vB): Rioboo's conversion, u·ln(A² + v²B²) + v·LogToAtan(A, vB), as I3c does
/// over ℚ(x) (Bronstein §2.8; the identity is algebraic, so it holds for any derivation).
fn quadratic(
    levels: &Levels,
    k: usize,
    [a, d, dd]: [&Poly<Tower>; 3],
    p: &Poly,
) -> Result<(Vec<Expr>, Rational), Undecided> {
    let (u, w) = roots_of_quadratic(p)?;
    let one = Tower::Number(Rational::ONE);
    let alpha = bounded(Surd::over_tower(Tower::Number(u.clone()), one, &w))?;
    let lift =
        |q: &Poly<Tower>| bounded(Poly::new(q.coeffs().iter().map(|c| alpha.lift(c.clone())).collect()));
    let a_minus = bounded(lift(a)?.checked_sub(&bounded(lift(dd)?.checked_scale(&alpha))?))?;
    let g = bounded(lift(d)?.monic_gcd(&a_minus))?;
    // Σ α·deg G over the two roots: (u + √w)·n + (u − √w)·n
    let n = Rational::integer(bounded(g.degree().and_then(|n| i128::try_from(n).ok()))?);
    let degrees = bounded(bounded(u.times(2))?.checked_mul(&n))?;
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
        return Ok((terms, degrees));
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
    Ok((terms, degrees))
}
