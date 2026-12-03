//! Polynomials in one variable (docs/design/cas/c2-polynomials.md, C2b; generic since I3b,
//! docs/design/cas/i3-risch.md): the type the algorithms that *divide* polynomials work in
//! (gcd and square-free parts here; rational roots, factoring and partial fractions in
//! C2c–C2e; resultants for the Risch algorithm, I3c on). Adding and multiplying out happen
//! in `Canon`, which is already a many-variable polynomial; a `Poly` is the dense view of
//! one in a single atom, where a plain list of coefficients is the easiest thing to picture:
//!
//! ```text
//! 3x² − 1   →  [−1, 0, 3]     (lowest power first)
//! 0         →  []             (no trailing zeros, so equal polynomials are equal values)
//! ```
//!
//! The coefficients are any `Field` (exact/field.rs): `Poly` alone is `Poly<Rational>`,
//! the CAS's polynomials; `Poly<ModP>` is the modular gcd's work modulo a prime. What works
//! in any field is written once (`impl<K: Field> Poly<K>`: arithmetic, division, Euclid's
//! gcd, subresultants); what needs fractions (primitive parts, the modular gcd, Yun's
//! square-free factoring, `Canon`) is in `impl Poly`.
//!
//! Exact or nothing, like `Rational`: an operation returns `None` when a coefficient (or a
//! step on the way to one) doesn't fit, never a wrong answer, and each caller says what
//! that means (for `factor`: that part stays unfactored).
//!
//! Bounded: the degree is at most `MAX_POLY_DEGREE` (every way of making a `Poly` refuses
//! past it); Euclid's algorithm and the subresultants take at most one round per degree,
//! and spend at most `MAX_SEQUENCE_WORK`, since over ℚ their numbers grow every round; the
//! modular gcd tries at most `modular::MAX_PRIMES` primes, and Yun's algorithm takes at
//! most one gcd per degree.

use crate::cas::canon::Canon;
use crate::cas::modular::{self, Crt};
use crate::exact::{Field, ModP, Rational};

/// The highest degree a `Poly` may have.
pub const MAX_POLY_DEGREE: usize = 1_000;

/// The most `Poly::work` one Euclid's gcd or subresultant sequence may spend, its rounds
/// added up; past it, `None`. Measured in a debug build on dense random inputs: over ℚ,
/// subresultants reach about degree 200 (coefficients of 1 900 bits) and Euclid about
/// degree 45 (its remainders are fractions, which `Rational::size` prices higher); at
/// degree 1 000 either gives up within 2 and 4 s. Modulo a prime nothing grows, and degree
/// 1 000 takes about half of it, so the modular gcd never stops here.
pub const MAX_SEQUENCE_WORK: usize = 1_000_000;

/// A polynomial with coefficients in a field `K`, lowest power first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poly<K = Rational> {
    /// Never a trailing zero (the zero polynomial is empty), at most `MAX_POLY_DEGREE + 1` long.
    coeffs: Vec<K>,
}

/// A square-free factoring: p = content · s₁ · s₂² · s₃³ ⋯, where `parts[i]` is sᵢ₊₁.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquareFree {
    pub content: Rational,
    /// Each primitive (see `Poly::primitive`), with no repeated roots, and no two sharing a
    /// root. A multiplicity no root has is the polynomial 1; the last part is never 1. Empty
    /// when p is a number.
    pub parts: Vec<Poly>,
}

/// The subresultant sequence of A and B and their resultant (`Poly::subresultants`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subresultants<K> {
    /// res(A, B): 0 exactly when A and B share a root.
    pub resultant: K,
    /// R₀ = A, R₁ = B, then each Rᵢ₊₁ the remainder of the two before it, scaled so that
    /// it is a subresultant of A and B (Bronstein §1.5); the last is their gcd, up to a
    /// constant factor. No zero polynomial in it.
    pub sequence: Vec<Poly<K>>,
}

impl<K: Field> Poly<K> {
    /// The polynomial with these coefficients, lowest power first (trailing zeros dropped).
    /// `None` when its degree is past `MAX_POLY_DEGREE`.
    #[must_use]
    pub fn new(mut coeffs: Vec<K>) -> Option<Poly<K>> {
        while coeffs.last().is_some_and(|c| c.is_zero()) {
            coeffs.pop();
        }
        (coeffs.len() <= MAX_POLY_DEGREE + 1).then_some(Poly { coeffs })
    }

