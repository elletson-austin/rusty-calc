//! The cubic formula (C4m, docs/design/cas/c4-solving.md): the three roots of an
//! irreducible cubic with rational coefficients. With x = t − a/3 the cubic is
//! t³ + pt + q = 0, and D = q²/4 + p³/27 says which way (D = 0 has a repeated root, so
//! such a cubic factors and never comes here):
//!
//! ```text
//! D > 0  one real root, Cardano:   u = ∛(|q|/2 + √D),  t = ∓(u − p/(3u))   (− when q > 0)
//!        and the pair              −t/2 ± (√3/2)·(u + p/(3u))·i
//! D < 0  three, by cosines:        t = 2√(−p/3)·cos(acos(z)/3 − 2πk/3),  z = (3q/2p)·√(−3/p)
//! ```
//!
//! Each form is one that evaluates accurately, since what is printed is what gets worked
//! out in floating point. One radicand, the sum of two positive numbers, instead of the
//! textbook's two (the small one, −|q|/2 + √D, can lose every digit); where u − p/(3u)
//! would cancel, the same difference as a quotient of sums; and a root that loses digits
//! in adding up (much smaller than its terms, or from a cosine near a double root) as 1/y,
//! y the root of the reversed cubic, when that one loses fewer. The f64 arithmetic here
//! only picks among equal forms and puts roots in order.

use crate::cas::isolate::{acos_of, multiple_of_pi, pi_times};
use crate::cas::poly::Poly;
use crate::cas::solve::Listed;
use crate::cas::solve_roots::Root;
use crate::exact::{Integer, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, Func};
use crate::lang::number::Number;

/// How many times a root's rounding error may be magnified before the reversed cubic's
/// form is looked at (about 1e-14 relative).
const WORST: f64 = 100.0;

/// The three roots of `f`, an irreducible cubic: the real ones smallest first, then
/// (when there is one real root) the two non-real ones, the one below the axis first.
/// `None` when a number overflows.
pub(crate) fn cubic_roots(f: &Poly) -> Option<Vec<Listed>> {
    let c = f.coeffs();
    let cubic = Cubic::of(c)?;
    let mut roots = cubic.roots()?;
    // a root that is a small difference of large terms (or comes from a cosine at an
    // ill-conditioned angle) may do better as 1/y, y a root of the reversed cubic
    let poor = |r: &Listed| !r.imaginary && cubic.magnification(r.key.0) > WORST;
    if roots.iter().any(poor) {
        let reversed: Vec<Rational> = c.iter().rev().cloned().collect();
        let other = Cubic::of(&reversed)?;
        let others = other.roots()?;
        for root in roots.iter_mut().filter(|r| poor(r)) {
            let of = 1.0 / root.key.0;
            let y = others
                .iter()
                .filter(|y| !y.imaginary)
                .min_by(|a, b| (a.key.0 - of).abs().total_cmp(&(b.key.0 - of).abs()))?;
            if other.magnification(y.key.0) < cubic.magnification(root.key.0) {
                root.value = divide(Expr::int(1), y.value.clone());
            }
        }
    }
    Some(roots)
}

/// c₀ + c₁x + c₂x² + c₃x³ as t³ + pt + q with x = t + shift.
struct Cubic {
    /// The monic coefficients x³ + ax² + bx + c, for the order of the roots.
    monic: [f64; 3],
    shift: Rational,
    p: Rational,
    q: Rational,
    /// D = q²/4 + p³/27.
    d: Rational,
}

impl Cubic {
    fn of(c: &[Rational]) -> Option<Cubic> {
        let [c0, c1, c2, c3] = c else { return None };
        let (a, b, c) = (c2.checked_div(c3)?, c1.checked_div(c3)?, c0.checked_div(c3)?);
        let int = Rational::integer;
        let third_a = a.checked_div(&int(3))?;
        // p = b − a²/3, q = 2a³/27 − ab/3 + c
        let p = b.checked_sub(&a.checked_mul(&third_a)?)?;
        let q =
            int(2).checked_mul(&third_a.pow(3)?)?.checked_sub(&third_a.checked_mul(&b)?)?.checked_add(&c)?;
        let d = q.pow(2)?.checked_div(&int(4))?.checked_add(&p.checked_div(&int(3))?.pow(3)?)?;
        Some(Cubic { monic: [a.to_f64(), b.to_f64(), c.to_f64()], shift: -&third_a, p, q, d })
    }

    fn one_real(&self) -> bool {
        self.d.signum() > 0
    }

    /// About how many rounding errors the real root `x` = shift + t, as printed, is off by,
    /// relative to x: the terms that add up to it, and for a cosine the angle's error,
    /// which grows as z nears ±1.
    fn magnification(&self, x: f64) -> f64 {
        let shift = self.shift.to_f64();
        let t = x - shift;
        let mut terms = shift.abs() + t.abs();
        if !self.one_real() {
            let amplitude = 2.0 * (-self.p.to_f64() / 3.0).max(0.0).sqrt();
            // 1 − z² = −27D/(−p³)
            let off = -27.0 * self.d.to_f64() / (-self.p.to_f64().powi(3));
            let sine = (1.0 - (t / amplitude).powi(2)).max(0.0).sqrt();
            terms += amplitude * sine / (3.0 * off.max(f64::MIN_POSITIVE).sqrt());
        }
        terms / x.abs()
    }

