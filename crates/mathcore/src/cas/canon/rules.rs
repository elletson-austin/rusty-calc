//! Exact values of calls, whole-number (C4c) rules and radicals.

use super::*;

// ---- building ---------------------------------------------------------------

/// f(arg) as an exact number, where it's one by an identity: f(0) for the functions that
/// are 0 or 1 there (what F(b) − F(a) leaves when a bound is 0: sin(0), cos(0), e⁰), and
/// |q| for an exact number q, ln(1) = 0, ln(e) = 1 (log is the natural log here too: d/dx eˣ once printed ln(e)·eˣ),
/// (The six trig functions are `trig_at_textbook_angle`'s.) Every one is defined there, so no
/// condition is lost. `None` for everything else.
pub(super) fn exact_value(f: Func, arg: &Canon) -> Option<Number> {
    let is = |n: i64| arg.as_number().is_some_and(|value| value.is_exact() && value.is_int(n));
    let zero = Number::int(0);
    let one = Number::int(1);
    match f {
        Func::Ln | Func::Log if is(1) => Some(zero),
        Func::Ln | Func::Log => (*arg == atom(Atom::Const(Constant::E))).then_some(one),
        // tan(0) and the rest: `trig_at_textbook_angle`, which has radicals too
        Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot => None,
        Func::Asin
        | Func::Atan
        | Func::Sinh
        | Func::Tanh
        | Func::Asinh
        | Func::Atanh
        | Func::Sqrt
        | Func::Cbrt
        | Func::Sign
        | Func::Erf => is(0).then_some(zero),
        // a whole number is its own floor and ceiling (a closed form's bounds, sums.rs)
        Func::Floor | Func::Ceil => match arg.as_number() {
            Some(Number::Exact(q)) if q.is_integer() => Some(Number::Exact(q.clone())),
            Some(Number::Exact(_) | Number::Approx(_)) | None => None,
        },
        // |q| for an exact number (what ∫₁² 1/x leaves: ln|2| − ln|1|)
        Func::Abs => match arg.as_number() {
            Some(Number::Exact(q)) if q.signum() < 0 => Some(Number::Exact(-q)),
            Some(number @ Number::Exact(_)) => Some(number.clone()),
            Some(Number::Approx(_)) | None => None,
        },
        Func::Cosh | Func::Exp | Func::Sech | Func::Erfc | Func::Factorial => is(0).then_some(one),
        // no identity used here (some have values elsewhere: acos(1) = 0, Γ(1) = 1)
        Func::Acos
        | Func::Acosh
        | Func::Asec
        | Func::Acsc
        | Func::Acot
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma => None,
    }
}

/// r when `arg` is exactly r·π (0 included).
fn pi_multiple(arg: &Canon) -> Option<Rational> {
    if let Some(number) = arg.as_number() {
        return match number {
            Number::Exact(r) if r.is_zero() => Some(Rational::ZERO),
            Number::Exact(_) | Number::Approx(_) => None,
        };
    }
    let [(product, Number::Exact(r))] = arg.terms.iter().collect::<Vec<_>>()[..] else { return None };
    let pi = Product(SortedMap::one(Atom::Const(Constant::Pi), 1));
    (is_zero(&arg.constant) && *product == pi).then(|| r.clone())
}

/// sin(k·π/12) as q·√m, for a multiple of π/6 or π/4 (k a multiple of 2 or of 3, 0 to 23).
fn sine_twelfths(k: u64) -> Option<(Rational, i64)> {
    let sign: i64 = if k < 12 { 1 } else { -1 };
    let k = k % 12;
    let (halves, m) = match k.min(12 - k) {
        0 => (0, 1),
        2 => (1, 1),
        3 => (1, 2),
        4 => (1, 3),
        6 => (2, 1),
        _ => return None,
    };
    Some((Rational::new(i128::from(sign * halves), 2)?, m))
}

/// A trig function at an exact multiple of π/6 or π/4, exactly: sin(π/4) = √2/2,
/// tan(π/3) = √3, sec(π) = −1. From sin and cos as q·√m, the others as their ratios. `None`
/// where it's undefined (tan(π/2), csc(π), cot(0)), or for any other argument. The one home
/// of these values (`cas/isolate/angles.rs` reads it back).
fn trig_at_textbook_angle(f: Func, arg: &Canon) -> Option<Canon> {
    let twelfths = pi_multiple(arg)?.checked_mul(&Rational::integer(12))?.to_integer()?;
    let k = twelfths.magnitude_rem(24);
    let k = if twelfths.signum() < 0 { (24 - k) % 24 } else { k };
    let (sin, cos) = (sine_twelfths(k)?, sine_twelfths((k + 6) % 24)?);
    let one = (Rational::ONE, 1);
    let (top, bottom) = match f {
        Func::Sin => (sin, one),
        Func::Cos => (cos, one),
        Func::Tan => (sin, cos),
        Func::Cot => (cos, sin),
        Func::Sec => (one, cos),
        Func::Csc => (one, sin),
        Func::Asin
        | Func::Acos
        | Func::Atan
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Acot
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Exp
        | Func::Log
        | Func::Ln
        | Func::Sqrt
        | Func::Cbrt
        | Func::Abs
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => return None,
    };
    if bottom.0.is_zero() {
        return None;
    }
    // (a√m)/(b√n) = a/(b·n) · √(m·n)
    let q = top.0.checked_div(&bottom.0.checked_mul(&Rational::integer(i128::from(bottom.1)))?)?;
    if q.is_zero() {
        return Some(number(Number::int(0)));
    }
    let under = number(Number::int(top.1 * bottom.1));
    scale(radical(&under)?, &Number::Exact(q))
}

