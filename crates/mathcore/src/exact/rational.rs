//! Exact fractions: the exact numbers of the CAS (docs/design/cas/c1-canon.md, C1a).
//!
//! A `Rational` is a numerator and a positive denominator in lowest terms, so each value has
//! exactly one representation and `==` is equality of values. Both parts are `Integer`s,
//! so each is at most `MAX_BITS` (I3a, docs/design/cas/i3-risch.md).
//!
//! Arithmetic is exact or nothing: every operation returns `None` when a part of its
//! result would be past `MAX_BITS`, never a wrong answer. The caller decides what to do
//! then (C1b: the number becomes approximate). Steps whose results aren't kept (comparing,
//! the digits of `to_f64`) use `Integer`'s unbounded operations, so they never fail.

use std::cmp::Ordering;
use std::fmt;

use super::integer::Integer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rational {
    num: Integer,
    /// Always > 0, and shares no factor with `num`.
    den: Integer,
}

/// Significant digits worked out when turning a fraction into an f64 (see `to_f64`): at
/// least 40, and one more for the estimate of where they start being off by one.
const F64_DIGITS: u64 = 42;

/// log₁₀2, for estimating a number's decimal digits from its bits.
const LOG10_2: f64 = std::f64::consts::LOG10_2;

impl Rational {
    pub const ZERO: Rational = Rational { num: Integer::ZERO, den: Integer::ONE };
    pub const ONE: Rational = Rational { num: Integer::ONE, den: Integer::ONE };

    /// `num/den` in lowest terms; `None` for a zero denominator.
    #[must_use]
    pub fn new(num: i128, den: i128) -> Option<Rational> {
        Rational::of(Integer::from(num), Integer::from(den))
    }

    /// `num/den` in lowest terms; `None` for a zero denominator. The parts only get
    /// smaller, so this never meets the bound.
    #[must_use]
    pub fn of(num: Integer, den: Integer) -> Option<Rational> {
        if den.is_zero() {
            return None;
        }
        let g = num.gcd(&den); // ≥ 1, since den ≠ 0
        let (num, _) = num.checked_div_rem(&g)?;
        let (den, _) = den.checked_div_rem(&g)?;
        Some(if den.signum() < 0 { Rational { num: -num, den: -den } } else { Rational { num, den } })
    }

    /// The whole number `n`.
    #[must_use]
    pub fn integer(n: i128) -> Rational {
        Rational::from(Integer::from(n))
    }

    #[must_use]
    pub fn numer(&self) -> &Integer {
        &self.num
    }