    #[must_use]
    pub fn zero() -> Poly<K> {
        Poly { coeffs: Vec::new() }
    }

    /// The number `c`, as a polynomial of degree 0 (or the zero polynomial).
    pub fn constant(c: K) -> Poly<K> {
        Poly::new(vec![c]).expect("degree 0 is within the limit")
    }

    /// The coefficients, lowest power first, with no trailing zeros.
    #[must_use]
    pub fn coeffs(&self) -> &[K] {
        &self.coeffs
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    /// `None` for the zero polynomial (whose degree isn't a number).
    #[must_use]
    pub fn degree(&self) -> Option<usize> {
        self.coeffs.len().checked_sub(1)
    }

    /// The coefficient of the highest power; `None` for the zero polynomial.
    #[must_use]
    pub fn lead(&self) -> Option<K> {
        self.coeffs.last().cloned()
    }

    /// The largest `Field::size` of a coefficient (at least 1): what one step of
    /// arithmetic on the coefficients costs, in steps on i128s (I3a: so a bound on work
    /// counts big coefficients as the slower work they are).
    pub fn size(&self) -> usize {
        self.coeffs.iter().map(Field::size).max().unwrap_or(1)
    }

    /// What one evaluation or division by this costs, in steps on i128s: a step per
    /// coefficient, each `size`² (fractions are reduced by a gcd, which takes about that
    /// many: Euclid's steps times the length of each).
    #[must_use]
    pub fn work(&self) -> usize {
        let size = self.size();
        self.coeffs.len().max(1).saturating_mul(size.saturating_mul(size))
    }

    #[must_use]
    pub fn checked_add(&self, other: &Poly<K>) -> Option<Poly<K>> {
        let (long, short) =
            if self.coeffs.len() >= other.coeffs.len() { (self, other) } else { (other, self) };
        let mut sum = long.coeffs.clone();
        for (s, c) in sum.iter_mut().zip(&short.coeffs) {
            *s = s.checked_add(c)?;
        }
        Poly::new(sum)
    }

    #[must_use]
    pub fn checked_sub(&self, other: &Poly<K>) -> Option<Poly<K>> {
        self.checked_add(&-other.clone())
    }

    /// `None` when a coefficient overflows, or the degree would pass `MAX_POLY_DEGREE`.
    #[must_use]
    pub fn checked_mul(&self, other: &Poly<K>) -> Option<Poly<K>> {
        let (Some(m), Some(n), Some(lead)) = (self.degree(), other.degree(), self.lead()) else {
            return Some(Poly::zero());
        };
        if m + n > MAX_POLY_DEGREE {
            return None;
        }
        let mut product = vec![lead.zero(); m + n + 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            for (j, b) in other.coeffs.iter().enumerate() {
                product[i + j] = product[i + j].checked_add(&a.checked_mul(b)?)?;
            }
        }
        Poly::new(product)
    }

    /// k·p.
    pub fn checked_scale(&self, k: &K) -> Option<Poly<K>> {
        let mut scaled = Vec::with_capacity(self.coeffs.len());
        for c in &self.coeffs {
            scaled.push(c.checked_mul(k)?);
        }
        Poly::new(scaled)
    }

    /// The quotient q and remainder r of dividing by `divisor` = b: self = b·q + r with r
    /// zero or of lower degree than b. Exact, since a field's numbers divide. `None` when b
    /// is 0, or on overflow.
    #[must_use]
    pub fn div_rem(&self, divisor: &Poly<K>) -> Option<(Poly<K>, Poly<K>)> {
        let (db, lead) = (divisor.degree()?, divisor.lead()?);
        let Some(da) = self.degree().filter(|&da| da >= db) else {
            return Some((Poly::zero(), self.clone()));
        };
        let inverse = lead.one().checked_div(&lead)?;
        let mut rem = self.coeffs.clone();
        let mut quotient = vec![lead.zero(); da - db + 1];
        // long division, highest power first: each round clears rem's top coefficient
        for i in (0..=da - db).rev() {
            let q = rem[i + db].checked_mul(&inverse)?;
            for (j, b) in divisor.coeffs.iter().enumerate() {
                rem[i + j] = rem[i + j].checked_sub(&q.checked_mul(b)?)?;
            }
            quotient[i] = q;
        }
        rem.truncate(db); // the top da − db + 1 are exactly 0 now
        Some((Poly::new(quotient)?, Poly::new(rem)?))
    }

    #[must_use]
    pub fn derivative(&self) -> Option<Poly<K>> {
        let mut d = Vec::with_capacity(self.coeffs.len());
        for (k, c) in self.coeffs.iter().enumerate().skip(1) {
            d.push(c.times(i64::try_from(k).ok()?)?);
        }
        Poly::new(d)
    }

    /// The value at `x` (Horner's rule).
    pub fn eval(&self, x: &K) -> Option<K> {
        let mut value = x.zero();
        for c in self.coeffs.iter().rev() {
            value = value.checked_mul(x)?.checked_add(c)?;
        }
        Some(value)
    }

    /// The polynomial of degree below `points.len()` through the points (xᵢ, yᵢ), the xᵢ
    /// different, in Newton's form: h = 0, then for each point h + q·(y − h(x))/q(x), with
    /// q the product of (t − x) over the points before, which is 0 at each of them, so h
    /// keeps their values. `None` for two equal xᵢ, more than `MAX_POLY_DEGREE` + 1 points,
    /// or past a bound. I3e2 evaluates a resultant at numbers and reads it back this way.
    pub fn interpolate(points: &[(K, K)]) -> Option<Poly<K>> {
        if points.len() > MAX_POLY_DEGREE + 1 {
            return None;
        }
        let Some((x, _)) = points.first() else { return Some(Poly::zero()) };
        let (mut h, mut q) = (Poly::zero(), Poly::constant(x.one()));
        for (x, y) in points {
            let correction = y.checked_sub(&h.eval(x)?)?.checked_div(&q.eval(x)?)?;
            h = h.checked_add(&q.checked_scale(&correction)?)?;
            q = q.checked_mul(&Poly::new(vec![x.negate(), x.one()])?)?;
        }
        Some(h)
    }

    /// self/divisor when it divides exactly; `None` when it doesn't, or past a bound.
    #[must_use]
    pub fn exact_quotient(&self, divisor: &Poly<K>) -> Option<Poly<K>> {
        let (q, r) = self.div_rem(divisor)?;
        r.is_zero().then_some(q)
    }

    /// The same polynomial divided by its lead, so the lead is 1 (0 stays 0).
    #[must_use]
    pub fn monic(&self) -> Option<Poly<K>> {
        let Some(lead) = self.lead() else { return Some(Poly::zero()) };
        self.checked_scale(&lead.one().checked_div(&lead)?)
    }

    /// The monic greatest common divisor, by Euclid's algorithm: gcd(0, 0) is 0, and
    /// polynomials with no common factor have gcd 1. Over the rationals the numbers on the
    /// way grow far past the answer's, so `Poly<Rational>` has its own `gcd`, by primes,
    /// which runs this one modulo each prime.
    #[must_use]
    pub fn monic_gcd(&self, other: &Poly<K>) -> Option<Poly<K>> {
        let (mut a, mut b) = (self.clone(), other.clone());
        // each round lowers b's degree (or ends), so it ends within MAX_POLY_DEGREE + 2 rounds
        let mut spent = 0;
        for _ in 0..MAX_POLY_DEGREE + 2 {
            if b.is_zero() {
                return a.monic();
            }
            spent = charge(spent, &a)?;
            let (_, r) = a.div_rem(&b)?;
            (a, b) = (b, r);
        }
        unreachable!("Euclid's algorithm lowers the degree every round")
    }

    /// The half-extended Euclidean algorithm (Bronstein §1.3): (s, g) with g the monic gcd
    /// of self = a and b, and s·a ≡ g modulo b. Bounded as `monic_gcd`. `None` when a is 0,
    /// or past the bounds.
    #[must_use]
    pub fn half_gcdex(&self, b: &Poly<K>) -> Option<(Poly<K>, Poly<K>)> {
        let one = Poly::constant(self.lead()?.one());
        // a₀ = s₀·a (mod b) and a₁ = s₁·a (mod b), all the way down
        let (mut a0, mut a1) = (self.clone(), b.clone());
        let (mut s0, mut s1) = (one, Poly::zero());
        let mut spent = 0;
        for _ in 0..MAX_POLY_DEGREE + 2 {
            if a1.is_zero() {
                let inverse = a0.lead()?.one().checked_div(&a0.lead()?)?;
                return Some((s0.checked_scale(&inverse)?, a0.checked_scale(&inverse)?));
            }
            spent = charge(spent, &a0)?;
            let (q, r) = a0.div_rem(&a1)?;
            let s = s0.checked_sub(&q.checked_mul(&s1)?)?;
            (a0, a1, s0, s1) = (a1, r, s1, s);
        }
        unreachable!("Euclid's algorithm lowers the degree every round")
    }

    /// s and t with s·a + t·b = c and s of lower degree than b (or 0), for a = self, when c
    /// is a multiple of gcd(a, b) (Bronstein §1.3, ExtendedEuclidean): the partial-fraction
    /// step of Hermite reduction. `None` when c isn't, a or b is 0, or past the bounds.
    #[must_use]
    pub fn solve_bezout(&self, b: &Poly<K>, c: &Poly<K>) -> Option<(Poly<K>, Poly<K>)> {
        let (s, g) = self.half_gcdex(b)?;
        let (q, r) = c.div_rem(&g)?;
        if !r.is_zero() {
            return None;
        }
        let mut s = s.checked_mul(&q)?;
        if s.degree() >= b.degree() {
            s = s.div_rem(b)?.1;
        }
        let (t, r) = c.checked_sub(&s.checked_mul(self)?)?.div_rem(b)?;
        r.is_zero().then_some((s, t))
    }

    /// The pseudo-remainder: what's left of lead(b)^(deg a − deg b + 1)·a divided by b,
    /// the remainder with no division by b's lead (Bronstein §1.4). For a < b in degree, a.
    #[must_use]
    pub fn pseudo_rem(&self, b: &Poly<K>) -> Option<Poly<K>> {
        let (Some(da), Some(db), Some(lead)) = (self.degree(), b.degree(), b.lead()) else {
            return if b.is_zero() { None } else { Some(Poly::zero()) };
        };
        if da < db {
            return Some(self.clone());
        }
        let scale = lead.power(i64::try_from(da - db + 1).ok()?)?;
        Some(self.checked_scale(&scale)?.div_rem(b)?.1)
    }

    /// The resultant of self and `other`: 0 exactly when they share a root (over every
    /// field holding K), and otherwise lead(A)^deg B·Π B(α) over A's roots α. 0 when
    /// either is 0 (`None` when both are: there's no coefficient to take K's 0 from). By
    /// `subresultants`, with A and B swapped when A is the lower degree
    /// (res(A, B) = (−1)^(deg A·deg B)·res(B, A)). `None` on overflow.
    #[must_use]
    pub fn resultant(&self, other: &Poly<K>) -> Option<K> {
        match (self.degree(), other.degree()) {
            (Some(m), Some(n)) if m >= n => Some(self.subresultants(other)?.resultant),
            (Some(m), Some(n)) => {
                let swapped = other.subresultants(self)?.resultant;
                Some(if m * n % 2 == 1 { swapped.negate() } else { swapped })
            }
            _ => self.lead().or_else(|| other.lead()).map(|c| c.zero()),
        }
    }

    /// The subresultant sequence and the resultant of A = self and B, for B ≠ 0 and
    /// deg A ≥ deg B, by Bronstein's algorithm SubResultant (§1.5; Collins and Brown's
    /// subresultant PRS). Each remainder is divided by a factor βᵢ known in advance, which
    /// keeps the Rᵢ the subresultants of A and B: over ℚ[z] (I3c's Lazard–Rioboo–Trager)
    /// they are polynomials in z, not fractions, and their degrees in z stay small.
    ///
    /// ```text
    /// R₀ = A, R₁ = B, γ₁ = −1, δ₁ = deg A − deg B, β₁ = (−1)^(δ₁+1)
    /// while Rᵢ ≠ 0:   rᵢ = lead(Rᵢ),  Rᵢ₊₁ = prem(Rᵢ₋₁, Rᵢ)/βᵢ,  i += 1
    ///                 γᵢ = (−rᵢ₋₁)^δᵢ₋₁ · γᵢ₋₁^(1−δᵢ₋₁),  δᵢ = deg Rᵢ₋₁ − deg Rᵢ,
    ///                 βᵢ = −rᵢ₋₁·γᵢ^δᵢ
    /// the last nonzero Rₖ: deg Rₖ > 0 → res = 0 (a common factor);
    ///                      deg Rₖ₋₁ = 1 → res = Rₖ;
    /// else res = s·c·Rₖ^deg Rₖ₋₁, with c = Π (βⱼ/rⱼ^(1+δⱼ))^deg Rⱼ · rⱼ^(deg Rⱼ₋₁ − deg Rⱼ₊₁)
    /// and s = −1 to the number of j with deg Rⱼ₋₁ and deg Rⱼ both odd (j = 1 … k−1)
    /// ```
    ///
    /// Why it holds: each pseudo-remainder is, up to a factor, the next subresultant
    /// (the fundamental theorem of subresultants, Bronstein Theorem 1.5.1), and γ and β are
    /// that factor, worked out from the leads so far. Bounded: deg B + 1 rounds at most.
    /// `None` when B is 0, deg A < deg B, or on overflow.
    #[must_use]
    pub fn subresultants(&self, b: &Poly<K>) -> Option<Subresultants<K>> {
        let (da, db) = (self.degree()?, b.degree()?);
        if da < db {
            return None;
        }
        let one = b.lead()?.one();
        let minus_one = one.negate();
        let degree =
            |p: &Poly<K>| i64::try_from(p.degree().expect("no zero in the sequence")).expect("small");
        let mut r = vec![self.clone(), b.clone()];
        // leads rᵢ, δᵢ and βᵢ, indexed from 1 like Bronstein's (index 0 unused)
        let (mut leads, mut deltas, mut betas) = (vec![one.clone()], vec![0], vec![one.clone()]);
        let mut gamma = minus_one.clone();
        let mut delta = i64::try_from(da - db).ok()?;
        let mut beta = minus_one.power(delta + 1)?;
        // one round per remainder, each of lower degree: at most deg B + 1
        let mut spent = 0;
        for i in 1..=db + 1 {
            let lead = r[i].lead().expect("no zero in the sequence");
            leads.push(lead.clone());
            deltas.push(delta);
            betas.push(beta.clone());
            if r[i].degree() == Some(0) {
                // the remainder by a constant is 0: working it out multiplies by the constant's
                // powers for nothing, which over a tower took 14 s of fraction arithmetic (I3e2)
                break;
            }
            spent = charge(spent, &r[i - 1])?;
            let next = r[i - 1].pseudo_rem(&r[i])?.checked_scale(&one.checked_div(&beta)?)?;
            if next.is_zero() {
                break;
            }
            r.push(next);
            // for round i + 1, from rᵢ and δᵢ
            gamma = lead.negate().power(delta)?.checked_mul(&gamma.power(1 - delta)?)?;
            delta = degree(&r[i]) - degree(&r[i + 1]);
            beta = lead.negate().checked_mul(&gamma.power(delta)?)?;
        }
        let k = r.len() - 1;
        let last = &r[k];
        let resultant = if degree(last) > 0 {
            last.lead()?.zero()
        } else if degree(&r[k - 1]) == 1 {
            last.lead()?
        } else {
            let mut sign = one.clone();
            let mut c = one.clone();
            for j in 1..k {
                if degree(&r[j - 1]) % 2 == 1 && degree(&r[j]) % 2 == 1 {
                    sign = sign.negate();
                }
                let ratio = betas[j].checked_div(&leads[j].power(1 + deltas[j])?)?;
                c = c
                    .checked_mul(&ratio.power(degree(&r[j]))?)?
                    .checked_mul(&leads[j].power(degree(&r[j - 1]) - degree(&r[j + 1]))?)?;
            }
            sign.checked_mul(&c)?.checked_mul(&last.lead()?.power(degree(&r[k - 1]))?)?
        };
        Some(Subresultants { resultant, sequence: r })
    }
}

impl Poly {
    /// `canon` as a polynomial in `x`, which must be one atom alone: a variable, or any
    /// other atom (`sin(x)`, C2 decision 8). `None` unless every term is an exact number
    /// times a whole, non-negative power of `x`, and the degree is at most `MAX_POLY_DEGREE`.
    #[must_use]
    pub fn of(canon: &Canon, x: &Canon) -> Option<Poly> {
        let pairs = canon.coefficients_in(x)?;
        let degree = pairs.iter().map(|&(k, _)| k).max().unwrap_or(0);
        let degree = usize::try_from(degree).ok().filter(|&d| d <= MAX_POLY_DEGREE)?;
        let mut coeffs = vec![Rational::ZERO; degree + 1];
        for (k, c) in pairs {
            coeffs[k as usize] = c; // k ≤ degree, checked above
        }
        Poly::new(coeffs)
    }

