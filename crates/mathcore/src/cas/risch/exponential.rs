//! ∫ f for f in K(t), t = e^u the top of a tower over ℚ(x) (I3f, docs/design/cas/i3-risch.md,
//! "I3f decided"; Bronstein, *Symbolic Integration I*, §5.9, the hyperexponential case): K any
//! tower of ln, exp and atan below t (I3f1 had K = ℚ(x) only; I3f2 any). A decision
//! procedure: the antiderivative, or a proof that it isn't elementary.
//!
//! ```text
//! f = Σ pᵢtⁱ + a/d + D(fractions)    Hermite reduction after the special part (`split`):
//!                                    i from −s up, d square-free, monic, t ∤ d
//! ∫ a/d = Σ α·ln gα + ∫ (Σ α·deg gα)·Du     the residue criterion (`log_part`)
//! ∫ pᵢtⁱ = yᵢtⁱ, i ≠ 0                Dyᵢ + i·Du·yᵢ = pᵢ in K (`prde`)
//! ∫ p₀ − (Σ α·deg gα)·Du            in K, one level down
//! ```
//!
//! Why "none" is a proof: by Liouville's theorem an elementary ∫ f is v₀ + Σ cᵢ ln vᵢ, cᵢ
//! constants, v's in K(t) (no new symbols needed: Bronstein §5.9, the hyperexponential case
//! of Liouville's). The residues of the logs at d's roots are the cᵢ, the roots of r: a root
//! that isn't constant means none, as in the primitive case. A log's D is a proper fraction
//! plus a constant times Du (ln t = u is in K), and D of v₀'s Laurent part keeps each power:
//! D(yᵢtⁱ) = (Dyᵢ + i·Du·yᵢ)tⁱ. So each pᵢtⁱ, i ≠ 0, must be D(yᵢtⁱ) for some yᵢ ∈ K: no
//! solution of that equation means none. Last, what's left is in K, where the integral is
//! elementary over K(t) exactly when over K (t is an exp over K): "none" there is "none" here.

use crate::cas::integrate::add;
use crate::cas::poly::Poly;
use crate::cas::risch::convert::{Undecided, bounded, to_expr};
use crate::cas::risch::hermite::{Split, split};
use crate::cas::risch::levels::Levels;
use crate::cas::risch::log_part::{LogPart, log_part};
use crate::cas::risch::primitive::integrate_tower;
use crate::cas::risch::rde::prde;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::Expr;

