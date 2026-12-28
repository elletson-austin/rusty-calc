//! What F does as t nears a finite end: read term by term as c·xᵖ·|ln x|ᵏ·(ln |ln x|)ˡ with
//! x = |t − s| (docs/design/cas/c3-integration.md, "Improper at an end").

use std::cmp::Ordering;

use super::*;

pub(super) fn by_terms(f: &Expr, end: &End) -> Limit {
    let Some(found) = lead(f, end, 0) else { return Limit::Unknown };
    match found.rank().cmp(&Lead::flat()) {
        Ordering::Less => Limit::Value(Expr::int(0)),
        Ordering::Equal => Limit::Value(found.c),
        Ordering::Greater => match sign(&found.c) {
            Some(Ordering::Less | Ordering::Greater) => Limit::Infinite,
            Some(Ordering::Equal) | None => Limit::Unknown,
        },
    }
}

/// e/(xᵖ·|ln x|ᵏ·(ln |ln x|)ˡ) → c as x = |t − s| → 0. A c of 0 says only that e is
/// smaller than that.
pub(super) struct Lead {
    pub(super) p: Rational,
    pub(super) k: Rational,
    pub(super) l: Rational,
    pub(super) c: Expr,
}

impl Lead {
    pub(super) fn constant(c: Expr) -> Lead {
        Lead { p: Rational::ZERO, k: Rational::ZERO, l: Rational::ZERO, c }
    }

    /// How fast it grows: the greater is stronger.
    pub(super) fn rank(&self) -> (Rational, Rational, Rational) {
        (-&self.p, self.k.clone(), self.l.clone())
    }

    /// The rank of a constant.
    pub(super) fn flat() -> (Rational, Rational, Rational) {
        (Rational::ZERO, Rational::ZERO, Rational::ZERO)
    }

    pub(super) fn vanishes(&self) -> bool {
        self.rank() < Lead::flat()
    }

    pub(super) fn times(self, other: Lead) -> Option<Lead> {
        let c = if is_zero(&self.c) || is_zero(&other.c) {
            Expr::int(0)
        } else {
            tidy(Expr::bin(BinOp::Mul, self.c, other.c))
        };
        Some(Lead {
            p: self.p.checked_add(&other.p)?,
            k: self.k.checked_add(&other.k)?,
            l: self.l.checked_add(&other.l)?,
            c,
        })
    }

    /// The r-th power. A negative or fractional one needs c's sign.
    pub(super) fn power(self, r: &Rational) -> Option<Lead> {
        let zero = is_zero(&self.c);
        let c = if r.is_integer() && r.signum() > 0 {
            tidy(Expr::bin(BinOp::Pow, self.c, Expr::Num(Number::Exact(r.clone()))))
        } else if zero && r.signum() > 0 {
            Expr::int(0)
        } else {
            let wanted = sign(&self.c)?;
            if wanted == Ordering::Equal || (!r.is_integer() && wanted == Ordering::Less) {
                return None;
            }
            tidy(Expr::bin(BinOp::Pow, self.c, Expr::Num(Number::Exact(r.clone()))))
        };
        Some(Lead { p: self.p.checked_mul(r)?, k: self.k.checked_mul(r)?, l: self.l.checked_mul(r)?, c })
    }

    /// The sum: the stronger term, or both where they grow alike.
    pub(super) fn plus(self, other: Lead) -> Lead {
        match self.rank().cmp(&other.rank()) {
            Ordering::Greater => self,
            Ordering::Less => other,
            Ordering::Equal => Lead { c: tidy(Expr::bin(BinOp::Add, self.c, other.c)), ..self },
        }
    }

    pub(super) fn negated(self) -> Lead {
        Lead { c: tidy(Expr::negate(self.c)), ..self }
    }
}

pub(super) fn tidy(e: Expr) -> Expr {
    simplify(&e).to_expr()
}

pub(super) fn is_zero(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.is_int(0))
}

