//! ∫ of a rational function of x (I3c, docs/design/cas/i3-risch.md): a decision procedure,
//! every rational function has an elementary antiderivative, and this finds it, after
//! Bronstein's *Symbolic Integration I*, chapter 2:
//!
//! ```text
//! f = P/D                      the polynomial part Q (P = Q·D + A), integrated term by term
//! ∫ A/D = g + ∫ A*/D*          Hermite reduction (§2.2, Mack's linear version): g rational,
//!                              D* square-free, with no factoring
//! ∫ A*/D* = Σ α·ln S(α, x)     Lazard–Rioboo–Trager (§2.5): the sum over the roots α of
//!                              each Qᵢ(t), the square-free parts of the resultant
//!                              res_x(D*, A* − t·D*′), and Sᵢ from the subresultants
//! α ∈ ℚ, α ∈ ℚ(√w) real        α·ln|S(α, x)|
//! α = u ± i·v                  u·ln(A² + B²) + v·LogToAtan(A, B), with S(α, x) = A + iB
//!                              (Rioboo's conversion, §2.8: real, with no jumps)
//! α of degree 3 or more        a `rootsum` over D's roots: Σ r(β)·ln(x − β)
//! ```
//!
//! Why the log part is right: the antiderivative's log part is Σ cᵢ ln vᵢ, and its
//! residues cᵢ at the roots of D* are exactly the roots of the resultant (Rothstein and
//! Trager); the subresultant of the right degree is the gcd of D* and A* − α·D*′ for every
//! root α of Qᵢ at once, with no algebraic numbers (Lazard, Rioboo, Trager).
//!
//! A factor of a Qᵢ of degree 3 or more (its roots aren't ln and atan over ℚ) becomes a
//! `rootsum` over the roots β of D* it stands for, r(β)·ln(x − β) with r the residue
//! (I3c2, `root_sum`). `None` only when the coefficients aren't exact rationals or a bound
//! is passed: never a wrong answer, and never "none exists" (every rational function has
//! one).

use std::collections::BTreeSet;

use crate::cas::calculus::fresh_name;
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::integrate::{add, div, integrate_poly, mul, poly_expr, rational, sqrt_of};
use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::surd::Surd;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};
use crate::lang::expr::{BinOp, Expr, Func, free_vars};

/// The highest degree of a denominator integrated here. Hermite reduction only takes gcds
/// and solves: 1/(x² + 1)¹² takes 80 ms in a debug build (measured, I3c).
pub const MAX_RATIONAL_DEGREE: usize = 24;

/// The highest degree of the square-free denominator D* whose log part is worked out: the
/// resultant has that degree in t, and the subresultants work over ℚ(t), every step a
/// polynomial gcd. Measured in a debug build on dense ones: degree 12 takes 0.4 s, 16 takes
/// 1.8 s, 24 took 3.9 s, worked out while a formula is read.
pub const MAX_LOG_DEGREE: usize = 12;

/// How far the resultant's factors of degree 1 and 2 are looked for: divisors by trial
/// division up to this (`Poly::factor_trying`). A root not found ends up in a `rootsum`,
/// still right. Measured (I3c2, release): 10⁶, `factor`'s own, took 0.3 s on dense degree-6
/// integrands, whose resultants' coefficients reach 10¹⁸.
const TRIAL_LIMIT: u64 = 10_000;

/// ∫ f dx for f a rational function of x alone with exact rational coefficients, or `None`
/// (see the module's doc).
pub(crate) fn integrate_rational(f: &Expr, x: &str) -> Option<Expr> {
    if free_vars(f).iter().any(|v| v != x) {
        return None; // other variables: coefficients outside ℚ
    }
    let var = Canon::of(&Expr::Var(x.to_string()))?;
    let (num, den) = over_one_denominator(&Canon::of(f)?)?;
    let (num, den) = (Poly::of(&num, &var)?, Poly::of(&den, &var)?);
    if den.degree()? == 0 || den.degree()? > MAX_RATIONAL_DEGREE {
        return None; // a polynomial: the table's; or too big
    }
    let (quotient, remainder) = num.div_rem(&den)?;
    let mut terms = vec![poly_expr(&integrate_poly(&quotient)?, x)?];
    let (fractions, a, d) = hermite(&remainder, &den)?;
    for (b, under) in fractions {
        terms.push(div(poly_expr(&b, x)?, poly_expr(&under, x)?));
    }
    if !a.is_zero() {
        if d.degree()? > MAX_LOG_DEGREE {
            return None;
        }
        terms.extend(log_part(&a, &d, x)?);
    }
    terms.into_iter().reduce(add)
}

