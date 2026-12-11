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
//! logs and atans by Rioboo's conversion when complex, as I3c does over ℚ(x)); the roots of a
//! factor of degree 3 or more are a `rootsum` of c·ln G(c), G over K(c) (`extension.rs`, I3h:
//! its body can't be evaluated numerically yet: the ln of a polynomial in c with t in its
//! coefficients).

use crate::cas::integrate::{add, integrate_poly, poly_expr, rational};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::convert::{Undecided, bounded, to_expr};
use crate::cas::risch::exponential::integrate_exponential;
use crate::cas::risch::hermite::{Split, split};
use crate::cas::risch::levels::{Levels, Monomial};
use crate::cas::risch::log_part::{LogPart, log_part};
use crate::cas::risch::parametric::limited_integration;
use crate::cas::risch::rational::integrate_rational;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::Expr;

/// ∫ f, for f a number of a tower: `Ok(Some(F))` with F′ = f; `Ok(None)` when ∫ f isn't
/// elementary (proved); `Err` when undecided: an exp with more in its tower (I3f2's), past a bound, or a
/// log part whose residues have degree 3 or more. Picks the case by f's own level, so a
/// level above it that f doesn't reach doesn't matter.
pub fn integrate_tower(levels: &Levels, f: &Tower) -> Result<Option<Expr>, Undecided> {
    let k = f.level();
    if k <= 1 {
        return integrate_in_x(levels, f).map(Some);
    }
    match levels.monomial(k) {
        Monomial::Log { .. } | Monomial::Atan(_) => integrate_primitive(levels, f, k),
        Monomial::Exp(_) => integrate_exponential(levels, f, k),
        Monomial::X => unreachable!("x is level 1, and only there"),
    }
}

/// ∫ f for f at level k, whose symbol t is primitive (ln or atan): the module's comment.
fn integrate_primitive(levels: &Levels, f: &Tower, k: usize) -> Result<Option<Expr>, Undecided> {
    let Split { fractions, a, d, p, special } = split(levels, k, f)?;
    debug_assert!(special.is_empty(), "only an exp level has a special part");
    let mut terms: Vec<Expr> = fractions.iter().map(|g| to_expr(levels, g)).collect();
    if !a.is_zero() {
        // η = 0 here, so the logs' degrees leave nothing in K
        let Some(LogPart { terms: logs, .. }) = log_part(levels, k, &a, &d)? else { return Ok(None) };
        terms.extend(logs);
    }
    let Some((q, rest)) = polynomial_part(levels, k, p)? else { return Ok(None) };
    terms.push(to_expr(levels, &bounded(Tower::poly(k, q))?));
    let Some(rest) = integrate_tower(levels, &rest)? else { return Ok(None) };
    terms.push(rest);
    Ok(terms.into_iter().reduce(add))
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
