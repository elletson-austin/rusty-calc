//! Polynomials in one variable with exact coefficients (docs/design/cas/c2-polynomials.md, C2b): the type the
//! algorithms that *divide* polynomials work in (gcd and square-free parts here; rational
//! roots, factoring and partial fractions in C2c–C2e). Adding and multiplying out happen in
//! `Canon`, which is already a many-variable polynomial; a `Poly` is the dense view of one in
//! a single atom, where a plain list of coefficients is the easiest thing to picture:
//!
//! ```text
//! 3x² − 1   →  [−1, 0, 3]     (lowest power first)
//! 0         →  []             (no trailing zeros, so equal polynomials are equal values)
//! ```
//!
//! Exact or nothing, like `Rational`: an operation returns `None` when a coefficient (or a
//! step on the way to one) doesn't fit, never a wrong answer, and each caller says what
//! that means (for `factor`: that part stays unfactored).
//!
//! Bounded: the degree is at most `Poly::MAX_DEGREE` (every way of making a `Poly` refuses
//! past it), Euclid's algorithm (modulo a prime, for the gcd) takes at most one step per
//! degree, the gcd at most `modular::MAX_PRIMES` primes, and Yun's algorithm at most one
//! gcd per degree.

use crate::cas::canon::Canon;
use crate::cas::modular::{self, Crt};
use crate::exact::Rational;

/// A polynomial with exact coefficients, lowest power first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poly {
    /// Never a trailing zero (the zero polynomial is empty), at most `MAX_DEGREE + 1` long.
    coeffs: Vec<Rational>,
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

impl Poly {
    /// The highest degree a `Poly` may have.
    pub const MAX_DEGREE: usize = 1_000;

    /// The polynomial with these coefficients, lowest power first (trailing zeros dropped).
    /// `None` when its degree is past `MAX_DEGREE`.
    pub fn new(mut coeffs: Vec<Rational>) -> Option<Poly> {
        while coeffs.last().is_some_and(|c| c.is_zero()) {
            coeffs.pop();
        }
        (coeffs.len() <= Poly::MAX_DEGREE + 1).then_some(Poly { coeffs })
    }

    pub fn zero() -> Poly {
        Poly { coeffs: Vec::new() }
    }

    /// The number `c`, as a polynomial of degree 0 (or the zero polynomial).
    pub fn constant(c: Rational) -> Poly {
        Poly::new(vec![c]).expect("degree 0 is within the limit")
    }

    /// `canon` as a polynomial in `x`, which must be one atom alone: a variable, or any
    /// other atom (`sin(x)`, C2 decision 8). `None` unless every term is an exact number
    /// times a whole, non-negative power of `x`, and the degree is at most `MAX_DEGREE`.
    pub fn of(canon: &Canon, x: &Canon) -> Option<Poly> {
        let pairs = canon.coefficients_in(x)?;
        let degree = pairs.iter().map(|&(k, _)| k).max().unwrap_or(0);
        let degree = usize::try_from(degree).ok().filter(|&d| d <= Poly::MAX_DEGREE)?;
        let mut coeffs = vec![Rational::ZERO; degree + 1];
        for (k, c) in pairs {
            coeffs[k as usize] = c; // k ≤ degree, checked above
        }
        Poly::new(coeffs)
    }

    /// Back to a canonical form in `x` (`None` when `x` isn't one atom alone).
    pub fn to_canon(&self, x: &Canon) -> Option<Canon> {
        Canon::from_coefficients(x, &self.coeffs)
    }

    /// The coefficients, lowest power first, with no trailing zeros.
    pub fn coeffs(&self) -> &[Rational] {
        &self.coeffs
    }

    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    /// `None` for the zero polynomial (whose degree isn't a number).
    pub fn degree(&self) -> Option<usize> {
        self.coeffs.len().checked_sub(1)
    }

    /// How many i128s the largest number in a coefficient takes (at least 1): what one
    /// step of arithmetic on the coefficients costs, in steps on i128s (I3a: so a bound on
    /// work counts big coefficients as the slower work they are).
    pub fn size(&self) -> usize {
        let bits = self.coeffs.iter().map(|c| c.numer().bits().max(c.denom().bits())).max().unwrap_or(0);
        usize::try_from(bits.div_ceil(128)).unwrap_or(usize::MAX).max(1)
    }

    /// What one evaluation or division by this costs, in steps on i128s: a step per
    /// coefficient, each `size`² (fractions are reduced by a gcd, which takes about that
    /// many: Euclid's steps times the length of each).
    pub fn work(&self) -> usize {
        let size = self.size();
        self.coeffs.len().max(1).saturating_mul(size.saturating_mul(size))
    }

    /// The coefficient of the highest power; `None` for the zero polynomial.
    pub fn lead(&self) -> Option<Rational> {
        self.coeffs.last().cloned()
    }

    pub fn checked_add(&self, other: &Poly) -> Option<Poly> {
        let n = self.coeffs.len().max(other.coeffs.len());
        let at = |p: &Poly, i: usize| p.coeffs.get(i).cloned().unwrap_or(Rational::ZERO);
        let mut sum = Vec::with_capacity(n);
        for i in 0..n {
            sum.push(at(self, i).checked_add(&at(other, i))?);
        }
        Poly::new(sum)
    }

    pub fn checked_sub(&self, other: &Poly) -> Option<Poly> {
        self.checked_add(&-other.clone())
    }

    /// `None` when a coefficient overflows, or the degree would pass `MAX_DEGREE`.
    pub fn checked_mul(&self, other: &Poly) -> Option<Poly> {
        let (Some(m), Some(n)) = (self.degree(), other.degree()) else { return Some(Poly::zero()) };
        if m + n > Poly::MAX_DEGREE {
            return None;
        }
        let mut product = vec![Rational::ZERO; m + n + 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            for (j, b) in other.coeffs.iter().enumerate() {
                product[i + j] = product[i + j].checked_add(&a.checked_mul(b)?)?;
            }
        }
        Poly::new(product)
    }

