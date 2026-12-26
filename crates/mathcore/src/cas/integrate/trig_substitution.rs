//! Trig substitution (front I, docs/design/cas/c3-integration.md): ∫ R(x)·√Q^h dx for a
//! rational R, an odd h and a quadratic Q that isn't a perfect square. Completing the square,
//! Q = a(x − m)² + k, a textbook puts x = m + s·sin θ, s·tan θ or s·sec θ; the step says
//! which. The answer is computed in x, by the reduction of ∫ S/y (y = √Q, S rational) that
//! the θ-integrals come to, so it has no trig of an inverse trig and no sign of sec θ to
//! lose, and it holds on all of the integrand's domain:
//!
//! ```text
//! S = P + Σ c/(x − r)ⁿ + Σ (αx + β)/Qⁿ            (partial fractions)
//! ∫ P/y      = T·y + λ ∫ 1/y                     (undetermined coefficients)
//! ∫ 1/y      = asin, asinh or ln, by the signs of a and k
//! ∫ 1/((x−r)ⁿy) = Σ t·y/(x−r)ᵐ + μ ∫ 1/((x−r)y)  (d/dx of y/(x−r)ᵐ)
//! ∫ 1/((x−r)y)  = ln, atan or asin, by the sign of Q(r)
//! ∫ (αx+β)/(Qⁿy) = y·(rational), with no transcendental part
//! ```
//!
//! R's denominator may have rational roots and powers of Q; anything else is refused.

use super::one_base::{composed, rooted};
use super::*;

/// The largest degree of R's numerator and denominator once the root's even part is in them,
/// and so the largest power of the root: the answer has about that many terms.
pub(super) const MAX_TRIG_SUBSTITUTION_DEGREE: usize = 24;

/// ∫ Π factors dx, when one of them is an odd power of the root of a quadratic.
pub(super) fn trig_substitution(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let found = read(factors, x)?;
    if found.quadratic.is_some() { numbers(&found, x) } else { letter(&found, x) }
}

/// The integrand as √scale·R·√radicand^half.
pub(super) struct Read {
    /// The radicand as written (multiplied out).
    pub(super) radicand: Expr,
    /// Its coefficients, when they're numbers.
    pub(super) quadratic: Option<Poly>,
    /// The odd power of the root.
    pub(super) half: i64,
    pub(super) scale: Rational,
    /// The factors that aren't roots.
    pub(super) rest: Vec<Factor>,
}

/// The factors as one root's odd power times the rest.
pub(super) fn read(factors: &[Factor], x: &str) -> Option<Read> {
    let limit = i64::try_from(MAX_TRIG_SUBSTITUTION_DEGREE).ok()?;
    let mut first: Option<(Expr, Option<Poly>)> = None;
    let (mut half, mut scale, mut rest) = (0_i64, Rational::ONE, Vec::new());
    for (f, k) in factors {
        let Some((u, r, q)) = rooted(f) else {
            rest.push((f.clone(), *k));
            continue;
        };
        if k.unsigned_abs() > limit.unsigned_abs() {
            return None;
        }
        // f = √q·u^r, r half a whole number (not a cube root)
        let twice = r.checked_mul(&Rational::integer(2))?.to_integer()?.to_i64()?;
        let power = twice.checked_mul(*k)?;
        half = half.checked_add(power)?;
        if half.unsigned_abs() > limit.unsigned_abs() || power.unsigned_abs() > limit.unsigned_abs() {
            return None;
        }
        scale = scale.checked_mul(&q.pow(i32::try_from(*k).ok()?)?)?;
        let poly = poly_in(&u, x).filter(|p| p.degree() == Some(2));
        if let Some((radicand, quadratic)) = &first {
            // another radicand must be a positive number of the first one: √(λQ) = √λ·√Q
            if u != *radicand {
                let (quadratic, poly) = (quadratic.as_ref()?, poly?);
                let lambda = poly.lead()?.checked_div(&quadratic.lead()?)?;
                if lambda.signum() != 1 || quadratic.checked_scale(&lambda)? != poly {
                    return None;
                }
                scale = scale.checked_mul(&lambda.pow(i32::try_from(power).ok()?)?)?;
            }
        } else {
            first = Some((u, poly));
        }
    }
    let (radicand, quadratic) = first?;
    (half % 2 != 0).then_some(Read { radicand, quadratic, half, scale, rest })
}