/// 1/r, when `arg` is an exact r with 0 < r < 1: ln r is written −ln(1/r), so a log of a
/// number has one spelling and ln(1/3) + ln(3) is 0. Both are defined: no condition is lost.
fn turned_over(arg: &Canon) -> Option<Rational> {
    let r = arg.exact_number()?;
    (r.signum() > 0 && r < Rational::ONE).then(|| r.recip()).flatten()
}

/// f(arg) as one node: its exact value where it has one (`exact_value`,
/// `trig_at_textbook_angle`, `radical`), minus
/// the log of the reciprocal for ln of a number below 1, or an atom.
pub(super) fn call(f: Func, arg: Box<Canon>) -> Canon {
    if let Some(value) = trig_at_textbook_angle(f, &arg) {
        return value;
    }
    match exact_value(f, &arg) {
        Some(value) => number(value),
        None if matches!(f, Func::Ln | Func::Log)
            && let Some(r) = turned_over(&arg) =>
        {
            let log = atom(Atom::Call(f, Box::new(number(Number::Exact(r)))));
            multiply(number(Number::int(-1)), log).expect("negating never overflows")
        }
        None if f == Func::Sqrt => match radical(&arg) {
            Some(root) => root,
            None => atom(Atom::Call(f, arg)),
        },
        None => atom(Atom::Call(f, arg)),
    }
}

// ---- whole numbers (C4c) ----------------------------------------------------
//
// A `{n in Z}` guard says n is a whole number; below it Canon uses that for the sign
// (−1)ⁿ (`parity`) and the trig functions at r + π·m (`shifted`). Nothing else changes: a
// tree with no such guard builds exactly as before.

/// The variables the `{n in Z}` guards at the top of `expr` name: known all the way down,
/// since guards are lifted to the top when parsed. (One set for the whole walk: a set per
/// level, for guards deeper down, put the deepest `hessdet` in tests/stress.rs past half
/// the stack.)
pub(super) fn integers_named(expr: &Expr) -> Integers {
    let Expr::Guarded(_, conditions) = expr else { return Integers::new() };
    conditions
        .iter()
        .filter_map(|c| if let Condition::Integer(Expr::Var(name)) = c { Some(name.clone()) } else { None })
        .collect()
}

/// A whole number written with whole variables: c + Σ kᵥ·v, every k and c whole and some
/// k ≠ 0. Only its parity matters here: whether c is odd, and the variables whose k is.
pub(super) struct Whole {
    pub(super) odd: bool,
    pub(super) odd_vars: Vec<Var>,
}

/// `m` as a `Whole`, when it is one: an exact whole number plus exact whole multiples of
/// variables in `integers` (each to the power 1), at least one of them.
pub(super) fn whole(m: &Canon, integers: &Integers) -> Option<Whole> {
    let odd = |n: &Number| n.exact_integer().map(|k| !k.is_even());
    let mut whole = Whole { odd: odd(&m.constant)?, odd_vars: Vec::new() };
    for (product, k) in &m.terms {
        let [(Atom::Var(v), 1)] = product.0.iter().map(|(a, &p)| (a, p)).collect::<Vec<_>>()[..] else {
            return None;
        };
        if !integers.contains(v) {
            return None;
        }
        if odd(k)? {
            whole.odd_vars.push(v.clone());
        }
    }
    (!m.terms.is_empty()).then_some(whole)
}

impl Whole {
    /// (−1) to this: ±1 times (−1)ᵛ for each odd variable, (−1)^(2n + 1) = −1.
    pub(super) fn sign(&self) -> Option<Canon> {
        let factors = self.odd_vars.iter().map(|v| (Atom::Parity(v.clone()), 1)).collect();
        from_term(Number::int(if self.odd { -1 } else { 1 }), factors)
    }
}

/// base^exponent when base is −1 and the exponent a whole number in whole variables
/// (`Whole`): (−1)^(2n) is 1, (−1)^(n + 1) is −(−1)ⁿ. `None` for anything else.
#[inline(never)]
pub(super) fn parity(base: &Canon, exponent: &Canon, integers: &Integers) -> Option<Canon> {
    if integers.is_empty() || !base.as_number().is_some_and(|b| b.is_exact() && b.is_int(-1)) {
        return None;
    }
    whole(exponent, integers)?.sign()
}

/// f(r + π·m) as a sign times f(r) (see `shifted`).
pub(super) struct Shift {
    pub(super) sign: Canon,
    pub(super) value: Canon,
}