/// The sign of a number, when it is decided.
pub(super) fn sign(c: &Expr) -> Option<Ordering> {
    if !free_vars(c).is_empty() {
        return None;
    }
    Canon::of(c).and_then(|canon| canon.exact_sign()).or_else(|| enclose::sign(c))
}

/// Whether `e` has a jump that enclosing it wouldn't show.
pub(super) fn jumps(e: &Expr) -> bool {
    matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign, _)) || children(e).into_iter().any(jumps)
}

/// What `e` does at the end. This only dispatches: its frames are on a recursion.
pub(super) fn lead(e: &Expr, end: &End, depth: usize) -> Option<Lead> {
    if depth > MAX_LEAD_DEPTH {
        return None;
    }
    if !free_vars(e).contains(end.t) {
        return Some(Lead::constant(e.clone()));
    }
    if let Some(found) = smooth(e, end) {
        return Some(found);
    }
    let next = depth + 1;
    match e {
        Expr::Neg(a) => Some(lead(a, end, next)?.negated()),
        Expr::Bin(op, a, b) => of_binary(*op, a, b, end, next),
        Expr::Call(f, u) => of_call(*f, u, end, next),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// `e` with a value and derivatives at the end: its value there, or the first derivative
/// that isn't 0 (Taylor's theorem).
#[inline(never)]
pub(super) fn smooth(e: &Expr, end: &End) -> Option<Lead> {
    let range = end.range(NEAR)?;
    if jumps(e) {
        return None;
    }
    end.has_value(e, &range)?;
    let value = end.value(e)?;
    if !is_zero(&value) {
        return Some(Lead::constant(value));
    }
    let mut slope = e.clone();
    let mut factorial = 1_i64;
    for n in 1..=MAX_ORDER {
        slope = derivative(&slope, end.t)?;
        factorial = factorial.checked_mul(i64::from(n))?;
        end.has_value(&slope, &range)?;
        let at_end = end.value(&slope)?;
        if is_zero(&at_end) {
            continue;
        }
        sign(&at_end)?;
        let turned = if end.side < 0 && n % 2 == 1 { -factorial } else { factorial };
        let c = tidy(Expr::bin(BinOp::Div, at_end, Expr::int(turned)));
        return Some(Lead { p: Rational::integer(i128::from(n)), ..Lead::constant(c) });
    }
    None
}

#[inline(never)]
fn of_binary(op: BinOp, a: &Expr, b: &Expr, end: &End, depth: usize) -> Option<Lead> {
    match op {
        BinOp::Add => Some(lead(a, end, depth)?.plus(lead(b, end, depth)?)),
        BinOp::Sub => Some(lead(a, end, depth)?.plus(lead(b, end, depth)?.negated())),
        BinOp::Mul => lead(a, end, depth)?.times(lead(b, end, depth)?),
        BinOp::Div => lead(a, end, depth)?.times(lead(b, end, depth)?.power(&-&Rational::ONE)?),
        BinOp::Pow => {
            if let Expr::Num(Number::Exact(r)) = b {
                return lead(a, end, depth)?.power(r);
            }
            // a constant base (e^u) or a constant limit of both
            let (base, exponent) = (lead(a, end, depth)?, lead(b, end, depth)?);
            let to = if exponent.vanishes() {
                Expr::int(0)
            } else if exponent.rank() == Lead::flat() {
                exponent.c
            } else {
                return None;
            };
            if base.rank() != Lead::flat() || sign(&base.c) != Some(Ordering::Greater) {
                return None;
            }
            Some(Lead::constant(tidy(Expr::bin(BinOp::Pow, base.c, to))))
        }
    }
}

#[inline(never)]
fn of_call(f: Func, u: &Expr, end: &End, depth: usize) -> Option<Lead> {
    let call = |g: Func| Expr::call(g, u.clone());
    let ratio = |top: Expr, bottom: Expr| lead(&Expr::bin(BinOp::Div, top, bottom), end, depth);
    match f {
        Func::Tan => ratio(call(Func::Sin), call(Func::Cos)),
        Func::Cot => ratio(call(Func::Cos), call(Func::Sin)),
        Func::Sec => ratio(Expr::int(1), call(Func::Cos)),
        Func::Csc => ratio(Expr::int(1), call(Func::Sin)),
        Func::Sqrt => lead(u, end, depth)?.power(&Rational::new(1, 2)?),
        Func::Cbrt => {
            let inner = lead(u, end, depth)?;
            let third = Rational::new(1, 3)?;
            let c = if is_zero(&inner.c) { Expr::int(0) } else { tidy(Expr::call(Func::Cbrt, inner.c)) };
            Some(Lead {
                p: inner.p.checked_mul(&third)?,
                k: inner.k.checked_mul(&third)?,
                l: inner.l.checked_mul(&third)?,
                c,
            })
        }
        Func::Abs => {
            let inner = lead(u, end, depth)?;
            Some(Lead { c: tidy(Expr::call(Func::Abs, inner.c)), ..inner })
        }
        Func::Ln | Func::Log => of_log(u, lead(u, end, depth)?, end, depth),
        // ±π/2 where u grows without bound
        Func::Atan => {
            let inner = lead(u, end, depth)?;
            if inner.rank() <= Lead::flat() {
                return if inner.vanishes() { Some(inner) } else { continuous(f, inner) };
            }
            let half_pi = Expr::bin(BinOp::Div, Expr::Const(Constant::Pi), Expr::int(2));
            match sign(&inner.c)? {
                Ordering::Greater => Some(Lead::constant(half_pi)),
                Ordering::Less => Some(Lead::constant(tidy(Expr::negate(half_pi)))),
                Ordering::Equal => None,
            }
        }
        // near 0 these are u itself
        Func::Sin | Func::Sinh | Func::Tanh | Func::Asin | Func::Asinh => {
            let inner = lead(u, end, depth)?;
            if inner.vanishes() {
                return Some(inner);
            }
            continuous(f, inner)
        }
        Func::Cos | Func::Cosh | Func::Exp | Func::Acos => continuous(f, lead(u, end, depth)?),
        Func::Acot
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => None,
    }
}

/// f(u) for u with a finite limit, f continuous there.
fn continuous(f: Func, inner: Lead) -> Option<Lead> {
    let to = if inner.vanishes() {
        Expr::int(0)
    } else if inner.rank() == Lead::flat() {
        inner.c
    } else {
        return None;
    };
    let value = tidy(Expr::call(f, to));
    let written = inverse_values(&value);
    Some(Lead::constant(if written == value { value } else { tidy(written) }))
}

/// ln u: −p·|ln x| where u is like xᵖ, k·ln |ln x| where it is like |ln x|ᵏ, and u − 1
/// where u → 1.
#[inline(never)]
fn of_log(u: &Expr, inner: Lead, end: &End, depth: usize) -> Option<Lead> {
    let number = |r: Rational| Expr::Num(Number::Exact(r));
    let grows = !inner.p.is_zero() || !inner.k.is_zero();
    if grows || !inner.l.is_zero() {
        if !grows || sign(&inner.c) != Some(Ordering::Greater) {
            return None;
        }
        return Some(if inner.p.is_zero() {
            Lead { l: Rational::ONE, ..Lead::constant(number(inner.k)) }
        } else {
            Lead { k: Rational::ONE, ..Lead::constant(number(-&inner.p)) }
        });
    }
    if is_zero(&tidy(Expr::bin(BinOp::Sub, inner.c.clone(), Expr::int(1)))) {
        let less_one = lead(&Expr::bin(BinOp::Sub, u.clone(), Expr::int(1)), end, depth)?;
        // 0 here would say nothing of which way ln u goes to 0, which is all that's asked
        return Some(less_one);
    }
    (sign(&inner.c) == Some(Ordering::Greater)).then(|| Lead::constant(tidy(Expr::call(Func::Ln, inner.c))))
}
