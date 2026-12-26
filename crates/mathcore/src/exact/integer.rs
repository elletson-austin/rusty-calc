//! Exact whole numbers: the one home for integer arithmetic (docs/design/numbers.md, O4a;
//! big since I3a, docs/design/cas/i3-risch.md). Before O4a, four modules each had a gcd.
//!
//! An `Integer` is any whole number of at most `MAX_BITS` bits. Those that fit an `i64`
//! are held inline (`Small`), so the common case never allocates and an `Integer` is 16
//! bytes, as the `i128` it replaced; larger ones hold their magnitude's limbs (`nat.rs`)
//! in a box. Each number has one form, so `==` is equality of values. Arithmetic is exact
//! or nothing: a result past `MAX_BITS` gives `None`, never a wrong answer, and the caller
//! decides what that means (an exact number in a formula turns approximate, C1b).

use std::cmp::Ordering;
use std::fmt;

use super::nat;

/// The most bits an `Integer` holds: 2^32768 is about 1.4·10^9864, so nearly 10 000
/// digits (I3a: one cap for every exact number, the user's choice). It bounds the work of
/// every operation: a product of two such numbers is 512 × 512 limb products.
pub const MAX_BITS: u64 = 32_768;

/// The most decimal digits a number of `MAX_BITS` bits has (⌈32768·log₁₀2⌉).
const MAX_DIGITS: usize = 9_865;

/// A whole number. The representation is private to this folder: `Rational` (next door)
/// uses the unbounded operations below for steps whose results it doesn't keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Integer(Repr);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Repr {
    /// Every value that fits an `i64`, and only those.
    Small(i64),
    /// Every other value.
    Big(Box<Big>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Big {
    negative: bool,
    /// Trimmed limbs, lowest first (`nat.rs`); the value is outside the `i64` range.
    magnitude: Vec<u64>,
}

/// Euclid's algorithm on magnitudes below 2^128. Each two steps at least halve `a`, so it
/// ends within 2·128 rounds. gcd(0, 0) is 0.
fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        // nearly every number is this small, and a u64 division is several times faster
        if let (Ok(a), Ok(b)) = (u64::try_from(a), u64::try_from(b)) {
            return u128::from(gcd_u64(a, b));
        }
        (a, b) = (b, a % b);
    }
    a
}

/// `gcd_u128` once both numbers fit a limb.
fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// gcd(a, b) when a is a power of two, 2^i, and b isn't 0: 2^min(i, b's trailing zeros).
fn power_of_two_gcd(a: &[u64], b: &[u64]) -> Option<u64> {
    let (&top, low) = a.split_last()?;
    if !top.is_power_of_two() || low.iter().any(|&limb| limb != 0) {
        return None;
    }
    let zeros = |m: &[u64]| {
        let (i, limb) = m.iter().enumerate().find(|(_, limb)| **limb != 0)?;
        Some(64 * i as u64 + u64::from(limb.trailing_zeros()))
    };
    Some(zeros(a)?.min(zeros(b)?))
}

impl Integer {
    pub const ZERO: Integer = Integer(Repr::Small(0));
    pub const ONE: Integer = Integer(Repr::Small(1));

    /// The number with this sign and magnitude, in its one form; any size (the callers
    /// that keep it check `MAX_BITS`).
    fn from_parts(negative: bool, magnitude: Vec<u64>) -> Integer {
        let small = match magnitude.as_slice() {
            [] => Some(0),
            [m] if *m <= i64::MAX as u64 => Some(if negative { -(*m as i64) } else { *m as i64 }),
            [m] if negative && *m == 1 << 63 => Some(i64::MIN),
            _ => None,
        };
        match small {
            Some(n) => Integer(Repr::Small(n)),
            None => Integer(Repr::Big(Box::new(Big { negative, magnitude }))),
        }
    }

