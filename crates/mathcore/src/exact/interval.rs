//! Intervals with rational ends: a value not known exactly (π, sin(1), √2) held as two
//! fractions it's between, with every operation rounding the ends outward, so the true value
//! is always inside (docs/design/cas/c3-integration.md, "Intervals as built").
//!
//! A `Precision` is the working size: ends are kept to that many significant bits (a longer
//! end is rounded down or up to it, so a number's size is bounded, where fractions grow
//! without limit), and every series stops when its remainder bound is under 2^-bits. All
//! work is bounded (`MAX_TERMS` terms, a bounded argument for `exp` and the trigonometric
//! functions); what can't be enclosed within them is `None`, never a wrong enclosure. An
//! interval that contains 0 has no sign: "can't tell" (decision 4's third kind).
//!
//! Each series has its remainder bound written where it's used. Nothing here is a float:
//! it is the one place the CAS's constants (π, e, the functions of exact arguments) get a
//! size, and it uses only `Integer` and `Rational`.

use std::cmp::Ordering;

use super::{Integer, Rational};

/// The most terms of any series. A series that needs more is `None`.
const MAX_TERMS: u64 = 4000;

/// `exp` is taken for arguments up to this large (e^1024 has about 1477 bits); beyond it the
/// value can't be held within `MAX_BITS` anyway, once powers come in.
const MAX_EXP_ARGUMENT: i64 = 1024;

/// `sin` and `cos` reduce their argument by a whole number of quarter turns, at most this
/// many (the extra bits that costs are added to the working size).
const MAX_QUARTER_TURNS: i64 = 1 << 20;

/// Extra bits worked with inside one function, so its result is good to the asked size.
const GUARD_BITS: u64 = 8;

/// An interval [lo, hi], lo ≤ hi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    lo: Rational,
    hi: Rational,
}

impl Interval {
    /// The one number `q`, exactly.
    #[must_use]
    pub fn point(q: Rational) -> Interval {
        Interval { lo: q.clone(), hi: q }
    }

    /// [lo, hi]; `None` when lo > hi.
    #[must_use]
    pub fn new(lo: Rational, hi: Rational) -> Option<Interval> {
        (lo <= hi).then_some(Interval { lo, hi })
    }

    #[must_use]
    pub fn lo(&self) -> &Rational {
        &self.lo
    }

    #[must_use]
    pub fn hi(&self) -> &Rational {
        &self.hi
    }

    /// Whether `q` is in it.
    #[must_use]
    pub fn contains(&self, q: &Rational) -> bool {
        self.lo <= *q && *q <= self.hi
    }

    /// `Greater` where every number in it is positive, `Less` where every one is negative,
    /// `None` when 0 is in it (or at an end): the sign isn't known. Never `Equal`.
    #[must_use]
    pub fn sign(&self) -> Option<Ordering> {
        if self.lo.signum() > 0 {
            Some(Ordering::Greater)
        } else if self.hi.signum() < 0 {
            Some(Ordering::Less)
        } else {
            None
        }
    }

    /// −self, exact.
    #[must_use]
    pub fn neg(&self) -> Interval {
        Interval { lo: -&self.hi, hi: -&self.lo }
    }

    /// The smallest interval holding both.
    #[must_use]
    pub fn hull(&self, other: &Interval) -> Interval {
        Interval { lo: self.lo.clone().min(other.lo.clone()), hi: self.hi.clone().max(other.hi.clone()) }
    }

    /// The numbers of the larger ends of the smaller of two values: min(a, b) is in
    /// [min(lo, lo), min(hi, hi)].
    #[must_use]
    pub fn min(&self, other: &Interval) -> Interval {
        Interval { lo: self.lo.clone().min(other.lo.clone()), hi: self.hi.clone().min(other.hi.clone()) }
    }

    /// max(a, b) is in [max(lo, lo), max(hi, hi)].
    #[must_use]
    pub fn max(&self, other: &Interval) -> Interval {
        Interval { lo: self.lo.clone().max(other.lo.clone()), hi: self.hi.clone().max(other.hi.clone()) }
    }

    /// Whether no whole number is in it: the largest one that isn't over `hi` is under `lo`.
    /// ⌊a⌋: the whole numbers below the two ends (it jumps between them).
    #[must_use]
    pub fn floor(&self) -> Option<Interval> {
        Interval::new(self.lo.floor()?.into(), self.hi.floor()?.into())
    }

