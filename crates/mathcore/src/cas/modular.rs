//! Working modulo primes (docs/design/numbers.md, O4b and O4c): how the polynomial gcd and
//! the linear solver keep their numbers near the size of the answer. Over the fractions,
//! the numbers on the way grow far past the answer's (Euclid's remainders, elimination's
//! entries) and overflow i128 long before the answer would. Modulo a prime p every number
//! is below p, so nothing grows; the answer is then rebuilt from what it is modulo a few
//! primes by the Chinese remainder theorem:
//!
//! ```text
//! x ≡ 2 (mod 3), x ≡ 3 (mod 5)   →   x ≡ 8 (mod 15)      (and x = 8 if |x| < 15/2)
//! ```
//!
//! A rebuilt number is only a candidate. Each caller checks its candidate exactly against
//! its input (the gcd divides both, the solution solves the system), so an unlucky prime
//! (one where the work goes differently than over the rationals) can make an answer slower
//! or `None`, never wrong.
//!
//! Residues are `ModP`s (exact/modp.rs), below p < 2³¹. Rebuilt numbers are
//! `Integer`s and this file only uses their methods, so it doesn't know how they're stored.

use crate::cas::poly::Poly;
use crate::exact::{Field, Integer, ModP, Rational, mul_mod, pow_mod};

/// The most primes one gcd or solve tries, lucky or not. Four of them (about 2¹²⁴) are as
/// much as an `Integer` holds, so the rest are spares for unlucky ones.
pub const MAX_PRIMES: usize = 16;

/// The most steps `distinct_degree_factors` and `equal_degree_factors` take together, one
/// call's worth (a Frobenius power, or one trial polynomial): far more than a degree up to
/// `mfactor::MAX_DEGREE` and a prime the size of `mfactor::PRIME` ever need (in practice,
/// every input tried here splits within a few tries: p odd makes about half the choices
/// work). Past it, `None`: the caller's sample is unlucky, not wrong.
const MAX_STEPS: usize = 4_096;

/// base^k mod h, reducing by h after every multiplication, for k ≥ 0 (however large):
/// the Frobenius power x^p (`distinct_degree_factors`) and Cantor–Zassenhaus's exponent
/// (pᵉ − 1)/2 (`equal_degree_factors`) don't fit a u64 past p near 2³¹ or e past a handful.
/// `None` only were h to be the zero or a constant polynomial (never, here).
fn pow_mod_poly(base: &Poly<ModP>, k: &Integer, h: &Poly<ModP>) -> Option<Poly<ModP>> {
    let mut result = Poly::constant(h.lead()?.one());
    let mut base = base.div_rem(h)?.1;
    let mut k = k.clone();
    while !k.is_zero() {
        if !k.is_even() {
            result = result.checked_mul(&base)?.div_rem(h)?.1;
        }
        base = base.checked_mul(&base)?.div_rem(h)?.1;
        k = k.checked_div_rem(&Integer::from(2i64))?.0;
    }
    Some(result)
}

/// The distinct-degree factorization of a monic, squarefree `f` over F_p (von zur Gathen
/// and Shoup): for each degree e that divides it, with a factor, the product of all its
/// monic irreducible factors of that degree, e increasing. qₑ = x^(p^e) mod h is worked out
/// by repeated p-th powering of the one before ((y mod h)^p ≡ yᵖ mod h, so applying that e
/// times gives x^(p^e) mod h without p^e itself, which doesn't fit a u64 past e in the
/// dozens): gcd(qₑ − x, h) then holds exactly the roots whose degree divides e, so dividing
/// the degrees already taken out of h leaves exactly the degree-e ones; what's left once no
/// smaller degree divides it (2·(e + 1) past its own degree) is one irreducible factor,
/// whatever its degree (the base case `mfactor`'s Sample needs: a polynomial no search
/// mod p splits is left whole, feeding Kronecker's search over the integers as any other
/// found factor would).
///
/// `None` past `MAX_STEPS` degrees tried, or on overflow (`f` not monic, or some coefficient
/// not reduced to its field, are bugs in the caller: not checked here).
pub(crate) fn distinct_degree_factors(f: &Poly<ModP>) -> Option<Vec<(Poly<ModP>, usize)>> {
    let lead = f.lead()?;
    let p = Integer::from(lead.prime() as i64);
    let x = Poly::new(vec![lead.zero(), lead.one()])?;
    let mut h = f.clone();
    let mut q = x.div_rem(&h)?.1;
    let mut result = Vec::new();
    let mut e = 0usize;
    for _ in 0..MAX_STEPS {
        let Some(degree) = h.degree().filter(|&d| d >= 1) else { break };
        if 2 * (e + 1) > degree {
            break;
        }
        e += 1;
        q = pow_mod_poly(&q, &p, &h)?;
        let g = q.checked_sub(&x)?.monic_gcd(&h)?;
        if g.degree().is_some_and(|dg| dg >= 1) {
            h = h.exact_quotient(&g)?;
            q = q.div_rem(&h)?.1;
            result.push((g, e));
        }
    }
    if let Some(d) = h.degree().filter(|&d| d >= 1) {
        result.push((h, d));
    }
    Some(result)
}