/// ∫ f for f at level k, whose symbol t is e^u (the module's comment): `Ok(Some(F))`,
/// `Ok(None)` when it isn't elementary, `Err` when undecided (a cancellation in a Risch
/// differential equation, residues of degree 3 or more, past a bound).
pub fn integrate_exponential(levels: &Levels, f: &Tower, k: usize) -> Result<Option<Expr>, Undecided> {
    let Split { fractions, a, d, p, special } = split(levels, k, f)?;
    let mut terms: Vec<Expr> = fractions.iter().map(|g| to_expr(levels, g)).collect();
    let eta = levels.rate(k);
    let mut rest = p.coeffs().first().cloned().unwrap_or(Tower::Number(Rational::ZERO));
    if !a.is_zero() {
        let Some(LogPart { terms: logs, degrees }) = log_part(levels, k, &a, &d)? else { return Ok(None) };
        terms.extend(logs);
        rest = bounded(rest.checked_sub(&bounded(eta.checked_mul(&Tower::Number(degrees)))?))?;
    }
    // the Laurent part: y_i·tⁱ for each power i ≠ 0, written over t^s as one fraction,
    // Σ yᵢ·t^(i + s) / tˢ
    let s = special.len();
    let mut shifted = vec![Tower::Number(Rational::ZERO); s + p.coeffs().len()];
    let powers = special.iter().enumerate().map(|(j, c)| (-(j as i64) - 1, c));
    let powers = powers.chain(p.coeffs().iter().enumerate().skip(1).map(|(i, c)| (i as i64, c)));
    for (i, c) in powers.filter(|(_, c)| !c.is_zero()) {
        let rate = bounded(eta.checked_mul(&Tower::Number(Rational::integer(i128::from(i)))))?;
        let solutions = prde(levels, k - 1, &rate, std::slice::from_ref(c))?;
        let Some(sol) = solutions.into_iter().find(|sol| !sol.c[0].is_zero()) else { return Ok(None) };
        let y = bounded(sol.b.checked_div(&Tower::Number(sol.c[0].clone())))?;
        let at = usize::try_from(i + bounded(i64::try_from(s).ok())?).expect("i is at least −s");
        shifted[at] = y;
    }
    let mut over = vec![Tower::Number(Rational::ZERO); s + 1];
    over[s] = Tower::Number(Rational::ONE);
    let laurent = bounded(Tower::of(k, bounded(Poly::new(shifted))?, bounded(Poly::new(over))?))?;
    if !laurent.is_zero() {
        terms.push(to_expr(levels, &laurent));
    }
    let Some(rest) = integrate_tower(levels, &rest)? else { return Ok(None) };
    terms.push(rest);
    Ok(terms.into_iter().reduce(add))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::risch::levels::Monomial;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    /// The tower ℚ(x, e^u), and x and t = e^u in it.
    fn with_exp(u: impl Fn(&Tower) -> Tower) -> (Levels, Tower, Tower) {
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let t = levels.push(Monomial::Exp(u(&x))).unwrap();
        (levels, x, Tower::symbol(t))
    }

    fn integrate(levels: &Levels, f: &Tower) -> Result<Option<String>, Undecided> {
        integrate_exponential(levels, f, f.level())
            .map(|found| found.map(|e| crate::cas::simplify::simplify(&e).to_string()))
    }

    fn mul(a: &Tower, b: &Tower) -> Tower {
        a.checked_mul(b).unwrap()
    }

    fn div(a: &Tower, b: &Tower) -> Tower {
        a.checked_div(b).unwrap()
    }

    fn add(a: &Tower, b: &Tower) -> Tower {
        a.checked_add(b).unwrap()
    }

    /// ∫ D(g) is found, and differentiates back exactly (D of what's found, less D(g), reads
    /// into a tower as 0).
    fn finds(levels: &Levels, g: &Tower) {
        let f = levels.derivative(g).unwrap();
        let found = integrate_exponential(levels, &f, f.level()).unwrap().unwrap();
        let back = crate::cas::calculus::diff(&found, "x").unwrap();
        let difference = Expr::bin(crate::lang::expr::BinOp::Sub, back, to_expr(levels, &f));
        let (_, zero) = crate::cas::risch::convert::to_tower(&difference, "x").unwrap();
        assert!(zero.is_zero(), "∫ D({}) = {found}", to_expr(levels, g));
    }

    #[test]
    fn no_elementary_antiderivative() {
        let (levels, x, t) = with_exp(|x| x.checked_mul(x).unwrap());
        // e^(x²), e^(x²)/x, e^(−x²)/x² (a negative power)
        assert_eq!(integrate(&levels, &t), Ok(None));
        assert_eq!(integrate(&levels, &div(&t, &x)), Ok(None));
        assert_eq!(integrate(&levels, &div(&q(1), &mul(&t, &mul(&x, &x)))), Ok(None));
        // eˣ/x: y′ + y = 1/x
        let (levels, x, t) = with_exp(Tower::clone);
        assert_eq!(integrate(&levels, &div(&t, &x)), Ok(None));
        // 1/(eˣ + x): its residue at eˣ = −x is 1/(1 − x), not a constant
        assert_eq!(integrate(&levels, &div(&q(1), &add(&t, &x))), Ok(None));
    }

    #[test]
    fn antiderivatives_found() {
        let (levels, x, t) = with_exp(Tower::clone);
        // x·eˣ, (x² + 1)/eˣ, x + eˣ/(eˣ + 1), eˣ/(eˣ + x), ln(e^(2x) + 1), atan(eˣ)-like logs
        finds(&levels, &mul(&x, &t));
        finds(&levels, &div(&add(&mul(&x, &x), &q(1)), &t));
        finds(&levels, &add(&x, &div(&t, &add(&t, &q(1)))));
        finds(&levels, &div(&t, &add(&t, &x)));
        finds(&levels, &div(&mul(&x, &x), &add(&mul(&t, &t), &q(3))));
        // 1/(eˣ + 1) = D(x − ln(eˣ + 1)): the logs' degrees·Du leave 1 in ℚ(x)
        let found = integrate(&levels, &div(&q(1), &add(&t, &q(1)))).unwrap().unwrap();
        assert_eq!(found, "x - ln(abs(e^x + 1))");
        // eˣ/(e^(2x) + 1) = D atan(eˣ): residues ±i/2, whose degrees sum to 0
        let found = integrate(&levels, &div(&t, &add(&mul(&t, &t), &q(1)))).unwrap().unwrap();
        assert!(found.contains("atan") && !found.contains("ln"), "{found}");
        // D(e^(x²)/x) and D(e^(−x²)/(x + 1))
        let (levels, x, t) = with_exp(|x| x.checked_mul(x).unwrap());
        finds(&levels, &div(&t, &x));
        finds(&levels, &div(&q(1), &mul(&t, &add(&x, &q(1)))));
    }
}