/// Hermite reduction, Mack's linear version (Bronstein §2.2, HermiteReduce): for A/D with
/// deg A < deg D, the rational part as fractions Bᵢ/Dᵢ and what's left, A*/D* with D*
/// square-free, so that ∫ A/D = Σ Bᵢ/Dᵢ + ∫ A*/D*. Each round peels one multiplicity off
/// D⁻ = gcd(D, D′): with D⁻* = D⁻/gcd(D⁻, D⁻′), solve B·(−D*·D⁻′/D⁻) + C·D⁻* = A; then
/// ∫ A/(D*·D⁻) = B/D⁻ + ∫ (C − B′·D*/D⁻*)/(D*·gcd(D⁻, D⁻′)). No factoring: only gcds.
#[allow(clippy::type_complexity)]
fn hermite(a: &Poly, d: &Poly) -> Option<(Vec<(Poly, Poly)>, Poly, Poly)> {
    let mut minus = d.gcd(&d.derivative()?)?;
    let star = exact_quotient(d, &minus)?;
    let mut a = a.clone();
    let mut fractions = Vec::new();
    // one round per multiplicity: at most deg D
    for _ in 0..=MAX_POLY_DEGREE {
        if minus.degree()? == 0 {
            return Some((fractions, a, star));
        }
        let minus_prime = minus.derivative()?;
        let minus2 = minus.gcd(&minus_prime)?;
        let minus_star = exact_quotient(&minus, &minus2)?;
        let left = -exact_quotient(&star.checked_mul(&minus_prime)?, &minus)?;
        let (b, c) = left.solve_bezout(&minus_star, &a)?;
        a = c.checked_sub(&b.derivative()?.checked_mul(&exact_quotient(&star, &minus_star)?)?)?;
        fractions.push((b, minus));
        minus = minus2;
    }
    unreachable!("Hermite reduction takes one round per multiplicity")
}

/// ∫ A/D for D square-free and deg A < deg D: Lazard–Rioboo–Trager (Bronstein §2.5,
/// IntRationalLogPart), then each Qᵢ's roots written out as real logs and atans.
fn log_part(a: &Poly, d: &Poly, x: &str) -> Option<Vec<Expr>> {
    let constant = |c: &Rational| Tower::Number(c.clone());
    // D and A − t·D′, polynomials in x over ℚ(t)
    let d_t = Poly::new(d.coeffs().iter().map(constant).collect())?;
    let d_prime = d.derivative()?;
    let length = a.coeffs().len().max(d_prime.coeffs().len());
    let mut a_minus_t = Vec::with_capacity(length);
    for k in 0..length {
        let a_k = a.coeffs().get(k).cloned().unwrap_or(Rational::ZERO);
        let d_k = d_prime.coeffs().get(k).cloned().unwrap_or(Rational::ZERO);
        a_minus_t.push(Tower::of_rational_poly(&Poly::new(vec![a_k, -d_k])?)?);
    }
    let found = d_t.subresultants(&Poly::new(a_minus_t)?)?;
    let (inverse, _) = d_prime.half_gcdex(d)?; // inverse·D′ ≡ 1 (mod D)
    let roots_of = Residues { d: d.clone(), residue: a.checked_mul(&inverse)?.div_rem(d)?.1 };
    let resultant = found.resultant.as_rational_poly()?;
    let mut terms = Vec::new();
    for (i, q) in resultant.square_free()?.parts.iter().enumerate() {
        let i = i + 1; // the multiplicity
        if q.degree()? == 0 {
            continue;
        }
        let s = if i == d.degree()? {
            d_t.clone()
        } else {
            found.sequence[1..].iter().find(|r| r.degree() == Some(i))?.clone()
        };
        // Sᵢ's coefficients, polynomials in t, with the factors of its lead it shares
        // with Qᵢ divided out (each to its multiplicity in the lead)
        let mut s: Vec<Poly> = s.coeffs().iter().map(Tower::as_rational_poly).collect::<Option<_>>()?;
        for (j, part) in s.last()?.square_free()?.parts.iter().enumerate() {
            let shared = part.gcd(q)?;
            if shared.degree()? > 0 {
                let mut power = Poly::constant(Rational::ONE);
                for _ in 0..=j {
                    power = power.checked_mul(&shared)?;
                }
                s = s.iter().map(|c| exact_quotient(c, &power)).collect::<Option<_>>()?;
            }
        }
        terms.extend(over_the_roots(q, &s, &roots_of, x)?);
    }
    Some(terms)
}

