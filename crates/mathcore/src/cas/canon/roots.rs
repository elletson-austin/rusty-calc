//! One root per index (c1-canon.md): the numeric powers with number exponents of a product,
//! by prime, and the primes whose exponents have one denominator under one root, so that
//! however the product was grouped it's one form: √2·√3 is √6, ∛3·√3·∛12 is 3·2^(2/3)·3^(1/6).

use std::collections::BTreeMap;

use super::*;
use crate::exact::SQUARE_PART_LIMIT;

/// b and e, when `a` is bᵉ for an exact number b > 0 and an exact number e.
fn numeric_root(a: &Atom) -> Option<(Rational, Rational)> {
    let (b, e) = match a {
        Atom::Call(Func::Sqrt, b) => (b.exact_number()?, Rational::new(1, 2)?),
        Atom::Pow(b, e) => (b.exact_number()?, e.exact_number()?),
        Atom::Num(_)
        | Atom::Const(_)
        | Atom::Parity(_)
        | Atom::Var(_)
        | Atom::Call(..)
        | Atom::Call2(..)
        | Atom::Group(_)
        | Atom::Diff(..)
        | Atom::Integrate { .. }
        | Atom::RootSum { .. }
        | Atom::Analysis(..) => return None,
    };
    (b.signum() > 0).then_some((b, e))
}

/// (c·∏ roots of numbers)^r, c > 0, as the roots' own powers, which one root per index then
/// writes in the one form: `(24^(1/3))^(1/3)`, whose inside is 2·3^(1/3), is `24^(1/9)`.
/// `None` when a factor isn't a root of a number, and when they're all square roots: 3√2 is
/// a base of its own, whose roots merge with its powers with letters, (3√2)^x·(3√2)^(1/3).
pub(super) fn root_of_numeric_roots(c: &Rational, product: &Product, r: &Rational) -> Option<Canon> {
    if product.0.keys().all(|a| matches!(a, Atom::Call(..))) {
        return None;
    }
    let mut result = power(number(Number::Exact(c.clone())), number(Number::Exact(r.clone())))?;
    for (a, &k) in &product.0 {
        let (b, e) = numeric_root(a)?;
        let e = e.checked_mul(&Rational::integer(i128::from(k)))?.checked_mul(r)?;
        result = multiply(result, power(number(Number::Exact(b)), number(Number::Exact(e)))?)?;
    }
    Some(result)
}

/// b, when `a` is bᵘ for an exact number b and a u that isn't a number.
fn letter_power_base(a: &Atom) -> Option<Rational> {
    let Atom::Pow(b, u) = a else { return None };
    u.exact_number().is_none().then(|| b.exact_number())?
}

/// Whether `factors` may not be in this form: two numeric roots, or one beside a power of a
/// number with letters in its exponent. (`expand`'s fast multiply asks.)
pub(super) fn may_group(factors: &SortedMap<Atom, i64>) -> bool {
    let roots = factors.keys().filter(|a| numeric_root(a).is_some()).count();
    roots >= 2 || (roots == 1 && factors.keys().any(|a| letter_power_base(a).is_some()))
}

/// Writes the numeric roots among `factors` in the one form, their whole parts in `c`. Left
/// as they are when a number in it can't be worked out.
pub(super) fn group_roots(c: &mut Number, factors: &mut SortedMap<Atom, i64>) -> Option<()> {
    // a second time for what a power with letters takes in (6^x takes √6, made of √2·√3)
    for _ in 0..2 {
        let Some((coefficient, roots, taken)) = grouped(c, factors) else { return Some(()) };
        for a in taken {
            factors.remove(&a);
        }
        *c = coefficient;
        let letters = factors.keys().any(|a| letter_power_base(a).is_some());
        for (atom, k) in roots {
            add_power(factors, atom, k)?;
        }
        if !letters {
            break;
        }
        merge_positive_power_bases(c, factors)?;
    }
    Some(())
}

type Grouped = (Number, Vec<(Atom, i64)>, Vec<Atom>);

