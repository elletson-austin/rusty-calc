//! Numbers modulo a prime p below 2³¹ (docs/design/numbers.md, O4b and O4c; a `Field`
//! since I3b): the field the modular gcd and solver work in, where nothing grows. Each
//! number carries its p, so it is its own field's description; two numbers modulo
//! different primes never meet (a bug if they do).
//!
//! Residues are below p < 2³², so a product of two fits in a u64. `mul_mod` and `pow_mod`
//! take any modulus below 2³² (not only primes): `cas::modular`'s primality test uses them.

use std::fmt;

use crate::exact::Integer;
use crate::exact::field::Field;

/// A number modulo a prime p: `value` in 0..p.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ModP {
    value: u64,
    p: u64,
}

impl ModP {
    /// n mod p, for a prime p below 2³¹ (taken on trust: the callers' primes come from
    /// `cas::modular::primes`).
    #[must_use]
    pub fn new(n: u64, p: u64) -> ModP {
        assert!((2..1 << 31).contains(&p), "residues are modulo a prime below 2³¹");
        ModP { value: n % p, p }
    }

    /// An integer modulo p.
    #[must_use]
    pub fn of(n: &Integer, p: u64) -> ModP {
        let r = n.magnitude_rem(p);
        // −|n| ≡ p − r
        ModP::new(if n.signum() < 0 && r != 0 { p - r } else { r }, p)
    }

    /// The representative in 0..p.
    #[must_use]
    pub fn value(self) -> u64 {
        self.value
    }

    #[must_use]
    pub fn prime(self) -> u64 {
        self.p
    }

    /// 1/self (Fermat: a^(p−2)); `None` for 0.
    #[must_use]
    pub fn inverse(self) -> Option<ModP> {
        (self.value != 0).then(|| ModP { value: pow_mod(self.value, self.p - 2, self.p), p: self.p })
    }

    fn with(self, other: ModP, op: impl FnOnce(u64, u64, u64) -> u64) -> ModP {
        assert_eq!(self.p, other.p, "numbers modulo different primes never meet");
        ModP { value: op(self.value, other.value, self.p), p: self.p }
    }
}

impl fmt::Debug for ModP {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (mod {})", self.value, self.p)
    }
}

// Modulo p nothing overflows, so the operators don't return Options (`Field`'s methods,
// which must, wrap them).
impl std::ops::Add for ModP {
    type Output = ModP;
    fn add(self, other: ModP) -> ModP {
        self.with(other, |a, b, p| (a + b) % p)
    }
}

impl std::ops::Sub for ModP {
    type Output = ModP;
    fn sub(self, other: ModP) -> ModP {
        self.with(other, |a, b, p| (a + p - b) % p)
    }
}

impl std::ops::Mul for ModP {
    type Output = ModP;
    fn mul(self, other: ModP) -> ModP {
        self.with(other, mul_mod)
    }
}
impl Field for ModP {
    fn zero(&self) -> ModP {
        ModP { value: 0, p: self.p }
    }

    fn one(&self) -> ModP {
        ModP { value: 1, p: self.p }
    }

    fn is_zero(&self) -> bool {
        self.value == 0
    }

    fn checked_add(&self, other: &ModP) -> Option<ModP> {
        Some(*self + *other)
    }

    fn checked_sub(&self, other: &ModP) -> Option<ModP> {
        Some(*self - *other)
    }

    fn checked_mul(&self, other: &ModP) -> Option<ModP> {
        Some(*self * *other)
    }

    fn checked_div(&self, other: &ModP) -> Option<ModP> {
        Some(*self * other.inverse()?)
    }

    fn negate(&self) -> ModP {
        ModP { value: (self.p - self.value) % self.p, p: self.p }
    }

    fn times(&self, k: i64) -> Option<ModP> {
        Some(*self * ModP::of(&Integer::from(k), self.p))
    }

    fn size(&self) -> usize {
        1
    }
}

/// a·b mod n, for a, b < n < 2³².
pub fn mul_mod(a: u64, b: u64, n: u64) -> u64 {
    a * b % n
}

/// a^k mod n, for a < n < 2³², by repeated squaring (at most 64 rounds).
pub fn pow_mod(mut a: u64, mut k: u64, n: u64) -> u64 {
    let mut result = 1 % n;
    while k > 0 {
        if k & 1 == 1 {
            result = mul_mod(result, a, n);
        }
        a = mul_mod(a, a, n);
        k >>= 1;
    }
    result
}
