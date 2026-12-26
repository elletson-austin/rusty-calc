//! Short intervals, for a proof that looks at thousands of boxes (`cas/certify/plane.rs`,
//! docs/design/confidence.md, "V2 as built"). The ends are m·2^e with a 48-bit m, so each
//! operation is a few whole-number ones: some hundreds of times cheaper than `Interval`'s
//! fractions, and as sure, since every result is rounded outward. No floats.
//!
//! `Interval` (`interval.rs`) stays the one for guards and one variable: it holds a number
//! to 256 bits, and these don't.
//!
//! The series are cut where the rest is under 2^-50 on the reduced argument, and widened by
//! that much.

use std::cmp::Ordering;

use super::{Integer, Rational};

/// The bits of a mantissa: 0, or 2^47 ≤ |m| ≤ 2^48.
const BITS: u32 = 48;

/// The largest size of an exponent. Past it upward there is no number; past it downward a
/// value is rounded to 0 or to the smallest.
const MAX_EXPONENT: i32 = 1 << 20;

/// The most halvings or doublings `exp` takes off its argument.
const MAX_TURNS: i64 = 1 << 19;

/// The number m·2^e.
#[derive(Debug, Clone, Copy)]
pub struct Dyadic {
    m: i64,
    e: i32,
}

impl PartialEq for Dyadic {
    fn eq(&self, other: &Dyadic) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Dyadic {}

impl PartialOrd for Dyadic {
    fn partial_cmp(&self, other: &Dyadic) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Dyadic {
    fn cmp(&self, other: &Dyadic) -> Ordering {
        let signs = self.m.signum().cmp(&other.m.signum());
        if signs != Ordering::Equal || self.m == 0 {
            return signs;
        }
        // same sign, not 0: by where the top bit is, then by the digits lined up there
        let top = |d: &Dyadic| i64::from(64 - d.m.unsigned_abs().leading_zeros()) + i64::from(d.e);
        let magnitude = top(self).cmp(&top(other)).then_with(|| {
            let e = self.e.min(other.e);
            // equal tops and mantissas of 48 or 49 bits: the shift is at most 1
            let at = |d: &Dyadic| u128::from(d.m.unsigned_abs()) << (d.e - e);
            at(self).cmp(&at(other))
        });
        if self.m > 0 { magnitude } else { magnitude.reverse() }
    }
}

/// m·2^e rounded to a 48-bit mantissa, down or up; `None` when it's too big.
fn round(m: i128, e: i64, up: bool) -> Option<Dyadic> {
    if m == 0 {
        return Some(Dyadic::ZERO);
    }
    let bits = 128 - m.unsigned_abs().leading_zeros();
    let (m, e) = if bits > BITS {
        let s = bits - BITS;
        let floor = m >> s;
        let exact = floor << s == m;
        (floor + i128::from(up && !exact), e + i64::from(s))
    } else {
        (m << (BITS - bits), e - i64::from(BITS - bits))
    };
    if e > i64::from(MAX_EXPONENT) {
        return None;
    }
    if e < i64::from(-MAX_EXPONENT) {
        // |value| < 2^(49 − MAX_EXPONENT): the end that's further out
        let tiny = Dyadic { m: 1 << (BITS - 1), e: -MAX_EXPONENT + 2 };
        return Some(match (m > 0, up) {
            (true, true) => tiny,
            (false, false) => tiny.neg(),
            (true, false) | (false, true) => Dyadic::ZERO,
        });
    }
    Some(Dyadic { m: i64::try_from(m).expect("at most 2^48"), e: i32::try_from(e).expect("checked") })
}

impl Dyadic {
    pub const ZERO: Dyadic = Dyadic { m: 0, e: 0 };

    /// The whole number `n` (rounded down past 48 bits).
    #[must_use]
    pub fn whole(n: i64) -> Dyadic {
        round(i128::from(n), 0, false).expect("an i64 is small")
    }

    #[must_use]
    pub fn neg(self) -> Dyadic {
        Dyadic { m: -self.m, e: self.e }
    }

    #[must_use]
    pub fn signum(self) -> i64 {
        self.m.signum()
    }

    /// 2^k times this.
    #[must_use]
    fn shifted(self, k: i64, up: bool) -> Option<Dyadic> {
        round(i128::from(self.m), i64::from(self.e) + k, up)
    }

