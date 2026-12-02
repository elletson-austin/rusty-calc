//! ∫ f for f in a tower of ln and atan over ℚ(x) (I3e, docs/design/cas/i3-risch.md, "I3e
//! decided"; Bronstein, *Symbolic Integration I*, chapter 5): f in K(t), t = ln u or atan u
//! the top symbol, Dt in K, and K itself such a tower or ℚ(x) (I3e1 had K = ℚ(x) only; I3e2
//! any height). A decision procedure: the antiderivative, or a proof that it isn't
//! elementary.
//!
//! ```text
//! f = p + a/d                        p ∈ K[t], deg a < deg d
//! ∫ a/d = Σ bᵢ/dᵢ + ∫ a*/d*          Hermite reduction (§5.3): d* square-free
//! ∫ a*/d* = Σ α·ln gcd(d*, a* − α·Dd*)   the residue criterion (§5.6): α over the roots of
//!                                    r(z) = res_t(d*, a* − z·Dd*), which must be constants
//! ∫ p, from the top coefficient      polynomial reduction (§5.8): pₘ = Db + c·Dt for b ∈ K
//!                                    and a constant c (limited integration, the parametric
//!                                    problem in K: `parametric.rs`), down to p₀ ∈ K,
//!                                    integrated in K by this same procedure, one level down
//! ```
//!
//! Why "none" is a proof: Liouville's theorem says an elementary ∫ f is v₀ + Σ cᵢ ln vᵢ
//! with constants cᵢ. Its logs' residues at the roots of d* are cᵢ, the roots of r: so if
//! a root of r isn't a constant, there is none (Rothstein–Trager, Bronstein Theorem 5.6.1).
//! And the part of v₀ in K[t] has its top coefficient's derivative tied to pₘ: D(b·tᵐ⁺¹)
//! and new logs can't make c·Dt + Db with c not constant, or with a log part of K's own
//! (Theorem 5.8.1): so if limited integration has no solution, there is none. Last, p₀ ∈ K
//! has an elementary integral exactly when it has one over K (t is a log over K, so
//! Liouville's theorem over K covers it): "none" one level down is "none" here.
//!
//! The residues are rational, or the two roots of a quadratic (written with √w, or as real
//! logs and atans by Rioboo's conversion when complex, as I3c does over ℚ(x)); roots of
//! degree 3 or more are undecided (`Undecided::Residues`): a `rootsum` of a log of a
//! polynomial in t isn't one `rootsum` can evaluate yet.

use crate::cas::integrate::{add, integrate_poly, mul, poly_expr, rational, sqrt_of};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::convert::{Undecided, bounded, to_expr};
use crate::cas::risch::hermite::{Split, split};
use crate::cas::risch::levels::{Levels, Monomial};
use crate::cas::risch::parametric::limited_integration;
use crate::cas::risch::rational::{TRIAL_LIMIT, integrate_rational, ln_abs, log_to_atan};
use crate::cas::risch::surd::Surd;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::Expr;

/// ∫ f, for f a number of a tower: `Ok(Some(F))` with F′ = f; `Ok(None)` when ∫ f isn't
/// elementary (proved); `Err` when undecided: an exp in the way (I3f's), past a bound, or a
/// log part whose residues have degree 3 or more. Picks the case by f's own level, so a
/// level above it that f doesn't reach doesn't matter.
pub fn integrate_tower(levels: &Levels, f: &Tower) -> Result<Option<Expr>, Undecided> {
    let k = f.level();
    if k <= 1 {
        return integrate_in_x(levels, f).map(Some);
    }
    match levels.monomial(k) {
        Monomial::Log { .. } | Monomial::Atan(_) => integrate_primitive(levels, f, k),
        Monomial::Exp(_) => Err(Undecided::Exp),
        Monomial::X => unreachable!("x is level 1, and only there"),
    }
}

