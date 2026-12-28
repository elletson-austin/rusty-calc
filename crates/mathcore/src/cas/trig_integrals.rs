//! Trig integrals (I2, docs/design/cas/i2-trig-powers.md): powers of the trig functions of
//! one linear argument by the reduction formulas, and products of two angles by Stewart's
//! product-to-sum identities (*Calculus*, 9e, §7.2). Every rule's derivation is in the
//! design file; the tests differentiate each answer back.
//!
//! A product of sin, cos, tan, sec, cot and csc of one u = ax + b is counted as
//! sinᵖ·cosᵠ (tan = sin/cos, sec = 1/cos, …), then integrated in the family it belongs to:
//!
//! ```text
//! p, q ≥ 0           ∫ sinᵐcosⁿ        (answer in sin and cos)
//! q < 0 ≤ p ≤ −q     ∫ tanᵐsecⁿ        m = p, n = −q − p
//! p < 0 ≤ q ≤ −p     ∫ cotᵐcscⁿ        m = q, n = −p − q
//! q < 0 < −q < p     sin's rule lowers p until p ≤ −q, then tan·sec (and the mirror for cot)
//! p, q < 0           ∫ cscᵐsecⁿ        m = −p, n = −q (sec·csc is ln|tan|)
//! ```
//!
//! The reductions are loops, not calls back into the integrator: the answer is a sum of
//! terms, each the last remaining integral's coefficient times a power product.
//!
//! sinhᵐcoshⁿ (m, n ≥ 0) is `sinh_cosh`: a polynomial in sinh or cosh when a power is odd,
//! else the two reductions with cosh² = 1 + sinh².
//!
//! What that leaves, a polynomial times sines and cosines and products of several angles'
//! powers, is `trig_sum`: the product written as a sum of single sines or cosines by the
//! product-to-sum identities, then each term by parts.

use std::collections::BTreeMap;

use crate::cas::canon::{Canon, expand};
use crate::cas::integrate::{
    Factor, add, call_table, div, integrate_poly, linear, mul, poly_expr, poly_in, power_of, rational,
};
use crate::cas::poly::Poly;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Expr, Func};

/// The largest power of one trig function the reductions take (sin(x)^24·cos(x)^24 is
/// about two dozen terms); past it, not found.
pub const MAX_TRIG_POWER: i64 = 24;

/// The largest answer `trig_sum` writes: its frequencies times (the polynomial's degree
/// plus one). Each is a term or two of the answer, and a sum of much more than this is deeper
/// than `MAX_DEPTH` allows.
const MAX_TRIG_SUM_TERMS: usize = 64;

/// The largest degree of the polynomial `trig_sum` takes by parts.
pub(super) const MAX_TRIG_PARTS_DEGREE: usize = 12;

/// ∫ Π fᵢ(u)^kᵢ dx for trig functions fᵢ of one u = ax + b, with the family it was reduced
/// in (for `Step::Reduction`). `None` when a factor isn't one, a power is past
/// `MAX_TRIG_POWER` (for sec·csc, also the sum of one function's powers).
pub(super) fn trig_power(factors: &[Factor], x: &str) -> Option<(Expr, &'static str)> {
    if let Some(found) = sinh_cosh(factors, x) {
        return Some(found);
    }
    let (u, mut p, mut q) = sin_cos_powers(factors)?;
    let (a, _) = linear(&u, x)?;
    let ax = mul(rational(a.clone()), Expr::var(x));
    let mut sum = Terms { scale: Rational::ONE, terms: Vec::new(), u, ax };
    // sin's rule (any whole n) lowers p into tan·sec's range; cos's into cot·csc's
    while q < 0 && p > -q {
        sum.sin_rule(p, q)?;
        p -= 2;
    }
    while p < 0 && q > -p {
        sum.cos_rule(p, q)?;
        q -= 2;
    }
    let family = if p >= 0 && q >= 0 {
        sum.sin_cos(p, q)?;
        "sinᵐcosⁿ"
    } else if p >= 0 {
        sum.tan_sec(p, -q - p, Pair::TAN_SEC)?;
        "tanᵐsecⁿ"
    } else if q >= 0 {
        sum.tan_sec(q, -p - q, Pair::COT_CSC)?;
        "cotᵐcscⁿ"
    } else {
        // both reciprocals: sin²'s bound on each, as the sum of several factors' powers
        if -p > MAX_TRIG_POWER || -q > MAX_TRIG_POWER {
            return None;
        }
        sum.csc_sec(-p, -q)?;
        "cscᵐsecⁿ"
    };
    Some((div(sum.total()?, rational(a)), family))
}