    /// sign(a): −1, 0 or 1 at each end.
    #[must_use]
    pub fn signs(&self) -> Interval {
        let of = |q: &Rational| Rational::integer(q.signum().into());
        Interval { lo: of(&self.lo), hi: of(&self.hi) }
    }

    #[must_use]
    pub fn holds_no_whole_number(&self) -> bool {
        self.hi.floor().is_some_and(|whole| Rational::from(whole) < self.lo)
    }

    /// The largest absolute value of a number in it.
    fn magnitude(&self) -> Rational {
        let (lo, hi) = (self.lo.signum(), self.hi.signum());
        let negated = |q: &Rational| -q;
        if lo >= 0 {
            self.hi.clone()
        } else if hi <= 0 {
            negated(&self.lo)
        } else {
            self.hi.clone().max(negated(&self.lo))
        }
    }
}

/// How many significant bits the ends of an interval are kept to (at least 16), and so how
/// finely a series is summed. The CAS tries a few (`cas/enclose.rs`), each bigger when 0 was
/// still inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Precision(u64);

/// 2^k, for any whole k within `MAX_BITS`.
fn two_pow(k: i64) -> Option<Rational> {
    let power = Integer::from(2i64).checked_pow(u32::try_from(k.unsigned_abs()).ok()?)?;
    let power = Rational::from(power);
    if k < 0 { power.recip() } else { Some(power) }
}

impl Precision {
    #[must_use]
    pub fn new(bits: u64) -> Precision {
        Precision(bits.max(16))
    }

    /// The same, `extra` bits finer.
    fn finer(self, extra: u64) -> Precision {
        Precision(self.0 + extra)
    }

    /// `q` rounded to this many significant bits, down, or up when `up`. A number already
    /// small stays as it is: only an end over twice the size is cut.
    fn round(self, q: &Rational, up: bool) -> Option<Rational> {
        let (n, d) = (q.numer().bits(), q.denom().bits());
        if n.max(d) <= self.0 + 16 {
            return Some(q.clone());
        }
        // |q| is between 2^(e-1) and 2^(e+1); q·2^k then has about `bits` bits
        let e = i64::try_from(n).ok()? - i64::try_from(d).ok()?;
        let k = i64::try_from(self.0).ok()? - e;
        // ⌊q·2ᵏ⌋ or its ceiling, by whole numbers: no fraction is formed but the answer
        let power = Integer::from(2i64).checked_pow(u32::try_from(k.unsigned_abs()).ok()?)?;
        let (top, bottom) = if k >= 0 {
            (q.numer().checked_mul(&power)?, q.denom().clone())
        } else {
            (q.numer().clone(), q.denom().checked_mul(&power)?)
        };
        let (mut whole, rest) = top.checked_div_rem(&bottom)?;
        // toward zero, so a negative quotient with a remainder is already the ceiling
        let step = if up { rest.signum() > 0 } else { rest.signum() < 0 };
        if step {
            whole = if up {
                whole.checked_add(&Integer::from(1i64))?
            } else {
                whole.checked_sub(&Integer::from(1i64))?
            };
        }
        if k >= 0 { Rational::of(whole, power) } else { Some(Rational::from(whole.checked_mul(&power)?)) }
    }

    /// [lo, hi] rounded outward.
    fn made(self, lo: &Rational, hi: &Rational) -> Option<Interval> {
        Some(Interval { lo: self.round(lo, false)?, hi: self.round(hi, true)? })
    }

    /// `a` with its ends rounded outward to this size.
    #[must_use]
    pub fn rounded(self, a: &Interval) -> Option<Interval> {
        self.made(&a.lo, &a.hi)
    }

    #[must_use]
    pub fn add(self, a: &Interval, b: &Interval) -> Option<Interval> {
        self.made(&a.lo.checked_add(&b.lo)?, &a.hi.checked_add(&b.hi)?)
    }

    #[must_use]
    pub fn sub(self, a: &Interval, b: &Interval) -> Option<Interval> {
        self.made(&a.lo.checked_sub(&b.hi)?, &a.hi.checked_sub(&b.lo)?)
    }

