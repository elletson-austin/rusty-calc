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
//! Residues are below p < 2³¹, so a product of two fits in a u64. Rebuilt numbers are
//! `Integer`s and this file only uses their methods, so it doesn't know how they're stored.

use crate::exact::{Integer, Rational};

/// The most primes one gcd or solve tries, lucky or not. Four of them (about 2¹²⁴) are as
/// much as an `Integer` holds, so the rest are spares for unlucky ones.
pub const MAX_PRIMES: usize = 16;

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

/// a·b mod p, for a, b < p < 2³².
pub fn mul_mod(a: u64, b: u64, p: u64) -> u64 {
    a * b % p
}

/// a − b mod p, for a, b < p.
pub fn sub_mod(a: u64, b: u64, p: u64) -> u64 {
    (a + p - b) % p
}

/// a^k mod p, by repeated squaring (at most 64 rounds).
fn pow_mod(mut a: u64, mut k: u64, p: u64) -> u64 {
    let mut result = 1 % p;
    while k > 0 {
        if k & 1 == 1 {
            result = mul_mod(result, a, p);
        }
        a = mul_mod(a, a, p);
        k >>= 1;
    }
    result
}

/// 1/a mod a prime p (Fermat: a^(p−2)), for a not a multiple of p.
pub fn inv_mod(a: u64, p: u64) -> u64 {
    assert!(!a.is_multiple_of(p), "only a number p doesn't divide has an inverse mod p");
    pow_mod(a, p - 2, p)
}

/// n mod p, in 0..p.
pub fn residue(n: &Integer, p: u64) -> u64 {
    let r = n.magnitude_rem(p);
    // −|n| ≡ p − r
    if n.signum() < 0 && r != 0 { p - r } else { r }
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
        let m_inverse = inv_mod(residue(&self.modulus, p), p); // m is a product of other primes
        for (v, &r) in self.values.iter_mut().zip(residues) {
            let t = mul_mod(sub_mod(r, residue(v, p), p), m_inverse, p);
            // v + m·t ≤ (m − 1) + m(p − 1) < m·p, which fits
            let step = self.modulus.checked_mul(&Integer::from(t as i64)).expect("m·t < m·p fits");
            *v = v.checked_add(&step).expect("v + m·t < m·p fits");
        }
        self.modulus = modulus;
        Some(())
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
            |numbers: &[Integer], p: u64| numbers.iter().map(|n| residue(n, p)).collect::<Vec<_>>();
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
        let of = |p: u64| vec![mul_mod(residue(&a, p), inv_mod(residue(&b, p), p), p)];
        let mut crt = Crt::new(&of(ps[0]), ps[0]);
        // one prime holds too little for a 30-bit a and b: what comes back is some other
        // small fraction with that residue, which is why every caller checks its candidate
        assert_ne!(crt.rational(0), Rational::of(a.clone(), b.clone()));
        crt.add(&of(ps[1]), ps[1]).unwrap();
        crt.add(&of(ps[2]), ps[2]).unwrap();
        assert_eq!(crt.rational(0), Rational::of(a, b));
    }
}
