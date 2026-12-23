//! Polynomials in several variables, and their gcd by Brown's modular algorithm (after I3d,
//! docs/design/cas/i3-risch.md, "The tower's gcd"). What the Risch tower's gcd runs on: its
//! symbols t₁, t₂, … are independent (no polynomial relation holds between them), so a gcd
//! of polynomials in t_k over the levels below is a gcd of polynomials in t₁ … t_k over ℚ,
//! their denominators cleared. Worked out that way it doesn't nest: Euclid's algorithm in
//! the tower does arithmetic a level down at every step, which takes gcds there, and so on
//! down, so its cost multiplied level by level.
//!
//! ```text
//! x²·y − y   and   x·y + y        gcd   x·y + y   (= y·(x + 1))
//! ```
//!
//! Terms are kept by their exponents, compared lexicographically (x₀ first), so the
//! leading term of x₀·x₁ + x₁³ is x₀·x₁.

use std::collections::BTreeMap;

use crate::cas::modular::{self, Crt};
use crate::cas::poly::Poly;
use crate::exact::{Field, ModP, Rational};

/// The most terms an `MPoly` may have; past it, `None`. Brown's algorithm interpolates one
/// variable at a time, so its work is about the gcd's terms times each variable's degree:
/// this bounds the candidates it builds, and the products the tower's conversion makes.
pub const MAX_TERMS: usize = 10_000;

/// How many values of a variable may be unlucky (the gcd there has a higher degree than
/// the true one's, or the check fails) before Brown's algorithm gives up. Values are
/// chosen modulo a prime near 2³¹, so one unlucky value is already rare.
const MAX_UNLUCKY: usize = 8;

/// x₀^e₀ · x₁^e₁ ⋯, as its exponents, one per variable.
pub type Monomial = Vec<u32>;

/// A polynomial in `vars` variables with coefficients in a field `K`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MPoly<K = Rational> {
    vars: usize,
    /// No zero coefficient; every monomial `vars` long; at most `MAX_TERMS`.
    terms: BTreeMap<Monomial, K>,
}

impl<K: Field> MPoly<K> {
    pub fn zero(vars: usize) -> MPoly<K> {
        MPoly { vars, terms: BTreeMap::new() }
    }

    /// c·x^m (0 when c is).
    pub fn term(m: Monomial, c: K) -> MPoly<K> {
        let vars = m.len();
        let mut terms = BTreeMap::new();
        if !c.is_zero() {
            terms.insert(m, c);
        }
        MPoly { vars, terms }
    }