/// Σ α·ln S(α, x) over the roots α of q (square-free), written with real functions: q is
/// factored over ℚ, each factor of degree 1 or 2 written out with ln and atan, and each of
/// degree 3 or more as a `rootsum` (I3c2). `None` when `factor` doesn't finish.
fn over_the_roots(q: &Poly, s: &[Poly], roots_of: &Residues, x: &str) -> Option<Vec<Expr>> {
    let mut terms = Vec::new();
    for (p, _) in q.factor_trying(TRIAL_LIMIT)?.factors {
        match p.degree()? {
            1 => {
                let [c, b] = p.coeffs() else { unreachable!("degree 1") };
                let alpha = (-c).checked_div(b)?;
                terms.push(real_log(&alpha, s, x)?);
            }
            2 => terms.extend(quadratic_roots(&p, s, x)?),
            _ => terms.push(root_sum(&p, roots_of, x)?),
        }
    }
    Some(terms)
}

/// Σ α·ln S(α, x) over the roots α of p (degree 3 or more, not split further by `factor`),
/// as a `rootsum` (decision 6): those roots can't be written with ln and atan over ℚ.
/// Written over the roots β of D instead of the roots α: every root of S(α, ·) is a root
/// β of D whose residue A(β)/D′(β) is α, so the sum is Σ r(β)·ln(x − β) over the roots β
/// of D_p = gcd(D, p(r)), with r = A·D′⁻¹ modulo D the residue as a polynomial:
/// `rootsum(D_p(z), z, r(z)*ln(x - z))`. The same sum, but evaluated from D's roots (small
/// coefficients) and linear logs; written over α, S(α, x)'s coefficients cancelled in
/// ~24 digits at a large root α (measured, I3c2), losing most of them.
fn root_sum(p: &Poly, roots_of: &Residues, x: &str) -> Option<Expr> {
    let Residues { d, residue } = roots_of;
    // p(r) modulo D, by Horner's rule: 0 exactly at the β whose residue is a root of p
    let mut at = Poly::zero();
    for c in p.coeffs().iter().rev() {
        at = at.checked_mul(residue)?.checked_add(&Poly::constant(c.clone()))?.div_rem(d)?.1;
    }
    let d_p = d.gcd(&at)?;
    if d_p.degree()? == 0 {
        return None; // no root of D has these residues: not reached for a factor of Qᵢ
    }
    let r = residue.div_rem(&d_p)?.1;
    // z, unless that's x
    let z = if x == "z" { fresh_name(&BTreeSet::from([x.to_string()])).ok()? } else { "z".to_string() };
    let linear = Expr::bin(BinOp::Sub, Expr::Var(x.to_string()), Expr::Var(z.clone()));
    let body = mul(poly_expr(&r, &z)?, Expr::call(Func::Ln, linear));
    Some(Expr::RootSum { poly: Box::new(poly_expr(&d_p, &z)?), var: z, body: Box::new(body) })
}

/// D and the residue at each of its roots as one polynomial: r = A·D′⁻¹ modulo D (D is
/// square-free, so D′ is invertible modulo it), r(β) = A(β)/D′(β).
struct Residues {
    d: Poly,
    residue: Poly,
}