    fn roots(&self) -> Option<Vec<Listed>> {
        if self.one_real() { self.cardano() } else { self.cosines() }
    }

    /// The real roots' values, smallest first, only to order what is printed: bisection
    /// between the turning points.
    fn approximately(&self) -> Vec<f64> {
        let [a, b, c] = self.monic;
        let f = |x: f64| ((x + a) * x + b) * x + c;
        let bound = 1.0 + a.abs().max(b.abs()).max(c.abs());
        let between = |mut lo: f64, mut hi: f64| {
            let rising = f(hi) > f(lo);
            for _ in 0..2100 {
                let mid = lo / 2.0 + hi / 2.0;
                if mid <= lo || mid >= hi {
                    break;
                }
                if (f(mid) > 0.0) == rising { hi = mid } else { lo = mid }
            }
            lo / 2.0 + hi / 2.0
        };
        if self.one_real() {
            return vec![between(-bound, bound)];
        }
        let turn = (-self.p.to_f64() / 3.0).max(0.0).sqrt();
        let (left, right) = (self.shift.to_f64() - turn, self.shift.to_f64() + turn);
        vec![between(-bound, left), between(left, right), between(right, bound)]
    }

    /// One real root (D > 0).
    fn cardano(&self) -> Option<Vec<Listed>> {
        let int = Rational::integer;
        let negative = self.q.signum() > 0; // t has the sign opposite to q's
        let half = if negative { self.q.clone() } else { -&self.q }.checked_div(&int(2))?;
        let third_p = self.p.checked_div(&int(3))?;
        let (s, m) = square_root(&self.d)?;
        let radicand = if m == Rational::ONE {
            number(half.checked_add(&s)?)
        } else {
            Root { r: half.clone(), s: s.clone(), m: m.clone(), imaginary: false }.to_expr()?
        };
        let third = number(Rational::new(1, 3)?);
        let u = Expr::bin(BinOp::Pow, radicand, third);
        // p/(3u)
        let w = |u: &Expr| {
            let n = Rational::from(third_p.numer().clone());
            let top = number(if third_p.signum() < 0 { -&n } else { n });
            let denominator = Rational::from(third_p.denom().clone());
            let bottom =
                if denominator == Rational::ONE { u.clone() } else { times(number(denominator), u.clone()) };
            divide(top, bottom)
        };
        let square = |e: Expr| Expr::bin(BinOp::Pow, e, Expr::int(2));
        let p_sign = self.p.signum();
        // |t| = u − p/(3u), as a quotient where that difference cancels: √D ≫ |q|/2, p > 0
        let cancels = p_sign > 0 && int(100).checked_mul(&half.pow(2)?)? < third_p.pow(3)?;
        // t as it reads alone, and x = shift + t written as one sum
        let quotient = cancels.then(|| {
            let top = number(-&self.q); // of t's sign already
            let sum = add(add(square(u.clone()), number(third_p.clone())), square(w(&u)));
            divide(top, sum)
        });
        let first = if negative { Expr::negate(u.clone()) } else { u.clone() };
        // q < 0: u − p/(3u); q > 0: −u + p/(3u)
        let second = if (p_sign > 0) != negative { BinOp::Sub } else { BinOp::Add };
        let with_w = |e: Expr| if p_sign == 0 { e } else { Expr::bin(second, e, w(&u)) };
        let t = quotient.clone().unwrap_or_else(|| with_w(first.clone()));
        let shifted = |e: Expr| if self.shift.is_zero() { e } else { add(number(self.shift.clone()), e) };
        let x = match quotient {
            Some(quotient) => shifted(quotient),
            None if self.shift.is_zero() => t.clone(),
            None if negative => with_w(Expr::bin(BinOp::Sub, number(self.shift.clone()), u.clone())),
            None => with_w(shifted(first)),
        };
        let real = self.approximately().first().copied()?;
        let mut roots = vec![Listed { key: (real, 0.0), imaginary: false, value: x, conditions: None }];
        // the pair: −t/2 ± (√3/2)·(u + p/(3u))·i
        let at = real - self.shift.to_f64();
        let re = self.shift.to_f64() - at / 2.0;
        let im = 3f64.sqrt() / 2.0 * (at * at + 4.0 * self.p.to_f64() / 3.0).max(0.0).sqrt();
        let root_three = Expr::call(Func::Sqrt, Expr::int(3));
        let i = Expr::Const(Constant::I);
        for below in [true, false] {
            let value = if p_sign == 0 {
                // r·(−1 ± √3·i)/2, as a cube undone is written (C4d)
                let minus = below != negative;
                let op = if minus { BinOp::Sub } else { BinOp::Add };
                let factor = Expr::bin(op, Expr::int(-1), times(root_three.clone(), i.clone()));
                shifted(divide(times(t.clone(), factor), Expr::int(2)))
            } else {
                // u + p/(3u) > 0 (|u| is the larger cube root), a quotient where it cancels
                let size = if p_sign > 0 {
                    add(u.clone(), w(&u))
                } else if int(100).checked_mul(&self.d)? < half.pow(2)? {
                    let minus_p = number(-&third_p);
                    let top = times(Expr::int(2), Expr::call(Func::Sqrt, number(self.d.clone())));
                    divide(top, add(add(square(u.clone()), minus_p), square(w(&u))))
                } else {
                    Expr::bin(BinOp::Sub, u.clone(), w(&u))
                };
                let imaginary = divide(times(times(root_three.clone(), size), i.clone()), Expr::int(2));
                let half_t = divide(t.clone(), Expr::int(2));
                let real_part = if self.shift.is_zero() {
                    divide(Expr::negate(t.clone()), Expr::int(2))
                } else {
                    Expr::bin(BinOp::Sub, number(self.shift.clone()), half_t)
                };
                Expr::bin(if below { BinOp::Sub } else { BinOp::Add }, real_part, imaginary)
            };
            let key = (re, if below { -im } else { im });
            roots.push(Listed { key, imaginary: true, value, conditions: None });
        }
        Some(roots)
    }

