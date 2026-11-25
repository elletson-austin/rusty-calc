//! Exact fractions: the exact numbers of the CAS (docs/design/cas/c1-canon.md, C1a).
//!
//! A `Rational` is a numerator and a positive denominator in lowest terms, so each value has
//! exactly one representation and `==` is equality of values. Both parts are `Integer`s
//! (never `i128::MIN`), so negating can't overflow.
//!
//! Arithmetic is exact or nothing: every operation returns `None` when its result (or a step
//! on the way to it) doesn't fit, never a wrong answer. The caller decides what to do then
//! (C1b: the number becomes approximate). The algorithms here work on the parts' `i128`s
//! directly, to avoid overflow where they can (comparing, digits); only this folder knows
//! what's inside (see `exact/mod.rs`).

use std::cmp::Ordering;
use std::fmt;

use super::integer::{Integer, gcd_u128 as gcd};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    num: Integer,
    /// Always > 0, and shares no factor with `num`.
    den: Integer,
}

/// Significant digits written out when turning a fraction into an f64 (see `to_f64`).
const F64_DIGITS: usize = 40;

/// Comparing two fractions takes one Euclid step per round, and Euclid's algorithm finishes
/// on numbers below 2^127 in fewer than 190 steps (Lamé: log base φ of 2^127·√5).
const MAX_COMPARE_STEPS: usize = 256;

/// The next decimal digit of rem/den (0 ≤ rem < den), and the new remainder: ⌊10·rem/den⌋
/// and 10·rem mod den, without computing 10·rem (which can overflow u128).
fn next_digit(rem: u128, den: u128) -> (u8, u128) {
    let (mut acc, mut digit) = (0u128, 0u8);
    for _ in 0..10 {
        acc += rem; // acc < den and rem < den ≤ 2^127, so this fits
        if acc >= den {
            acc -= den;
            digit += 1;
        }
    }
    (digit, acc)
}

impl Rational {
    pub const ZERO: Rational = Rational { num: Integer::ZERO, den: Integer::ONE };
    pub const ONE: Rational = Rational { num: Integer::ONE, den: Integer::ONE };

    /// `num/den` in lowest terms. `None` for a zero denominator, or when a part of the
    /// reduced fraction is 2^127 (only possible when `num` or `den` is `i128::MIN`).
    pub fn new(num: i128, den: i128) -> Option<Rational> {
        if den == 0 {
            return None;
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()); // ≥ 1, since den ≠ 0
        let n = i128::try_from(num.unsigned_abs() / g).ok()?;
        let d = i128::try_from(den.unsigned_abs() / g).ok()?;
        let negative = (num < 0) != (den < 0);
        Some(Rational { num: Integer(if negative { -n } else { n }), den: Integer(d) })
    }

    /// `num/den` in lowest terms; `None` for a zero denominator.
    pub fn of(num: Integer, den: Integer) -> Option<Rational> {
        Rational::new(num.0, den.0)
    }

    /// The whole number `n` (`None` only for `i128::MIN`).
    pub fn integer(n: i128) -> Option<Rational> {
        Rational::new(n, 1)
    }

    pub fn numer(self) -> Integer {
        self.num
    }

    /// Always positive.
    pub fn denom(self) -> Integer {
        self.den
    }

    pub fn is_zero(self) -> bool {
        self.num.is_zero()
    }

    pub fn is_integer(self) -> bool {
        self.den == Integer::ONE
    }

    pub fn to_integer(self) -> Option<Integer> {
        self.is_integer().then_some(self.num)
    }

    /// −1, 0 or 1.
    pub fn signum(self) -> i32 {
        self.num.signum()
    }

    /// The content of a list of fractions: the gcd of their numerators over the lcm of
    /// their denominators, positive (0 when all are 0, or there are none). Dividing each by
    /// it leaves whole numbers with no common factor. `None` when the lcm overflows.
    pub fn content(values: &[Rational]) -> Option<Rational> {
        let (mut g, mut l) = (Integer::ZERO, Integer::ONE);
        for q in values {
            g = g.gcd(q.num);
            l = l.checked_lcm(q.den)?;
        }
        Rational::of(g, l)
    }