/// ∫ sinhᵐcoshⁿ, m, n ≥ 0 (not both 0), of one u = ax + b (the design file). With one power
/// odd, what u = sinh or u = cosh gives, by cosh² = 1 + sinh² (∫ cosh³ is
/// sinh³/3 + sinh); with both even, sin and cos's reductions. `None` for anything else, or
/// a power past `MAX_TRIG_POWER`.
fn sinh_cosh(factors: &[Factor], x: &str) -> Option<(Expr, &'static str)> {
    let mut argument: Option<&Expr> = None;
    let (mut m, mut n) = (0, 0);
    for (base, k) in factors {
        let Expr::Call(func @ (Func::Sinh | Func::Cosh), u) = base else { return None };
        if argument.is_some_and(|seen| seen != &**u) || !(1..=MAX_TRIG_POWER).contains(k) {
            return None;
        }
        argument = Some(u);
        *(if *func == Func::Sinh { &mut m } else { &mut n }) += k;
    }
    let u = argument?.clone();
    let (a, _) = linear(&u, x)?;
    if m > MAX_TRIG_POWER || n > MAX_TRIG_POWER {
        return None;
    }
    let integral = if n % 2 == 1 {
        odd_power(Func::Sinh, &u, m, n, 1)?
    } else if m % 2 == 1 {
        odd_power(Func::Cosh, &u, n, m, -1)?
    } else {
        let ax = mul(rational(a.clone()), Expr::var(x));
        let mut sum = Terms { scale: Rational::ONE, terms: Vec::new(), u, ax };
        sum.sinh_cosh(m, n)?;
        sum.total()?
    };
    Some((div(integral, rational(a)), "sinhᵐcoshⁿ"))
}

/// ∫ fᵖ·gᵠ du for q odd, where g = f′ and g² = f² + `sign` (sinh and cosh, or cosh and
/// sinh): ∫ tᵖ·(t² + sign)^((q − 1)/2) dt at t = f(u), a polynomial.
fn odd_power(f: Func, u: &Expr, p: i64, q: i64, sign: i128) -> Option<Expr> {
    let square = Poly::new(vec![Rational::integer(sign), Rational::ZERO, Rational::ONE])?;
    let mut coefficients = vec![Rational::ZERO; usize::try_from(p).ok()?];
    coefficients.push(Rational::ONE);
    let mut product = Poly::new(coefficients)?;
    for _ in 0..(q - 1) / 2 {
        product = product.checked_mul(&square)?;
    }
    let atom = Canon::of(&Expr::call(f, u.clone()))?;
    integrate_poly(&product)?.to_canon(&atom)?.to_expr()
}