    /// Always positive.
    #[must_use]
    pub fn denom(&self) -> &Integer {
        &self.den
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    #[must_use]
    pub fn is_integer(&self) -> bool {
        self.den == Integer::ONE
    }

    #[must_use]
    pub fn to_integer(&self) -> Option<Integer> {
        self.is_integer().then(|| self.num.clone())
    }

    /// ⌊q⌋: 7/2 is 3, −1/2 is −1.
    #[must_use]
    pub fn floor(&self) -> Option<Integer> {
        let (whole, rest) = self.num.checked_div_rem(&self.den)?;
        if rest.signum() < 0 { whole.checked_sub(&Integer::ONE) } else { Some(whole) }
    }

    /// −1, 0 or 1.
    #[must_use]
    pub fn signum(&self) -> i32 {
        self.num.signum()
    }

    /// The content of a list of fractions: the gcd of their numerators over the lcm of
    /// their denominators, positive (0 when all are 0, or there are none). Dividing each by
    /// it leaves whole numbers with no common factor. `None` when the lcm is past the bound.
    #[must_use]
    pub fn content(values: &[Rational]) -> Option<Rational> {
        let (mut g, mut l) = (Integer::ZERO, Integer::ONE);
        for q in values {
            g = g.gcd(&q.num);
            l = l.checked_lcm(&q.den)?;
        }
        Rational::of(g, l)
    }

    #[must_use]
    pub fn checked_add(&self, other: &Rational) -> Option<Rational> {
        if self.is_integer() && other.is_integer() {
            return Some(Rational { num: self.num.checked_add(&other.num)?, den: Integer::ONE });
        }
        // a/b + c/d over the least common denominator, so the parts stay as small as they can
        let g = self.den.gcd(&other.den);
        let (b1, _) = self.den.checked_div_rem(&g)?;
        let (d1, _) = other.den.checked_div_rem(&g)?;
        let num = self.num.checked_mul(&d1)?.checked_add(&other.num.checked_mul(&b1)?)?;
        Rational::of(num, self.den.checked_mul(&d1)?)
    }

    #[must_use]
    pub fn checked_sub(&self, other: &Rational) -> Option<Rational> {
        self.checked_add(&-other)
    }

    #[must_use]
    pub fn checked_mul(&self, other: &Rational) -> Option<Rational> {
        // cancel across first: (a/b)·(c/d) = (a/g1 · c/g2) / (b/g2 · d/g1), already in
        // lowest terms
        if self.is_zero() || other.is_zero() {
            return Some(Rational::ZERO);
        }
        if self.is_integer() && other.is_integer() {
            return Some(Rational { num: self.num.checked_mul(&other.num)?, den: Integer::ONE });
        }
        let g1 = self.num.gcd(&other.den);
        let g2 = other.num.gcd(&self.den);
        let quotient = |n: &Integer, g: &Integer| n.checked_div_rem(g).map(|(q, _)| q);
        let num = quotient(&self.num, &g1)?.checked_mul(&quotient(&other.num, &g2)?)?;
        let den = quotient(&self.den, &g2)?.checked_mul(&quotient(&other.den, &g1)?)?;
        Some(Rational { num, den })
    }

    /// `None` when dividing by zero, as well as past the bound.
    #[must_use]
    pub fn checked_div(&self, other: &Rational) -> Option<Rational> {
        self.checked_mul(&other.recip()?)
    }

    /// 1/self; `None` for zero.
    #[must_use]
    pub fn recip(&self) -> Option<Rational> {
        if self.is_zero() { None } else { Rational::of(self.den.clone(), self.num.clone()) }
    }

    /// self^k for a whole number k. 0^0 is 1 (as f64's `powf`); 0 to a negative power is
    /// `None`.
    #[must_use]
    pub fn pow(&self, k: i32) -> Option<Rational> {
        let base = if k < 0 { self.recip()? } else { self.clone() };
        let k = k.unsigned_abs();
        // powers of parts with no common factor have none
        Some(Rational { num: base.num.checked_pow(k)?, den: base.den.checked_pow(k)? })
    }

    /// The square root, if it's a fraction (9/4 → 3/2; in lowest terms, both parts must be
    /// squares); `None` for a negative number or an irrational root (2 → √2).
    #[must_use]
    pub fn sqrt_exact(&self) -> Option<Rational> {
        Rational::of(self.num.sqrt_exact()?, self.den.sqrt_exact()?)
    }

    /// The `k`th root, if it's a fraction (16/81 → 2/3 for k = 4: in lowest terms, both
    /// parts must be `k`th powers); `None` for a negative number or an irrational root.
    #[must_use]
    pub fn root_exact(&self, k: u32) -> Option<Rational> {
        Rational::of(self.num.root_exact(k)?, self.den.root_exact(k)?)
    }

    /// Reads a number literal as the tokenizer accepts it (`3`, `3.14`, `.5`, `3.`, `3e2`,
    /// `3.14e-2`), digit for digit: `0.1` is exactly 1/10. No sign and no spaces. `None`
    /// for text that isn't such a literal, or whose value is past the bound (`1e10000`).
    #[must_use]
    pub fn from_decimal(text: &str) -> Option<Rational> {
        let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        let (mantissa, exponent) = match text.find(['e', 'E']) {
            Some(i) => (&text[..i], Some(&text[i + 1..])),
            None => (text, None),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if (whole.is_empty() && fraction.is_empty()) || !all_digits(whole) || !all_digits(fraction) {
            return None;
        }
        let exponent: i64 = match exponent {
            None => 0,
            Some(e) => {
                let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
                if digits.is_empty() || !all_digits(digits) {
                    return None;
                }
                let magnitude: i64 = digits.parse().ok()?; // too many digits: past the bound
                if e.starts_with('-') { -magnitude } else { magnitude }
            }
        };
        // the value is digits × 10^shift; zeros at either end don't count against the size
        let digits = format!("{whole}{fraction}");
        let significant = digits.trim_start_matches('0').trim_end_matches('0');
        if significant.is_empty() {
            return Some(Rational::ZERO);
        }
        let trailing_zeros = digits.len() - digits.trim_end_matches('0').len();
        let shift = exponent
            .checked_sub(i64::try_from(fraction.len()).ok()?)?
            .checked_add(i64::try_from(trailing_zeros).ok()?)?;
        let m = Integer::from_decimal(significant)?;
        // checked_pow refuses a power past the bound before working it out
        let power = Integer::from(10i64).checked_pow(u32::try_from(shift.unsigned_abs()).ok()?)?;
        if shift >= 0 { Some(Rational::from(m.checked_mul(&power)?)) } else { Rational::of(m, power) }
    }

    /// The fraction an f64 *prints as* (its shortest decimal), not its exact binary value:
    /// the f64 nearest 0.1 gives exactly 1/10. `None` for infinities and NaN.
    #[must_use]
    pub fn from_f64(x: f64) -> Option<Rational> {
        if !x.is_finite() {
            return None;
        }
        let magnitude = Rational::from_decimal(&format!("{:e}", x.abs()))?; // e.g. "1e-1"
        Some(if x < 0.0 { -magnitude } else { magnitude })
    }

    /// The nearest f64 (infinite past f64's range, 0 below it). Parts below 2^53 divide
    /// exactly in hardware. Otherwise the fraction is scaled by a power of ten so its whole
    /// part has at least 40 digits, a final 1 is written after them if the division left
    /// a remainder, and Rust's correctly rounded parsing picks the float: the nearest one,
    /// except for a value within 10^-40 (relative) of a point exactly halfway between two
    /// floats, which may round to the other of the two.
    #[must_use]
    pub fn to_f64(&self) -> f64 {
        const EXACT: u64 = 53;
        if self.num.bits() <= EXACT && self.den.bits() <= EXACT {
            let part = |n: &Integer| n.to_i64().expect("a number of at most 53 bits fits an i64") as f64;
            return part(&self.num) / part(&self.den);
        }
        // |num/den| is below 2^(bits(num) − bits(den) + 1), so about that many digits
        // before the point; scale by 10^s to have F64_DIGITS or a few more
        let digits = (self.num.bits() as f64 - self.den.bits() as f64) * LOG10_2;
        let s = F64_DIGITS as i64 - digits.floor() as i64;
        let ten = Integer::from(10i64);
        let scale =
            ten.pow_unbounded(u32::try_from(s.unsigned_abs()).expect("an exponent of 2·MAX_BITS fits"));
        let magnitude = self.num.abs();
        let (whole, rest) = if s >= 0 {
            magnitude.mul_unbounded(&scale).checked_div_rem(&self.den)
        } else {
            magnitude.checked_div_rem(&self.den.mul_unbounded(&scale))
        }
        .expect("the denominator isn't 0");
        // the value is whole·10^−s, or a little more ("1" marks it) when rest isn't 0
        let text = if rest.is_zero() { format!("{whole}e{}", -s) } else { format!("{whole}1e{}", -s - 1) };
        let magnitude: f64 = text.parse().expect("digits and an exponent always read as an f64");
        if self.signum() < 0 { -magnitude } else { magnitude }
    }

    /// The fraction as a terminating decimal (`0.5`, `-2.25`, `1000`), when it is one: when
    /// the denominator has no prime factors but 2 and 5. `None` otherwise (1/3).
    #[must_use]
    pub fn to_decimal(&self) -> Option<String> {
        let (two, five) = (Integer::from(2i64), Integer::from(5i64));
        let mut d = self.den.clone();
        let (mut twos, mut fives) = (0u32, 0u32);
        // each loop divides d, so each runs at most its bits times
        while d.checked_rem(&two)?.is_zero() {
            d = d.checked_div_rem(&two)?.0;
            twos += 1;
        }
        while d.checked_rem(&five)?.is_zero() {
            d = d.checked_div_rem(&five)?.0;
            fives += 1;
        }
        if d != Integer::ONE {
            return None;
        }
        // den = 2^twos · 5^fives, so the decimal has exactly max(twos, fives) digits after
        // the point; num·10^places/den is whole, and its digits are the decimal's
        let places = twos.max(fives) as usize;
        let scaled = self.num.abs().mul_unbounded(&Integer::from(10i64).pow_unbounded(places as u32));
        let (digits, rest) = scaled.checked_div_rem(&self.den).expect("the denominator isn't 0");
        debug_assert!(rest.is_zero(), "a denominator of 2s and 5s divides num·10^places");
        let digits = format!("{:0>width$}", digits.to_string(), width = places + 1);
        let (whole, fraction) = digits.split_at(digits.len() - places);
        let sign = if self.signum() < 0 { "-" } else { "" };
        Some(if fraction.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{fraction}") })
    }
}

impl std::ops::Neg for &Rational {
    type Output = Rational;

    fn neg(self) -> Rational {
        Rational { num: -&self.num, den: self.den.clone() }
    }
}

impl std::ops::Neg for Rational {
    type Output = Rational;

    fn neg(self) -> Rational {
        Rational { num: -self.num, den: self.den }
    }
}

impl Ord for Rational {
    /// By value: a/b against c/d is a·d against c·b, the denominators being positive.
    fn cmp(&self, other: &Rational) -> Ordering {
        // one denominator (whole numbers, mostly): no products to work out. Every canonical
        // form compares its numbers, so this is on the path of every sorted set of them
        if self.den == other.den {
            return self.num.cmp(&other.num);
        }
        self.num.mul_unbounded(&other.den).cmp(&other.num.mul_unbounded(&self.den))
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Rational) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Rational {
    /// `3`, `-3`, `1/3`, `-1/3`. (Printing inside expressions, where 1/2 shows as 0.5, is
    /// C1b's.)
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_integer() { write!(f, "{}", self.num) } else { write!(f, "{}/{}", self.num, self.den) }
    }
}

impl From<Integer> for Rational {
    fn from(n: Integer) -> Rational {
        Rational { num: n, den: Integer::ONE }
    }
}

impl crate::exact::field::Field for Rational {
    fn zero(&self) -> Rational {
        Rational::ZERO
    }

    fn one(&self) -> Rational {
        Rational::ONE
    }

    fn is_zero(&self) -> bool {
        Rational::is_zero(self)
    }

    fn checked_add(&self, other: &Rational) -> Option<Rational> {
        Rational::checked_add(self, other)
    }

    fn checked_sub(&self, other: &Rational) -> Option<Rational> {
        Rational::checked_sub(self, other)
    }

    fn checked_mul(&self, other: &Rational) -> Option<Rational> {
        Rational::checked_mul(self, other)
    }

    fn checked_div(&self, other: &Rational) -> Option<Rational> {
        Rational::checked_div(self, other)
    }

    fn negate(&self) -> Rational {
        -self
    }

    fn times(&self, k: i64) -> Option<Rational> {
        Rational::checked_mul(self, &Rational::integer(i128::from(k)))
    }

    /// In i128s; a fraction counts three times its length, so its work (`Poly::work`,
    /// size²) is nine times a whole number's: every step on a fraction reduces it by a gcd.
    /// Measured (I3b, debug): Euclid's remainders over ℚ, all fractions, took 12 µs per
    /// unit of work counted at one; the subresultants' whole numbers 1 to 4 µs.
    fn size(&self) -> usize {
        let bits = self.numer().bits().max(self.denom().bits());
        let words = usize::try_from(bits.div_ceil(128)).unwrap_or(usize::MAX).max(1);
        if self.is_integer() { words } else { words.saturating_mul(3) }
    }
}