/// α·ln|S(α, x)| for a rational root α.
fn real_log(alpha: &Rational, s: &[Poly], x: &str) -> Option<Expr> {
    let at: Vec<Rational> = s.iter().map(|c| c.eval(alpha)).collect::<Option<_>>()?;
    // monic: ln(c·S) is ln|c| + ln S, the same up to a constant, and reads better
    Some(mul(rational(alpha.clone()), ln_abs(poly_expr(&Poly::new(at)?.monic()?, x)?)))
}

/// The two roots of a quadratic p = a·t² + b·t + c, u ± √w with u = −b/2a and
/// w = (b² − 4ac)/4a²: real (w > 0), each α·ln|S(α, x)| over ℚ(√w); or complex
/// (u ± i·v, v = √(−w)), both at once by Rioboo's conversion (Bronstein §2.8, LogToReal):
/// α·ln S(α) + ᾱ·ln S(ᾱ) = u·ln(A² + B²) + v·LogToAtan(A, B) for S(u + iv, x) = A + iB.
fn quadratic_roots(p: &Poly, s: &[Poly], x: &str) -> Option<Vec<Expr>> {
    let [c, b, a] = p.coeffs() else { unreachable!("degree 2") };
    let two_a = a.times(2)?;
    let u = (-b).checked_div(&two_a)?;
    let w = b
        .checked_mul(b)?
        .checked_sub(&a.times(4)?.checked_mul(c)?)?
        .checked_div(&two_a.checked_mul(&two_a)?)?;
    // S's coefficients modulo p: r₀ + r₁·t, so S(u ± √w) has r₀ + r₁·u ± r₁·√w
    let mut real = Vec::new(); // r₀ + r₁·u
    let mut root = Vec::new(); // r₁
    for coefficient in s {
        let r = coefficient.div_rem(p)?.1;
        let r0 = r.coeffs().first().cloned().unwrap_or(Rational::ZERO);
        let r1 = r.coeffs().get(1).cloned().unwrap_or(Rational::ZERO);
        real.push(r0.checked_add(&r1.checked_mul(&u)?)?);
        root.push(r1);
    }
    match w.signum() {
        1 => {
            if let Some(v) = w.sqrt_exact() {
                // rational roots `factor` left together: each on its own
                let roots = [u.checked_add(&v)?, u.checked_sub(&v)?];
                return roots.iter().map(|alpha| real_log(alpha, s, x)).collect();
            }
            let mut terms = Vec::new();
            for sign in [Rational::ONE, -Rational::ONE] {
                let alpha = Surd::new(u.clone(), sign.clone(), w.clone())?;
                let at: Vec<Surd> = real
                    .iter()
                    .zip(&root)
                    .map(|(r, r1)| Surd::new(r.clone(), r1.checked_mul(&sign)?, w.clone()))
                    .collect::<Option<_>>()?;
                terms.push(mul(
                    surd_expr(&alpha)?,
                    ln_abs(poly_with(&Poly::new(at)?.monic()?, x, surd_expr)?),
                ));
            }
            Some(terms)
        }
        -1 => {
            let v_squared = -w;
            let a_part = Poly::new(real)?;
            let b_tilde = Poly::new(root)?; // B = v·B̃
            // A² + B² = A² + v²·B̃², in ℚ[x]
            let norm = a_part
                .checked_mul(&a_part)?
                .checked_add(&b_tilde.checked_mul(&b_tilde)?.checked_scale(&v_squared)?)?;
            // u = 0 (the roots ±iv) has no log; ln|…| as everywhere else in ∫ (A² + B² > 0 on ℝ
            // but where A and B share a real root, which a square-free D rules out)
            let log =
                (!u.is_zero()).then(|| Some(mul(rational(u.clone()), ln_abs(poly_expr(&norm.monic()?, x)?))));
            let atan = match v_squared.sqrt_exact() {
                Some(v) => {
                    let b_part = b_tilde.checked_scale(&v)?;
                    mul(rational(v), log_to_atan(a_part, b_part, &|q: &Poly| poly_expr(q, x))?)
                }
                None => {
                    let unit = Surd::new(Rational::ZERO, Rational::ONE, v_squared.clone())?; // √(v²)
                    let lift = |q: &Poly, by: &Surd| {
                        Poly::new(
                            q.coeffs()
                                .iter()
                                .map(|c| unit.rational(c.clone()).checked_mul(by))
                                .collect::<Option<_>>()?,
                        )
                    };
                    let (a_s, b_s) = (lift(&a_part, &unit.one())?, lift(&b_tilde, &unit)?);
                    mul(
                        sqrt_of(v_squared),
                        log_to_atan(a_s, b_s, &|q: &Poly<Surd>| poly_with(q, x, surd_expr))?,
                    )
                }
            };
            Some(log.flatten().into_iter().chain([atan]).collect())
        }
        _ => None, // a repeated root: q wasn't square-free
    }
}

