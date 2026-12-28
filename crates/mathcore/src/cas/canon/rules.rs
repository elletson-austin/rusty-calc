//! Exact values of calls, whole-number (C4c) rules, radicals and roots of positive powers.

use super::*;
use crate::lang::expr::size;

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
        // tan(0) and the rest: `trig_at_textbook_angle`, which has radicals too, and the
        // way back, `inverse_at_textbook_value`
        Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot => None,
        Func::Asin | Func::Acos | Func::Atan => None,
        // the cube root of a perfect cube, either sign: cbrt(-8) = -2
        Func::Cbrt => match arg.as_number()? {
            Number::Exact(q) if q.signum() < 0 => (-&q).root_exact(3).map(|r| Number::Exact(-&r)),
            Number::Exact(q) => q.root_exact(3).map(Number::Exact),
            Number::Approx(_) => None,
        },
        Func::Sinh | Func::Tanh | Func::Asinh | Func::Atanh | Func::Sqrt | Func::Sign | Func::Erf => {
            is(0).then_some(zero)
        }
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
        // no identity used here (some have values elsewhere: acosh(1) = 0, Γ(1) = 1)
        Func::Acosh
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

/// Σ q·√m, as a sum.
fn surds<const N: usize>(parts: [(i128, i64); N]) -> Option<Canon> {
    let mut sum = number(Number::int(0));
    for (q, m) in parts {
        let part = if m == 1 { number(Number::int(1)) } else { radical(&number(Number::int(m)))? };
        sum = add(sum, scale(part, &Number::Exact(Rational::integer(q)))?)?;
    }
    settle(sum)
}

/// A trig function at k·π/12 for an odd k that isn't a multiple of 3 (0 < k < 24):
/// sin(π/12) = (√6 − √2)/4, tan(π/12) = 2 − √3, sec(π/12) = √6 − √2. `None` for every other
/// function.
fn odd_twelfths(f: Func, k: u64) -> Option<Canon> {
    let (half, sin_sign): (u64, i128) = (k % 12, if k < 12 { 1 } else { -1 });
    let cos_sign: i128 = if (6..18).contains(&k) { -1 } else { 1 };
    // the reference angle a·π/12, a = 1 or 5, and −1 or 1 as it's the smaller or the larger
    let a = half.min(12 - half);
    let larger: i128 = if a == 1 { -1 } else { 1 };
    // (√6 ∓ √2)/4, the sine of π/12 and of 5π/12; a product, as `(sqrt(6) - sqrt(2))/4` reads
    let quarter = |second: i128, sign: i128| {
        let quarter = Number::Exact(Rational::new(sign, 4)?);
        multiply(number(quarter), surds([(1, 6), (second, 2)])?)
    };
    if f == Func::Sin {
        quarter(larger, sin_sign)
    } else if f == Func::Cos {
        quarter(-larger, cos_sign)
    } else if f == Func::Tan {
        surds([(2 * sin_sign * cos_sign, 1), (larger * sin_sign * cos_sign, 3)])
    } else if f == Func::Cot {
        surds([(2 * sin_sign * cos_sign, 1), (-larger * sin_sign * cos_sign, 3)])
    } else if f == Func::Sec {
        surds([(cos_sign, 6), (larger * cos_sign, 2)])
    } else if f == Func::Csc {
        surds([(sin_sign, 6), (-larger * sin_sign, 2)])
    } else {
        None
    }
}