/// ∫ f for f at level k, whose symbol t is primitive (ln or atan): the module's comment.
fn integrate_primitive(levels: &Levels, f: &Tower, k: usize) -> Result<Option<Expr>, Undecided> {
    let Split { fractions, a, d, p } = split(levels, k, f)?;
    let mut terms: Vec<Expr> = fractions.iter().map(|g| to_expr(levels, g)).collect();
    if !a.is_zero() {
        let Some(logs) = log_part(levels, k, &a, &d)? else { return Ok(None) };
        terms.extend(logs);
    }
    let Some((q, rest)) = polynomial_part(levels, k, p)? else { return Ok(None) };
    terms.push(to_expr(levels, &bounded(Tower::poly(k, q))?));
    let Some(rest) = integrate_tower(levels, &rest)? else { return Ok(None) };
    terms.push(rest);
    Ok(terms.into_iter().reduce(add))
}

/// ∫ a/d for d square-free and deg a < deg d, by the residue criterion (Bronstein §5.6):
/// the roots α of r(z) = res_t(d, a − z·Dd) are the residues; `Ok(None)` when they aren't
/// all constants (r isn't a number of K times a polynomial in ℚ[z], `residues`): not
/// elementary. Otherwise the log part, Σ α·ln gcd(d, a − α·Dd) over the roots, one factor
/// of r over ℚ at a time: a rational root's gcd made monic in t, so that D of its part is
/// exactly what it stands for (D(g)/g of a monic g is proper, with residue 1 at each root
/// of g, and those roots are where a/d has residue α), which is checked when every root
/// is rational; a quadratic's two roots by `quadratic`. `Err(Residues)` for a factor of
/// degree 3 or more.
fn log_part(
    levels: &Levels,
    k: usize,
    a: &Poly<Tower>,
    d: &Poly<Tower>,
) -> Result<Option<Vec<Expr>>, Undecided> {
    let dd = bounded(levels.derivative_poly(k, d))?;
    let Some(r) = residues(a, d, &dd)? else { return Ok(None) };
    let gcd_at = |alpha: &Rational| -> Result<Poly<Tower>, Undecided> {
        let alpha_dd = bounded(dd.checked_scale(&Tower::Number(alpha.clone())))?;
        bounded(d.monic_gcd(&bounded(a.checked_sub(&alpha_dd))?))
    };
    let mut logs = Vec::new(); // (α, g) for the rational roots
    let mut terms = Vec::new();
    for (factor, _) in bounded(r.factor_trying(TRIAL_LIMIT))?.factors {
        let roots = match factor.degree() {
            Some(1) => vec![root_of_linear(&factor)?],
            Some(2) => match rational_roots(&factor)? {
                Some(roots) => roots,
                None => {
                    terms.extend(quadratic(levels, k, [a, d, &dd], &factor)?);
                    continue;
                }
            },
            _ => return Err(Undecided::Residues),
        };
        for alpha in roots {
            let g = gcd_at(&alpha)?;
            logs.push((alpha, g));
        }
    }
    if terms.is_empty() {
        // the sum of α·Dg/g is a/d (see above): a check that the theory and the code agree
        let mut sum = Tower::Number(Rational::ZERO);
        for (alpha, g) in &logs {
            let g = bounded(Tower::poly(k, g.clone()))?;
            let dg = bounded(levels.derivative(&g))?;
            let term = bounded(bounded(dg.checked_div(&g))?.checked_mul(&Tower::Number(alpha.clone())))?;
            sum = bounded(sum.checked_add(&term))?;
        }
        if sum != bounded(Tower::of(k, a.clone(), d.clone()))? {
            return Err(Undecided::TooBig); // not reached: a bug, so not a wrong answer either
        }
    }
    for (alpha, g) in logs {
        let g = to_expr(levels, &bounded(Tower::poly(k, g))?);
        terms.push(mul(rational(alpha), ln_abs(g)));
    }
    Ok(Some(terms))
}