    /// Back to a canonical form in `x` (`None` when `x` isn't one atom alone).
    #[must_use]
    pub fn to_canon(&self, x: &Canon) -> Option<Canon> {
        Canon::from_coefficients(x, &self.coeffs)
    }

    /// The content c and primitive part q, with p = c·q: q has whole coefficients with no
    /// common factor and a positive lead (so the sign is c's). For p = 0 both are 0.
    /// The content of a/b, c/d, … is gcd(a, c, …)/lcm(b, d, …), the numerators and
    /// denominators being in lowest terms.
    #[must_use]
    pub fn primitive(&self) -> Option<(Rational, Poly)> {
        let Some(lead) = self.lead() else { return Some((Rational::ZERO, Poly::zero())) };
        let magnitude = Rational::content(&self.coeffs)?; // > 0: the lead isn't 0
        let content = if lead.signum() < 0 { -magnitude } else { magnitude };
        let mut part = Vec::with_capacity(self.coeffs.len());
        for c in &self.coeffs {
            part.push(c.checked_div(&content)?);
        }
        Some((content, Poly::new(part)?))
    }

    /// The greatest common divisor, primitive (whole coprime coefficients, positive lead):
    /// gcd(0, 0) is 0, and polynomials with no common factor have gcd 1. Worked out modulo
    /// primes (`gcd_by_primes`), so the numbers on the way stay the size of the answer.
    /// `None` when the answer or the check of it doesn't fit.
    #[must_use]
    pub fn gcd(&self, other: &Poly) -> Option<Poly> {
        let (a, b) = (self.primitive()?.1, other.primitive()?.1);
        match (a.degree(), b.degree()) {
            (None, _) => Some(b),
            (_, None) => Some(a),
            (Some(0), _) | (_, Some(0)) => Some(Poly::constant(Rational::ONE)),
            _ => a.gcd_by_primes(&b),
        }
    }