    /// Three real roots (D < 0, so p < 0).
    fn cosines(&self) -> Option<Vec<Listed>> {
        let int = Rational::integer;
        let third_p = self.p.checked_div(&int(3))?;
        // 2√(−p/3)
        let (s, m) = square_root(&-&third_p)?;
        let amplitude =
            Root { r: Rational::ZERO, s: s.checked_mul(&int(2))?, m: m.clone(), imaginary: false };
        let amplitude = if m == Rational::ONE { number(amplitude.s.clone()) } else { amplitude.to_expr()? };
        // z = (3q/2p)·√(−3/p): z² = −27q²/(4p³) < 1, z of the sign opposite to q's
        let z2 = self.q.pow(2)?.checked_div(&int(-4).checked_mul(&third_p.pow(3)?)?)?;
        let negative = self.q.signum() > 0;
        let (s, m) = square_root(&z2)?;
        let size = if Rational::ONE.checked_sub(&z2)? < Rational::new(1, 1_000_000_000_000)? {
            // that close to ±1 the reduced radical could round past it, and acos of it is
            // NaN; a quotient of two numbers below one another can't
            Expr::call(Func::Sqrt, number(z2.clone()))
        } else if m == Rational::ONE {
            number(s.clone())
        } else {
            Root { r: Rational::ZERO, s: s.clone(), m, imaginary: false }.to_expr()?
        };
        let z = match (&size, negative) {
            (_, false) => size.clone(),
            (Expr::Num(n), true) => Expr::Num(-n.clone()),
            (_, true) => Expr::negate(size.clone()),
        };
        let angle = acos_of(z);
        let exact = multiple_of_pi(&angle);
        let keys = self.approximately();
        let mut roots = Vec::new();
        // k = 2, 1, 0 is smallest first
        for (k, key) in [2, 1, 0].into_iter().zip(keys) {
            let argument = match &exact {
                // cos(π(r − 2k)/3), the angle brought into [0, π]
                Some(r) => {
                    let turned = r.checked_sub(&int(2 * k))?.checked_div(&int(3))?;
                    let turned = if turned.signum() < 0 { -&turned } else { turned };
                    let turned = if turned > Rational::ONE { int(2).checked_sub(&turned)? } else { turned };
                    pi_times(turned)
                }
                None => {
                    let third = divide(angle.clone(), Expr::int(3));
                    if k == 0 {
                        third
                    } else {
                        let turn = divide(times(number(int(2 * k)), Expr::Const(Constant::Pi)), Expr::int(3));
                        Expr::bin(BinOp::Sub, third, turn)
                    }
                }
            };
            let cosine = Expr::call(Func::Cos, argument);
            let t = if amplitude == Expr::int(1) { cosine } else { times(amplitude.clone(), cosine) };
            let value = if self.shift.is_zero() { t } else { add(number(self.shift.clone()), t) };
            roots.push(Listed { key: (key, 0.0), imaginary: false, value, conditions: None });
        }
        Some(roots)
    }
}

/// (s, m) with √q = s·√m, m a whole number (1 when √q is a fraction), for q > 0.
fn square_root(q: &Rational) -> Option<(Rational, Rational)> {
    // √(n/d) = √(n·d)/d
    let (k, m): (Integer, Integer) = q.numer().checked_mul(q.denom())?.square_part()?;
    let s = Rational::from(k).checked_div(&Rational::from(q.denom().clone()))?;
    Some((s, Rational::from(m)))
}

fn number(q: Rational) -> Expr {
    Expr::Num(Number::Exact(q))
}

fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}

fn times(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}

fn divide(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}