/// The product of two sines or cosines of different linear arguments A and B as a sum
/// (Stewart §7.2): sin A cos B = ½[sin(A − B) + sin(A + B)],
/// sin A sin B = ½[cos(A − B) − cos(A + B)], cos A cos B = ½[cos(A − B) + cos(A + B)].
/// The difference is written with a positive slope (sin(x) − …, not sin(−x)): sin is odd,
/// cos even. The caller integrates the sum term by term.
pub(super) fn product_to_sum(factors: &[Factor], x: &str) -> Option<Expr> {
    let [(Expr::Call(f, a), 1), (Expr::Call(g, b), 1)] = factors else { return None };
    if a == b {
        return None; // one angle: `trig_power`'s
    }
    // sin·cos with sin's argument as A; sin·sin and cos·cos are symmetric
    let (f, a, g, b) = if (*f, *g) == (Func::Cos, Func::Sin) { (*g, b, *f, a) } else { (*f, a, *g, b) };
    let (a, b) = ((**a).clone(), (**b).clone());
    let flipped = linear(&a, x)?.0 < linear(&b, x)?.0;
    let minus = |l: Expr, r: Expr| Expr::bin(BinOp::Sub, l, r);
    let difference = if flipped { minus(b.clone(), a.clone()) } else { minus(a.clone(), b.clone()) };
    let total = add(a, b);
    let sum = match (f, g) {
        (Func::Sin, Func::Cos) => {
            let odd = Expr::call(Func::Sin, difference);
            add(if flipped { Expr::negate(odd) } else { odd }, Expr::call(Func::Sin, total))
        }
        (Func::Sin, Func::Sin) => minus(Expr::call(Func::Cos, difference), Expr::call(Func::Cos, total)),
        (Func::Cos, Func::Cos) => add(Expr::call(Func::Cos, difference), Expr::call(Func::Cos, total)),
        _ => return None,
    };
    Some(div(sum, Expr::int(2)))
}

/// A sum of sines, or of cosines, of linear arguments: Σ c·sin(ax + b) when `odd`, else
/// Σ c·cos(ax + b), as (a, b) → c. Each argument is written once, with (a, b) ≥ (0, 0)
/// (sin is odd, cos even); (0, 0) is the constant term.
struct Waves {
    odd: bool,
    terms: BTreeMap<(Rational, Rational), Rational>,
}

impl Waves {
    /// The constant 1 = cos 0.
    fn one() -> Waves {
        let zero = (Rational::ZERO, Rational::ZERO);
        Waves { odd: false, terms: BTreeMap::from([(zero, Rational::ONE)]) }
    }

    /// The product of the powers in `trig`; `None` past `limit` arguments.
    fn product(trig: Vec<Wave>, limit: usize) -> Option<Waves> {
        let mut waves = Waves::one();
        for (sine, argument, k) in trig {
            for _ in 0..k {
                waves = waves.times(sine, &argument, limit)?;
            }
        }
        Some(waves)
    }

    /// This times sin(ax + b) (`sine`) or cos(ax + b), by
    ///   cos A cos B = ½[cos(A + B) + cos(A − B)]    sin A cos B = ½[sin(A + B) + sin(A − B)]
    ///   cos A sin B = ½[sin(A + B) − sin(A − B)]    sin A sin B = ½[cos(A − B) − cos(A + B)]
    /// `None` past `limit` arguments.
    fn times(&self, sine: bool, (a, b): &(Rational, Rational), limit: usize) -> Option<Waves> {
        let odd = self.odd != sine;
        let half = Rational::new(1, 2)?;
        let mut product = Waves { odd, terms: BTreeMap::new() };
        for ((c, d), k) in &self.terms {
            let k = k.checked_mul(&half)?;
            let sum = if self.odd && sine { -&k } else { k.clone() };
            let difference = if !self.odd && sine { -&k } else { k };
            product.add((c.checked_add(a)?, d.checked_add(b)?), sum)?;
            product.add((c.checked_sub(a)?, d.checked_sub(b)?), difference)?;
            if product.terms.len() > limit {
                return None;
            }
        }
        Some(product)
    }

    fn add(&mut self, (mut a, mut b): (Rational, Rational), mut k: Rational) -> Option<()> {
        let negative = a.signum() < 0 || (a.is_zero() && b.signum() < 0);
        if negative {
            (a, b) = (-a, -b);
            if self.odd {
                k = -k;
            }
        }
        if self.odd && a.is_zero() && b.is_zero() {
            return Some(()); // sin 0
        }
        let key = (a, b);
        let total = match self.terms.get(&key) {
            Some(before) => before.checked_add(&k)?,
            None => k,
        };
        if total.is_zero() {
            self.terms.remove(&key);
        } else {
            self.terms.insert(key, total);
        }
        Some(())
    }
}

/// A sine (`true`) or cosine of ax + b, (a, b), and its power.
type Wave = (bool, (Rational, Rational), i64);