    /// The sign (true for negative) and the magnitude's limbs, without copying them: a
    /// small number's one limb is written into `buf`.
    fn view<'a>(&'a self, buf: &'a mut [u64; 1]) -> (bool, &'a [u64]) {
        match &self.0 {
            Repr::Small(n) => {
                buf[0] = n.unsigned_abs();
                (*n < 0, if *n == 0 { &buf[..0] } else { &buf[..] })
            }
            Repr::Big(big) => (big.negative, &big.magnitude),
        }
    }

    /// How far trial division by numbers up to `limit` may go on this number: `limit` for
    /// one of up to 128 bits (all an i128 held), and less for a larger one by the square of
    /// how much larger: each division takes longer, and small divisors say less about a big
    /// number (I3a: 1/4 of `limit` at 256 bits, 1/400 at 2560). At least 100, so small
    /// factors still come out. `Integer::square_part` and `factor`'s divisors share it.
    #[must_use]
    pub fn trial_limit(&self, limit: u64) -> u64 {
        let ratio = (self.bits().max(128) as f64 / 128.0).powi(2);
        ((limit as f64 / ratio) as u64).max(limit.min(100))
    }

    /// Itself, if it is within `MAX_BITS`.
    fn bounded(self) -> Option<Integer> {
        (self.bits() <= MAX_BITS).then_some(self)
    }

    /// How many bits the magnitude takes: 0 for 0, 3 for ±5.
    #[must_use]
    pub fn bits(&self) -> u64 {
        match &self.0 {
            Repr::Small(n) => u64::from(64 - n.unsigned_abs().leading_zeros()),
            Repr::Big(big) => nat::bits(&big.magnitude),
        }
    }

    /// The value as an `i128`, when it fits.
    #[must_use]
    pub fn to_i128(&self) -> Option<i128> {
        match &self.0 {
            Repr::Small(n) => Some(i128::from(*n)),
            Repr::Big(big) => {
                let m = nat::to_u128(&big.magnitude)?;
                if big.negative {
                    (m <= 1 << 127).then(|| (m as i128).wrapping_neg())
                } else {
                    i128::try_from(m).ok()
                }
            }
        }
    }

    /// The value as an `i64`, when it fits.
    #[must_use]
    pub fn to_i64(&self) -> Option<i64> {
        match &self.0 {
            Repr::Small(n) => Some(*n),
            Repr::Big(_) => None,
        }
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == Repr::Small(0)
    }

    #[must_use]
    pub fn is_even(&self) -> bool {
        match &self.0 {
            Repr::Small(n) => n % 2 == 0,
            Repr::Big(big) => big.magnitude[0] % 2 == 0,
        }
    }

    /// −1, 0 or 1.
    #[must_use]
    pub fn signum(&self) -> i32 {
        match &self.0 {
            Repr::Small(n) => n.signum() as i32,
            Repr::Big(big) => {
                if big.negative {
                    -1
                } else {
                    1
                }
            }
        }
    }

    #[must_use]
    pub fn abs(&self) -> Integer {
        if self.signum() < 0 { -self } else { self.clone() }
    }

    #[must_use]
    pub fn checked_add(&self, other: &Integer) -> Option<Integer> {
        if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &other.0) {
            return Some(Integer::from(i128::from(*a) + i128::from(*b)));
        }
        let (mut buf_a, mut buf_b) = ([0], [0]);
        let ((sa, ma), (sb, mb)) = (self.view(&mut buf_a), other.view(&mut buf_b));
        let sum = if sa == sb {
            Integer::from_parts(sa, nat::add(ma, mb))
        } else {
            // opposite signs: the larger magnitude wins
            match nat::cmp(ma, mb) {
                Ordering::Less => Integer::from_parts(sb, nat::sub(mb, ma)),
                _ => Integer::from_parts(sa, nat::sub(ma, mb)),
            }
        };
        sum.bounded()
    }

    #[must_use]
    pub fn checked_sub(&self, other: &Integer) -> Option<Integer> {
        self.checked_add(&-other)
    }

    #[must_use]
    pub fn checked_mul(&self, other: &Integer) -> Option<Integer> {
        self.mul_unbounded(other).bounded()
    }

    /// The product, of any size: for `Rational`'s steps whose results it doesn't keep
    /// (comparing by cross-multiplying); two numbers within `MAX_BITS` give one within
    /// twice that.
    pub(super) fn mul_unbounded(&self, other: &Integer) -> Integer {
        if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &other.0) {
            return Integer::from(i128::from(*a) * i128::from(*b));
        }
        let (mut buf_a, mut buf_b) = ([0], [0]);
        let ((sa, ma), (sb, mb)) = (self.view(&mut buf_a), other.view(&mut buf_b));
        Integer::from_parts(sa != sb, nat::mul(ma, mb))
    }

    /// The quotient rounded toward zero and the remainder (with self's sign), as Rust's
    /// `/` and `%`: 7 = 3·2 + 1, −7 = −3·2 − 1. `None` when dividing by zero. Never larger
    /// than self, so never past the bound when self isn't.
    #[must_use]
    pub fn checked_div_rem(&self, other: &Integer) -> Option<(Integer, Integer)> {
        if other.is_zero() {
            return None;
        }
        if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &other.0) {
            // in i128: i64::MIN / −1 doesn't fit an i64
            let (a, b) = (i128::from(*a), i128::from(*b));
            return Some((Integer::from(a / b), Integer::from(a % b)));
        }
        let (mut buf_a, mut buf_b) = ([0], [0]);
        let ((sa, ma), (sb, mb)) = (self.view(&mut buf_a), other.view(&mut buf_b));
        let (q, r) = nat::div_rem(ma, mb);
        Some((Integer::from_parts(sa != sb, q), Integer::from_parts(sa, r)))
    }

    /// |self| mod d, for d > 0, with nothing built: trial division and residues modulo
    /// primes, the hot loops of `factor` and the modular algorithms.
    #[must_use]
    pub fn magnitude_rem(&self, d: u64) -> u64 {
        assert!(d != 0, "magnitude_rem needs a positive divisor");
        match &self.0 {
            Repr::Small(n) => n.unsigned_abs() % d,
            Repr::Big(big) => nat::rem_small(&big.magnitude, d),
        }
    }

    /// The remainder of `checked_div_rem`; `None` when dividing by zero.
    #[must_use]
    pub fn checked_rem(&self, other: &Integer) -> Option<Integer> {
        match (&self.0, &other.0) {
            (_, Repr::Small(0)) => None,
            // a big number modulo a small one (residues modulo primes): no quotient built
            (Repr::Big(big), Repr::Small(d)) => {
                let r = nat::rem_small(&big.magnitude, d.unsigned_abs());
                let r = i128::from(r);
                Some(Integer::from(if big.negative { -r } else { r }))
            }
            _ => Some(self.checked_div_rem(other)?.1),
        }
    }

    /// The greatest common divisor of the magnitudes; gcd(0, 0) is 0. Never larger than
    /// either, so never past the bound.
    #[must_use]
    pub fn gcd(&self, other: &Integer) -> Integer {
        let (mut buf_a, mut buf_b) = ([0], [0]);
        let (a, b) = (self.view(&mut buf_a).1, other.view(&mut buf_b).1);
        // the common case, with nothing allocated: every fraction made asks for two gcds
        if let (Some(x), Some(y)) = (nat::to_u128(a), nat::to_u128(b)) {
            return Integer::from_parts(false, nat::from_u128(gcd_u128(x, y)));
        }
        let (mut a, mut b) = (a.to_vec(), b.to_vec());
        // with a power of two, the answer is a shift: the ends of an interval are all such
        // fractions, and Euclid's hundreds of divisions on them made a ln at 256 bits take
        // 90 ms (organization.md, "Property test times")
        if let Some(k) = power_of_two_gcd(&a, &b).or_else(|| power_of_two_gcd(&b, &a)) {
            let mut magnitude = vec![0; usize::try_from(k / 64).expect("no more limbs than a number has")];
            magnitude.push(1 << (k % 64));
            return Integer::from_parts(false, magnitude);
        }
        // each two rounds at least halve the larger number
        let rounds = 2 * nat::bits(&a).max(nat::bits(&b)) + 2;
        for _ in 0..=rounds {
            if let (Some(x), Some(y)) = (nat::to_u128(&a), nat::to_u128(&b)) {
                return Integer::from_parts(false, nat::from_u128(gcd_u128(x, y)));
            }
            if b.is_empty() {
                return Integer::from_parts(false, a);
            }
            let r = nat::div_rem(&a, &b).1;
            (a, b) = (b, r);
        }
        unreachable!("Euclid's algorithm ends within twice the bits of its numbers")
    }

    /// The least common multiple of the magnitudes; 0 when either is 0. `None` past the
    /// bound.
    #[must_use]
    pub fn checked_lcm(&self, other: &Integer) -> Option<Integer> {
        if self.is_zero() || other.is_zero() {
            return Some(Integer::ZERO);
        }
        // divide first: |a|/gcd is whole
        let (quotient, _) = self.abs().checked_div_rem(&self.gcd(other))?;
        quotient.checked_mul(&other.abs())
    }

    /// self^k. 0^0 is 1. `None` past the bound, found before working it out when the
    /// answer must be too big (2^(10^9) costs nothing).
    #[must_use]
    pub fn checked_pow(&self, k: u32) -> Option<Integer> {
        // |self| ≥ 2^(bits − 1), so the power has more than (bits − 1)·k bits
        let at_least = (self.bits().saturating_sub(1)).saturating_mul(u64::from(k));
        if at_least >= MAX_BITS {
            return None;
        }
        self.pow_unbounded(k).bounded()
    }

    /// self^k of any size, by squaring: for `Rational`'s scaling by powers of ten, which
    /// it bounds itself. At most 32 squarings.
    pub(super) fn pow_unbounded(&self, mut k: u32) -> Integer {
        let (mut result, mut base) = (Integer::ONE, self.clone());
        while k > 0 {
            if k & 1 == 1 {
                result = result.mul_unbounded(&base);
            }
            k >>= 1;
            if k > 0 {
                base = base.mul_unbounded(&base);
            }
        }
        result
    }

    /// The whole square root, if this is a perfect square (0, 1, 4, 9, …); `None` for a
    /// negative number or one that isn't a square.
    #[must_use]
    pub fn sqrt_exact(&self) -> Option<Integer> {
        if self.signum() < 0 {
            return None;
        }
        let mut buf = [0];
        let n = self.view(&mut buf).1;
        let root = floor_sqrt(n);
        (nat::cmp(&nat::mul(&root, &root), n) == Ordering::Equal).then(|| Integer::from_parts(false, root))
    }

    /// ⌊√self⌋, for a number ≥ 0 (8 → 2); `None` for a negative one. The one floor root: the
    /// interval square root (`Precision::sqrt`) scales a fraction up and takes this.
    #[must_use]
    pub fn sqrt_floor(&self) -> Option<Integer> {
        if self.signum() < 0 {
            return None;
        }
        let mut buf = [0];
        let n = self.view(&mut buf).1;
        Some(Integer::from_parts(false, floor_sqrt(n)))
    }

    /// The whole `k`th root, if this is a perfect `k`th power (16 is one for k = 4); `None`
    /// for a negative number, k = 0 or a number that isn't. Newton's iteration from a
    /// power of two above the root, at most `bits/k + 2` steps, each bounded like a division.
    #[must_use]
    pub fn root_exact(&self, k: u32) -> Option<Integer> {
        if self.signum() < 0 || k == 0 {
            return None;
        }
        if k == 1 || self.is_zero() || *self == Integer::ONE {
            return Some(self.clone());
        }
        // a root of 2 or more needs 2^k ≤ n, which has k + 1 bits
        if u64::from(k) >= self.bits() {
            return None;
        }
        if k == 2 {
            return self.sqrt_exact();
        }
        // Newton: x ← ((k − 1)·x + n / x^(k−1)) / k falls to ⌊root⌋ from any start above it
        let top = u32::try_from(self.bits() / u64::from(k) + 1).ok()?;
        let mut x = Integer::from(2i64).checked_pow(top)?;
        let (k_less, k_whole) = (Integer::from(i64::from(k) - 1), Integer::from(i64::from(k)));
        // 2 bits of progress per step at the least, so a bound on the steps is a bound on the work
        for _ in 0..=top {
            let power = x.checked_pow(k - 1)?;
            let (quotient, _) = self.checked_div_rem(&power)?;
            let next = k_less.checked_mul(&x)?.checked_add(&quotient)?.checked_div_rem(&k_whole)?.0;
            if next >= x {
                return (x.checked_pow(k)? == *self).then_some(x);
            }
            x = next;
        }
        None
    }

    /// n = k²·m for n > 0, the square part k taken out as far as trial division finds:
    /// (k, m). √8 = 2√2 is (2, 2). The squares of primes up to `SQUARE_PART_LIMIT` all come
    /// out (fewer past 128 bits: `trial_limit`), and so does what's left beside the smaller
    /// primes if it's a square; two larger primes, one of them squared, stay in m, which is
    /// still k²·m = n, just not the simplest. `None` for n ≤ 0.
    ///
    /// Each prime found is taken out of n whole, so the search ends at the cube root of what's
    /// left, not its square root: with no prime factor up to ∛r, r has at most two, and holds
    /// a square only by being one (a cubic's roots ask for √n of 12 digits hundreds of times:
    /// `numbers.md`, "Square parts by cube roots").
    #[must_use]
    pub fn square_part(&self) -> Option<(Integer, Integer)> {
        if self.signum() <= 0 {
            return None;
        }
        let limit = self.trial_limit(SQUARE_PART_LIMIT);
        let mut buf = [0];
        let mut left = Unfactored::of(self.view(&mut buf).1.to_vec());
        // n = k²·once·left, no prime tried so far in `left`
        let (mut k, mut once) = (Integer::ONE, Integer::ONE);
        let mut take_out = |d: u64, left: &mut Unfactored| {
            let mut twice = false;
            while left.rem(d) == 0 {
                *left = left.divided(d);
                let d = Integer::from(i128::from(d));
                // all of these divide n: smaller
                if twice {
                    k = k.mul_unbounded(&d);
                }
                twice = !twice;
            }
            if twice {
                once = once.mul_unbounded(&Integer::from(i128::from(d)));
            }
        };
        for d in [2, 3, 5] {
            take_out(d, &mut left);
        }
        // the numbers prime to 30, a few at a time: every prime, and products of primes, which
        // divide nothing once their primes are out. Up to 2^20, three fit in one remainder
        const TURN: [&[u64]; 3] = [&[7, 11, 13], &[17, 19, 23], &[29, 31]];
        for base in (0..limit).step_by(30) {
            if left.is_below_cube(base + 7) {
                break;
            }
            for few in TURN {
                let r = left.rem(few.iter().map(|o| base + o).product());
                for d in few.iter().map(|o| base + o).filter(|&d| d <= limit && r.is_multiple_of(d)) {
                    take_out(d, &mut left);
                }
            }
        }
        let left = left.into_integer();
        Some(match left.sqrt_exact() {
            Some(root) => (k.mul_unbounded(&root), once),
            None => (k, once.mul_unbounded(&left)),
        })
    }

    /// The number written in decimal digits (`"123"`, no sign); `None` for anything else,
    /// or one past the bound.
    #[must_use]
    pub fn from_decimal(digits: &str) -> Option<Integer> {
        if digits.trim_start_matches('0').len() > MAX_DIGITS {
            return None; // past the bound: don't read it all first
        }
        Integer::from_parts(false, nat::from_decimal(digits)?).bounded()
    }
}