    #[must_use]
    pub fn mul(self, a: &Interval, b: &Interval) -> Option<Interval> {
        // by a single number: two products, in the order its sign gives
        for (point, other) in [(b, a), (a, b)] {
            if point.lo == point.hi {
                let (x, y) = (other.lo.checked_mul(&point.lo)?, other.hi.checked_mul(&point.lo)?);
                return if point.lo.signum() >= 0 { self.made(&x, &y) } else { self.made(&y, &x) };
            }
        }
        // both on one side of 0: two products, in the order the signs give
        let (a_up, b_up) = (a.lo.signum() >= 0, b.lo.signum() >= 0);
        let (a_down, b_down) = (a.hi.signum() <= 0, b.hi.signum() <= 0);
        let sided = if a_up && b_up {
            Some((&a.lo, &b.lo, &a.hi, &b.hi))
        } else if a_up && b_down {
            Some((&a.hi, &b.lo, &a.lo, &b.hi))
        } else if a_down && b_up {
            Some((&a.lo, &b.hi, &a.hi, &b.lo))
        } else if a_down && b_down {
            Some((&a.hi, &b.hi, &a.lo, &b.lo))
        } else {
            None
        };
        if let Some((x1, y1, x2, y2)) = sided {
            return self.made(&x1.checked_mul(y1)?, &x2.checked_mul(y2)?);
        }
        let products = [
            a.lo.checked_mul(&b.lo)?,
            a.lo.checked_mul(&b.hi)?,
            a.hi.checked_mul(&b.lo)?,
            a.hi.checked_mul(&b.hi)?,
        ];
        let lo = products.iter().min().expect("four products");
        let hi = products.iter().max().expect("four products");
        self.made(lo, hi)
    }

    /// 1/a; `None` when 0 is in a.
    #[must_use]
    pub fn recip(self, a: &Interval) -> Option<Interval> {
        a.sign()?;
        self.made(&a.hi.recip()?, &a.lo.recip()?)
    }

    #[must_use]
    pub fn div(self, a: &Interval, b: &Interval) -> Option<Interval> {
        self.mul(a, &self.recip(b)?)
    }

    /// |a|.
    #[must_use]
    pub fn abs(self, a: &Interval) -> Interval {
        if a.lo.signum() >= 0 {
            a.clone()
        } else if a.hi.signum() <= 0 {
            a.neg()
        } else {
            Interval { lo: Rational::ZERO, hi: a.magnitude() }
        }
    }

    /// aᵏ for a whole k, by squaring (an even power of an interval around 0 starts at 0, not
    /// below it). `None` for a negative k when 0 is in a, or when the power is too big.
    #[must_use]
    pub fn pow(self, a: &Interval, k: i64) -> Option<Interval> {
        if k < 0 {
            return self.pow(&self.recip(a)?, k.checked_neg()?);
        }
        let mut base = if k % 2 == 0 { self.abs(a) } else { a.clone() };
        let mut rest = k.unsigned_abs();
        let mut result = Interval::point(Rational::ONE);
        while rest > 0 {
            if rest & 1 == 1 {
                result = self.mul(&result, &base)?;
            }
            rest >>= 1;
            if rest > 0 {
                base = self.mul(&base, &base)?;
            }
        }
        Some(result)
    }

    /// Bounds on √q for q ≥ 0: ⌊√(p·d·4ᵏ)⌋ and one more, over d·2ᵏ, where q = p/d (so
    /// √q = √(p·d)/d), k so the root has this many bits.
    fn sqrt_bounds(self, q: &Rational) -> Option<(Rational, Rational)> {
        if q.signum() < 0 {
            return None;
        }
        if q.is_zero() {
            return Some((Rational::ZERO, Rational::ZERO));
        }
        let product = q.numer().checked_mul(q.denom())?;
        let k = (2 * self.0).saturating_sub(product.bits()) / 2 + 1;
        let scale = Integer::from(4i64).checked_pow(u32::try_from(k).ok()?)?;
        let root = product.checked_mul(&scale)?.sqrt_floor()?;
        let under = q.denom().checked_mul(&Integer::from(2i64).checked_pow(u32::try_from(k).ok()?)?)?;
        let lower = Rational::of(root.clone(), under.clone())?;
        let upper = Rational::of(root.checked_add(&Integer::from(1i64))?, under)?;
        Some((lower, upper))
    }

    /// √a for a ≥ 0; `None` when a can be negative.
    #[must_use]
    pub fn sqrt(self, a: &Interval) -> Option<Interval> {
        let (lower, _) = self.sqrt_bounds(&a.lo)?;
        let (_, upper) = self.sqrt_bounds(&a.hi)?;
        self.made(&lower, &upper)
    }