/// r(z) = res_t(d, a − z·Dd) up to a number of K, as a polynomial in ℚ[z] when it is one
/// (its roots then all constants), or `Ok(None)` when it isn't (a root isn't constant).
/// From its values at z = 0, 1, …, n (n = deg d, and r's degree is at most n: d is monic,
/// so r = Π (a − z·Dd)(β) over d's roots β): r = c·P with P ∈ ℚ[z] exactly when every
/// value is a rational multiple of one that isn't 0, and P is then those multiples
/// interpolated. Each value is a resultant over K; with z a symbol over K instead, the
/// arithmetic is one level higher, and took 0.6 s of a 0.6 s integral (I3e2, measured).
fn residues(a: &Poly<Tower>, d: &Poly<Tower>, dd: &Poly<Tower>) -> Result<Option<Poly>, Undecided> {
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
) -> Result<Vec<Expr>, Undecided> {
    let (u, w) = roots_of_quadratic(p)?;
    let one = Tower::Number(Rational::ONE);
    let alpha = bounded(Surd::over_tower(Tower::Number(u.clone()), one, &w))?;
    let lift =
        |q: &Poly<Tower>| bounded(Poly::new(q.coeffs().iter().map(|c| alpha.lift(c.clone())).collect()));
    let a_minus = bounded(lift(a)?.checked_sub(&bounded(lift(dd)?.checked_scale(&alpha))?))?;
    let g = bounded(lift(d)?.monic_gcd(&a_minus))?;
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
        return Ok(terms);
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
    Ok(terms)
}

/// ∫ p for p ∈ K[t], from its top coefficient down (Bronstein §5.8,
/// IntegratePrimitivePolynomial): for the lead pₘ, b ∈ K and a constant c with
/// pₘ = Db + c·Dt (`limited_integration` in K, level k − 1); then q₀ = c·tᵐ⁺¹/(m + 1) + b·tᵐ
/// has D(q₀) = pₘ·tᵐ + (lower powers), so p − D(q₀) has degree below m. `Ok(None)` when
/// some lead has no such b and c: not elementary. Otherwise (q, p₀): ∫ p = q + ∫ p₀, p₀ ∈ K.
fn polynomial_part(
    levels: &Levels,
    k: usize,
    mut p: Poly<Tower>,
) -> Result<Option<(Poly<Tower>, Tower)>, Undecided> {
    let w = bounded(levels.dt(k))?;
    let zero = Tower::Number(Rational::ZERO);
    let mut q = Poly::zero();
    // each round lowers p's degree
    for _ in 0..=MAX_POLY_DEGREE {
        let m = match p.degree() {
            None => return Ok(Some((q, zero))),
            Some(0) => return Ok(Some((q, bounded(p.lead())?))),
            Some(m) => m,
        };
        let Some((b, c)) = limited_integration(levels, k - 1, &bounded(p.lead())?, &w)? else {
            return Ok(None);
        };
        let mut coeffs = vec![zero.clone(); m + 2];
        coeffs[m] = b;
        let m_plus_one = Rational::integer(bounded(i128::try_from(m + 1).ok())?);
        coeffs[m + 1] = Tower::Number(bounded(c.checked_div(&m_plus_one))?);
        let q0 = bounded(Poly::new(coeffs))?;
        p = bounded(p.checked_sub(&bounded(levels.derivative_poly(k, &q0))?))?;
        q = bounded(q.checked_add(&q0))?;
        if p.degree().is_some_and(|d| d >= m) {
            return Err(Undecided::TooBig); // not reached: D(q₀) cancels pₘ·tᵐ
        }
    }
    unreachable!("each round lowers the degree")
}