/// A trig function at r + π·m, m a `Whole` (the terms of the argument that are a whole
/// multiple of π times a whole variable, and π's own whole multiple): sin, cos, sec and
/// csc are (−1)ᵐ times their value at r, tan and cot their value at r. So sin(π·n) is 0,
/// cos(π·n) is (−1)ⁿ, sin(x + 2π·n) is sin(x). csc and cot at π·m alone aren't changed:
/// they're undefined there, as written. `None` for anything else.
#[inline(never)]
pub(super) fn shifted(f: Func, arg: &Canon, integers: &Integers) -> Option<Shift> {
    use Func::{Cos, Cot, Csc, Sec, Sin, Tan};
    if integers.is_empty() || !matches!(f, Sin | Cos | Tan | Sec | Csc | Cot) {
        return None;
    }
    // π·(n + 1) is a product: its sums multiplied out, it's π·n + π
    shifted_as_written(f, arg, integers)
        .or_else(|| shifted_as_written(f, &arg.expanded_on_top().ok().filter(|e| e != arg)?, integers))
}

/// `shifted`, reading the argument's terms as they are.
pub(super) fn shifted_as_written(f: Func, arg: &Canon, integers: &Integers) -> Option<Shift> {
    use Func::{Cot, Csc, Tan};
    let pi = Atom::Const(Constant::Pi);
    let (mut m, mut r) = (number(Number::int(0)), number(arg.constant.clone()));
    for (product, k) in &arg.terms {
        let whole_multiple = k.exact_integer().is_some() && product.0.get(&pi) == Some(&1);
        let mut rest = product.0.clone();
        rest.remove(&pi);
        let in_m = whole_multiple
            && match rest.iter().collect::<Vec<_>>()[..] {
                [] => true,
                [(Atom::Var(v), 1)] => integers.contains(v),
                _ => false,
            };
        if in_m {
            add_term(&mut m, Product(rest), k.clone())?;
        } else {
            add_term(&mut r, product.clone(), k.clone())?;
        }
    }
    let m = whole(&m, integers)?;
    let r = settle(r)?;
    if r.as_number().is_some_and(|n| is_zero(&n)) && matches!(f, Csc | Cot) {
        return None;
    }
    let sign = if matches!(f, Tan | Cot) { number(Number::int(1)) } else { m.sign()? };
    Some(Shift { sign, value: call(f, Box::new(r)) })
}

/// √q for an exact q > 0, in the one form a square root of a fraction has here (C4): a
/// fraction times √m, m whole with its square part taken out (`Integer::square_part`) and
/// the denominator cleared, as SymPy writes them: √8 = 2√2, √4 = 2, √(1/2) = √2/2.
/// `None` for anything else (√x, √π and √(−1) stay atoms; √0 is `exact_value`'s).
pub(super) fn radical(arg: &Canon) -> Option<Canon> {
    let Number::Exact(q) = arg.as_number()? else { return None };
    if q.signum() <= 0 {
        return None;
    }
    // √(a/b) = √(a·b)/b
    let (k, m) = q.numer().checked_mul(q.denom())?.square_part()?;
    let coefficient = Rational::of(k, q.denom().clone())?;
    if m == Integer::ONE {
        return Some(number(Number::Exact(coefficient)));
    }
    let root = Atom::Call(Func::Sqrt, Box::new(number(Number::Exact(Rational::from(m)))));
    from_term(Number::Exact(coefficient), SortedMap::one(root, 1))
}

/// The sign of a + b·√m (a ≠ 0 and b exact, m from `radical`), exactly: what a root from
/// the quadratic formula needs to be checked against a condition (C4). With a and b of one
/// sign, that sign; otherwise the larger of a² and b²·m decides (they're never equal: √m is
/// irrational). `None` for any other shape, or on overflow.
pub(super) fn quadratic_irrational_sign(a: &Number, product: &Product, b: &Number) -> Option<Ordering> {
    let (Number::Exact(a), Number::Exact(b)) = (a, b) else { return None };
    let [(root, 1)] = product.0.iter().map(|(atom, &k)| (atom, k)).collect::<Vec<_>>()[..] else {
        return None;
    };
    let m = radical_base(root)?;
    let (sa, sb) = (a.signum(), b.signum());
    if sa == 0 || sa == sb {
        return Some(sb.cmp(&0));
    }
    let a_squared = a.checked_mul(a)?;
    let b_squared_m = b.checked_mul(b)?.checked_mul(&m)?;
    Some(if a_squared > b_squared_m { sa.cmp(&0) } else { sb.cmp(&0) })
}

/// The whole number m ≥ 2 when `a` is √m (made by `radical`, so m has no square part).
pub(super) fn radical_base(a: &Atom) -> Option<Rational> {
    let Atom::Call(Func::Sqrt, arg) = a else { return None };
    match arg.as_number()? {
        Number::Exact(m) if m.is_integer() && m.signum() > 0 && m != Rational::ONE => Some(m),
        Number::Exact(_) | Number::Approx(_) => None,
    }
}