    /// ∛q = ±e^(ln|q| / 3), and ∛0 = 0.
    fn cbrt_point(self, q: &Rational) -> Option<Interval> {
        if q.is_zero() {
            return Some(Interval::point(Rational::ZERO));
        }
        if q.signum() < 0 {
            return Some(self.cbrt_point(&-q)?.neg());
        }
        let w = self.finer(GUARD_BITS);
        let third = Interval::point(Rational::integer(3).recip()?);
        self.rounded(&w.exp(&w.mul(&w.ln_point(q)?, &third)?)?)
    }

    /// The real cube root, increasing everywhere.
    #[must_use]
    pub fn cbrt(self, a: &Interval) -> Option<Interval> {
        Precision::from_ends(a, |q| self.cbrt_point(q))
    }

    /// The tail bound of a series whose terms from the nth on are at most uᵏ/k! (exp, sin,
    /// cos): once n + 1 ≥ 2u each term is at most half the one before, so the tail is at
    /// most twice the nth, 2·uⁿ/n!. The first n where that is under 2^-bits, and the bound
    /// (rounded up).
    fn taylor_terms(self, u: &Rational) -> Option<(usize, Rational)> {
        let eps = two_pow(-i64::try_from(self.0).ok()?)?;
        let two = Rational::integer(2);
        let mut t = Rational::ONE; // uⁿ/n!, rounded up
        for n in 0..MAX_TERMS {
            let steady = u.checked_mul(&two)? <= Rational::integer(i128::from(n) + 1);
            let tail = self.round(&t.checked_mul(&two)?, true)?;
            if steady && tail <= eps {
                return Some((usize::try_from(n).ok()?, tail));
            }
            let next = t.checked_mul(u)?.checked_div(&Rational::integer(i128::from(n) + 1))?;
            t = self.round(&next, true)?;
        }
        None
    }

    /// yᵏ/k! for k = 0..n, each rounded outward.
    fn power_terms(self, y: &Interval, n: usize) -> Option<Vec<Interval>> {
        let mut terms = Vec::with_capacity(n);
        let mut term = Interval::point(Rational::ONE);
        for k in 0..n {
            terms.push(term.clone());
            let next = self.mul(&term, y)?;
            term =
                self.mul(&next, &Interval::point(Rational::integer(i128::try_from(k + 1).ok()?).recip()?))?;
        }
        Some(terms)
    }

    /// The sum of intervals, then ± `tail`.
    fn sum_with_tail(self, terms: &[Interval], tail: &Rational) -> Option<Interval> {
        let mut sum = Interval::point(Rational::ZERO);
        for term in terms {
            sum = self.add(&sum, term)?;
        }
        self.add(&sum, &Interval { lo: -tail, hi: tail.clone() })
    }

    /// eʸ for an interval y by its Taylor series: Σ yᵏ/k! and the tail (`taylor_terms`).
    fn exp_series(self, y: &Interval) -> Option<Interval> {
        let (n, tail) = self.taylor_terms(&self.round(&y.magnitude(), true)?)?;
        let terms = self.power_terms(y, n)?;
        self.sum_with_tail(&terms, &tail)
    }

    /// Σ (±1)ᵏ y^(2k+1)/(2k+1) for an interval y with |y| ≤ 1/2: atan y with alternating
    /// signs, atanh y without. The terms from the nth on add up to at most
    /// u^(2n+1)/(1 − u²) ≤ 2·u^(2n+1), u = |y| at most; the first n where that is under
    /// 2^-bits.
    fn odd_series(self, y: &Interval, alternating: bool) -> Option<Interval> {
        let u = self.round(&y.magnitude(), true)?;
        if u > Rational::ONE.checked_div(&Rational::integer(2))? {
            return None;
        }
        let eps = two_pow(-i64::try_from(self.0).ok()?)?;
        let two = Rational::integer(2);
        let u_squared = self.round(&u.checked_mul(&u)?, true)?;
        let square = self.pow(y, 2)?;
        let mut g = u; // u^(2n+1), rounded up
        let mut power = y.clone(); // y^(2n+1)
        let mut terms = Vec::new();
        for n in 0..MAX_TERMS {
            let tail = self.round(&g.checked_mul(&two)?, true)?;
            if tail <= eps {
                return self.sum_with_tail(&terms, &tail);
            }
            let odd = Interval::point(Rational::integer(2 * i128::from(n) + 1).recip()?);
            let term = self.mul(&power, &odd)?;
            terms.push(if alternating && n % 2 == 1 { term.neg() } else { term });
            power = self.mul(&power, &square)?;
            g = self.round(&g.checked_mul(&u_squared)?, true)?;
        }
        None
    }