/// How far `Integer::square_part` tries divisors (for a number of up to 128 bits).
pub const SQUARE_PART_LIMIT: u64 = 1_000_000;

/// What `square_part` hasn't factored yet: a plain number once it fits in 128 bits (the common
/// case: no limbs, nothing allocated per divisor).
enum Unfactored {
    Plain(u128),
    Limbs(Vec<u64>),
}

impl Unfactored {
    fn of(limbs: Vec<u64>) -> Unfactored {
        nat::to_u128(&limbs).map_or(Unfactored::Limbs(limbs), Unfactored::Plain)
    }

    fn rem(&self, d: u64) -> u64 {
        match self {
            Unfactored::Plain(n) => match u64::try_from(*n) {
                Ok(n) => n % d,
                Err(_) => (n % u128::from(d)) as u64,
            },
            Unfactored::Limbs(n) => nat::rem_small(n, d),
        }
    }

    fn divided(&self, d: u64) -> Unfactored {
        match self {
            Unfactored::Plain(n) => Unfactored::Plain(n / u128::from(d)),
            Unfactored::Limbs(n) => Unfactored::of(nat::div_rem_small(n, d).0),
        }
    }

    /// Whether it is below d³ (limbs are past 2^128, over any d tried cubed).
    fn is_below_cube(&self, d: u64) -> bool {
        match self {
            Unfactored::Plain(n) => *n < u128::from(d).pow(3),
            Unfactored::Limbs(_) => false,
        }
    }

