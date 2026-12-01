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
//! p, q < 0           not found (sec·csc)
//! ```
//!
//! The reductions are loops, not calls back into the integrator: the answer is a sum of
//! terms, each the last remaining integral's coefficient times a power product.

use crate::cas::integrate::{Factor, add, call_table, div, linear, mul, power_of, rational};
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Expr, Func};

/// The largest power of one trig function the reductions take (sin(x)^24·cos(x)^24 is
/// about two dozen terms); past it, not found.
pub const MAX_TRIG_POWER: i64 = 24;

/// ∫ Π fᵢ(u)^kᵢ dx for trig functions fᵢ of one u = ax + b, with the family it was reduced
/// in (for `Step::Reduction`). `None` when a factor isn't one, a power is past
/// `MAX_TRIG_POWER`, or sec·csc remains (p and q both negative).
pub(super) fn trig_power(factors: &[Factor], x: &str) -> Option<(Expr, &'static str)> {
    let (u, mut p, mut q) = sin_cos_powers(factors)?;
    let (a, _) = linear(&u, x)?;
    let ax = mul(rational(a.clone()), Expr::Var(x.to_string()));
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
        return None;
    };
    Some((div(sum.total()?, rational(a)), family))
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