/// Rioboo's LogToAtan (Bronstein §2.8): a sum of 2·atan(…) whose derivative is that of
/// i·ln((A + iB)/(A − iB)), with every atan's argument a polynomial or a quotient of
/// polynomials that never has a pole on ℝ, so the sum has no jumps (2·atan(A/B) itself
/// would jump where B = 0). A loop, each round lowering the degrees:
///
/// ```text
/// B divides A          → 2·atan(A/B)
/// deg A < deg B        → LogToAtan(−B, A)
/// else B·D − A·C = G   → 2·atan((A·D + B·C)/G) + LogToAtan(D, C)
/// ```
fn log_to_atan<K: Field>(
    mut a: Poly<K>,
    mut b: Poly<K>,
    show: &dyn Fn(&Poly<K>) -> Option<Expr>,
) -> Option<Expr> {
    let two_atan = |e: Expr| mul(Expr::int(2), Expr::call(Func::Atan, e));
    let mut terms = Vec::new();
    // each round lowers deg A + deg B, or swaps once
    for _ in 0..4 * MAX_POLY_DEGREE + 4 {
        let (quotient, remainder) = a.div_rem(&b)?;
        if remainder.is_zero() {
            // a constant atan is a constant of integration: left out
            if quotient.degree().is_some_and(|d| d > 0) {
                terms.push(two_atan(show(&quotient)?));
            }
            return Some(terms.into_iter().reduce(add).unwrap_or(Expr::int(0)));
        }
        if a.degree() < b.degree() {
            (a, b) = (-b, a);
            continue;
        }
        // D·B + C·(−A) = G
        let minus_a = -a.clone();
        let (d, g) = b.half_gcdex(&minus_a)?;
        let c = exact_quotient(&g.checked_sub(&d.checked_mul(&b)?)?, &minus_a)?;
        let top = a.checked_mul(&d)?.checked_add(&b.checked_mul(&c)?)?;
        if top.degree().is_some_and(|d| d > 0) || g.degree().is_some_and(|d| d > 0) {
            terms.push(two_atan(div(show(&top)?, show(&g)?)));
        }
        (a, b) = (d, c);
    }
    unreachable!("LogToAtan lowers the degrees every round")
}

/// a/b when b divides a exactly.
fn exact_quotient<K: Field>(a: &Poly<K>, b: &Poly<K>) -> Option<Poly<K>> {
    let (q, r) = a.div_rem(b)?;
    r.is_zero().then_some(q)
}

fn ln_abs(e: Expr) -> Expr {
    Expr::call(Func::Ln, Expr::call(Func::Abs, e))
}

/// a + b√w.
fn surd_expr(s: &Surd) -> Option<Expr> {
    Some(add(rational(s.a.clone()), mul(rational(s.b.clone()), sqrt_of(s.w().clone()))))
}

/// Σ cₖ·xᵏ, each coefficient written by `show`.
fn poly_with<K: Field>(p: &Poly<K>, x: &str, show: impl Fn(&K) -> Option<Expr>) -> Option<Expr> {
    let mut sum: Option<Expr> = None;
    for (k, c) in p.coeffs().iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let power = Expr::bin(BinOp::Pow, Expr::Var(x.to_string()), Expr::int(i64::try_from(k).ok()?));
        let term = mul(show(c)?, power);
        sum = Some(match sum {
            None => term,
            Some(s) => add(s, term),
        });
    }
    Some(sum.unwrap_or(Expr::int(0)))
}