    /// The gcd of two primitive polynomials of degree at least 1, by Brown's modular
    /// algorithm (how Maple, Mathematica and FLINT do it; docs/design/numbers.md, O4b):
    ///
    /// 1. Modulo a prime p that divides neither lead, take the gcd by Euclid's algorithm
    ///    (`monic_gcd` over `ModP`: exact there, and nothing grows). Its degree is at least
    ///    the true gcd's, since the true gcd still divides both modulo p.
    /// 2. Scale it to have lead γ = gcd(the leads): the true gcd times γ/(its lead) has
    ///    whole coefficients and lead γ, so this is that polynomial modulo p, whatever p.
    /// 3. Rebuild the coefficients from several primes (Chinese remainders), keeping the
    ///    primes of the lowest degree seen (a higher one is unlucky: the inputs share more
    ///    modulo that p than over the rationals). Degree 0 anywhere: the gcd is 1.
    /// 4. After each prime, the primitive part of what's rebuilt is a candidate; it's the
    ///    gcd when it divides both. (It has the lowest degree seen, which is at least the
    ///    true gcd's; a common divisor of that degree is the gcd.)
    ///
    /// `None` when `MAX_PRIMES` primes don't give a candidate that divides both: its
    /// coefficients or the check overflow.
    fn gcd_by_primes(&self, other: &Poly) -> Option<Poly> {
        let leads = [self.lead()?.numer().clone(), other.lead()?.numer().clone()];
        let gamma = leads[0].gcd(&leads[1]);
        // the lowest degree seen, and the gcd's coefficients rebuilt from its primes
        let mut lowest: Option<(usize, Crt)> = None;
        for p in modular::primes().take(modular::MAX_PRIMES) {
            if leads.iter().any(|lead| ModP::of(lead, p).is_zero()) {
                continue; // the degree drops modulo p: no use
            }
            // γ isn't 0 modulo p: it divides a lead p doesn't
            let g = self.modulo(p).monic_gcd(&other.modulo(p))?.checked_scale(&ModP::of(&gamma, p))?;
            let degree = g.degree().expect("the gcd of two nonzero polynomials isn't 0");
            if degree == 0 {
                return Some(Poly::constant(Rational::ONE));
            }
            let residues: Vec<u64> = g.coeffs().iter().map(|c| c.value()).collect();
            match lowest.as_mut() {
                Some((d, _)) if degree > *d => continue, // unlucky
                Some((d, crt)) if degree == *d => crt.add(&residues, p)?,
                _ => lowest = Some((degree, Crt::new(&residues, p))),
            }
            let (_, crt) = lowest.as_ref().expect("set above");
            let rebuilt = Poly::new(crt.symmetric().into_iter().map(Rational::from).collect())?;
            let candidate = rebuilt.primitive()?.1;
            // a check that overflows isn't a no: the next prime may give the same candidate
            if candidate.divides(self) == Some(true) && candidate.divides(other) == Some(true) {
                return Some(candidate);
            }
        }
        None
    }