/// The sines and cosines of linear arguments among `factors`, their powers whole, positive
/// and bounded, and the product of the rest.
fn waves_of(factors: &[Factor], x: &str) -> Option<(Vec<Wave>, Expr)> {
    let mut trig = Vec::new();
    let mut rest = Expr::int(1);
    let mut powers = 0;
    for (base, k) in factors {
        let Expr::Call(func @ (Func::Sin | Func::Cos), u) = base else {
            rest = mul(rest, power_of(base.clone(), *k));
            continue;
        };
        if !(1..=MAX_TRIG_POWER).contains(k) {
            return None;
        }
        powers += k;
        if powers > 2 * MAX_TRIG_POWER {
            return None;
        }
        trig.push((*func == Func::Sin, linear(u, x)?, *k));
    }
    Some((trig, rest))
}

/// The powers of sines and cosines in `factors` as a sum of single waves, each c·sin(ax + b),
/// c·cos(ax + b) or c, and the product of the other factors. `None` when there's nothing to
/// rewrite (one sine or cosine, or none) or the sum is too long.
pub(super) fn as_waves(factors: &[Factor], x: &str) -> Option<(Vec<Expr>, Expr)> {
    let (trig, rest) = waves_of(factors, x)?;
    if trig.is_empty() || matches!(trig[..], [(_, _, 1)]) {
        return None;
    }
    let waves = Waves::product(trig, MAX_TRIG_SUM_TERMS)?;
    let func = if waves.odd { Func::Sin } else { Func::Cos };
    let terms = waves.terms.into_iter().map(|((a, b), c)| {
        if a.is_zero() && b.is_zero() {
            return rational(c);
        }
        let argument = add(mul(rational(a), Expr::var(x)), rational(b));
        mul(rational(c), Expr::call(func, argument))
    });
    Some((terms.collect(), rest))
}

/// ∫ P(x)·Π sin(aᵢx + bᵢ)^kᵢ·cos(cⱼx + dⱼ)^lⱼ dx for a polynomial P of degree at most
/// `MAX_TRIG_PARTS_DEGREE` (perhaps 1) with exact coefficients, and whole positive powers
/// of sin and cos of linear arguments with exact ones: the powers written as a sum of
/// waves (power reduction and product-to-sum), then each times P by parts. With whether P
/// needed parts. `None` when the integrand isn't that, a power is past `MAX_TRIG_POWER`
/// (all of them together past twice that), or the answer would pass `MAX_TRIG_SUM_TERMS`;
/// also for a single sine or cosine, the table's and `parts`'s.
pub(super) fn trig_sum(factors: &[Factor], x: &str) -> Option<(Expr, bool)> {
    let (trig, rest) = waves_of(factors, x)?;
    // nothing to rewrite in one sine or cosine: the table's, or `parts`'s
    if trig.is_empty() || matches!(trig[..], [(_, _, 1)]) {
        return None;
    }
    // (x + 1)² is multiplied out to be read as a polynomial
    let p = poly_in(&expand(&rest).ok()?, x)?;
    let degree = p.degree()?;
    if degree > MAX_TRIG_PARTS_DEGREE {
        return None;
    }
    let waves = Waves::product(trig, MAX_TRIG_SUM_TERMS / (degree + 1))?;
    let mut terms = Vec::new();
    for ((a, b), c) in &waves.terms {
        integrate_wave(&p, waves.odd, (a, b), c, x, &mut terms)?;
    }
    // every wave can cancel (sin(x)·cos(x) − …), leaving ∫ 0
    let result = terms.into_iter().reduce(add).unwrap_or_else(|| Expr::int(0));
    Some((result, degree > 0))
}