    /// π, by Machin's formula 16·atan(1/5) − 4·atan(1/239).
    #[must_use]
    pub fn pi(self) -> Option<Interval> {
        let w = self.finer(GUARD_BITS);
        let atan = |n: i128| w.odd_series(&Interval::point(Rational::integer(n).recip()?), true);
        let (a, b) = (atan(5)?, atan(239)?);
        let sixteen = Interval::point(Rational::integer(16));
        let four = Interval::point(Rational::integer(4));
        self.rounded(&w.sub(&w.mul(&sixteen, &a)?, &w.mul(&four, &b)?)?)
    }

    /// eʳ for a fraction r: e^|r| by halving |r| to at most 1/2 (m times), the series, and
    /// squaring m times; the reciprocal for a negative r. `None` for |r| over
    /// `MAX_EXP_ARGUMENT`.
    fn exp_point(self, r: &Rational) -> Option<Interval> {
        let half = Rational::ONE.checked_div(&Rational::integer(2))?;
        let mut y = if r.signum() < 0 { -r } else { r.clone() };
        if y > Rational::integer(i128::from(MAX_EXP_ARGUMENT)) {
            return None;
        }
        let mut squarings = 0u32;
        while y > half {
            y = y.checked_mul(&half)?;
            squarings += 1;
        }
        let w = self.finer(GUARD_BITS + u64::from(squarings));
        let mut value = w.exp_series(&Interval::point(y))?;
        for _ in 0..squarings {
            value = w.mul(&value, &value)?;
        }
        if r.signum() < 0 { self.recip(&value) } else { self.rounded(&value) }
    }

    /// A monotone rising function's value on a, from its values at the two ends: one of them
    /// worked out when a is a single number (exp(−6), ln 2: most of a guard's calls).
    fn from_ends(a: &Interval, at: impl Fn(&Rational) -> Option<Interval>) -> Option<Interval> {
        let low = at(&a.lo)?;
        if a.lo == a.hi {
            return Some(low);
        }
        Some(Interval { lo: low.lo, hi: at(&a.hi)?.hi })
    }

    /// eᵃ.
    #[must_use]
    pub fn exp(self, a: &Interval) -> Option<Interval> {
        Precision::from_ends(a, |q| self.exp_point(q))
    }

    /// ln 2 = 2·atanh(1/3).
    fn ln2(self) -> Option<Interval> {
        let w = self.finer(GUARD_BITS);
        let third = Interval::point(Rational::integer(3).recip()?);
        w.mul(&Interval::point(Rational::integer(2)), &w.odd_series(&third, false)?)
    }

    /// ln q for a fraction q > 0: q = y·2^m with y between 1/2 and 2, so
    /// ln q = 2·atanh((y − 1)/(y + 1)) + m·ln 2 (the argument of atanh is under 1/3).
    fn ln_point(self, q: &Rational) -> Option<Interval> {
        if q.signum() <= 0 {
            return None;
        }
        let m = i64::try_from(q.numer().bits()).ok()? - i64::try_from(q.denom().bits()).ok()?;
        let y = q.checked_mul(&two_pow(-m)?)?;
        let z = y.checked_sub(&Rational::ONE)?.checked_div(&y.checked_add(&Rational::ONE)?)?;
        let w = self.finer(GUARD_BITS + 16);
        let two = Interval::point(Rational::integer(2));
        let mut value = w.mul(&two, &w.odd_series(&Interval::point(z), false)?)?;
        if m != 0 {
            let turns = Interval::point(Rational::integer(i128::from(m)));
            value = w.add(&value, &w.mul(&turns, &w.ln2()?)?)?;
        }
        self.rounded(&value)
    }

    /// ln a for a > 0; `None` when a can be 0 or negative.
    #[must_use]
    pub fn ln(self, a: &Interval) -> Option<Interval> {
        a.sign().filter(|s| s.is_gt())?;
        Precision::from_ends(a, |q| self.ln_point(q))
    }