/// Which of sin, tan and sec a textbook puts in, for Q = a(x − m)² + k.
fn form(a: &Rational, k: &Rational) -> Option<Func> {
    [(-1, 1, Func::Sin), (1, 1, Func::Tan), (1, -1, Func::Sec)]
        .into_iter()
        .find_map(|(of_a, of_k, f)| (a.signum() == of_a && k.signum() == of_k).then_some(f))
}

/// The case of number coefficients.
fn numbers(found: &Read, x: &str) -> Option<(Expr, Step)> {
    let q = found.quadratic.as_ref()?;
    let [_, b, a] = q.coeffs() else { return None };
    // Q = a(x − m)² + k
    let m = (-b).checked_div(&a.checked_mul(&Rational::integer(2))?)?;
    let k = q.eval(&m)?;
    // a perfect square, or no value anywhere, has none
    let function = form(a, &k)?;
    let (mut top, mut bottom) = (Poly::constant(Rational::ONE), Poly::constant(Rational::ONE));
    for (f, power) in &found.rest {
        let p = poly_in(f, x)?;
        let into = if *power > 0 { &mut top } else { &mut bottom };
        times_power(into, &p, power.unsigned_abs())?;
    }
    // ∫ R·√Q^h = ∫ R·Q^((h + 1)/2)/√Q
    let even = (found.half + 1) / 2;
    times_power(if even > 0 { &mut top } else { &mut bottom }, q, even.unsigned_abs())?;
    let y = Expr::call(Func::Sqrt, found.radicand.clone());
    let integral = over_root(&top, &bottom, q, &y, x)?;
    let ratio = k.checked_div(a)?;
    let s = sqrt_of(if ratio.signum() < 0 { -ratio } else { ratio });
    let step = substitution_step(x, rational(m), s, function)?;
    Some((scaled_by_root(integral, &found.scale), step))
}

/// x = m + s·f(θ), for the steps.
fn substitution_step(x: &str, m: Expr, s: Expr, f: Func) -> Option<Step> {
    let angle = Expr::call(f, var("theta"));
    let to = simplify(&add(m, mul(s, angle))).to_expr();
    Some(Step::TrigSubstitution { x: Var::new(x).ok()?, to })
}

fn scaled_by_root(e: Expr, scale: &Rational) -> Expr {
    if *scale == Rational::ONE { e } else { mul(sqrt_of(scale.clone()), e) }
}

/// into·p^k, `None` past `MAX_TRIG_SUBSTITUTION_DEGREE`.
fn times_power(into: &mut Poly, p: &Poly, k: u64) -> Option<()> {
    let k = usize::try_from(k).ok()?;
    if p.degree()?.checked_mul(k)?.checked_add(into.degree()?)? > MAX_TRIG_SUBSTITUTION_DEGREE {
        return None;
    }
    for _ in 0..k.min(MAX_TRIG_SUBSTITUTION_DEGREE) {
        *into = into.checked_mul(p)?;
    }
    // (a constant p to a large power isn't taken)
    (k <= MAX_TRIG_SUBSTITUTION_DEGREE).then_some(())
}

/// The textbook's letter: Q = ±x² + a² and R a power of x. With x = |a|·t the integral is
/// |a|^(n + h + 1)·∫ tⁿ·√(±t² ± 1)^h dt, a ≠ 0.
fn letter(found: &Read, x: &str) -> Option<(Expr, Step)> {
    let views = Canon::of(&found.radicand)?.term_views();
    if views.len() != 2 {
        return None;
    }
    let (mut of_x, mut of_a, mut a) = (None, None, None);
    for (c, factors) in &views {
        let Number::Exact(c) = c else { return None };
        let [(base, 2)] = &factors[..] else { return None };
        let Expr::Var(name) = base.to_expr()? else { return None };
        if *c != Rational::ONE && *c != Rational::integer(-1) {
            return None;
        }
        if name.as_str() == x {
            of_x = Some(c.clone());
        } else {
            (of_a, a) = (Some(c.clone()), Some(name));
        }
    }
    let (of_x, of_a, a) = (of_x?, of_a?, a?);
    let function = form(&of_x, &of_a)?;
    let mut n = 0_i64;
    for (f, k) in &found.rest {
        if *f != var(x) {
            return None;
        }
        n = n.checked_add(*k)?;
    }
    let q = Poly::new(vec![of_a, Rational::ZERO, of_x])?;
    let (mut top, mut bottom) = (Poly::constant(Rational::ONE), Poly::constant(Rational::ONE));
    let t = Poly::new(vec![Rational::ZERO, Rational::ONE])?;
    times_power(if n > 0 { &mut top } else { &mut bottom }, &t, n.unsigned_abs())?;
    let even = (found.half + 1) / 2;
    times_power(if even > 0 { &mut top } else { &mut bottom }, &q, even.unsigned_abs())?;

    let a = Expr::Var(a);
    let size = Expr::call(Func::Abs, a.clone());
    let mut taken = free_vars(&found.radicand);
    taken.insert(x.to_string());
    let y = fresh_name(&taken).ok()?;
    let in_t = over_root(&top, &bottom, &q, &Expr::Var(y.clone()), x)?;
    let in_x = substitute(&in_t, x, &div(var(x), size.clone())).ok()?;
    let root = div(Expr::call(Func::Sqrt, found.radicand.clone()), size.clone());
    let in_x = substitute(&in_x, y.as_str(), &root).ok()?;
    let power = n.checked_add(found.half)?.checked_add(1)?;
    // |a| to an even power is a to it
    let outer = power_of(if power % 2 == 0 { a.clone() } else { size.clone() }, power);
    let integral = if power == 0 { in_x } else { mul(outer, in_x) };
    let step = substitution_step(x, Expr::int(0), size, function)?;
    let integral = scaled_by_root(integral, &found.scale);
    Some((Expr::guarded(integral, vec![Condition::NonZero(a)]), step))
}

