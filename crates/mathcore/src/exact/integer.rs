//! Exact whole numbers: the one home for integer arithmetic (docs/design/numbers.md, O4a).
//! Before it, four modules each had their own gcd.
//!
//! An `Integer` is any `i128` except `i128::MIN`, so negating and taking the magnitude
//! never overflow. Arithmetic is exact or nothing: an operation whose result doesn't fit
//! gives `None`, never a wrong answer, and the caller decides what that means.

use std::fmt;

/// A whole number. The field is visible to `Rational` (same folder), whose overflow-safe
/// algorithms work on the parts directly, and to nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Integer(pub(super) i128);

/// Euclid's algorithm on magnitudes: the crate's only copy. Each two steps at least halve
/// `a`, so it ends within 2·128 rounds. gcd(0, 0) is 0.
pub(super) fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Integer {
    pub const ZERO: Integer = Integer(0);
    pub const ONE: Integer = Integer(1);

    /// `n` as an Integer; `None` only for `i128::MIN`.
    pub fn new(n: i128) -> Option<Integer> {
        (n != i128::MIN).then_some(Integer(n))
    }

    /// The value as an `i128`, when it fits (always, while that's how it's stored).
    pub fn to_i128(self) -> Option<i128> {
        Some(self.0)
    }

    /// The value as an `i64`, when it fits.
    pub fn to_i64(self) -> Option<i64> {
        i64::try_from(self.0).ok()
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_even(self) -> bool {
        self.0 % 2 == 0
    }

    /// −1, 0 or 1.
    pub fn signum(self) -> i32 {
        self.0.signum() as i32
    }

    /// Never overflows: `i128::MIN` is never an Integer.
    pub fn abs(self) -> Integer {
        Integer(self.0.abs())
    }

    pub fn checked_add(self, other: Integer) -> Option<Integer> {
        Integer::new(self.0.checked_add(other.0)?)
    }

    pub fn checked_sub(self, other: Integer) -> Option<Integer> {
        Integer::new(self.0.checked_sub(other.0)?)
    }

    pub fn checked_mul(self, other: Integer) -> Option<Integer> {
        Integer::new(self.0.checked_mul(other.0)?)
    }

    /// The quotient rounded toward zero and the remainder (with self's sign), as Rust's
    /// `/` and `%`: 7 = 3·2 + 1, −7 = −3·2 − 1. `None` when dividing by zero.
    pub fn checked_div_rem(self, other: Integer) -> Option<(Integer, Integer)> {
        // never overflows: i128::MIN / −1 is the only case, and MIN is never an Integer
        Some((Integer(self.0.checked_div(other.0)?), Integer(self.0.checked_rem(other.0)?)))
    }

    /// The remainder of `checked_div_rem`; `None` when dividing by zero.
    pub fn checked_rem(self, other: Integer) -> Option<Integer> {
        Some(Integer(self.0.checked_rem(other.0)?))
    }

    /// The greatest common divisor of the magnitudes; gcd(0, 0) is 0. Never overflows: it
    /// divides a magnitude, which is below 2^127.
    pub fn gcd(self, other: Integer) -> Integer {
        let g = gcd_u128(self.0.unsigned_abs(), other.0.unsigned_abs());
        Integer(i128::try_from(g).expect("a gcd divides a magnitude below 2^127"))
    }

    /// The least common multiple of the magnitudes; 0 when either is 0. `None` when it
    /// doesn't fit.
    pub fn checked_lcm(self, other: Integer) -> Option<Integer> {
        if self.is_zero() || other.is_zero() {
            return Some(Integer::ZERO);
        }
        // divide first, so only the result can overflow
        (self.abs().0 / self.gcd(other).0).checked_mul(other.abs().0).and_then(Integer::new)
    }

    /// The whole square root, if this is a perfect square (0, 1, 4, 9, …); `None` for a
    /// negative number or one that isn't a square. Bisection on whole numbers: exact, and at
    /// most 64 steps, since a root of a magnitude below 2^127 is below 2^64.
    pub fn sqrt_exact(self) -> Option<Integer> {
        if self.0 < 0 {
            return None;
        }
        let n = self.0.unsigned_abs();
        let (mut lo, mut hi) = (0u128, 1u128 << 64);
        // the largest r with r² ≤ n is in [lo, hi)
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if mid.checked_mul(mid).is_some_and(|square| square <= n) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo * lo == n).then(|| Integer(i128::try_from(lo).expect("a root below 2^64 fits")))
    }

    /// n = k²·m for n > 0, the square part k taken out as far as trial division finds:
    /// (k, m). √8 = 2√2 is (2, 2). The squares of primes up to `SQUARE_PART_LIMIT` all come
    /// out, and so does what's left if it's a square; a larger prime squared times
    /// something else (only in huge n) stays in m, which is still k²·m = n, just not the
    /// simplest. Bounded by the limit. `None` for n ≤ 0.
    pub fn square_part(self) -> Option<(Integer, Integer)> {
        if self.0 <= 0 {
            return None;
        }
        let (mut k, mut m) = (1i128, self.0);
        let mut d = 2i128;
        while d <= SQUARE_PART_LIMIT && d * d <= m {
            while m % (d * d) == 0 {
                m /= d * d;
                k *= d; // k² divides n, so k fits
            }
            d += 1;
        }
        if let Some(root) = Integer(m).sqrt_exact() {
            k *= root.0;
            m = 1;
        }
        Some((Integer(k), Integer(m)))
    }
}

/// How far `Integer::square_part` tries divisors.
pub const SQUARE_PART_LIMIT: i128 = 1_000_000;

impl From<i64> for Integer {
    fn from(n: i64) -> Integer {
        Integer(i128::from(n))
    }
}

impl std::ops::Neg for Integer {
    type Output = Integer;

    /// Never overflows: `i128::MIN` is never an Integer.
    fn neg(self) -> Integer {
        Integer(-self.0)
    }
}

impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