    #[must_use]
    pub fn add(self, other: Dyadic, up: bool) -> Option<Dyadic> {
        if self.m == 0 {
            return Some(other);
        }
        if other.m == 0 {
            return Some(self);
        }
        let (big, small) = if self.e >= other.e { (self, other) } else { (other, self) };
        let apart = i64::from(big.e) - i64::from(small.e);
        if apart <= 63 {
            return round((i128::from(big.m) << apart) + i128::from(small.m), i64::from(small.e), up);
        }
        // the small one is under a unit of the big one shifted by 14
        let sticky = if up { i128::from(small.m > 0) } else { -i128::from(small.m < 0) };
        round((i128::from(big.m) << 14) + sticky, i64::from(big.e) - 14, up)
    }

    #[must_use]
    pub fn mul(self, other: Dyadic, up: bool) -> Option<Dyadic> {
        round(i128::from(self.m) * i128::from(other.m), i64::from(self.e) + i64::from(other.e), up)
    }

    /// self / other; `None` when other is 0.
    #[must_use]
    pub fn div(self, other: Dyadic, up: bool) -> Option<Dyadic> {
        if other.m == 0 {
            return None;
        }
        let (n, d) = (i128::from(self.m) << 64, i128::from(other.m));
        let (q, r) = (n / d, n % d);
        // toward zero: one less when the true quotient is below, one more when above
        let q = if r == 0 {
            q
        } else if (r < 0) == (d < 0) {
            q + i128::from(up)
        } else {
            q - i128::from(!up)
        };
        round(q, i64::from(self.e) - i64::from(other.e) - 64, up)
    }

    /// self / n for 0 < n < 2^12: one 64-bit division, where `div` takes a 128-bit one.
    fn div_small(self, n: i64, up: bool) -> Option<Dyadic> {
        debug_assert!(0 < n && n < 1 << 12, "a series divides by small numbers");
        let m = self.m << 13;
        let q = m.div_euclid(n) + i64::from(up && m.rem_euclid(n) != 0);
        round(i128::from(q), i64::from(self.e) - 13, up)
    }

    /// √self; `None` below 0.
    #[must_use]
    pub fn sqrt(self, up: bool) -> Option<Dyadic> {
        if self.m < 0 {
            return None;
        }
        let shift = if (self.e - 64) % 2 == 0 { 64 } else { 65 };
        let n = u128::from(self.m.unsigned_abs()) << shift;
        let root = n.isqrt();
        let root = root + u128::from(up && root * root != n);
        round(i128::try_from(root).ok()?, i64::from((self.e - shift) / 2), up)
    }

    /// The largest whole number not above this; `None` past an i64.
    #[must_use]
    pub fn floor(self) -> Option<i64> {
        if self.e >= 0 { (self.e < 15).then(|| self.m << self.e) } else { Some(self.m >> (-self.e).min(63)) }
    }

    /// The nearest whole number.
    fn nearest(self) -> Option<i64> {
        self.add(Dyadic { m: 1 << (BITS - 1), e: -48 }, false)?.floor()
    }

    /// This as a fraction, exactly.
    #[must_use]
    pub fn to_rational(self) -> Option<Rational> {
        Rational::integer(2).pow(self.e)?.checked_mul(&Rational::integer(self.m.into()))
    }
}

/// Every number from `lo` to `hi`. A result too big to hold is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub lo: Dyadic,
    pub hi: Dyadic,
}

/// The rest of a series cut where it is under this: 2^-50.
const REST: Dyadic = Dyadic { m: 1 << (BITS - 1), e: -97 };

/// π, ln 2 and e, each between two neighbors: m and m + 1 times 2^e.
const fn between(m: i64, e: i32) -> Span {
    Span { lo: Dyadic { m, e }, hi: Dyadic { m: m + 1, e } }
}

impl Span {
    pub const PI: Span = between(221_069_929_750_888, -46);
    pub const E: Span = between(191_282_078_589_627, -46);
    pub const HALF_PI: Span = between(221_069_929_750_888, -47);
    const LN_2: Span = between(195_103_586_505_167, -48);

    #[must_use]
    pub fn point(d: Dyadic) -> Span {
        Span { lo: d, hi: d }
    }