/// Adds ∫ c·P(x)·sin(ax + b) dx (`odd`) or ∫ c·P(x)·cos(ax + b) dx to `terms`. By parts
/// until P is gone (the tabular method): with U = P/a − P″/a³ + … and V = P′/a² − P‴/a⁴ +
/// …, ∫ P cos = U sin + V cos and ∫ P sin = −U cos + V sin. For a = 0 the wave is a
/// constant.
fn integrate_wave(
    p: &Poly,
    odd: bool,
    (a, b): (&Rational, &Rational),
    c: &Rational,
    x: &str,
    terms: &mut Vec<Expr>,
) -> Option<()> {
    let func = if odd { Func::Sin } else { Func::Cos };
    if a.is_zero() {
        let q = poly_expr(&integrate_poly(p)?.checked_scale(c)?, x)?;
        let constant = b.is_zero().then(|| Expr::int(1));
        terms.push(mul(q, constant.unwrap_or_else(|| Expr::call(func, rational(b.clone())))));
        return Some(());
    }
    let (mut u, mut v) = (Poly::new(Vec::new())?, Poly::new(Vec::new())?);
    let inverse = a.recip()?;
    let (mut derivative, mut scale, mut k) = (p.clone(), inverse.clone(), 0);
    while !derivative.is_zero() {
        let term = derivative.checked_scale(&if k % 4 < 2 { scale.clone() } else { -&scale })?;
        let into = if k % 2 == 0 { &mut u } else { &mut v };
        *into = into.checked_add(&term)?;
        derivative = derivative.derivative()?;
        scale = scale.checked_mul(&inverse)?;
        k += 1;
    }
    let argument = add(mul(rational(a.clone()), Expr::var(x)), rational(b.clone()));
    let wave = |f: Func| Expr::call(f, argument.clone());
    let parts = if odd {
        [(u.checked_scale(&-c)?, Func::Cos), (v.checked_scale(c)?, Func::Sin)]
    } else {
        [(u.checked_scale(c)?, Func::Sin), (v.checked_scale(c)?, Func::Cos)]
    };
    for (poly, f) in parts {
        if !poly.is_zero() {
            terms.push(mul(poly_expr(&poly, x)?, wave(f)));
        }
    }
    Some(())
}

/// The factors as sinᵖ(u)·cosᵠ(u), all of one argument u: (u, p, q).
fn sin_cos_powers(factors: &[Factor]) -> Option<(Expr, i64, i64)> {
    let mut argument: Option<&Expr> = None;
    let (mut p, mut q) = (0, 0);
    for (base, k) in factors {
        let Expr::Call(func, u) = base else { return None };
        if argument.is_some_and(|seen| seen != &**u) || k.abs() > MAX_TRIG_POWER {
            return None;
        }
        argument = Some(u);
        // (sin, cos) powers of one power of func
        let (s, c) = match func {
            Func::Sin => (1, 0),
            Func::Cos => (0, 1),
            Func::Tan => (1, -1),
            Func::Sec => (0, -1),
            Func::Cot => (-1, 1),
            Func::Csc => (-1, 0),
            _ => return None,
        };
        p += s * k;
        q += c * k;
    }
    Some((argument?.clone(), p, q))
}

/// tan and sec, or cot and csc: the functions of a family, its first terms' sign, and its
/// end cases' functions.
struct Pair {
    tan: Func,
    sec: Func,
    /// +1 for tan·sec; −1 for cot·csc, whose rules negate each first term.
    sign: i128,
}

impl Pair {
    const TAN_SEC: Pair = Pair { tan: Func::Tan, sec: Func::Sec, sign: 1 };
    const COT_CSC: Pair = Pair { tan: Func::Cot, sec: Func::Csc, sign: -1 };
}

/// The answer so far: the terms found, and the coefficient of the integral still left.
struct Terms {
    scale: Rational,
    terms: Vec<Expr>,
    u: Expr,
    /// u − b: the end case ∫ du without a constant, so ∫ sin²(3x + 1) has no 1/6 in it.
    ax: Expr,
}

