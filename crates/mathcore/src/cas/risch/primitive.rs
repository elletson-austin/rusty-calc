//! ∫ f for f in K(t), t a primitive monomial over K = ℚ(x): t = ln u or atan u, its
//! derivative Dt in K (I3e1, docs/design/cas/i3-risch.md, "I3e decided"; Bronstein,
//! *Symbolic Integration I*, chapter 5). A decision procedure: the antiderivative, or a
//! proof that it isn't elementary.
//!
//! ```text
//! f = p + a/d                        p ∈ K[t], deg a < deg d
//! ∫ a/d = Σ bᵢ/dᵢ + ∫ a*/d*          Hermite reduction (§5.3): d* square-free
//! ∫ a*/d* = Σ α·ln gcd(d*, a* − α·Dd*)   the residue criterion (§5.6): α over the roots of
//!                                    r(z) = res_t(d*, a* − z·Dd*), which must be constants
//! ∫ p, from the top coefficient      polynomial reduction (§5.8): pₘ = Db + c·Dt for b ∈ K
//!                                    and a constant c (limited integration), down to p₀ ∈ K,
//!                                    integrated in ℚ(x) by I3c
//! ```
//!
//! Why "none" is a proof: Liouville's theorem says an elementary ∫ f is v₀ + Σ cᵢ ln vᵢ
//! with constants cᵢ. Its logs' residues at the roots of d* are cᵢ, the roots of r: so if
//! a root of r isn't a constant, there is none (Rothstein–Trager, Bronstein Theorem 5.6.1).
//! And the part of v₀ in K[t] has its top coefficient's derivative tied to pₘ: D(b·tᵐ⁺¹)
//! and new logs can't make c·Dt + Db with c not constant, or with a log part of K's own
//! (Theorem 5.8.1): so if limited integration has no solution, there is none.
//!
//! I3e1 writes log parts only with rational residues; a log part with other constant
//! residues exists but is undecided here (I3e2).

use crate::cas::integrate::{add, integrate_poly, mul, poly_expr, rational};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::convert::{Undecided, to_expr};
use crate::cas::risch::hermite::{Reduced, hermite};
use crate::cas::risch::levels::Levels;
use crate::cas::risch::rational::{MAX_LOG_DEGREE, TRIAL_LIMIT, integrate_rational};
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::{Expr, Func};

/// A log part: Σ α·ln g over these (α, g).
type Logs = Vec<(Rational, Poly<Tower>)>;

/// `Some(value)`, or past a bound.
fn bounded<T>(value: Option<T>) -> Result<T, Undecided> {
    value.ok_or(Undecided::TooBig)
}

/// ∫ f, for f a number at level k whose symbol is primitive (ln or atan) over ℚ(x): f's
/// coefficients and Dt are of level 1 or 0. `Ok(Some(F))` with F′ = f; `Ok(None)` when ∫ f
/// isn't elementary (proved); `Err` when undecided: past a bound, or a log part whose
/// residues aren't rational.
pub fn integrate_primitive(levels: &Levels, f: &Tower, k: usize) -> Result<Option<Expr>, Undecided> {
    let (num, den) = f.parts(k);
    if den.degree().is_none_or(|d| d > MAX_LOG_DEGREE) {
        return Err(Undecided::TooBig);
    }
    let (poly, remainder) = bounded(num.div_rem(&den))?;
    let derive = |p: &Poly<Tower>| levels.derivative_poly(k, p);
    let gcd = |a: &Poly<Tower>, b: &Poly<Tower>| a.monic_gcd(b);
    let Reduced { fractions, a, d } = bounded(hermite(&remainder, &den, gcd, derive))?;
    let mut terms = Vec::new();
    for (b, under) in fractions {
        terms.push(to_expr(levels, &bounded(Tower::of(k, b, under))?));
    }
    // Hermite's remainder may have a polynomial part (D of the fractions' numerators)
    let (extra, a) = bounded(a.div_rem(&d))?;
    let poly = bounded(poly.checked_add(&extra))?;
    if !a.is_zero() {
        let Some(logs) = log_part(levels, k, &a, &d)? else { return Ok(None) };
        for (alpha, g) in logs {
            let ln =
                Expr::call(Func::Ln, Expr::call(Func::Abs, to_expr(levels, &bounded(Tower::poly(k, g))?)));
            terms.push(mul(rational(alpha), ln));
        }
    }
    let Some((q, rest)) = polynomial_part(levels, k, poly)? else { return Ok(None) };
    terms.push(to_expr(levels, &bounded(Tower::poly(k, q))?));
    terms.push(integrate_in_x(levels, &rest)?);
    Ok(terms.into_iter().reduce(add))
}