    /// k·p.
    pub fn checked_scale(&self, k: &Rational) -> Option<Poly> {
        let mut scaled = Vec::with_capacity(self.coeffs.len());
        for c in &self.coeffs {
            scaled.push(c.checked_mul(k)?);
        }
        Poly::new(scaled)
    }

    /// The quotient q and remainder r of dividing by `divisor` = b: self = b·q + r with r
    /// zero or of lower degree than b. Exact, since rationals divide. `None` when b is 0,
    /// or on overflow.
    pub fn div_rem(&self, divisor: &Poly) -> Option<(Poly, Poly)> {
        let (db, lead) = (divisor.degree()?, divisor.lead()?);
        let Some(da) = self.degree().filter(|&da| da >= db) else {
            return Some((Poly::zero(), self.clone()));
        };
        let mut rem = self.coeffs.clone();
        let mut quotient = vec![Rational::ZERO; da - db + 1];
        // long division, highest power first: each round clears rem's top coefficient
        for i in (0..=da - db).rev() {
            let q = rem[i + db].checked_div(&lead)?;
            quotient[i] = q.clone();
            for (j, b) in divisor.coeffs.iter().enumerate() {
                rem[i + j] = rem[i + j].checked_sub(&q.checked_mul(b)?)?;
            }
        }
        rem.truncate(db); // the top da − db + 1 are exactly 0 now
        Some((Poly::new(quotient)?, Poly::new(rem)?))
    }

    pub fn derivative(&self) -> Option<Poly> {
        let mut d = Vec::with_capacity(self.coeffs.len());
        for (k, c) in self.coeffs.iter().enumerate().skip(1) {
            d.push(c.checked_mul(&Rational::integer(k as i128))?);
        }
        Poly::new(d)
    }

    /// The value at `x` (Horner's rule).
    pub fn eval(&self, x: &Rational) -> Option<Rational> {
        let mut value = Rational::ZERO;
        for c in self.coeffs.iter().rev() {
            value = value.checked_mul(x)?.checked_add(c)?;
        }
        Some(value)
    }

    /// The content c and primitive part q, with p = c·q: q has whole coefficients with no
    /// common factor and a positive lead (so the sign is c's). For p = 0 both are 0.
    /// The content of a/b, c/d, … is gcd(a, c, …)/lcm(b, d, …), the numerators and
    /// denominators being in lowest terms.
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
    ///    (exact there, and nothing grows), made monic. Its degree is at least the true
    ///    gcd's, since the true gcd still divides both modulo p.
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
            if leads.iter().any(|lead| modular::residue(lead, p) == 0) {
                continue; // the degree drops modulo p: no use
            }
            let mut g = gcd_mod(self.residues(p), other.residues(p), p);
            let degree = g.len() - 1;
            if degree == 0 {
                return Some(Poly::constant(Rational::ONE));
            }
            let scale = modular::residue(&gamma, p); // not 0: γ divides a lead p doesn't
            for c in &mut g {
                *c = modular::mul_mod(*c, scale, p);
            }
            match lowest.as_mut() {
                Some((d, _)) if degree > *d => continue, // unlucky
                Some((d, crt)) if degree == *d => crt.add(&g, p)?,
                _ => lowest = Some((degree, Crt::new(&g, p))),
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

    /// The coefficients modulo a prime p, lowest power first; they must be whole.
    fn residues(&self, p: u64) -> Vec<u64> {
        let whole = |c: &Rational| {
            assert!(c.is_integer(), "only whole coefficients are reduced modulo p");
            modular::residue(c.numer(), p)
        };
        self.coeffs.iter().map(whole).collect()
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
        for _ in 0..=Poly::MAX_DEGREE {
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

/// The monic gcd of two polynomials modulo a prime p (coefficients in 0..p, lowest power
/// first, trailing zeros allowed), by Euclid's algorithm; the zero polynomial when both
/// are 0. Nothing grows: every number is below p.
fn gcd_mod(mut a: Vec<u64>, mut b: Vec<u64>, p: u64) -> Vec<u64> {
    let trim = |v: &mut Vec<u64>| {
        while v.last() == Some(&0) {
            v.pop();
        }
    };
    trim(&mut a);
    trim(&mut b);
    // each round lowers b's degree (or ends), so it ends within MAX_DEGREE + 2 rounds
    for _ in 0..Poly::MAX_DEGREE + 2 {
        let Some(&lead) = b.last() else {
            // monic: divided by its lead
            let inverse = a.last().map_or(1, |&l| modular::inv_mod(l, p));
            return a.into_iter().map(|c| modular::mul_mod(c, inverse, p)).collect();
        };
        // a mod b, by long division, highest power first
        let (inverse, db) = (modular::inv_mod(lead, p), b.len() - 1);
        while a.len() > db {
            let top = a.len() - 1;
            let q = modular::mul_mod(a[top], inverse, p);
            for (j, &c) in b.iter().enumerate() {
                let at = top - db + j;
                a[at] = modular::sub_mod(a[at], modular::mul_mod(q, c, p), p);
            }
            trim(&mut a); // a's top is 0 now, so this lowers its degree
        }
        (a, b) = (b, a);
    }
    unreachable!("Euclid's algorithm lowers the degree every round")
}

impl std::ops::Neg for Poly {
    type Output = Poly;

    /// Never overflows (no `Rational` negation does).
    fn neg(self) -> Poly {
        Poly { coeffs: self.coeffs.into_iter().map(|c| -c).collect() }
    }
}