impl Terms {
    /// ∫ sinhᵐcoshⁿ, m, n ≥ 0 both even: lower m, then n, to ∫ du.
    ///   ∫ sinhᵐcoshⁿ = sinhᵐ⁻¹coshⁿ⁺¹/(m+n) − (m−1)/(m+n) ∫ sinhᵐ⁻²coshⁿ   (m ≥ 2)
    ///   ∫ sinhᵐcoshⁿ = sinhᵐ⁺¹coshⁿ⁻¹/(m+n) + (n−1)/(m+n) ∫ sinhᵐcoshⁿ⁻²   (n ≥ 2)
    fn sinh_cosh(&mut self, mut m: i64, mut n: i64) -> Option<()> {
        while m >= 2 || n >= 2 {
            let over = i128::from(m + n);
            if m >= 2 {
                self.term(Rational::new(1, over)?, (Func::Sinh, m - 1), (Func::Cosh, n + 1))?;
                self.next(Rational::new(-i128::from(m - 1), over)?)?;
                m -= 2;
            } else {
                self.term(Rational::new(1, over)?, (Func::Sinh, m + 1), (Func::Cosh, n - 1))?;
                self.next(Rational::new(i128::from(n - 1), over)?)?;
                n -= 2;
            }
        }
        // ∫ du = u, less its constant b
        self.end(self.ax.clone())
    }

    /// ∫ sinᵐcosⁿ, m, n ≥ 0: lower m, then n, to the end cases.
    fn sin_cos(&mut self, mut m: i64, mut n: i64) -> Option<()> {
        while m >= 2 || n >= 2 {
            if m >= 2 {
                self.sin_rule(m, n)?;
                m -= 2;
            } else {
                self.cos_rule(m, n)?;
                n -= 2;
            }
        }
        let call = |f: Func| Expr::call(f, self.u.clone());
        let end = match (m, n) {
            (0, 0) => self.ax.clone(), // ∫ du = u, less its constant b
            (1, 0) => call_table(Func::Sin, 1, &self.u)?.0,
            (0, 1) => call_table(Func::Cos, 1, &self.u)?.0,
            // what u-substitution gives for sin·cos
            _ => div(power_of(call(Func::Sin), 2), Expr::int(2)),
        };
        self.end(end)
    }

    /// ∫ sinᵐcosⁿ = −sinᵐ⁻¹cosⁿ⁺¹/(m+n) + (m−1)/(m+n) ∫ sinᵐ⁻²cosⁿ, for m ≥ 2 and any
    /// whole n with m + n ≠ 0 (Stewart §7.1's ∫ sinⁿ, for any n: the design file).
    fn sin_rule(&mut self, m: i64, n: i64) -> Option<()> {
        let over = i128::from(m + n);
        self.term(Rational::new(-1, over)?, (Func::Sin, m - 1), (Func::Cos, n + 1))?;
        self.next(Rational::new(i128::from(m - 1), over)?)
    }

    /// ∫ sinᵐcosⁿ = sinᵐ⁺¹cosⁿ⁻¹/(m+n) + (n−1)/(m+n) ∫ sinᵐcosⁿ⁻², for n ≥ 2 and any
    /// whole m with m + n ≠ 0 (as `sin_rule`).
    fn cos_rule(&mut self, m: i64, n: i64) -> Option<()> {
        let over = i128::from(m + n);
        self.term(Rational::new(1, over)?, (Func::Sin, m + 1), (Func::Cos, n - 1))?;
        self.next(Rational::new(i128::from(n - 1), over)?)
    }

    /// ∫ tanᵐsecⁿ (or cotᵐcscⁿ), m, n ≥ 0 (Stewart §7.1's ∫ secⁿ and ∫ tanⁿ, mixed: the
    /// design file). n first: at n = 2 nothing is left (∫ tanᵐsec² = tanᵐ⁺¹/(m+1)).
    ///   ∫ tanᵐsecⁿ = tanᵐ⁺¹secⁿ⁻²/(m+n−1) + (n−2)/(m+n−1) ∫ tanᵐsecⁿ⁻²   (n ≥ 2)
    ///   ∫ tanᵐsecⁿ = tanᵐ⁻¹secⁿ/(m+n−1) − (m−1)/(m+n−1) ∫ tanᵐ⁻²secⁿ     (m ≥ 2)
    /// For cot and csc, each first term negated (§7.2).
    fn tan_sec(&mut self, mut m: i64, mut n: i64, pair: Pair) -> Option<()> {
        while m >= 2 || n >= 2 {
            let over = i128::from(m + n - 1);
            if n >= 2 {
                self.term(Rational::new(pair.sign, over)?, (pair.tan, m + 1), (pair.sec, n - 2))?;
                self.next(Rational::new(i128::from(n - 2), over)?)?;
                n -= 2;
            } else {
                self.term(Rational::new(pair.sign, over)?, (pair.tan, m - 1), (pair.sec, n))?;
                self.next(Rational::new(-i128::from(m - 1), over)?)?;
                m -= 2;
            }
            if self.scale.is_zero() {
                return Some(());
            }
        }
        let end = match (m, n) {
            (0, 0) => self.ax.clone(), // ∫ du = u, less its constant b
            (1, 0) => call_table(pair.tan, 1, &self.u)?.0,
            (0, 1) => call_table(pair.sec, 1, &self.u)?.0,
            // (sec u)′ = sec u·tan u, (csc u)′ = −csc u·cot u
            _ => mul(rational(Rational::integer(pair.sign)), Expr::call(pair.sec, self.u.clone())),
        };
        self.end(end)
    }