/// Splits `h` (monic, a product of one or more irreducible factors over F_p, each of
/// degree exactly `e`) into those factors, by Cantor–Zassenhaus: for p odd (every prime
/// used here but 2), x + c stands in for the "random" polynomial the textbook algorithm
/// draws (no clock or RNG: `clippy.toml` bans both for anything mathcore touches, and
/// nothing here needs true randomness, only enough different tries), and
/// gcd((x + c)^((pᵉ − 1)/2) − 1, piece) splits a piece with more than one factor about half
/// the time it's tried, for almost any c. `None` past `MAX_STEPS` tries altogether, or when
/// some piece has no working c within those tries (an unlucky prime, the same as elsewhere
/// here: the caller's sample is skipped, not a wrong answer).
pub(crate) fn equal_degree_factors(h: &Poly<ModP>, e: usize) -> Option<Vec<Poly<ModP>>> {
    let p = h.lead()?.prime();
    let exponent = Integer::from(p as i64)
        .checked_pow(u32::try_from(e).ok()?)?
        .checked_sub(&Integer::from(1i64))?
        .checked_div_rem(&Integer::from(2i64))?
        .0;
    let mut queue = vec![h.clone()];
    let mut result = Vec::new();
    let mut steps = 0usize;
    while let Some(piece) = queue.pop() {
        let Some(degree) = piece.degree() else { continue };
        if degree == e {
            result.push(piece);
            continue;
        }
        let mut split = None;
        for c in 0..p {
            steps += 1;
            if steps > MAX_STEPS {
                return None;
            }
            let r = Poly::new(vec![ModP::new(c, p), ModP::new(1, p)])?;
            let power = pow_mod_poly(&r, &exponent, &piece)?;
            let shifted = power.checked_sub(&Poly::constant(ModP::new(1, p)))?;
            let g = shifted.monic_gcd(&piece)?;
            if g.degree().is_some_and(|dg| dg >= 1 && dg < degree) {
                split = Some(g);
                break;
            }
        }
        let g = split?;
        queue.push(piece.exact_quotient(&g)?);
        queue.push(g);
    }
    Some(result)
}

/// The primes below 2³¹, largest first (the first is 2³¹ − 1).
pub fn primes() -> impl Iterator<Item = u64> {
    (1..1u64 << 30).rev().map(|k| 2 * k + 1).filter(|&n| is_prime(n))
}

/// Miller–Rabin with the bases 2, 7 and 61, which decides every n below 4 759 123 141
/// (Jaeschke, 1993): exact for every residue modulus used here.
fn is_prime(n: u64) -> bool {
    const BASES: [u64; 3] = [2, 7, 61];
    assert!(n < 1 << 32, "the bases decide only n below 4 759 123 141");
    if n < 2 {
        return false;
    }
    for b in BASES.into_iter().chain([3, 5]) {
        if n.is_multiple_of(b) {
            return n == b;
        }
    }
    // n − 1 = d·2^s with d odd
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    'bases: for a in BASES {
        let mut x = pow_mod(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul_mod(x, x, n);
            if x == n - 1 {
                continue 'bases;
            }
        }
        return false;
    }
    true
}

/// Numbers known by their residues modulo the primes seen so far: each is held as the one
/// number in 0..modulus with those residues (the Chinese remainder theorem), modulus being
/// the product of the primes.
#[derive(Debug, Clone)]
pub struct Crt {
    modulus: Integer,
    values: Vec<Integer>,
}