    /// The polynomial modulo a prime p; its coefficients must be whole.
    fn modulo(&self, p: u64) -> Poly<ModP> {
        let whole = |c: &Rational| {
            assert!(c.is_integer(), "only whole coefficients are reduced modulo p");
            ModP::of(c.numer(), p)
        };
        Poly::new(self.coeffs.iter().map(whole).collect()).expect("no higher degree than self's")
    }

    /// Whether self (primitive, not 0) divides `p` (whole coefficients) exactly: long
    /// division, stopping at the first quotient coefficient that isn't whole (by Gauss's
    /// lemma a primitive factor of a whole polynomial leaves a whole quotient). `None`
    /// on overflow.
    fn divides(&self, p: &Poly) -> Option<bool> {
        let (db, lead) = (self.degree()?, self.lead()?);
        let Some(dp) = p.degree() else { return Some(true) };
        if dp < db {
            return Some(false);
        }
        let mut rem = p.coeffs.clone();
        for i in (0..=dp - db).rev() {
            let q = rem[i + db].checked_div(&lead)?;
            if !q.is_integer() {
                return Some(false);
            }
            for (j, b) in self.coeffs.iter().enumerate() {
                rem[i + j] = rem[i + j].checked_sub(&q.checked_mul(b)?)?;
            }
        }
        Some(rem[..db].iter().all(|c| c.is_zero()))
    }