    /// The number c.
    pub fn constant(vars: usize, c: K) -> MPoly<K> {
        MPoly::term(vec![0; vars], c)
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// How many variables (the length of every monomial).
    pub fn vars(&self) -> usize {
        self.vars
    }

    /// The leading term (lexicographically highest); `None` for 0.
    pub fn lead(&self) -> Option<(&Monomial, &K)> {
        self.terms.last_key_value()
    }

    /// Whether this is a number (0 included).
    pub fn is_constant(&self) -> bool {
        self.terms.keys().all(|m| m.iter().all(|&e| e == 0))
    }

    /// The terms, each monomial with its coefficient, lowest monomial first.
    pub fn terms(&self) -> impl Iterator<Item = (&Monomial, &K)> {
        self.terms.iter()
    }

    /// The highest power of x_i; 0 for 0.
    pub fn degree_in(&self, i: usize) -> u32 {
        self.terms.keys().map(|m| m[i]).max().unwrap_or(0)
    }

    fn of(vars: usize, terms: BTreeMap<Monomial, K>) -> Option<MPoly<K>> {
        (terms.len() <= MAX_TERMS).then_some(MPoly { vars, terms })
    }

    /// terms[m] += c, dropping a sum of 0.
    fn accumulate(terms: &mut BTreeMap<Monomial, K>, m: Monomial, c: &K) -> Option<()> {
        match terms.get_mut(&m) {
            Some(sum) => {
                *sum = sum.checked_add(c)?;
                if sum.is_zero() {
                    terms.remove(&m);
                }
            }
            None if !c.is_zero() => {
                terms.insert(m, c.clone());
            }
            None => {}
        }
        Some(())
    }

    pub fn checked_add(&self, other: &MPoly<K>) -> Option<MPoly<K>> {
        let mut terms = self.terms.clone();
        for (m, c) in &other.terms {
            MPoly::accumulate(&mut terms, m.clone(), c)?;
        }
        MPoly::of(self.vars, terms)
    }

    pub fn negate(&self) -> MPoly<K> {
        MPoly { vars: self.vars, terms: self.terms.iter().map(|(m, c)| (m.clone(), c.negate())).collect() }
    }

    pub fn checked_sub(&self, other: &MPoly<K>) -> Option<MPoly<K>> {
        self.checked_add(&other.negate())
    }

    pub fn checked_mul(&self, other: &MPoly<K>) -> Option<MPoly<K>> {
        let mut terms = BTreeMap::new();
        for (m, c) in &self.terms {
            for (n, d) in &other.terms {
                let product: Monomial =
                    m.iter().zip(n).map(|(a, b)| a.checked_add(*b)).collect::<Option<_>>()?;
                MPoly::accumulate(&mut terms, product, &c.checked_mul(d)?)?;
                if terms.len() > MAX_TERMS {
                    return None;
                }
            }
        }
        MPoly::of(self.vars, terms)
    }

    /// k·self.
    pub fn checked_scale(&self, k: &K) -> Option<MPoly<K>> {
        if k.is_zero() {
            return Some(MPoly::zero(self.vars));
        }
        let terms =
            self.terms.iter().map(|(m, c)| Some((m.clone(), c.checked_mul(k)?))).collect::<Option<_>>()?;
        Some(MPoly { vars: self.vars, terms })
    }

    /// The same polynomial divided by its lead's coefficient (0 stays 0).
    pub fn monic(&self) -> Option<MPoly<K>> {
        let Some((_, lead)) = self.lead() else { return Some(self.clone()) };
        self.checked_scale(&lead.one().checked_div(lead)?)
    }

    /// The value where x_i = `value`: a polynomial in the other variables (x_i's exponent
    /// 0 in every term).
    pub fn eval(&self, i: usize, value: &K) -> Option<MPoly<K>> {
        let mut terms = BTreeMap::new();
        for (m, c) in &self.terms {
            let mut rest = m.clone();
            rest[i] = 0;
            MPoly::accumulate(&mut terms, rest, &c.checked_mul(&value.power(i64::from(m[i]))?)?)?;
        }
        MPoly::of(self.vars, terms)
    }

    /// self/d when d divides self exactly; `None` when it doesn't, or past a bound. By
    /// division on leading terms: if d divides, each remainder's leading term is d's times
    /// some monomial, and the leading term falls every round.
    pub fn div_exact(&self, d: &MPoly<K>) -> Option<MPoly<K>> {
        let (dm, dc) = d.lead()?;
        let (mut rest, mut quotient) = (self.clone(), BTreeMap::new());
        while let Some((m, c)) = rest.lead() {
            let shift: Monomial = m.iter().zip(dm).map(|(a, b)| a.checked_sub(*b)).collect::<Option<_>>()?;
            let step = MPoly::term(shift.clone(), c.checked_div(dc)?);
            MPoly::accumulate(&mut quotient, shift, step.lead()?.1)?;
            rest = rest.checked_sub(&step.checked_mul(d)?)?;
        }
        MPoly::of(self.vars, quotient)
    }

    /// The coefficient of each power of x_i, lowest first: polynomials without x_i.
    pub fn powers_of(&self, i: usize) -> Vec<MPoly<K>> {
        let mut powers =
            vec![MPoly::zero(self.vars); self.degree_in(i) as usize + if self.is_zero() { 0 } else { 1 }];
        for (m, c) in &self.terms {
            let mut rest = m.clone();
            rest[i] = 0;
            powers[m[i] as usize].terms.insert(rest, c.clone());
        }
        powers
    }

    /// self · x_i^k.
    pub fn times_power(&self, i: usize, k: u32) -> Option<MPoly<K>> {
        let mut terms = BTreeMap::new();
        for (m, c) in &self.terms {
            let mut shifted = m.clone();
            shifted[i] = shifted[i].checked_add(k)?;
            terms.insert(shifted, c.clone());
        }
        Some(MPoly { vars: self.vars, terms })
    }

    /// Grouped by the other variables' exponents: for each, the polynomial in x_i that is
    /// its coefficient (so self = Σ coefficient(x_i) · monomial).
    fn by_others(&self, i: usize) -> Option<BTreeMap<Monomial, Poly<K>>> {
        let mut groups: BTreeMap<Monomial, Vec<K>> = BTreeMap::new();
        for (m, c) in &self.terms {
            let mut rest = m.clone();
            rest[i] = 0;
            let coeffs = groups.entry(rest).or_default();
            let k = m[i] as usize;
            if coeffs.len() <= k {
                coeffs.resize(k + 1, c.zero());
            }
            coeffs[k] = c.clone();
        }
        groups.into_iter().map(|(m, coeffs)| Some((m, Poly::new(coeffs)?))).collect()
    }

    /// The inverse of `by_others`.
    fn of_others(vars: usize, i: usize, groups: &BTreeMap<Monomial, Poly<K>>) -> Option<MPoly<K>> {
        let mut terms = BTreeMap::new();
        for (m, coefficient) in groups {
            for (k, c) in coefficient.coeffs().iter().enumerate() {
                if !c.is_zero() {
                    let mut full = m.clone();
                    full[i] = u32::try_from(k).ok()?;
                    terms.insert(full, c.clone());
                }
            }
        }
        MPoly::of(vars, terms)
    }

    /// The polynomial p in x_i.
    fn of_univariate(vars: usize, i: usize, p: &Poly<K>) -> Option<MPoly<K>> {
        MPoly::of_others(vars, i, &BTreeMap::from([(vec![0; vars], p.clone())]))
    }

    /// The content in x_i (the monic gcd of the coefficients `by_others` gives) and the
    /// primitive part, self over it. Not for 0.
    fn content_in(&self, i: usize) -> Option<(Poly<K>, MPoly<K>)> {
        let mut groups = self.by_others(i)?;
        let mut content = Poly::zero();
        for coefficient in groups.values() {
            content = content.monic_gcd(coefficient)?;
        }
        for coefficient in groups.values_mut() {
            let (q, r) = coefficient.div_rem(&content)?;
            debug_assert!(r.is_zero(), "the content divides every coefficient");
            *coefficient = q;
        }
        Some((content.clone(), MPoly::of_others(self.vars, i, &groups)?))
    }

    /// The leading coefficient in the other variables, a polynomial in x_i. Not for 0.
    fn lead_in(&self, i: usize) -> Option<Poly<K>> {
        self.by_others(i)?.into_values().next_back()
    }
}

impl MPoly {
    /// The content c and primitive part q, with self = c·q: q has whole coefficients with
    /// no common factor and a positive lead. For 0 both are 0.
    pub fn primitive(&self) -> Option<(Rational, MPoly)> {
        let Some((_, lead)) = self.lead() else { return Some((Rational::ZERO, self.clone())) };
        let coeffs: Vec<Rational> = self.terms.values().cloned().collect();
        let magnitude = Rational::content(&coeffs)?;
        let content = if lead.signum() < 0 { -magnitude } else { magnitude };
        let terms = self
            .terms
            .iter()
            .map(|(m, c)| Some((m.clone(), c.checked_div(&content)?)))
            .collect::<Option<_>>()?;
        Some((content, MPoly { vars: self.vars, terms }))
    }