    /// atan q: the odd function; for q > 1, π/2 − atan(1/q); for q ≤ 1 the half-angle
    /// formula twice (atan t = 2·atan(t/(1 + √(1 + t²)))) brings it under 1/4 for the series.
    fn atan_point(self, q: &Rational) -> Option<Interval> {
        if q.is_zero() {
            return Some(Interval::point(Rational::ZERO));
        }
        if q.signum() < 0 {
            return Some(self.atan_point(&-q)?.neg());
        }
        let w = self.finer(GUARD_BITS + 4);
        if *q > Rational::ONE {
            let half_pi =
                w.mul(&w.pi()?, &Interval::point(Rational::ONE.checked_div(&Rational::integer(2))?))?;
            let rest = w.atan_point(&q.recip()?)?;
            return self.rounded(&w.sub(&half_pi, &rest)?);
        }
        let one = Interval::point(Rational::ONE);
        let mut t = Interval::point(q.clone());
        for _ in 0..2 {
            let root = w.sqrt(&w.add(&one, &w.pow(&t, 2)?)?)?;
            t = w.div(&t, &w.add(&one, &root)?)?;
        }
        let series = w.odd_series(&t, true)?;
        self.rounded(&w.mul(&Interval::point(Rational::integer(4)), &series)?)
    }

    /// atan a.
    #[must_use]
    pub fn atan(self, a: &Interval) -> Option<Interval> {
        Precision::from_ends(a, |q| self.atan_point(q))
    }

    /// sin a, or cos a when `cosine`. A wide interval is [−1, 1]. Otherwise a = r + k·π/2
    /// for the nearest whole k to the middle (at most `MAX_QUARTER_TURNS`), r between about
    /// −1.3 and 1.3, and the Taylor series of sin r or cos r (the odd or even terms of
    /// Σ rᵏ/k!, signs alternating; the same tail bound as exp's).
    fn trig(self, a: &Interval, cosine: bool) -> Option<Interval> {
        let unit = Interval { lo: Rational::integer(-1), hi: Rational::ONE };
        if a.hi.checked_sub(&a.lo)? > Rational::ONE {
            return Some(unit);
        }
        let two = Rational::integer(2);
        let half = Rational::ONE.checked_div(&two)?;
        let middle = a.lo.checked_add(&a.hi)?.checked_mul(&half)?;
        // the number of quarter turns, middle / (π/2), nearest: found with a rough π (any whole
        // number is right, only a smaller r is better); none at all up to 3/2, so no π then
        let rough_pi = Rational::from_decimal("3.14159265358979")?;
        let turns = if middle.checked_mul(&middle)? <= Rational::new(9, 4)? {
            0
        } else {
            middle.checked_mul(&two)?.checked_div(&rough_pi)?.checked_add(&half)?.floor()?.to_i64()?
        };
        if turns.abs() > MAX_QUARTER_TURNS {
            return None;
        }
        // the turns·π/2 taken off is good to the bits of the turns' count more than asked
        let w =
            self.finer(GUARD_BITS + if turns == 0 { 0 } else { 8 + u64::from(turns.unsigned_abs().ilog2()) });
        let r = if turns == 0 {
            a.clone()
        } else {
            let quarter = w.mul(&w.pi()?, &Interval::point(half.clone()))?;
            w.sub(a, &w.mul(&Interval::point(Rational::integer(i128::from(turns))), &quarter)?)?
        };
        let (n, tail) = w.taylor_terms(&w.round(&r.magnitude(), true)?)?;
        let terms = w.power_terms(&r, n)?;
        // which of sin r, cos r it is, and its sign, by the quarter turns modulo 4
        // (cos x is sin of one more quarter turn): 0 sin r, 1 cos r, 2 −sin r, 3 −cos r
        let which = (turns + i64::from(cosine)).rem_euclid(4);
        let (use_sin, negative) = (which % 2 == 0, which >= 2);
        // sin r is the odd terms, r − r³/3! + …; cos r the even ones, 1 − r²/2! + …
        let signed: Vec<Interval> = terms
            .iter()
            .enumerate()
            .filter(|(k, _)| (k % 2 == 1) == use_sin)
            .map(|(k, term)| if (k / 2) % 2 == 1 { term.neg() } else { term.clone() })
            .collect();
        let part = w.sum_with_tail(&signed, &tail)?;
        let value = if negative { part.neg() } else { part };
        // sin and cos are within [−1, 1]
        let (lo, hi) = (value.lo.max(unit.lo.clone()), value.hi.min(unit.hi.clone()));
        let inside = Interval::new(lo, hi)?;
        self.rounded(&inside)
    }

    /// sin a.
    #[must_use]
    pub fn sin(self, a: &Interval) -> Option<Interval> {
        self.trig(a, false)
    }

    /// cos a.
    #[must_use]
    pub fn cos(self, a: &Interval) -> Option<Interval> {
        self.trig(a, true)
    }
}