/// The algebraic part of an answer, y·(Σ cᵢ/(a product of powers)), as it's found.
struct Algebraic {
    /// T: y·T.
    polynomial: Vec<Rational>,
    /// (r, m) → c: c·y/(x − r)ᵐ.
    poles: BTreeMap<(Rational, usize), Rational>,
    /// n → p: p·y/Qⁿ.
    powers: BTreeMap<usize, Poly>,
}

impl Algebraic {
    fn add_power(&mut self, n: usize, p: &Poly) -> Option<()> {
        let sum = self.powers.entry(n).or_insert_with(Poly::zero);
        *sum = sum.checked_add(p)?;
        Some(())
    }

    /// y·(all of it), over one denominator; where Q divides it, y/Q = 1/y.
    fn written(&self, q: &Poly, y: &Expr, x: &str) -> Option<Option<Expr>> {
        let mut pole_orders: BTreeMap<&Rational, usize> = BTreeMap::new();
        for ((r, m), c) in &self.poles {
            if !c.is_zero() {
                let order = pole_orders.entry(r).or_insert(0);
                *order = (*order).max(*m);
            }
        }
        let mut denominator = Poly::constant(Rational::ONE);
        for (r, m) in &pole_orders {
            let factor = Poly::new(vec![-*r, Rational::ONE])?;
            for _ in 0..*m {
                denominator = denominator.checked_mul(&factor)?;
            }
        }
        let highest = self.powers.iter().filter(|(_, p)| !p.is_zero()).map(|(n, _)| *n).max().unwrap_or(0);
        for _ in 0..highest {
            denominator = denominator.checked_mul(q)?;
        }
        let mut numerator = Poly::new(self.polynomial.clone())?.checked_mul(&denominator)?;
        for ((r, m), c) in &self.poles {
            if c.is_zero() {
                continue;
            }
            let factor = Poly::new(vec![-r, Rational::ONE])?;
            let mut over = denominator.clone();
            for _ in 0..*m {
                over = over.exact_quotient(&factor)?;
            }
            numerator = numerator.checked_add(&over.checked_scale(c)?)?;
        }
        for (n, p) in &self.powers {
            if p.is_zero() {
                continue;
            }
            let mut over = denominator.clone();
            for _ in 0..*n {
                over = over.exact_quotient(q)?;
            }
            numerator = numerator.checked_add(&over.checked_mul(p)?)?;
        }
        if numerator.is_zero() {
            return Some(None);
        }
        let common = numerator.gcd(&denominator)?;
        let mut numerator = numerator.exact_quotient(&common)?;
        let mut denominator = denominator.exact_quotient(&common)?;
        // Q = κ·Qₚ, so y/Qₚ = κ/y
        let (content, primitive) = q.primitive()?;
        let mut roots = 0_i64;
        while let Some(quotient) = denominator.exact_quotient(&primitive) {
            denominator = quotient;
            numerator = numerator.checked_scale(&content)?;
            roots += 1;
        }
        // whole coefficients above and below, one fraction in front
        let (top_content, numerator) = numerator.primitive()?;
        let (bottom_content, denominator) = denominator.primitive()?;
        let front = top_content.checked_div(&bottom_content)?;
        let (above, below) = (Rational::from(front.numer().clone()), Rational::from(front.denom().clone()));
        let mut top = poly_expr(&numerator, x)?;
        if roots == 0 {
            top = mul(top, y.clone());
        }
        let mut bottom = poly_expr(&denominator, x)?;
        if roots > 0 {
            // y/Qᵏ = y^(1 − 2k)
            bottom = mul(bottom, power_of(y.clone(), 2 * roots - 1));
        }
        if above != Rational::ONE {
            top = mul(rational(above), top);
        }
        if below != Rational::ONE {
            bottom = mul(rational(below), bottom);
        }
        Some(Some(if bottom == Expr::int(1) { top } else { div(top, bottom) }))
    }
}