/// ∫ f dx for f ∈ ℚ(x): a polynomial term by term, a rational function by I3c.
fn integrate_in_x(levels: &Levels, f: &Tower) -> Result<Expr, Undecided> {
    let (num, den) = f.parts(1);
    if f.is_zero() {
        return Ok(rational(Rational::ZERO));
    }
    if den.degree() == Some(0) {
        let p = bounded(Tower::poly(1, num).and_then(|t| t.as_rational_poly()))?;
        return bounded(poly_expr(&bounded(integrate_poly(&p))?, levels.x()));
    }
    bounded(integrate_rational(&to_expr(levels, f), levels.x()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    /// The tower ℚ(x, ln x), and x and t = ln x in it.
    fn with_ln() -> (Levels, Tower, Tower) {
        let mut levels = Levels::new("x");
        let t = levels.push(Monomial::Log { arg: Tower::symbol(1), abs: false }).unwrap();
        (levels, Tower::symbol(1), Tower::symbol(t))
    }

    fn integrate(levels: &Levels, f: &Tower) -> Result<Option<String>, Undecided> {
        integrate_tower(levels, f).map(|found| found.map(|e| crate::cas::simplify::simplify(&e).to_string()))
    }

    fn mul(a: &Tower, b: &Tower) -> Tower {
        a.checked_mul(b).unwrap()
    }

    fn div(a: &Tower, b: &Tower) -> Tower {
        a.checked_div(b).unwrap()
    }

    #[test]
    fn no_elementary_antiderivative() {
        let (levels, x, t) = with_ln();
        // 1/ln x: the residue at ln x = 0 is x, not a constant (the logarithmic integral)
        assert_eq!(integrate(&levels, &div(&q(1), &t)), Ok(None));
        // x/ln x: residue x²
        assert_eq!(integrate(&levels, &div(&x, &t)), Ok(None));
        // ln(x)/(x + 1): 1/(x + 1) isn't Db + c/x (the dilogarithm)
        assert_eq!(integrate(&levels, &div(&t, &x.checked_add(&q(1)).unwrap())), Ok(None));
    }

    #[test]
    fn antiderivatives_found() {
        let (levels, x, t) = with_ln();
        // 1/(x ln x) = D ln|ln x|
        assert_eq!(integrate(&levels, &div(&q(1), &mul(&x, &t))), Ok(Some("ln(abs(ln(x)))".to_string())));
        // ln x and ln(x)²: polynomial reduction
        assert_eq!(integrate(&levels, &t), Ok(Some("x*ln(x) - x".to_string())));
        let found = integrate(&levels, &mul(&t, &t)).unwrap().unwrap();
        assert!(found.contains("x*ln(x)^2"), "{found}");
        // ln(x)/(ln(x) + 1)²: D(x/(ln x + 1)), Hermite's
        let t1 = t.checked_add(&q(1)).unwrap();
        assert_eq!(integrate(&levels, &div(&t, &mul(&t1, &t1))), Ok(Some("x/(ln(x) + 1)".to_string())));
    }

    /// The tower ℚ(x, ln x, ln ln x): x, ln x and ln ln x.
    fn with_ln_ln() -> (Levels, Tower, Tower, Tower) {
        let (mut levels, x, t) = with_ln();
        let s = levels.push(Monomial::Log { arg: t.clone(), abs: false }).unwrap();
        (levels, x, t, Tower::symbol(s))
    }

    #[test]
    fn towers_of_two_logs() {
        let (levels, x, t, s) = with_ln_ln();
        // D(x·ln ln x) = ln ln x + 1/ln x: found, though ∫ 1/ln x alone has none
        let f = s.checked_add(&div(&q(1), &t)).unwrap();
        assert_eq!(integrate(&levels, &f), Ok(Some("x*ln(ln(x))".to_string())));
        // ln ln x alone: its lead 1 = Db + c·(1/(x ln x)) needs b = x, then ∫ −1/ln x: none
        assert_eq!(integrate(&levels, &s), Ok(None));
        // 1/(x ln x ln ln x) = D ln|ln ln x|
        let f = div(&q(1), &mul(&mul(&x, &t), &s));
        assert_eq!(integrate(&levels, &f), Ok(Some("ln(abs(ln(ln(x))))".to_string())));
    }

    #[test]
    fn complex_residues_become_atans() {
        // 1/(x(ln² x + 1)) = D atan(ln x): residues ±i/2
        let (levels, x, t) = with_ln();
        let f = div(&q(1), &mul(&x, &mul(&t, &t).checked_add(&q(1)).unwrap()));
        let found = integrate(&levels, &f).unwrap().unwrap();
        assert!(found.contains("atan(ln(x))") && !found.contains("ln(abs"), "{found}");
    }
}