    /// The greatest common divisor, primitive (whole coprime coefficients, positive lead):
    /// gcd(0, 0) is 0, and polynomials with no common factor have gcd 1. By Brown's modular
    /// algorithm (`gcd_by_primes`). `None` when the answer or the check of it doesn't fit.
    pub fn gcd(&self, other: &MPoly) -> Option<MPoly> {
        let (a, b) = (self.primitive()?.1, other.primitive()?.1);
        if a.is_zero() {
            return Some(b);
        }
        if b.is_zero() {
            return Some(a);
        }
        if a.is_constant() || b.is_constant() {
            return Some(MPoly::constant(self.vars, Rational::ONE));
        }
        gcd_by_primes(&a, &b)
    }

    /// The polynomial modulo a prime p; its coefficients must be whole.
    fn modulo(&self, p: u64) -> MPoly<ModP> {
        let terms = self.terms.iter().map(|(m, c)| (m.clone(), ModP::of(c.numer(), p)));
        MPoly { vars: self.vars, terms: terms.filter(|(_, c)| !c.is_zero()).collect() }
    }
}

/// The gcd of two primitive polynomials, neither a number, by Brown's modular algorithm
/// (Geddes, Czapor and Labahn, *Algorithms for Computer Algebra*, §7.4), as
/// `Poly::gcd_by_primes` does it for one variable:
///
/// 1. Modulo a prime p that divides neither lead, the gcd by `gcd_mod_p`, scaled to have
///    lead γ = gcd(the leads): the true gcd times γ/(its lead) has whole coefficients and
///    lead γ, so this is that polynomial modulo p.
/// 2. Rebuild the coefficients from several primes (Chinese remainders), keeping the
///    primes whose gcd has the lowest leading monomial (a higher one is unlucky). A number
///    anywhere: the gcd is 1.
/// 3. After each prime, the primitive part of what's rebuilt is a candidate; it's the gcd
///    when it divides both.
///
/// `None` when `MAX_PRIMES` primes don't give a candidate that divides both.
fn gcd_by_primes(a: &MPoly, b: &MPoly) -> Option<MPoly> {
    let leads = [a.lead()?.1.numer().clone(), b.lead()?.1.numer().clone()];
    let gamma = leads[0].gcd(&leads[1]);
    // the lowest leading monomial seen, its gcd's monomials, and their coefficients
    let mut lowest: Option<(Monomial, Vec<Monomial>, Crt)> = None;
    for p in modular::primes().take(modular::MAX_PRIMES) {
        if leads.iter().any(|lead| ModP::of(lead, p).is_zero()) {
            continue; // a lead vanishes modulo p: no use
        }
        let g = gcd_mod_p(&a.modulo(p), &b.modulo(p), a.vars)?.checked_scale(&ModP::of(&gamma, p))?;
        if g.is_constant() {
            return Some(MPoly::constant(a.vars, Rational::ONE));
        }
        let lead = g.lead()?.0.clone();
        let residue = |m: &Monomial| g.terms.get(m).map_or(0, |c| c.value());
        match lowest.as_mut() {
            Some((l, _, _)) if lead > *l => continue, // unlucky
            Some((l, monomials, crt)) if lead == *l => {
                // a monomial that was 0 modulo every prime so far
                for m in g.terms.keys().filter(|m| !monomials.contains(m)).cloned().collect::<Vec<_>>() {
                    monomials.push(m);
                    crt.push_zero();
                }
                crt.add(&monomials.iter().map(residue).collect::<Vec<_>>(), p)?;
            }
            _ => {
                let monomials: Vec<Monomial> = g.terms.keys().cloned().collect();
                let residues: Vec<u64> = monomials.iter().map(residue).collect();
                lowest = Some((lead, monomials, Crt::new(&residues, p)));
            }
        }
        let (_, monomials, crt) = lowest.as_ref().expect("set above");
        let terms = monomials.iter().cloned().zip(crt.symmetric().into_iter().map(Rational::from));
        let rebuilt = MPoly::of(a.vars, terms.filter(|(_, c)| !c.is_zero()).collect())?;
        let candidate = rebuilt.primitive()?.1;
        if a.div_exact(&candidate).is_some() && b.div_exact(&candidate).is_some() {
            return Some(candidate);
        }
    }
    None
}

/// The monic gcd modulo p of two polynomials (not 0) in x₀ … x_{n−1} (the variables past
/// those don't appear), by Brown's algorithm: one variable at a time, x_{n−1} first, so
/// every step is in one variable fewer.
///
/// 1. Take out the contents in x_{n−1}; their gcd is the gcd's content.
/// 2. At values b of x_{n−1} where neither lead in the other variables vanishes, the gcd
///    of a(b) and b(b) in one variable fewer, scaled by g(b), g the gcd of those leads:
///    the true gcd's primitive part times g/(its lead), at b. Interpolated (Newton's form),
///    keeping the values whose gcd has the lowest leading monomial (a higher one is
///    unlucky). A number at any value: the gcd is the content.
/// 3. Once there are more values than that product's degree in x_{n−1} can be
///    (deg g + the lower of a's and b's), its primitive part is the candidate; it's the
///    gcd's primitive part when it divides both.
fn gcd_mod_p(a: &MPoly<ModP>, b: &MPoly<ModP>, n: usize) -> Option<MPoly<ModP>> {
    let vars = a.vars;
    let one = a.lead()?.1.one();
    if n <= 1 {
        let univariate = |m: &MPoly<ModP>| -> Option<Poly<ModP>> {
            let groups = m.by_others(0)?;
            groups.into_values().next()
        };
        if n == 0 {
            return Some(MPoly::constant(vars, one));
        }
        let g = univariate(a)?.monic_gcd(&univariate(b)?)?;
        return MPoly::of_univariate(vars, 0, &g);
    }
    let v = n - 1;
    if a.degree_in(v) == 0 && b.degree_in(v) == 0 {
        return gcd_mod_p(a, b, v); // x_v isn't in either
    }
    let ((content_a, a), (content_b, b)) = (a.content_in(v)?, b.content_in(v)?);
    let content = MPoly::of_univariate(vars, v, &content_a.monic_gcd(&content_b)?)?;
    let (lead_a, lead_b) = (a.lead_in(v)?, b.lead_in(v)?);
    let g = lead_a.monic_gcd(&lead_b)?;
    let bound = g.degree()? + a.degree_in(v).min(b.degree_in(v)) as usize;
    let p = one.prime();
    // the lowest leading monomial seen, what's interpolated from its values, and the
    // product of (x_v − b) over them
    let mut interpolated: Option<(Monomial, MPoly<ModP>, Poly<ModP>)> = None;
    let mut unlucky = 0;
    for value in (0..p).map(|k| ModP::new(k, p)) {
        if lead_a.eval(&value)?.is_zero() || lead_b.eval(&value)?.is_zero() {
            continue;
        }
        let image = gcd_mod_p(&a.eval(v, &value)?, &b.eval(v, &value)?, v)?;
        if image.is_constant() {
            return content.monic();
        }
        let image = image.checked_scale(&g.eval(&value)?)?;
        let lead = image.lead()?.0.clone();
        let x_minus_b = Poly::new(vec![value.negate(), one])?;
        interpolated = match interpolated.take() {
            Some((l, h, q)) if lead == l => {
                // h + q·(image − h(b))/q(b): still h at the values before, image at b
                let correction = image.checked_sub(&h.eval(v, &value)?)?;
                let step = MPoly::of_univariate(vars, v, &q)?
                    .checked_mul(&correction)?
                    .checked_scale(&one.checked_div(&q.eval(&value)?)?)?;
                Some((l, h.checked_add(&step)?, q.checked_mul(&x_minus_b)?))
            }
            Some((l, h, q)) if lead > l => {
                unlucky += 1;
                Some((l, h, q))
            }
            // the first value, or one lower than all before (they were unlucky)
            _ => Some((lead, image, x_minus_b)),
        };
        let (_, h, q) = interpolated.as_ref().expect("set above");
        if q.degree()? > bound {
            let candidate = h.content_in(v)?.1;
            if a.div_exact(&candidate).is_some() && b.div_exact(&candidate).is_some() {
                return content.checked_mul(&candidate)?.monic();
            }
            unlucky += 1;
        }
        if unlucky > MAX_UNLUCKY {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A polynomial in x, y, z from (coefficient, [ex, ey, ez]) terms.
    fn m(terms: &[(i128, [u32; 3])]) -> MPoly {
        let mut sum = MPoly::zero(3);
        for &(c, e) in terms {
            sum = sum.checked_add(&MPoly::term(e.to_vec(), Rational::integer(c))).unwrap();
        }
        sum
    }

    #[test]
    fn arithmetic_and_exact_division() {
        // (x + y)(x − y) = x² − y²
        let (x_plus_y, x_minus_y) =
            (m(&[(1, [1, 0, 0]), (1, [0, 1, 0])]), m(&[(1, [1, 0, 0]), (-1, [0, 1, 0])]));
        let product = x_plus_y.checked_mul(&x_minus_y).unwrap();
        assert_eq!(product, m(&[(1, [2, 0, 0]), (-1, [0, 2, 0])]));
        assert_eq!(product.div_exact(&x_plus_y), Some(x_minus_y.clone()));
        assert_eq!(product.div_exact(&m(&[(1, [0, 0, 1])])), None, "z doesn't divide");
        assert_eq!(x_plus_y.div_exact(&product), None);
        // the leading term is lexicographically highest: x₀ first
        assert_eq!(m(&[(1, [1, 1, 0]), (1, [0, 3, 0])]).lead().unwrap().0, &vec![1, 1, 0]);
        // y = 2 in x·y + y² is 2x + 4
        assert_eq!(
            m(&[(1, [1, 1, 0]), (1, [0, 2, 0])]).eval(1, &Rational::integer(2)).unwrap(),
            m(&[(2, [1, 0, 0]), (4, [0, 0, 0])])
        );
        assert_eq!(
            m(&[(3, [0, 2, 0]), (1, [1, 0, 0])]).powers_of(1),
            vec![m(&[(1, [1, 0, 0])]), m(&[]), m(&[(3, [0, 0, 0])])]
        );
    }

    #[test]
    fn gcds_of_several_variables() {
        // the module comment's: x²y − y and xy + y have gcd y(x + 1)
        let (a, b) = (m(&[(1, [2, 1, 0]), (-1, [0, 1, 0])]), m(&[(1, [1, 1, 0]), (1, [0, 1, 0])]));
        assert_eq!(a.gcd(&b), Some(m(&[(1, [1, 1, 0]), (1, [0, 1, 0])])));
        // no common factor
        assert_eq!(a.gcd(&m(&[(1, [0, 0, 1]), (1, [0, 0, 0])])), Some(m(&[(1, [0, 0, 0])])));
        // primitive, positive lead: (2x + 2z)·(y − 3) and (−4x − 4z)·(y + 1) share x + z
        let x_plus_z = m(&[(1, [1, 0, 0]), (1, [0, 0, 1])]);
        let a = x_plus_z.checked_mul(&m(&[(2, [0, 1, 0]), (-6, [0, 0, 0])])).unwrap();
        let b = x_plus_z.checked_mul(&m(&[(-4, [0, 1, 0]), (-4, [0, 0, 0])])).unwrap();
        assert_eq!(a.gcd(&b), Some(x_plus_z.clone()));
        // a gcd in z alone, the other variables' content: (z² − 1)·x and (z − 1)·y
        let a = m(&[(1, [1, 0, 2]), (-1, [1, 0, 0])]);
        let b = m(&[(1, [0, 1, 1]), (-1, [0, 1, 0])]);
        assert_eq!(a.gcd(&b), Some(m(&[(1, [0, 0, 1]), (-1, [0, 0, 0])])));
        // with 0 and a number
        assert_eq!(MPoly::zero(3).gcd(&a), Some(a.clone()));
        assert_eq!(a.gcd(&m(&[(7, [0, 0, 0])])), Some(m(&[(1, [0, 0, 0])])));
    }

    #[test]
    fn coefficients_past_one_prime_are_rebuilt_from_several() {
        // the gcd's coefficients need about 100 bits: four primes
        let big = Rational::integer(1 << 100);
        let g = MPoly::term(vec![1, 1, 0], big).checked_add(&m(&[(3, [0, 0, 1]), (1, [0, 0, 0])])).unwrap();
        let a = g.checked_mul(&m(&[(1, [1, 0, 0]), (5, [0, 2, 0])])).unwrap();
        let b = g.checked_mul(&m(&[(1, [0, 1, 1]), (-2, [0, 0, 0])])).unwrap();
        assert_eq!(a.gcd(&b), Some(g));
    }

    /// A small polynomial in x, y, z, not 0: one to four different terms, each of degree up
    /// to 2 in each variable, coefficients ±1 to ±4.
    fn small() -> impl Strategy<Value = MPoly> {
        let coefficient = (1i128..=4, any::<bool>()).prop_map(|(n, negative)| if negative { -n } else { n });
        prop::collection::btree_map([0u32..=2, 0u32..=2, 0u32..=2], coefficient, 1..=4)
            .prop_map(|terms| m(&terms.into_iter().map(|(e, c)| (c, e)).collect::<Vec<_>>()))
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

        /// g = gcd(a·c, b·c) divides both, and c divides g: the common factor put in is
        /// found (with whatever a and b shared besides).
        #[test]
        fn a_common_factor_is_found(a in small(), b in small(), c in small()) {
            let (ac, bc) = (a.checked_mul(&c).unwrap(), b.checked_mul(&c).unwrap());
            let g = ac.gcd(&bc).unwrap();
            prop_assert!(ac.div_exact(&g).is_some() && bc.div_exact(&g).is_some(), "{:?} doesn't divide both", g);
            prop_assert!(g.div_exact(&c).is_some(), "{:?} isn't a multiple of {:?}", g, c);
            // and nothing more: the cofactors share no factor
            let (ra, rb) = (ac.div_exact(&g).unwrap(), bc.div_exact(&g).unwrap());
            prop_assert!(ra.gcd(&rb).unwrap().is_constant(), "cofactors {:?} and {:?}", ra, rb);
        }

        /// In one variable it's `Poly::gcd`'s answer.
        #[test]
        fn one_variable_agrees_with_poly(a in prop::collection::vec(-5i128..=5, 1..=6), b in prop::collection::vec(-5i128..=5, 1..=6), c in prop::collection::vec(-5i128..=5, 1..=4)) {
            let poly = |cs: &[i128]| Poly::new(cs.iter().map(|&n| Rational::integer(n)).collect()).unwrap();
            let (pa, pb) = (poly(&a).checked_mul(&poly(&c)).unwrap(), poly(&b).checked_mul(&poly(&c)).unwrap());
            let multi = |p: &Poly| {
                let terms: Vec<(i128, [u32; 3])> = p.coeffs().iter().enumerate()
                    .map(|(k, q)| (q.numer().to_i128().unwrap(), [k as u32, 0, 0])).collect();
                m(&terms)
            };
            let expected = multi(&pa.gcd(&pb).unwrap());
            prop_assert_eq!(multi(&pa).gcd(&multi(&pb)).unwrap(), expected);
        }
    }
}