/// The coefficient and the roots to write in place of the numeric roots among `factors`,
/// and those. `None` when there's nothing to change.
fn grouped(c: &Number, factors: &SortedMap<Atom, i64>) -> Option<Grouped> {
    let roots: Vec<(Atom, Rational, Rational, i64)> =
        factors.iter().filter_map(|(a, &k)| numeric_root(a).map(|(b, e)| (a.clone(), b, e, k))).collect();
    let letters: Vec<Rational> = factors.keys().filter_map(letter_power_base).collect();
    // √m alone, as `radical` made it, is in the form: nothing to factor
    let alone = letters.is_empty() && matches!(&roots[..], [(Atom::Call(..), .., 1)]);
    if roots.is_empty() || alone {
        return None;
    }
    // each prime's exponent
    let mut exponents: BTreeMap<Integer, Rational> = BTreeMap::new();
    for (_, b, e, k) in &roots {
        let e = e.checked_mul(&Rational::integer(i128::from(*k)))?;
        for (n, sign) in [(b.numer(), 1), (b.denom(), -1)] {
            for (p, times) in primes(n)? {
                let more = e.checked_mul(&Rational::integer(sign * i128::from(times)))?;
                let total = exponents.entry(p).or_insert(Rational::ZERO);
                *total = total.checked_add(&more)?;
            }
        }
    }
    let mut coefficient = c.clone();
    let mut found = Vec::new();
    // the primes under each root, by the root's index
    let mut under: BTreeMap<Integer, Integer> = BTreeMap::new();
    for (p, e) in exponents {
        let whole = e.floor()?;
        if !whole.is_zero() {
            let out = Rational::from(p.clone()).pow(i32::try_from(whole.to_i64()?).ok()?)?;
            coefficient = Number::fold(BinOp::Mul, &coefficient, &Number::Exact(out))?;
        }
        let left = e.checked_sub(&Rational::from(whole))?;
        if left.is_zero() {
            continue;
        }
        // a power of this prime with letters in its exponent takes it in
        if letters.contains(&Rational::from(p.clone())) {
            let base = number(Number::Exact(Rational::from(p)));
            found.push((Atom::Pow(Box::new(base), Box::new(number(Number::Exact(left)))), 1));
            continue;
        }
        let power = p.checked_pow(u32::try_from(left.numer().to_i64()?).ok()?)?;
        let n = under.entry(left.denom().clone()).or_insert(Integer::ONE);
        *n = n.checked_mul(&power)?;
    }
    for (index, n) in under {
        let n = number(Number::Exact(Rational::from(n)));
        if index == Integer::from(2i64) {
            let (k, root) = into_factor(radical(&n)?);
            coefficient = Number::fold(BinOp::Mul, &coefficient, &k)?;
            found.extend(root.0);
            continue;
        }
        // 4^(1/3) is 2^(2/3): a number has one base (`power_of_a_perfect_power`)
        let e = Rational::of(Integer::ONE, index)?;
        let (base, e) = match smallest_base(&n) {
            Some((m, j)) => (number(Number::Exact(m)), e.checked_mul(&Rational::integer(j))?),
            None => (n, e),
        };
        found.push((Atom::Pow(Box::new(base), Box::new(number(Number::Exact(e)))), 1));
    }
    let taken: Vec<Atom> = roots.iter().map(|(a, ..)| a.clone()).collect();
    let same = coefficient == *c
        && found.len() == roots.len()
        && found.iter().all(|(a, k)| factors.get(a) == Some(k));
    (!same).then_some((coefficient, found, taken))
}

/// n > 0 as primes and how often each goes, by trial division up to `SQUARE_PART_LIMIT`
/// (`Integer::trial_limit`). What that leaves of a number with larger primes stays one
/// factor, as `Integer::square_part` leaves it (or what it's a power of).
fn primes(n: &Integer) -> Option<Vec<(Integer, u32)>> {
    let limit = n.trial_limit(SQUARE_PART_LIMIT);
    let mut left = n.clone();
    let mut found = Vec::new();
    let mut d = 2u64;
    let mut whole = false;
    while d <= limit && left != Integer::ONE {
        // past √left, what's left is a prime
        if left.to_i128().is_some_and(|v| u128::from(d) * u128::from(d) > v.unsigned_abs()) {
            whole = true;
            break;
        }
        let mut times = 0;
        while left.magnitude_rem(d) == 0 {
            left = left.checked_div_rem(&Integer::from(i128::from(d)))?.0;
            times += 1;
        }
        if times > 0 {
            found.push((Integer::from(i128::from(d)), times));
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if left != Integer::ONE {
        let power =
            if whole { None } else { smallest_base(&number(Number::Exact(Rational::from(left.clone())))) };
        match power {
            Some((m, j)) => found.push((m.numer().clone(), u32::try_from(j).ok()?)),
            None => found.push((left, 1)),
        }
    }
    Some(found)
}