/// ∫ top/(bottom·y) dx with y = √q (written `y`), by the design above. `None` when the
/// denominator has a factor that is neither linear nor q.
fn over_root(top: &Poly, bottom: &Poly, q: &Poly, y: &Expr, x: &str) -> Option<Expr> {
    let [_, b, a] = q.coeffs() else { return None };
    let delta = b
        .checked_mul(b)?
        .checked_sub(&Rational::integer(4).checked_mul(a)?.checked_mul(q.coeffs().first()?)?)?;
    let common = top.gcd(bottom)?;
    let top = top.exact_quotient(&common)?;
    let mut bottom = bottom.exact_quotient(&common)?;
    // S = polynomial + remainder/bottom
    let (polynomial, remainder) = top.div_rem(&bottom)?;
    let mut found = Algebraic { polynomial: Vec::new(), poles: BTreeMap::new(), powers: BTreeMap::new() };
    // q's own powers come off the denominator where q has no rational root (where it has,
    // they're poles like the others)
    let (_, primitive) = q.primitive()?;
    let mut j = 0;
    if delta.sqrt_exact().is_none() {
        while let Some(quotient) = bottom.exact_quotient(&primitive) {
            bottom = quotient;
            j += 1;
        }
    }
    let mut rest = remainder;
    if j > 0 {
        let mut power = Poly::constant(Rational::ONE);
        for _ in 0..j {
            power = power.checked_mul(&primitive)?;
        }
        // of_q·bottom + other·Qₚʲ = remainder
        let (of_q, other) = bottom.solve_bezout(&power, &rest)?;
        rest = other;
        // over Qʲ, written in powers of Q
        let content = q.primitive()?.0;
        let mut left = of_q.checked_scale(&content.pow(i32::try_from(j).ok()?)?)?;
        for i in 0..j {
            let (quotient, linear) = left.div_rem(q)?;
            left = quotient;
            over_a_power(&mut found, &linear, j - i, q, &delta)?;
        }
    }
    let polynomial_rest = polynomial_part(&mut found, &polynomial, q)?;
    let mut terms = Vec::new();
    if !rest.is_zero() {
        let factors = bottom.factor()?;
        let scale = factors.content.recip()?;
        let rest = rest.checked_scale(&scale)?;
        let monic = bottom.checked_scale(&scale)?;
        for (factor, k) in &factors.factors {
            let [c0, c1] = factor.coeffs() else { return None };
            let r = (-c0).checked_div(c1)?;
            let k = usize::try_from(*k).ok()?;
            // the other factors, made monic with it
            let linear = Poly::new(vec![-&r, Rational::ONE])?;
            let mut cofactor = monic.checked_scale(&monic.lead()?.recip()?)?;
            for _ in 0..k {
                cofactor = cofactor.exact_quotient(&linear)?;
            }
            let numerator = rest.checked_scale(&monic.lead()?.recip()?)?;
            let coefficients = expansion(&numerator, &cofactor, &r, k)?;
            let mu = pole_part(&mut found, &coefficients, &r, q)?;
            if !mu.is_zero() {
                terms.push(times(mu, simple_pole(&r, q, &delta, y, x)?));
            }
        }
    }
    if !polynomial_rest.is_zero() {
        terms.insert(0, times(polynomial_rest, reciprocal_root(q, y, x)?));
    }
    if let Some(algebraic) = found.written(q, y, x)? {
        terms.insert(0, algebraic);
    }
    terms.into_iter().reduce(add)
}

fn times(c: Rational, e: Expr) -> Expr {
    if c == Rational::ONE { e } else { mul(rational(c), e) }
}