    /// ∫ cscᵐsecⁿ, m, n ≥ 1 (sec·csc): lower n, then m, to 1 or 0 (the two sin/cos rules
    /// solved for the integral with the higher reciprocal power: the design file).
    ///   ∫ cscᵐsecⁿ = cscᵐ⁻¹secⁿ⁻¹/(n−1) + (m+n−2)/(n−1) ∫ cscᵐsecⁿ⁻²    (n ≥ 2)
    ///   ∫ cscᵐsecⁿ = −cscᵐ⁻¹secⁿ⁻¹/(m−1) + (m+n−2)/(m−1) ∫ cscᵐ⁻²secⁿ   (m ≥ 2)
    fn csc_sec(&mut self, mut m: i64, mut n: i64) -> Option<()> {
        while m >= 2 || n >= 2 {
            let lower_sec = n >= 2;
            let (sign, over) = if lower_sec { (1, i128::from(n - 1)) } else { (-1, i128::from(m - 1)) };
            // sec⁻¹ is cos: n can be 0 here; m is at least 1 while n is lowered, 2 after
            let sec = if n >= 1 { (Func::Sec, n - 1) } else { (Func::Cos, 1) };
            self.term(Rational::new(sign, over)?, (Func::Csc, m - 1), sec)?;
            self.next(Rational::new(i128::from(m + n - 2), over)?)?;
            if lower_sec {
                n -= 2;
            } else {
                m -= 2;
            }
            if self.scale.is_zero() {
                return Some(());
            }
        }
        // m and n are each 0 or 1 now
        let end = match (m == 1, n == 1) {
            // ∫ sec·csc = ∫ (tan + cot) = ln|tan|
            (true, true) => {
                Expr::call(Func::Ln, Expr::call(Func::Abs, Expr::call(Func::Tan, self.u.clone())))
            }
            (true, false) => call_table(Func::Csc, 1, &self.u)?.0,
            (false, true) => call_table(Func::Sec, 1, &self.u)?.0,
            (false, false) => self.ax.clone(),
        };
        self.end(end)
    }

    /// Adds scale·c·f(u)ⁱ·g(u)ʲ.
    fn term(&mut self, c: Rational, (f, i): (Func, i64), (g, j): (Func, i64)) -> Option<()> {
        let mut product = rational(self.scale.checked_mul(&c)?);
        for (func, k) in [(f, i), (g, j)] {
            if k != 0 {
                product = mul(product, power_of(Expr::call(func, self.u.clone()), k));
            }
        }
        self.terms.push(product);
        Some(())
    }

    /// The integral left is c times the next one.
    fn next(&mut self, c: Rational) -> Option<()> {
        self.scale = self.scale.checked_mul(&c)?;
        Some(())
    }

    /// The last integral left, worked out: scale·end.
    fn end(&mut self, end: Expr) -> Option<()> {
        if !self.scale.is_zero() {
            self.terms.push(mul(rational(self.scale.clone()), end));
        }
        Some(())
    }

    fn total(self) -> Option<Expr> {
        self.terms.into_iter().reduce(add)
    }
}