/// A trig function at an exact multiple of π/12, exactly: sin(π/4) = √2/2,
/// tan(π/3) = √3, sec(π) = −1. At multiples of π/6 and π/4 from sin and cos as q·√m, the
/// others as their ratios; the rest are `odd_twelfths`'. `None`
/// where it's undefined (tan(π/2), csc(π), cot(0)), or for any other argument. The one home
/// of these values (`cas/isolate/angles.rs` reads it back).
fn trig_at_textbook_angle(f: Func, arg: &Canon) -> Option<Canon> {
    let twelfths = pi_multiple(arg)?.checked_mul(&Rational::integer(12))?.to_integer()?;
    let k = twelfths.magnitude_rem(24);
    let k = if twelfths.signum() < 0 { (24 - k) % 24 } else { k };
    if !k.is_multiple_of(2) && !k.is_multiple_of(3) {
        return odd_twelfths(f, k);
    }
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

/// asin, acos or atan of a value a textbook angle has, as that multiple of π: asin(1) = π/2,
/// acos(√3/2) = π/6, atan(-√3) = -π/3. The values are `trig_at_textbook_angle`'s, read the
/// other way: the angle in the function's range whose sine, cosine or tangent is `v`.
fn inverse_at_textbook_value(f: Func, v: &Canon) -> Option<Canon> {
    // the angle in twelfths of π, over the function's range
    let (forward, range) = if f == Func::Asin {
        (Func::Sin, -6..=6)
    } else if f == Func::Acos {
        (Func::Cos, 0..=12)
    } else if f == Func::Atan {
        (Func::Tan, -5..=5)
    } else {
        return None;
    };
    // only what a textbook value can be: numbers and square roots of them
    if !is_surd(v, true) {
        return None;
    }
    let spread = v.expanded_on_top().ok()?;
    range.filter_map(|k| Some((k, Rational::new(k, 12)?))).find_map(|(_, r)| {
        let angle = scale(atom(Atom::Const(Constant::Pi)), &Number::Exact(r))?;
        let value = trig_at_textbook_angle(forward, &angle)?;
        (value.expanded_on_top().ok()? == spread).then_some(angle)
    })
}

/// Whether `v` is at most two exact numbers times square roots of numbers, or (`grouped`)
/// times one such sum: the shapes of `trig_at_textbook_angle`'s values.
fn is_surd(v: &Canon, grouped: bool) -> bool {
    v.constant.is_exact()
        && v.terms.len() <= 2
        && v.terms.iter().all(|(product, c)| {
            c.is_exact()
                && product.0.len() == 1
                && product.0.iter().all(|(a, &k)| match a {
                    Atom::Group(g) => grouped && k == 1 && is_surd(g, false),
                    a => k == 1 && radical_base(a).is_some(),
                })
        })
}

// ---- roots of positive powers -----------------------------------------------

/// base^v, v not a whole number, as a power of what base is a power of, where base is a
/// power of a number known positive: (bᵘ)ᵛ = b^(u·v), which holds for b > 0 and real u and v.
/// `sqrt(e^2)` is e, `(e^2)^x` is e^(2x), `sqrt(e^x)` is e^(x/2), `sqrt(2)^x` is 2^(x/2),
/// `sqrt(pi^3)` is pi^(3/2). Every v, not the roots alone: powers of one base merge, so
/// (e²)ˣ·(e²)^(1/2 − x) makes a root however the rest is grouped, and e² must not stay a base
/// of its own beside it. A root also comes off a product that all comes out from under it
/// (`sqrt(4*e^2)` is 2·e). `None` where it doesn't come down: a letter's sign isn't known, so
/// `sqrt(x^2)` stays as it is, with its guards.
pub(super) fn power_of_a_positive_power(base: &Canon, v: &Canon) -> Option<Canon> {
    let root = v.exact_number();
    if root.as_ref().is_some_and(Rational::is_integer)
        || !is_zero(&base.constant)
        || base.terms.len() != 1
        || !is_real(v)
    {
        return None;
    }
    let (product, Number::Exact(c)) = base.terms.iter().next()? else { return None };
    if c.signum() <= 0 {
        return None;
    }
    let times = |k: i64| multiplied_out(scale(v.clone(), &Number::int(k))?);
    // one power alone: its exponent is multiplied by v
    if product.0.len() == 1
        && let Some((a, &k)) = product.0.iter().next()
    {
        if *c == Rational::ONE {
            match a {
                Atom::Const(Constant::Pi | Constant::E) if k != 1 => {
                    return power(atom(a.clone()), times(k)?);
                }
                Atom::Call(Func::Exp, u) if k != 1 && is_real(u) => return power(atom(a.clone()), times(k)?),
                Atom::Group(g) if k != 1 && known_positive(g) => return power((**g).clone(), times(k)?),
                // √u is u^(1/2)
                Atom::Call(Func::Sqrt, u) if known_positive(u) => {
                    let half = Number::Exact(Rational::new(1, 2)?);
                    return power((**u).clone(), multiplied_out(scale(times(k)?, &half)?)?);
                }
                // k is 1: a base known positive has its whole powers in the exponent
                Atom::Pow(b, u) if k == 1 && known_positive(b) && is_real(u) => {
                    return power((**b).clone(), multiplied_out(multiply((**u).clone(), v.clone())?)?);
                }
                Atom::Const(_)
                | Atom::Num(_)
                | Atom::Parity(_)
                | Atom::Var(_)
                | Atom::Call(..)
                | Atom::Call2(..)
                | Atom::Pow(..)
                | Atom::Group(_)
                | Atom::Diff(..)
                | Atom::Integrate { .. }
                | Atom::RootSum { .. }
                | Atom::Analysis(..) => {}
            }
        } else if k == 1
            && let Some((b, u)) = number_power(a)
            && let Some(m) = exponent_of(c, &b)
        {
            // a number base's whole powers are in the number beside it: √(2·∛2) is √(2^(4/3))
            let whole = add(u, number(Number::int(m)))?;
            return power(number(Number::Exact(b)), multiplied_out(multiply(whole, v.clone())?)?);
        }
    }
    // a product or a number times it: only a root, and only where all of it comes out
    let r = root?;
    if let Some(found) = root_of_numeric_roots(c, product, &r) {
        return Some(found);
    }
    let order = u32::try_from(r.denom().to_i64()?).ok()?;
    let c = c.root_exact(order)?.pow(i32::try_from(r.numer().to_i64()?).ok()?)?;
    let mut result = number(Number::Exact(c));
    for (a, &k) in &product.0 {
        let e = Rational::integer(i128::from(k)).checked_mul(&r)?;
        if !e.is_integer() || !atom_is_positive(a) {
            return None;
        }
        result = multiply(result, power(atom(a.clone()), number(Number::Exact(e)))?)?;
    }
    Some(result)
}

/// Exactly 1: a number that only rounds to it isn't.
pub(super) fn is_one(c: &Canon) -> bool {
    matches!(c.as_number(), Some(Number::Exact(q)) if q == Rational::ONE)
}

/// b and u, when `a` is bᵘ for a number b > 0 and a real u (√b is b^(1/2)).
fn number_power(a: &Atom) -> Option<(Rational, Canon)> {
    let (b, u) = match a {
        Atom::Pow(b, u) if is_real(u) => (b, (**u).clone()),
        Atom::Call(Func::Sqrt, b) => (b, number(Number::Exact(Rational::new(1, 2)?))),
        Atom::Num(_)
        | Atom::Const(_)
        | Atom::Parity(_)
        | Atom::Var(_)
        | Atom::Call(..)
        | Atom::Call2(..)
        | Atom::Pow(..)
        | Atom::Group(_)
        | Atom::Diff(..)
        | Atom::Integrate { .. }
        | Atom::RootSum { .. }
        | Atom::Analysis(..) => return None,
    };
    let b = b.exact_number().filter(|b| b.signum() > 0)?;
    Some((b, u))
}

/// The exponent with a number times a sum multiplied out: (x + 1)/3 as x/3 + 1/3. It's what
/// adding another exponent to it would give, so however the powers were grouped.
fn multiplied_out(e: Canon) -> Option<Canon> {
    if is_zero(&e.constant)
        && e.terms.len() == 1
        && let Some((product, c)) = e.terms.iter().next()
        && let Some(sum) = lone_group(product)
        && let Some(out) = distribute(c, sum)
    {
        return settle(out);
    }
    settle(e)
}

/// Whether there's no i or inf anywhere inside: a letter is a real number.
pub(super) fn is_real(c: &Canon) -> bool {
    // a list in place of recursion: a tree can be `MAX_DEPTH` deep
    let mut left = vec![c];
    while let Some(c) = left.pop() {
        for a in c.terms.keys().flat_map(|p| p.0.keys()) {
            if matches!(a, Atom::Const(Constant::I | Constant::Inf)) {
                return false;
            }
            left.extend(a.inside());
        }
    }
    true
}

/// The largest numerator or denominator, in bits, looked at for being a power.
const PERFECT_POWER_BITS: u64 = 128;

/// base^r for a number base that's a power of a smaller one, as that one's power: 8^(1/6)
/// is √2, 4^(1/3) is 2^(2/3). So one number has one base. r isn't whole, and the power
/// didn't work out to a number. `None` when the base is no power.
pub(super) fn power_of_a_perfect_power(base: &Canon, r: &Rational) -> Option<Canon> {
    let (m, j) = smallest_base(base)?;
    let r = r.checked_mul(&Rational::integer(j)).filter(|_| !r.is_integer())?;
    power(number(Number::Exact(m)), number(Number::Exact(r)))
}

/// m and j, when the number `base` is mʲ for a whole j other than 1, m the smallest: 8 is
/// (2, 3), 1/4 is (2, −2). `None` for anything else, and past `PERFECT_POWER_BITS`.
pub(super) fn smallest_base(base: &Canon) -> Option<(Rational, i128)> {
    let Number::Exact(q) = base.as_number()? else { return None };
    if q.signum() <= 0 || q == Rational::ONE {
        return None;
    }
    // below 1, a negative power of the reciprocal
    let (mut m, sign) = if q < Rational::ONE { (q.recip()?, -1) } else { (q, 1) };
    if m.numer().bits() > PERFECT_POWER_BITS || m.denom().bits() > PERFECT_POWER_BITS {
        return None;
    }
    let mut j: i128 = 1;
    // prime orders are enough, each as often as it goes; none past the bits
    for p in (2..=127u32).filter(|p| (2..*p).all(|d| p % d != 0)) {
        while let Some(root) = m.root_exact(p) {
            m = root;
            j = j.checked_mul(i128::from(p))?;
        }
    }
    (j > 1).then_some((m, sign * j))
}

/// 1/r, when `arg` is an exact r with 0 < r < 1: ln r is written −ln(1/r), so a log of a
/// number has one spelling and ln(1/3) + ln(3) is 0. Both are defined: no condition is lost.
fn turned_over(arg: &Canon) -> Option<Rational> {
    let r = arg.exact_number()?;
    (r.signum() > 0 && r < Rational::ONE).then(|| r.recip()).flatten()
}

// ---- trig of inverse trig ---------------------------------------------------

/// The most nodes u may have, as it prints, for a trig function of an inverse one at u to be
/// written out: two of the forms write u twice, so a nest would double at each level.
const MAX_INVERSE_ARGUMENT: usize = 40;

/// sin, cos or tan of asin, acos or atan of u, written out (c1-canon.md, "Trig of inverse
/// trig").
pub(super) struct OfInverse {
    pub(super) value: Canon,
    /// √(1 − u²) after asin and acos, where the value is written with it.
    pub(super) root: Option<Canon>,
    /// What tan's denominator needs not to be 0, beside what the inverse function needs.
    pub(super) below: Option<Canon>,
}

/// f(arg) written out, when f is sin, cos or tan and arg is one inverse of them alone, at a u
/// without i of at most `MAX_INVERSE_ARGUMENT` nodes.
#[inline(never)]
pub(super) fn of_inverse(f: Func, arg: &Canon) -> Option<OfInverse> {
    if !matches!(f, Func::Sin | Func::Cos | Func::Tan) {
        return None;
    }
    let Atom::Call(g @ (Func::Asin | Func::Acos | Func::Atan), u) = lone_atom(arg)? else { return None };
    if !is_real(u) || !at_most_nodes(u, MAX_INVERSE_ARGUMENT) {
        return None;
    }
    let u = (**u).clone();
    let square = power(u.clone(), number(Number::int(2)))?;
    // √(1 − u²) after asin and acos, √(u² + 1) after atan
    let root = |sign: i64| {
        let under = add(number(Number::int(1)), scale(square.clone(), &Number::int(sign))?)?;
        Some(call(Func::Sqrt, Box::new(settle(under)?)))
    };
    let over = |top: Canon, bottom: Canon| multiply(top, power(bottom, number(Number::int(-1)))?);
    let one = number(Number::int(1));
    // `kept`: the root of 1 − u² the value has
    let sine = f == Func::Sin;
    let (value, below, kept) = if (*g == Func::Asin && sine)
        || (*g == Func::Acos && f == Func::Cos)
        || (*g == Func::Atan && f == Func::Tan)
    {
        (u, None, None)
    } else if *g == Func::Atan {
        (over(if sine { u } else { one }, root(1)?)?, None, None)
    } else if f != Func::Tan {
        let under = root(-1)?;
        (under.clone(), None, Some(under))
    } else if *g == Func::Asin {
        let under = root(-1)?;
        (over(u, under.clone())?, Some(under.clone()), Some(under))
    } else {
        let under = root(-1)?;
        (over(under.clone(), u.clone())?, Some(u), Some(under))
    };
    Some(OfInverse { value: settle(value)?, root: kept, below })
}

/// Whether `c` prints with at most `most` nodes. Each atom is at least one, so a big form is
/// refused without printing it.
fn at_most_nodes(c: &Canon, most: usize) -> bool {
    let (mut left, mut seen) = (vec![c], 0);
    while let Some(c) = left.pop() {
        for a in c.terms.keys().flat_map(|p| p.0.keys()) {
            seen += 1;
            if seen > most {
                return false;
            }
            left.extend(a.inside());
        }
    }
    c.to_expr().is_some_and(|e| size(&e) <= most)
}

/// f(arg) as one node: its exact value where it has one (`exact_value`,
/// `trig_at_textbook_angle`, `inverse_at_textbook_value`, `radical`, `power_of_a_positive_power`),
/// trig of inverse trig written out (`of_inverse`), minus the log of the reciprocal for ln of
/// a number below 1, or an atom.
pub(super) fn call(f: Func, arg: Box<Canon>) -> Canon {
    if let Some(value) = trig_at_textbook_angle(f, &arg).or_else(|| inverse_at_textbook_value(f, &arg)) {
        return value;
    }
    if let Some(found) = of_inverse(f, &arg) {
        return found.value;
    }
    if let Some(order) = root_order(f)
        && let Some(value) = power_of_a_positive_power(&arg, &number(Number::Exact(order)))
    {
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

/// 1/2 for sqrt and 1/3 for cbrt.
pub(super) fn root_order(f: Func) -> Option<Rational> {
    let order = if f == Func::Sqrt {
        2
    } else if f == Func::Cbrt {
        3
    } else {
        return None;
    };
    Rational::new(1, order)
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