/// ∫ (αx + β)/(Qⁿ·y): αx + β = α/(2a)·Q′ + β′; ∫ Q′/y^(2n+1) = −2/((2n − 1)·y^(2n−1)), and
/// with Iₙ = ∫ 1/y^(2n+1), Iₙ = −2/((2n − 1)Δ)·(Q′·y/Qⁿ + 4a(n − 1)·Iₙ₋₁), which ends at
/// n = 1. (y^(1−2n) = y/Qⁿ.)
fn over_a_power(found: &mut Algebraic, linear: &Poly, n: usize, q: &Poly, delta: &Rational) -> Option<()> {
    let [_, b, a] = q.coeffs() else { return None };
    let at = |k: usize| linear.coeffs().get(k).cloned().unwrap_or(Rational::ZERO);
    let (beta, alpha) = (at(0), at(1));
    let odd = |m: usize| Rational::integer(2 * i128::try_from(m).unwrap_or(0) - 1);
    let first = (-&alpha).checked_div(&a.checked_mul(&odd(n))?)?;
    found.add_power(n, &Poly::constant(first))?;
    let mut c =
        beta.checked_sub(&alpha.checked_mul(b)?.checked_div(&a.checked_mul(&Rational::integer(2))?)?)?;
    let slope = q.derivative()?;
    for m in (1..=n).rev() {
        let s = c.checked_mul(&Rational::integer(-2))?.checked_div(&odd(m).checked_mul(delta)?)?;
        found.add_power(m, &slope.checked_scale(&s)?)?;
        let four_a = a.checked_mul(&Rational::integer(4))?;
        c = s.checked_mul(&four_a)?.checked_mul(&Rational::integer(i128::try_from(m - 1).ok()?))?;
    }
    Some(())
}

/// ∫ P/y = T·y + λ ∫ 1/y, from the top: d/dx(x^(m−1)·y) = (a·m·xᵐ + b(m − ½)x^(m−1) +
/// c(m − 1)x^(m−2))/y. λ.
fn polynomial_part(found: &mut Algebraic, p: &Poly, q: &Poly) -> Option<Rational> {
    let [c, b, a] = q.coeffs() else { return None };
    let mut left = p.coeffs().to_vec();
    let mut t = vec![Rational::ZERO; left.len().saturating_sub(1)];
    for m in (1..left.len()).rev() {
        let whole = i128::try_from(m).ok()?;
        let s = left[m].checked_div(&a.checked_mul(&Rational::integer(whole))?)?;
        let middle = b.checked_mul(&Rational::new(2 * whole - 1, 2)?)?;
        left[m - 1] = left[m - 1].checked_sub(&s.checked_mul(&middle)?)?;
        if m >= 2 {
            let low = c.checked_mul(&Rational::integer(whole - 1))?;
            left[m - 2] = left[m - 2].checked_sub(&s.checked_mul(&low)?)?;
        }
        t[m - 1] = s;
    }
    found.polynomial = t;
    Some(left.first().cloned().unwrap_or(Rational::ZERO))
}

/// The first k coefficients of top/cofactor in powers of w = x − r: top/(wᵏ·cofactor) has
/// Σ cⱼ/w^(k−j) as its part at r. In order of the power below, c₁/w first.
fn expansion(top: &Poly, cofactor: &Poly, r: &Rational, k: usize) -> Option<Vec<Rational>> {
    let shift = Poly::new(vec![r.clone(), Rational::ONE])?;
    let (top, below) = (composed(top, &shift)?, composed(cofactor, &shift)?);
    let at = |p: &Poly, i: usize| p.coeffs().get(i).cloned().unwrap_or(Rational::ZERO);
    let mut series: Vec<Rational> = Vec::with_capacity(k);
    for j in 0..k {
        let mut c = at(&top, j);
        for i in 1..=j {
            c = c.checked_sub(&at(&below, i).checked_mul(&series[j - i])?)?;
        }
        series.push(c.checked_div(&at(&below, 0))?);
    }
    series.reverse();
    Some(series)
}