/// ∫ a/d for d square-free and deg a < deg d, by the residue criterion (Bronstein §5.6):
/// the roots α of r(z) = res_t(d, a − z·Dd) are the residues; `Ok(None)` when they aren't
/// all constants (r made monic in z isn't in ℚ[z]): not elementary. Otherwise the log part
/// as (α, gcd(d, a − α·Dd)), one per root, each gcd monic in t: then D of the part is a/d
/// exactly (D(g)/g of a monic g is proper, with residue 1 at each root of g, and those
/// roots are where a/d has residue α), which is checked. `Err(Residues)` for a root that
/// isn't rational.
fn log_part(levels: &Levels, k: usize, a: &Poly<Tower>, d: &Poly<Tower>) -> Result<Option<Logs>, Undecided> {
    let dd = bounded(levels.derivative_poly(k, d))?;
    // z as a symbol over ℚ(x): level 2 of a tower of its own (a, d and Dd are of level 1
    // or 0, polynomials in t, which isn't a level here)
    let z = Tower::symbol(2);
    let minus_z_dd = bounded(dd.checked_scale(&z.negate()))?;
    let r = bounded(d.resultant(&bounded(a.checked_add(&minus_z_dd))?))?;
    let monic = bounded(bounded(r.as_poly(2))?.monic())?;
    let coefficients: Option<Vec<Rational>> = monic
        .coeffs()
        .iter()
        .map(|c| match c {
            Tower::Number(q) => Some(q.clone()),
            Tower::Fraction(_) => None,
        })
        .collect();
    let Some(coefficients) = coefficients else { return Ok(None) }; // a residue isn't constant
    let r = bounded(Poly::new(coefficients))?;
    let mut logs = Vec::new();
    for (factor, _) in bounded(r.factor_trying(TRIAL_LIMIT))?.factors {
        let [c, b] = factor.coeffs() else { return Err(Undecided::Residues) };
        let alpha = bounded((-c).checked_div(b))?;
        let alpha_dd = bounded(dd.checked_scale(&Tower::Number(alpha.clone())))?;
        let g = bounded(d.monic_gcd(&bounded(a.checked_sub(&alpha_dd))?))?;
        logs.push((alpha, g));
    }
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
    Ok(Some(logs))
}

/// ∫ p for p ∈ K[t], from its top coefficient down (Bronstein §5.8,
/// IntegratePrimitivePolynomial): for the lead pₘ, b ∈ K and a constant c with
/// pₘ = Db + c·Dt (`limited_integration`); then q₀ = c·tᵐ⁺¹/(m + 1) + b·tᵐ has D(q₀) =
/// pₘ·tᵐ + (lower powers), so p − D(q₀) has degree below m. `Ok(None)` when some lead has
/// no such b and c: not elementary. Otherwise (q, p₀): ∫ p = q + ∫ p₀, p₀ ∈ K.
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
        let Some((b, c)) = limited_integration(&bounded(p.lead())?, &w)? else { return Ok(None) };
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

/// For f and w in ℚ(x), b ∈ ℚ(x) and a constant c with f = Db + c·w, or `Ok(None)` when
/// there are none (Bronstein §7.2, limited integration, here over ℚ(x) alone). By Hermite
/// reduction, f = Dg_f + h_f + P_f and w = Dg_w + h_w + P_w, each h proper with a
/// square-free denominator and P a polynomial: f − c·w has an integral in ℚ(x) exactly when
/// h_f − c·h_w is 0 (proper, square-free denominator: its integral is all logs, unless it's
/// 0). So c is h_f/h_w when that is a constant (or 0 when h_f is), and then
/// b = g_f − c·g_w + ∫ (P_f − c·P_w).
fn limited_integration(f: &Tower, w: &Tower) -> Result<Option<(Tower, Rational)>, Undecided> {
    let (g_f, h_f, p_f) = reduce_in_x(f)?;
    let (g_w, h_w, p_w) = reduce_in_x(w)?;
    let c = if h_f.is_zero() {
        Rational::ZERO
    } else if h_w.is_zero() {
        return Ok(None);
    } else {
        match bounded(h_f.checked_div(&h_w))? {
            Tower::Number(c) => c,
            Tower::Fraction(_) => return Ok(None),
        }
    };
    let polynomial = bounded(integrate_poly(&bounded(p_f.checked_sub(&bounded(p_w.checked_scale(&c))?))?))?;
    let g = bounded(g_f.checked_sub(&bounded(g_w.checked_mul(&Tower::Number(c.clone())))?))?;
    let b = bounded(g.checked_add(&bounded(Tower::of_rational_poly(&polynomial))?))?;
    Ok(Some((b, c)))
}

/// A rational function f of x as (g, h, P), f = Dg + h + P (D = d/dx): Hermite reduction
/// over ℚ (I3c's), h proper with a square-free denominator, P a polynomial.
fn reduce_in_x(f: &Tower) -> Result<(Tower, Tower, Poly), Undecided> {
    let (num, den) = f.parts(1);
    let as_rational = |p: Poly<Tower>| Tower::poly(1, p).and_then(|t| t.as_rational_poly());
    let (num, den) = (bounded(as_rational(num))?, bounded(as_rational(den))?);
    let (mut polynomial, remainder) = bounded(num.div_rem(&den))?;
    let gcd = |p: &Poly, q: &Poly| p.gcd(q);
    let Reduced { fractions, a, d } = bounded(hermite(&remainder, &den, gcd, Poly::derivative))?;
    let fraction = |b: &Poly, d: &Poly| -> Option<Tower> {
        Tower::of_rational_poly(b)?.checked_div(&Tower::of_rational_poly(d)?)
    };
    let mut g = Tower::Number(Rational::ZERO);
    for (b, under) in &fractions {
        g = bounded(g.checked_add(&bounded(fraction(b, under))?))?;
    }
    let (extra, a) = bounded(a.div_rem(&d))?;
    polynomial = bounded(polynomial.checked_add(&extra))?;
    Ok((g, bounded(fraction(&a, &d))?, polynomial))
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
    use crate::cas::risch::levels::Monomial;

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
        integrate_primitive(levels, f, 2)
            .map(|found| found.map(|e| crate::cas::simplify::simplify(&e).to_string()))
    }

    #[test]
    fn no_elementary_antiderivative() {
        let (levels, x, t) = with_ln();
        let div = |a: &Tower, b: &Tower| a.checked_div(b).unwrap();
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
        let mul = |a: &Tower, b: &Tower| a.checked_mul(b).unwrap();
        let div = |a: &Tower, b: &Tower| a.checked_div(b).unwrap();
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
}