    /// The square-free factoring p = c · s₁ · s₂² · s₃³ ⋯ (see `SquareFree`), by Yun's
    /// algorithm: g = gcd(p, p′) holds each repeated root once less, so p/g has every root
    /// once, and gcds with what's left split it up by multiplicity. `None` on overflow.
    #[must_use]
    pub fn square_free(&self) -> Option<SquareFree> {
        let (content, p) = self.primitive()?;
        if p.degree().is_none_or(|d| d == 0) {
            return Some(SquareFree { content, parts: Vec::new() });
        }
        let dp = p.derivative()?;
        let g = p.gcd(&dp)?;
        // b: every root not yet assigned, once; d: what tells which have multiplicity i
        let mut b = p.divided_by(&g)?;
        let mut d = dp.divided_by(&g)?.checked_sub(&b.derivative()?)?;
        let mut parts = Vec::new();
        // each round takes the roots of one multiplicity, at most deg p of them
        for _ in 0..=MAX_POLY_DEGREE {
            if b.degree() == Some(0) {
                // parts are primitive with positive leads, so their product is too (Gauss's
                // lemma): it's p itself, and the content is p's
                return Some(SquareFree { content, parts });
            }
            let a = b.gcd(&d)?;
            b = b.divided_by(&a)?;
            d = d.divided_by(&a)?.checked_sub(&b.derivative()?)?;
            parts.push(a);
        }
        unreachable!("Yun's algorithm takes one round per multiplicity")
    }

    /// self/divisor, when it divides exactly (as every division in Yun's algorithm does).
    fn divided_by(&self, divisor: &Poly) -> Option<Poly> {
        let (q, r) = self.div_rem(divisor)?;
        assert!(r.is_zero(), "Yun's algorithm only divides by a factor");
        Some(q)
    }
}

impl<K: Field> std::ops::Neg for Poly<K> {
    type Output = Poly<K>;

    /// Never overflows (no field's negation does).
    fn neg(self) -> Poly<K> {
        Poly { coeffs: self.coeffs.iter().map(Field::negate).collect() }
    }
}

/// `spent` plus one round's work on `p` (`Poly::work`), or `None` past `MAX_SEQUENCE_WORK`.
fn charge<K: Field>(spent: usize, p: &Poly<K>) -> Option<usize> {
    Some(spent.saturating_add(p.work())).filter(|&total| total <= MAX_SEQUENCE_WORK)
}