    #[must_use]
    pub fn whole(n: i64) -> Span {
        Span::point(Dyadic::whole(n))
    }

    /// The narrowest span of these around `q`.
    #[must_use]
    pub fn around(q: &Rational) -> Option<Span> {
        if q.is_zero() {
            return Some(Span::point(Dyadic::ZERO));
        }
        // ⌊q·2^k⌋, with about 60 bits
        let size = i64::try_from(q.numer().bits()).ok()? - i64::try_from(q.denom().bits()).ok()?;
        let k = 60 - size;
        let power = Integer::from(2i64).checked_pow(u32::try_from(k.unsigned_abs()).ok()?)?;
        let (top, bottom) = if k >= 0 {
            (q.numer().checked_mul(&power)?, q.denom().clone())
        } else {
            (q.numer().clone(), q.denom().checked_mul(&power)?)
        };
        let (whole, rest) = top.checked_div_rem(&bottom)?;
        let whole = i128::from(whole.to_i64()?);
        // toward zero, so the other end is a step out from it
        let (lo, hi) = (whole - i128::from(rest.signum() < 0), whole + i128::from(rest.signum() > 0));
        Some(Span { lo: round(lo, -k, false)?, hi: round(hi, -k, true)? })
    }

    #[must_use]
    pub fn has_zero(self) -> bool {
        self.lo.signum() <= 0 && self.hi.signum() >= 0
    }