    pub fn checked_add(self, other: Rational) -> Option<Rational> {
        // a/b + c/d over the least common denominator, so the parts stay as small as they can
        let (a, b, c, d) = (self.num.0, self.den.0, other.num.0, other.den.0);
        let g = gcd(b as u128, d as u128) as i128;
        let (b1, d1) = (b / g, d / g);
        let num = a.checked_mul(d1)?.checked_add(c.checked_mul(b1)?)?;
        Rational::new(num, b.checked_mul(d1)?)
    }

    pub fn checked_sub(self, other: Rational) -> Option<Rational> {
        self.checked_add(-other)
    }

    pub fn checked_mul(self, other: Rational) -> Option<Rational> {
        // cancel across first: (a/b)·(c/d) = (a/g1 · c/g2) / (b/g2 · d/g1)
        let (a, b, c, d) = (self.num.0, self.den.0, other.num.0, other.den.0);
        let g1 = gcd(a.unsigned_abs(), d as u128) as i128;
        let g2 = gcd(c.unsigned_abs(), b as u128) as i128;
        let num = (a / g1).checked_mul(c / g2)?;
        let den = (b / g2).checked_mul(d / g1)?;
        Rational::new(num, den)
    }

    /// `None` when dividing by zero, as well as on overflow.
    pub fn checked_div(self, other: Rational) -> Option<Rational> {
        self.checked_mul(other.recip()?)
    }

    /// 1/self; `None` for zero.
    pub fn recip(self) -> Option<Rational> {
        if self.is_zero() { None } else { Rational::new(self.den.0, self.num.0) }
    }

    /// self^k for a whole number k. 0^0 is 1 (as f64's `powf`); 0 to a negative power is
    /// `None`.
    pub fn pow(self, k: i32) -> Option<Rational> {
        let base = if k < 0 { self.recip()? } else { self };
        let k = k.unsigned_abs();
        Rational::new(base.num.0.checked_pow(k)?, base.den.0.checked_pow(k)?)
    }

    /// The square root, if it's a fraction (9/4 → 3/2; in lowest terms, both parts must be
    /// squares); `None` for a negative number or an irrational root (2 → √2).
    pub fn sqrt_exact(self) -> Option<Rational> {
        Rational::of(self.num.sqrt_exact()?, self.den.sqrt_exact()?)
    }