    fn into_integer(self) -> Integer {
        Integer::from_parts(
            false,
            match self {
                Unfactored::Plain(n) => nat::from_u128(n),
                Unfactored::Limbs(n) => n,
            },
        )
    }
}

/// ⌊√n⌋ by Newton's method from above: x ↦ (x + n/x)/2 falls to the root, at least
/// halving its distance each step, from a start below twice the root; so at most about
/// half n's bits of steps.
fn floor_sqrt(n: &[u64]) -> Vec<u64> {
    if n.is_empty() {
        return Vec::new();
    }
    // 2^⌈bits/2⌉ ≥ √n
    let half = nat::bits(n).div_ceil(2);
    let mut x = vec![0u64; (half / 64) as usize];
    x.push(1u64 << (half % 64));
    for _ in 0..=nat::bits(n) {
        let (q, _) = nat::div_rem(n, &x);
        let (y, _) = nat::div_rem_small(&nat::add(&x, &q), 2);
        if nat::cmp(&y, &x) != Ordering::Less {
            return x;
        }
        x = y;
    }
    unreachable!("Newton's method for √n ends within n's bits of steps")
}

impl From<i64> for Integer {
    fn from(n: i64) -> Integer {
        Integer(Repr::Small(n))
    }
}

impl From<i128> for Integer {
    fn from(n: i128) -> Integer {
        match i64::try_from(n) {
            Ok(small) => Integer(Repr::Small(small)),
            Err(_) => Integer::from_parts(n < 0, nat::from_u128(n.unsigned_abs())),
        }
    }
}

impl std::ops::Neg for &Integer {
    type Output = Integer;

    fn neg(self) -> Integer {
        match &self.0 {
            Repr::Small(n) => Integer::from(-i128::from(*n)),
            Repr::Big(big) => Integer::from_parts(!big.negative, big.magnitude.clone()),
        }
    }
}

impl std::ops::Neg for Integer {
    type Output = Integer;

    fn neg(self) -> Integer {
        -&self
    }
}

impl Ord for Integer {
    fn cmp(&self, other: &Integer) -> Ordering {
        if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &other.0) {
            return a.cmp(b);
        }
        let (mut buf_a, mut buf_b) = ([0], [0]);
        let ((sa, ma), (sb, mb)) = (self.view(&mut buf_a), other.view(&mut buf_b));
        match (sa, sb) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => nat::cmp(ma, mb),
            (true, true) => nat::cmp(mb, ma),
        }
    }
}

impl PartialOrd for Integer {
    fn partial_cmp(&self, other: &Integer) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Small(n) => write!(f, "{n}"),
            Repr::Big(big) => {
                let sign = if big.negative { "-" } else { "" };
                write!(f, "{sign}{}", nat::to_decimal(&big.magnitude))
            }
        }
    }
}