impl Crt {
    /// Numbers known modulo one prime.
    pub fn new(residues: &[u64], p: u64) -> Crt {
        Crt {
            modulus: Integer::from(p as i64),
            values: residues.iter().map(|&r| Integer::from(r as i64)).collect(),
        }
    }

    /// What the numbers are modulo one more prime p (not seen before). `None`, changing
    /// nothing, when the product of the primes would be past what an `Integer` holds.
    pub fn add(&mut self, residues: &[u64], p: u64) -> Option<()> {
        assert_eq!(residues.len(), self.values.len(), "one residue per number");
        let modulus = self.modulus.checked_mul(&Integer::from(p as i64))?;
        // v + m·t is still v modulo m; t is chosen so it's r modulo p
        let m_inverse = ModP::of(&self.modulus, p).inverse().expect("m is a product of other primes");
        for (v, &r) in self.values.iter_mut().zip(residues) {
            let t = ((ModP::new(r, p) - ModP::of(v, p)) * m_inverse).value();
            // v + m·t ≤ (m − 1) + m(p − 1) < m·p, which fits
            let step = self.modulus.checked_mul(&Integer::from(t as i64)).expect("m·t < m·p fits");
            *v = v.checked_add(&step).expect("v + m·t < m·p fits");
        }
        self.modulus = modulus;
        Some(())
    }

    /// One more number, 0 modulo every prime so far (`MPoly`'s gcd: a coefficient seen
    /// for the first time, 0 modulo the primes before).
    pub fn push_zero(&mut self) {
        self.values.push(Integer::ZERO);
    }

    /// The numbers as the residues' representatives nearest 0: in −m/2..=m/2. These are
    /// the numbers themselves when each is smaller than half the modulus.
    pub fn symmetric(&self) -> Vec<Integer> {
        let m = &self.modulus;
        let fold = |v: &Integer| {
            let rest = m.checked_sub(v).expect("0 ≤ v < m");
            if *v > rest { -rest } else { v.clone() }
        };
        self.values.iter().map(fold).collect()
    }