    /// Reads a number literal as the tokenizer accepts it (`3`, `3.14`, `.5`, `3.`, `3e2`,
    /// `3.14e-2`), digit for digit: `0.1` is exactly 1/10. No sign and no spaces. `None`
    /// for text that isn't such a literal, or whose value doesn't fit (`1e300`).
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
                let magnitude: i64 = digits.parse().ok()?; // too many digits: doesn't fit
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
        let m: i128 = significant.parse().ok()?; // more than 38 digits: doesn't fit
        let s = u32::try_from(shift.unsigned_abs()).ok()?;
        if shift >= 0 {
            return Rational::integer(m.checked_mul(10i128.checked_pow(s)?)?);
        }
        // m/10^s is m/(2^s·5^s): cancel m's 2s and 5s first, so a decimal written over a
        // power of 10 too big for i128 still reads when its value fits (1/2^40 is written
        // as 5^40 over 10^40). Each loop runs at most 127 times: m has no more factors.
        let (mut m, mut twos, mut fives) = (m, s, s);
        while twos > 0 && m % 2 == 0 {
            (m, twos) = (m / 2, twos - 1);
        }
        while fives > 0 && m % 5 == 0 {
            (m, fives) = (m / 5, fives - 1);
        }
        Rational::new(m, 2i128.checked_pow(twos)?.checked_mul(5i128.checked_pow(fives)?)?)
    }

    /// The fraction an f64 *prints as* (its shortest decimal), not its exact binary value:
    /// the f64 nearest 0.1 gives exactly 1/10. `None` for infinities, NaN, and values whose
    /// decimal doesn't fit (`1e300`).
    pub fn from_f64(x: f64) -> Option<Rational> {
        if !x.is_finite() {
            return None;
        }
        let magnitude = Rational::from_decimal(&format!("{:e}", x.abs()))?; // e.g. "1e-1"
        Some(if x < 0.0 { -magnitude } else { magnitude })
    }

    /// The nearest f64. Exact parts below 2^53 divide exactly in hardware. Otherwise the
    /// fraction is written as a decimal of up to 40 significant digits, plus a final 1 if
    /// digits remained, and Rust's correctly rounded parsing picks the float: the nearest
    /// one, except for a value within 10^-40 (relative) of a point exactly halfway between
    /// two floats, which may round to the other of the two.
    pub fn to_f64(self) -> f64 {
        const EXACT: u128 = 1 << 53;
        let (n, d) = (self.num.0.unsigned_abs(), self.den.0 as u128);
        if n <= EXACT && d <= EXACT {
            return self.num.0 as f64 / self.den.0 as f64;
        }
        let whole = n / d;
        let mut rem = n % d;
        let mut fraction = String::new();
        let mut significant = if whole > 0 { whole.to_string().len() } else { 0 };
        // leading zeros after the point are at most 39 (d < 2^127), then the digits
        for _ in 0..(F64_DIGITS + 40) {
            if rem == 0 || significant >= F64_DIGITS {
                break;
            }
            let (digit, next) = next_digit(rem, d);
            rem = next;
            fraction.push(char::from(b'0' + digit));
            if digit != 0 || significant > 0 {
                significant += 1;
            }
        }
        if rem != 0 {
            fraction.push('1'); // marks "a little more than these digits"
        }
        let text = if fraction.is_empty() { whole.to_string() } else { format!("{whole}.{fraction}") };
        let magnitude: f64 = text.parse().expect("digits and one point always read as an f64");
        if self.num.0 < 0 { -magnitude } else { magnitude }
    }

    /// The fraction as a terminating decimal (`0.5`, `-2.25`, `1000`), when it is one: when
    /// the denominator has no prime factors but 2 and 5. `None` otherwise (1/3).
    pub fn to_decimal(self) -> Option<String> {
        let mut d = self.den.0;
        let (mut twos, mut fives) = (0u32, 0u32);
        while d % 2 == 0 {
            d /= 2;
            twos += 1;
        }
        while d % 5 == 0 {
            d /= 5;
            fives += 1;
        }
        if d != 1 {
            return None;
        }
        // den = 2^twos · 5^fives, so the decimal has exactly max(twos, fives) digits after
        // the point, at most 127
        let (n, d) = (self.num.0.unsigned_abs(), self.den.0 as u128);
        let mut rem = n % d;
        let mut fraction = String::new();
        for _ in 0..twos.max(fives) {
            let (digit, next) = next_digit(rem, d);
            rem = next;
            fraction.push(char::from(b'0' + digit));
        }
        debug_assert_eq!(rem, 0, "a denominator of 2s and 5s ends within max(twos, fives) digits");
        let sign = if self.num.0 < 0 { "-" } else { "" };
        let whole = n / d;
        Some(if fraction.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{fraction}") })
    }
}

impl std::ops::Neg for Rational {
    type Output = Rational;

    /// Never overflows: `i128::MIN` is never a numerator.
    fn neg(self) -> Rational {
        Rational { num: -self.num, den: self.den }
    }
}

impl Ord for Rational {
    /// By value. Cross-multiplying can overflow, so this compares continued fractions:
    /// the whole parts first, and if they're equal, the remainders r1/b and r2/d, which
    /// compare as their reciprocals d/r2 and b/r1 (swapped, since 1/x reverses order).
    fn cmp(&self, other: &Rational) -> Ordering {
        let (mut a, mut b, mut c, mut d) = (self.num.0, self.den.0, other.num.0, other.den.0);
        for _ in 0..MAX_COMPARE_STEPS {
            let (q1, r1) = (a.div_euclid(b), a.rem_euclid(b));
            let (q2, r2) = (c.div_euclid(d), c.rem_euclid(d));
            if q1 != q2 {
                return q1.cmp(&q2);
            }
            match (r1 == 0, r2 == 0) {
                (true, true) => return Ordering::Equal,
                (true, false) => return Ordering::Less,
                (false, true) => return Ordering::Greater,
                (false, false) => (a, b, c, d) = (d, r2, b, r1),
            }
        }
        unreachable!("comparing fractions is Euclid's algorithm, done in under {MAX_COMPARE_STEPS} steps")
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
    /// Never fails: an Integer is never `i128::MIN`.
    fn from(n: Integer) -> Rational {
        Rational { num: n, den: Integer::ONE }
    }
}