    #[must_use]
    pub fn hull(self, other: Span) -> Span {
        Span { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }

    #[must_use]
    pub fn neg(self) -> Span {
        Span { lo: self.hi.neg(), hi: self.lo.neg() }
    }

    #[must_use]
    pub fn abs(self) -> Span {
        if self.lo.signum() >= 0 {
            self
        } else if self.hi.signum() <= 0 {
            self.neg()
        } else {
            Span { lo: Dyadic::ZERO, hi: self.lo.neg().max(self.hi) }
        }
    }

    #[must_use]
    pub fn add(self, other: Span) -> Option<Span> {
        Some(Span { lo: self.lo.add(other.lo, false)?, hi: self.hi.add(other.hi, true)? })
    }

    #[must_use]
    pub fn sub(self, other: Span) -> Option<Span> {
        self.add(other.neg())
    }

    #[must_use]
    pub fn mul(self, other: Span) -> Option<Span> {
        // both at least 0: the usual case in a series, and two products
        if self.lo.signum() >= 0 && other.lo.signum() >= 0 {
            return Some(Span { lo: self.lo.mul(other.lo, false)?, hi: self.hi.mul(other.hi, true)? });
        }
        let pairs = [(self.lo, other.lo), (self.lo, other.hi), (self.hi, other.lo), (self.hi, other.hi)];
        let (mut lo, mut hi) = (pairs[0].0.mul(pairs[0].1, false)?, pairs[0].0.mul(pairs[0].1, true)?);
        for (a, b) in &pairs[1..] {
            lo = lo.min(a.mul(*b, false)?);
            hi = hi.max(a.mul(*b, true)?);
        }
        Some(Span { lo, hi })
    }

    /// self / other; `None` when 0 is in other.
    #[must_use]
    pub fn div(self, other: Span) -> Option<Span> {
        if other.has_zero() {
            return None;
        }
        let pairs = [(self.lo, other.lo), (self.lo, other.hi), (self.hi, other.lo), (self.hi, other.hi)];
        let (mut lo, mut hi) = (pairs[0].0.div(pairs[0].1, false)?, pairs[0].0.div(pairs[0].1, true)?);
        for (a, b) in &pairs[1..] {
            lo = lo.min(a.div(*b, false)?);
            hi = hi.max(a.div(*b, true)?);
        }
        Some(Span { lo, hi })
    }

    /// self / n for 0 < n < 2^12.
    fn div_small(self, n: i64) -> Option<Span> {
        Some(Span { lo: self.lo.div_small(n, false)?, hi: self.hi.div_small(n, true)? })
    }

    /// The square root of the part that isn't below 0.
    #[must_use]
    pub fn sqrt(self) -> Option<Span> {
        let lo = self.lo.max(Dyadic::ZERO);
        Some(Span { lo: lo.sqrt(false)?, hi: self.hi.sqrt(true)? })
    }

    /// selfᵏ for a whole k ≥ 0.
    #[must_use]
    pub fn powi(self, k: u64) -> Option<Span> {
        // of a number not below 0, by squaring
        let raise = |d: Dyadic| {
            let (mut value, mut base, mut k) = (Span::whole(1), Span::point(d), k);
            while k > 0 {
                if k % 2 == 1 {
                    value = value.mul(base)?;
                }
                k /= 2;
                if k > 0 {
                    base = base.mul(base)?;
                }
            }
            Some(value)
        };
        if k == 0 {
            Some(Span::whole(1))
        } else if k.is_multiple_of(2) {
            let a = self.abs();
            Some(Span { lo: raise(a.lo)?.lo, hi: raise(a.hi)?.hi })
        } else {
            // odd: rising, and −(−x)ᵏ below 0
            let at = |d: Dyadic| {
                if d.signum() < 0 { raise(d.neg()).map(Span::neg) } else { raise(d) }
            };
            Some(Span { lo: at(self.lo)?.lo, hi: at(self.hi)?.hi })
        }
    }

    /// A rising function's value on the span, from its values at the ends.
    fn rising(self, at: impl Fn(Dyadic) -> Option<Span>) -> Option<Span> {
        let low = at(self.lo)?;
        if self.lo == self.hi {
            return Some(low);
        }
        Some(Span { lo: low.lo, hi: at(self.hi)?.hi })
    }

    #[must_use]
    pub fn exp(self) -> Option<Span> {
        self.rising(exp_point)
    }

    /// ln on a span above 0.
    #[must_use]
    pub fn ln(self) -> Option<Span> {
        if self.lo.signum() <= 0 {
            return None;
        }
        self.rising(ln_point)
    }

    #[must_use]
    pub fn atan(self) -> Option<Span> {
        self.rising(atan_point)
    }

    #[must_use]
    pub fn sin(self) -> Span {
        self.trig(false)
    }

    #[must_use]
    pub fn cos(self) -> Span {
        self.trig(true)
    }

    /// The values at the ends, and ±1 where a crest or a trough may be between them: at the
    /// quarter turns n·π/2 with n odd (sin) or even (cos). [−1, 1] where that can't be told.
    fn trig(self, cosine: bool) -> Span {
        let all = Span { lo: Dyadic::whole(-1), hi: Dyadic::whole(1) };
        let ends = || {
            let width = self.hi.add(self.lo.neg(), true)?;
            if width > Dyadic::whole(6) {
                return None;
            }
            let mut value = trig_point(self.lo, cosine)?;
            if self.lo == self.hi {
                return Some(value);
            }
            value = value.hull(trig_point(self.hi, cosine)?);
            let turns = self.mul(TWO_OVER_PI)?;
            let (first, last) = (turns.lo.floor()?, turns.hi.floor()?);
            // at most 6·2/π + 2 of them
            for n in first..=last {
                if Dyadic::whole(n) < turns.lo {
                    continue;
                }
                let which = (n + i64::from(cosine)).rem_euclid(4);
                if which == 1 {
                    value = value.hull(Span::whole(1));
                } else if which == 3 {
                    value = value.hull(Span::whole(-1));
                }
            }
            Some(value)
        };
        match ends() {
            Some(v) => Span { lo: v.lo.max(all.lo), hi: v.hi.min(all.hi) },
            None => all,
        }
    }

    /// Widened by `REST` each way.
    fn with_rest(self) -> Option<Span> {
        self.add(Span { lo: REST.neg(), hi: REST })
    }
}

/// 2/π, between two neighbors.
const TWO_OVER_PI: Span = between(179192535600708, -48);

/// e^x: x = k·ln 2 + r with |r| ≤ ln 2/2, the series of e^r to r^13, and 2^k times it.
fn exp_point(x: Dyadic) -> Option<Span> {
    // 1/ln 2, about: any whole k is right, a near one makes r small
    let per_ln_2 = Dyadic { m: 203_042_680_437_503, e: -47 };
    let k = x.mul(per_ln_2, false)?.nearest()?;
    if k.abs() > MAX_TURNS {
        return None;
    }
    let r = Span::point(x).sub(Span::whole(k).mul(Span::LN_2)?)?;
    let one = Span::whole(1);
    let mut sum = one;
    for n in (1..=13).rev() {
        sum = one.add(r.mul(sum)?.div_small(n)?)?;
    }
    let sum = sum.with_rest()?;
    Some(Span { lo: sum.lo.shifted(k, false)?, hi: sum.hi.shifted(k, true)? })
}

/// ln x for x > 0: x = y·2^k with y from √½ to √2, and ln y = 2·atanh z for
/// z = (y − 1)/(y + 1), |z| < 0.172.
fn ln_point(x: Dyadic) -> Option<Span> {
    // √2·2^47
    const ROOT_TWO: i64 = 199_032_864_766_430;
    let (mut y, mut k) = (Dyadic { m: x.m, e: -47 }, i64::from(x.e) + 47);
    if x.m > ROOT_TWO {
        (y, k) = (Dyadic { m: x.m, e: -48 }, k + 1);
    }
    let y = Span::point(y);
    let z = y.sub(Span::whole(1))?.div(y.add(Span::whole(1))?)?;
    let square = z.powi(2)?;
    let mut sum = Span::whole(1).div(Span::whole(21))?;
    for n in (0..10).rev() {
        sum = Span::whole(1).div(Span::whole(2 * n + 1))?.add(square.mul(sum)?)?;
    }
    let log = Span::whole(2).mul(z)?.mul(sum.with_rest()?)?;
    log.add(Span::whole(k).mul(Span::LN_2)?)
}

/// atan x: odd; past 1, π/2 − atan(1/x); else the half-angle formula twice brings it
/// under 0.2 for the series.
fn atan_point(x: Dyadic) -> Option<Span> {
    if x.signum() < 0 {
        return Some(atan_small_or_large(x.neg())?.neg());
    }
    atan_small_or_large(x)
}

fn atan_small_or_large(x: Dyadic) -> Option<Span> {
    let one = Span::whole(1);
    if x <= Dyadic::whole(1) {
        return atan_series(Span::point(x));
    }
    let half_pi = Span::PI.div(Span::whole(2))?;
    half_pi.sub(atan_series(one.div(Span::point(x))?)?)
}

/// atan of a span within [0, 1].
fn atan_series(mut t: Span) -> Option<Span> {
    let one = Span::whole(1);
    for _ in 0..2 {
        let root = one.add(t.powi(2)?)?.sqrt()?;
        t = t.div(one.add(root)?)?;
    }
    let square = t.powi(2)?;
    let mut sum = one.div(Span::whole(23))?;
    for n in (0..11).rev() {
        sum = one.div(Span::whole(2 * n + 1))?.sub(square.mul(sum)?)?;
    }
    Span::whole(4).mul(t)?.mul(sum.with_rest()?)
}

/// sin x or cos x: x = k·π/2 + r for the nearest whole k, and the series of sin r or cos r.
fn trig_point(x: Dyadic, cosine: bool) -> Option<Span> {
    let k = x.mul(TWO_OVER_PI.lo, false)?.nearest()?;
    if k.abs() > 1 << 30 {
        return None;
    }
    let r = Span::point(x).sub(Span::whole(k).mul(Span::HALF_PI)?)?;
    let square = r.powi(2)?;
    let one = Span::whole(1);
    let which = (k + i64::from(cosine)).rem_euclid(4);
    let odd = which % 2 == 0;
    let mut sum = one;
    for n in (1..=9).rev() {
        let below = if odd { 2 * n * (2 * n + 1) } else { (2 * n - 1) * 2 * n };
        sum = one.sub(square.mul(sum)?.div_small(below)?)?;
    }
    let sum = sum.with_rest()?;
    let value = if odd { r.mul(sum)? } else { sum };
    Some(if which >= 2 { value.neg() } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exact::{Interval, Precision};

    fn fraction(n: i128, d: i128) -> Rational {
        Rational::new(n, d).expect("not by 0")
    }

    /// `span` holds the value `exact` encloses (at 128 bits, far narrower), and is no wider
    /// than 2^-35 of it (or of 1e-3, near 0).
    fn agrees(span: Span, exact: &Interval, what: &str) {
        let (lo, hi) = (span.lo.to_rational().unwrap(), span.hi.to_rational().unwrap());
        assert!(lo <= *exact.hi() && *exact.lo() <= hi, "{what}: {lo:?}..{hi:?} misses {exact:?}");
        let width = hi.checked_sub(&lo).unwrap().to_f64();
        let size = exact.hi().to_f64().abs().max(1e-3);
        assert!(width <= size * 3e-11, "{what}: width {width} at {size}");
    }

    #[test]
    fn the_functions_agree_with_the_long_intervals() {
        let p = Precision::new(128);
        let points = [
            (0, 1),
            (1, 1),
            (-1, 1),
            (1, 3),
            (-22, 7),
            (355, 113),
            (100, 7),
            (-1000, 3),
            (1, 1_000_000),
            (12345, 16),
            (7, 5),
            (-3, 1),
        ];
        for (n, d) in points {
            let q = fraction(n, d);
            let x = Span::around(&q).unwrap();
            let exact = Interval::point(q.clone());
            agrees(x, &exact, "around");
            agrees(x.sin(), &p.sin(&exact).unwrap(), &format!("sin {n}/{d}"));
            agrees(x.cos(), &p.cos(&exact).unwrap(), &format!("cos {n}/{d}"));
            agrees(x.atan().unwrap(), &p.atan(&exact).unwrap(), &format!("atan {n}/{d}"));
            if (-100..=100).contains(&(n / d)) {
                agrees(x.exp().unwrap(), &p.exp(&exact).unwrap(), &format!("exp {n}/{d}"));
            }
            if n > 0 {
                agrees(x.ln().unwrap(), &p.ln(&exact).unwrap(), &format!("ln {n}/{d}"));
                agrees(x.sqrt().unwrap(), &p.sqrt(&exact).unwrap(), &format!("sqrt {n}/{d}"));
            }
        }
        agrees(Span::PI, &p.pi().unwrap(), "pi");
        let half_pi = p.mul(&p.pi().unwrap(), &Interval::point(fraction(1, 2))).unwrap();
        agrees(Span::HALF_PI, &half_pi, "pi/2");
        agrees(TWO_OVER_PI, &p.recip(&half_pi).unwrap(), "2/pi");
        agrees(Span::E, &p.exp(&Interval::point(Rational::ONE)).unwrap(), "e");
        agrees(Span::LN_2, &p.ln(&Interval::point(fraction(2, 1))).unwrap(), "ln 2");
    }

    /// Every operation on two spans holds the exact result at points inside them.
    #[test]
    fn arithmetic_is_outward() {
        let numbers = [-7i128, -3, -1, 0, 1, 2, 5, 11];
        let scales = [1i128, 3, 1 << 20, 1_000_000_007];
        let mut values = Vec::new();
        for n in numbers {
            for d in scales {
                values.push(fraction(n, d));
                values.push(fraction(n * d, 1));
            }
        }
        for a in &values {
            for b in &values {
                let (x, y) = (Span::around(a).unwrap(), Span::around(b).unwrap());
                let holds = |span: Option<Span>, exact: Option<Rational>| {
                    let (Some(span), Some(exact)) = (span, exact) else { return };
                    let (lo, hi) = (span.lo.to_rational().unwrap(), span.hi.to_rational().unwrap());
                    assert!(lo <= exact && exact <= hi, "{a:?} {b:?}: {lo:?}..{hi:?}, {exact:?}");
                };
                holds(x.add(y), a.checked_add(b));
                holds(x.sub(y), a.checked_sub(b));
                holds(x.mul(y), a.checked_mul(b));
                holds(x.div(y), a.checked_div(b));
                holds(x.powi(3), a.pow(3));
                assert_eq!(
                    x.lo.cmp(&y.lo).is_lt(),
                    x.lo.to_rational().unwrap() < y.lo.to_rational().unwrap()
                );
            }
        }
    }

    #[test]
    fn a_crest_inside_a_span_is_held() {
        let span = Span { lo: Dyadic::whole(1), hi: Dyadic::whole(2) };
        assert_eq!(span.sin().hi, Dyadic::whole(1));
        assert!(span.cos().hi < Dyadic::whole(1));
        let turn = Span { lo: Dyadic::whole(3), hi: Dyadic::whole(4) };
        assert_eq!(turn.cos().lo, Dyadic::whole(-1));
    }
}