/// ∫ Σ cₙ/((x − r)ⁿ·y), cₙ in `coefficients` from n = 1: the algebraic terms, and μ, what's
/// left of ∫ 1/((x − r)·y). With q₀ = Q(r), q₁ = Q′(r):
/// d/dx(y/(x−r)ᵐ) = [−m·q₀/(x−r)^(m+1) + q₁(½ − m)/(x−r)ᵐ + a(1 − m)/(x−r)^(m−1)]/y.
fn pole_part(found: &mut Algebraic, coefficients: &[Rational], r: &Rational, q: &Poly) -> Option<Rational> {
    let a = q.lead()?;
    let (q0, q1) = (q.eval(r)?, q.derivative()?.eval(r)?);
    let mut left = vec![Rational::ZERO];
    left.extend_from_slice(coefficients);
    let lowest = if q0.is_zero() { 1 } else { 2 };
    for n in (lowest..left.len()).rev() {
        let m = if q0.is_zero() { n } else { n - 1 };
        let whole = i128::try_from(m).ok()?;
        let half_less = q1.checked_mul(&Rational::new(1 - 2 * whole, 2)?)?;
        let below = a.checked_mul(&Rational::integer(1 - whole))?;
        let t = if q0.is_zero() {
            left[n].checked_div(&half_less)?
        } else {
            let top = (-&q0).checked_mul(&Rational::integer(whole))?;
            let t = left[n].checked_div(&top)?;
            left[m] = left[m].checked_sub(&t.checked_mul(&half_less)?)?;
            t
        };
        if m >= 2 {
            left[m - 1] = left[m - 1].checked_sub(&t.checked_mul(&below)?)?;
        }
        let sum = found.poles.entry((r.clone(), m)).or_insert(Rational::ZERO);
        *sum = sum.checked_add(&t)?;
    }
    Some(if q0.is_zero() { Rational::ZERO } else { left.get(1).cloned().unwrap_or(Rational::ZERO) })
}

/// ∫ dx/√Q for Q = a(x − m)² + k.
fn reciprocal_root(q: &Poly, y: &Expr, x: &str) -> Option<Expr> {
    let [_, b, a] = q.coeffs() else { return None };
    let m = (-b).checked_div(&a.checked_mul(&Rational::integer(2))?)?;
    let k = q.eval(&m)?;
    let from_m = if m.is_zero() { var(x) } else { add(var(x), rational(-&m)) };
    let size = sqrt_of(if a.signum() < 0 { -a } else { a.clone() });
    let over_size = |e: Expr| if size == Expr::int(1) { e } else { div(e, size.clone()) };
    let function = form(a, &k)?;
    let found = if function == Func::Sin {
        Expr::call(Func::Asin, mul(from_m, sqrt_of((-a).checked_div(&k)?)))
    } else if function == Func::Tan {
        Expr::call(Func::Asinh, mul(from_m, sqrt_of(a.checked_div(&k)?)))
    } else {
        let root = if size == Expr::int(1) { y.clone() } else { div(y.clone(), size.clone()) };
        Expr::call(Func::Ln, Expr::call(Func::Abs, add(from_m, root)))
    };
    Some(over_size(found))
}

/// ∫ dx/((x − r)·√Q), with q₀ = Q(r) ≠ 0 and N = q₀ + q₁(x − r)/2:
///
/// ```text
/// q₀ > 0            −ln|(N + √q₀·y)/(x − r)|/√q₀
/// q₀ < 0, q₁ = 0    atan(y/√−q₀)/√−q₀
/// q₀ < 0            asin(N/(√(Δ/4)·|x − r|))/√−q₀
/// ```
///
/// Each holds on both sides of r.
fn simple_pole(r: &Rational, q: &Poly, delta: &Rational, y: &Expr, x: &str) -> Option<Expr> {
    let (q0, q1) = (q.eval(r)?, q.derivative()?.eval(r)?);
    let from_r = if r.is_zero() { var(x) } else { add(var(x), rational(-r)) };
    let half = q1.checked_mul(&Rational::new(1, 2)?)?;
    let n = if half.is_zero() {
        rational(q0.clone())
    } else {
        add(times(half.clone(), from_r.clone()), rational(q0.clone()))
    };
    let s = sqrt_of(if q0.signum() < 0 { -&q0 } else { q0.clone() });
    let over_s = |e: Expr| if s == Expr::int(1) { e } else { div(e, s.clone()) };
    let times_s = |e: Expr| if s == Expr::int(1) { e } else { mul(s.clone(), e) };
    Some(if q0.signum() > 0 {
        let inside = div(add(n, times_s(y.clone())), from_r);
        Expr::negate(over_s(Expr::call(Func::Ln, Expr::call(Func::Abs, inside))))
    } else if half.is_zero() {
        over_s(Expr::call(Func::Atan, over_s(y.clone())))
    } else {
        let width = sqrt_of(delta.checked_div(&Rational::integer(4))?);
        let below = Expr::call(Func::Abs, from_r);
        let below = if width == Expr::int(1) { below } else { mul(width, below) };
        over_s(Expr::call(Func::Asin, div(n, below)))
    })
}