    /// Number i as a fraction a/b with |a| and b at most √(m/2), when there is one
    /// (rational reconstruction, Wang's algorithm: Euclid on (m, v), stopped halfway, as
    /// in the extended gcd). There is at most one such fraction, and when the true value
    /// is one, it's that. `None` when there's none: more primes are needed.
    pub fn rational(&self, i: usize) -> Option<Rational> {
        let m = &self.modulus;
        // "past the bound": 2·x² > m, also when 2·x² is too big to hold
        let past = |x: &Integer| x.checked_mul(x).and_then(|s| s.checked_add(&s)).is_none_or(|s| s > *m);
        let (mut r0, mut r1) = (m.clone(), self.values[i].clone());
        let (mut t0, mut t1) = (Integer::ZERO, Integer::ONE);
        // the remainders at least halve every two rounds, so this ends within twice m's
        // bits of rounds
        while past(&r1) {
            let (q, r) = r0.checked_div_rem(&r1).expect("r1 > 0 while past the bound");
            let t = t0.checked_sub(&q.checked_mul(&t1)?)?;
            (r0, r1) = (r1, r);
            (t0, t1) = (t1, t);
        }
        // r1 ≡ t1·v (mod m): v is r1/t1, if t1 is small and they have no common factor
        if t1.is_zero() || past(&t1.abs()) || r1.gcd(&t1) != Integer::ONE {
            return None;
        }
        Rational::of(r1, t1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modp(n: i64, p: u64) -> ModP {
        ModP::of(&Integer::from(n), p)
    }

    fn poly(coeffs: &[i64], p: u64) -> Poly<ModP> {
        Poly::new(coeffs.iter().map(|&c| modp(c, p)).collect()).unwrap()
    }

    /// Every factor found multiplies back to `f`, and each has the degree `distinct_degree`
    /// said its group would (`equal_degree` only ever splits one of those groups).
    #[test]
    fn distinct_and_equal_degree_split_a_product_of_known_pieces() {
        let p = 11;
        // four distinct linear factors: one group of degree 1, with four pieces in it
        let linear = [poly(&[0, 1], p), poly(&[-1, 1], p), poly(&[-2, 1], p), poly(&[-3, 1], p)];
        let f = linear.iter().skip(1).fold(linear[0].clone(), |a, b| a.checked_mul(b).unwrap());
        let groups = distinct_degree_factors(&f).unwrap();
        assert_eq!(groups.iter().map(|(_, e)| *e).collect::<Vec<_>>(), vec![1]);
        let mut pieces = equal_degree_factors(&groups[0].0, 1).unwrap();
        assert_eq!(pieces.len(), 4, "{pieces:?}");
        pieces.sort_by_key(|q| q.coeffs()[0].value());
        for (found, root) in pieces.iter().zip([0, 3, 2, 1]) {
            assert_eq!(found, &poly(&[-root, 1], p).monic().unwrap());
        }
        let product = pieces.iter().fold(Poly::constant(modp(1, p)), |a, b| a.checked_mul(b).unwrap());
        assert_eq!(product, f);

        // one linear group (two roots) and one irreducible quadratic (11 ≡ 3 mod 4, so
        // x² + 1 has no root): distinct_degree must not merge the two groups, and
        // equal_degree must leave the quadratic whole
        let quadratic = poly(&[1, 0, 1], p);
        let mixed = linear[0].checked_mul(&linear[1]).unwrap().checked_mul(&quadratic).unwrap();
        let groups = distinct_degree_factors(&mixed).unwrap();
        assert_eq!(groups.iter().map(|(_, e)| *e).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(equal_degree_factors(&groups[0].0, 1).unwrap().len(), 2);
        assert_eq!(equal_degree_factors(&groups[1].0, 2).unwrap(), vec![quadratic]);
    }

    /// Primality by trial division: the oracle for Miller–Rabin.
    fn by_trial_division(n: u64) -> bool {
        n >= 2 && (2..).take_while(|d| d * d <= n).all(|d| !n.is_multiple_of(d))
    }

    #[test]
    fn miller_rabin_agrees_with_trial_division() {
        for n in (0..20_000).chain((1 << 31) - 2_000..1 << 31) {
            assert_eq!(is_prime(n), by_trial_division(n), "{n}");
        }
        // strong pseudoprimes to some of the bases
        for n in [2047, 3215031751, 1373653, 25326001] {
            assert!(!is_prime(n), "{n}");
        }
    }

    #[test]
    fn the_primes_are_the_largest_below_2_to_the_31() {
        let first: Vec<u64> = primes().take(3).collect();
        assert_eq!(first, [2147483647, 2147483629, 2147483587]);
    }

    #[test]
    fn chinese_remainders_rebuild_numbers_and_fractions() {
        let ps: Vec<u64> = primes().take(4).collect();
        let int = |n: i128| Integer::from(n);
        let numbers = [int(0), int(-1), int(123_456_789_012_345_678_901), int(-(1 << 100))];
        let residues =
            |numbers: &[Integer], p: u64| numbers.iter().map(|n| ModP::of(n, p).value()).collect::<Vec<_>>();
        let mut crt = Crt::new(&residues(&numbers, ps[0]), ps[0]);
        for &p in &ps[1..] {
            crt.add(&residues(&numbers, p), p).unwrap();
        }
        assert_eq!(crt.symmetric(), numbers);
        // past i128 (I3a): eight primes rebuild a 200-bit number
        let big = int(1 << 100).checked_mul(&int(-(1 << 100) - 3)).unwrap();
        let mut crt = Crt::new(&residues(std::slice::from_ref(&big), ps[0]), ps[0]);
        for p in primes().skip(1).take(7) {
            crt.add(&residues(std::slice::from_ref(&big), p), p).unwrap();
        }
        assert_eq!(crt.symmetric(), [big]);
        // a fraction a/b is rebuilt from a·b⁻¹ modulo primes once |a|, b ≤ √(m/2)
        let (a, b) = (int(-987_654_321), int(1_000_000_007));
        let of = |p: u64| vec![(ModP::of(&a, p) * ModP::of(&b, p).inverse().unwrap()).value()];
        let mut crt = Crt::new(&of(ps[0]), ps[0]);
        // one prime holds too little for a 30-bit a and b: what comes back is some other
        // small fraction with that residue, which is why every caller checks its candidate
        assert_ne!(crt.rational(0), Rational::of(a.clone(), b.clone()));
        crt.add(&of(ps[1]), ps[1]).unwrap();
        crt.add(&of(ps[2]), ps[2]).unwrap();
        assert_eq!(crt.rational(0), Rational::of(a, b));
    }
}
