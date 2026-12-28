//! Arithmetic on canonical forms: sums, products, powers, Gaussian terms.

use super::*;

/// The atom `c` is, when it's one atom alone (coefficient 1, power 1).
pub(super) fn lone_atom(c: &Canon) -> Option<&Atom> {
    let (product, coefficient) = c.terms.iter().next()?;
    let mut atoms = product.0.iter();
    match (c.terms.len(), is_zero(&c.constant), coefficient.is_int(1), atoms.next(), atoms.next()) {
        (1, true, true, Some((a, 1)), None) => Some(a),
        _ => None,
    }
}

/// The exponent as a whole number, if it is one (and fits an i64).
pub(super) fn whole_power(exponent: &Canon) -> Option<i64> {
    exponent.as_number().and_then(|n| n.exact_integer()).and_then(|n| n.to_i64())
}

pub(super) fn is_zero(n: &Number) -> bool {
    n.is_int(0)
}

/// Whether `c` is known to be a positive real (`Canon::exact_sign` is `Some(Greater)`).
/// What `merge_positive_power_bases` needs to know a base is safe to combine: one home,
/// shared with `Canon::exact_sign`'s own `√3 ≠ 0`.
pub(super) fn known_positive(c: &Canon) -> bool {
    c.exact_sign() == Some(Ordering::Greater)
}

/// Whether the atom `a`, alone, is a known-positive real: π, e; `√u` and `bᵘ` for a known
/// positive `u` or `b`; `eᵘ` for any number `u`. What `Canon::exact_sign` uses for `√3 ≠ 0`
/// (a term of positive atoms has the sign of its coefficient), and what
/// `merge_positive_power_bases` uses to know combining a base's powers is safe.
pub(super) fn atom_is_positive(a: &Atom) -> bool {
    match a {
        Atom::Const(Constant::Pi | Constant::E) => true,
        Atom::Const(Constant::I | Constant::Inf) => false, // no sign: not a real number
        Atom::Call(Func::Sqrt, u) => known_positive(u),
        Atom::Call(Func::Exp, u) => u.exact_sign().is_some(),
        Atom::Pow(base, exponent) => known_positive(base) && exponent.exact_sign().is_some(),
        Atom::Num(_)
        | Atom::Parity(_)
        | Atom::Var(_)
        | Atom::Call(..)
        | Atom::Call2(..)
        | Atom::Group(_)
        | Atom::Diff(..)
        | Atom::Integrate { .. }
        | Atom::RootSum { .. }
        | Atom::Analysis(..) => false,
    }
}

/// The powers of one base `b`, known positive, in one form however they were grouped: `bᵘ·bᵛ`
/// is `b^(u + v)` (√b is b^(1/2): `square_root_of`) and `(bᵘ)ᵏ` is `b^(u·k)`, always safe, since `b > 0` means `b^anything` is
/// defined (and positive) for every real exponent, unlike a variable base (C1c:
/// `x^(1/3)·x^(2/3)` is NaN for `x < 0`, `x` isn't). A base that's an atom (π, e) takes its
/// own whole powers into the exponent too: `e·eˣ` is `e^(x + 1)`. Any other base gives the
/// whole part of its exponent back: `2^(4/3)` is `2·2^(1/3)`, since a coefficient 2 doesn't
/// say it came from a power. Without both, `π^(1/3)·π^(1/3)·π^(2/3)` was `π^(4/3)` or
/// `π·π^(1/3)` by how it was grouped (c1-canon.md, "Powers of one base").
///
/// Ends: what a base gives back is made of what's inside it, so each turn leaves work only
/// for bases inside the one it settled.
pub(super) fn merge_positive_power_bases(c: &mut Number, factors: &mut SortedMap<Atom, i64>) -> Option<()> {
    while let Some(base) = unmerged_base(factors) {
        let of_base = |a: &&Atom| matches!(a, Atom::Pow(b, _) if **b == base);
        let powers: Vec<Atom> = factors.keys().filter(of_base).cloned().collect();
        let mut exponent = number(Number::int(0));
        for power in powers {
            let k = factors.remove(&power).expect("just found as a key");
            let Atom::Pow(_, e) = power else { unreachable!("filtered to Pow atoms above") };
            exponent = add(exponent, scale(*e, &Number::int(k))?)?;
        }
        if let Some(own) = own_atom(&base)
            && let Some(k) = factors.remove(own)
        {
            exponent = add(exponent, number(Number::int(k)))?;
        }
        // √b = q·(its atom), so the atom's k-th power is b^(k/2) over q^k
        if let Some((q, root)) = taken_root(&base, &exponent, factors)
            && let Some(k) = factors.remove(&root)
        {
            let halves = Number::Exact(Rational::new(i128::from(k), 2)?);
            exponent = add(exponent, number(halves))?;
            let over = q.pow(i32::try_from(k.checked_neg()?).ok()?)?;
            *c = Number::fold(BinOp::Mul, c, &Number::Exact(over))?;
        }
        // a lone group among them is multiplied out, as reading the sum back would
        let mut exponent = settle(exponent)?;
        // 4^(x + 1/3) is 2^(2/3)·4^x: the number beside it is a power of 2 (`smallest_base`),
        // which 4^x can't take back
        if constant_comes_out(&base, &exponent) {
            let constant = exponent.constant.clone();
            exponent = add(exponent, number(-constant.clone()))?;
            multiply_in(c, factors, power(base.clone(), number(constant))?)?;
        }
        // 1/√u that isn't written √u/u stays one reciprocal root, however it came about
        let kept = half_power(&exponent) == Some(-1) && base.as_number().is_none() && !rationalizes(&base);
        if whole_power(&exponent).is_none() && !kept {
            let whole = whole_part(&base, &exponent);
            let rest = add(exponent, number(Number::int(-whole.unwrap_or(0))))?;
            // through `power`: √b for a half, and a number where one works out
            // (b^approx(-1e300), from 1/b^approx(1e300), is approx(0))
            multiply_in(c, factors, power(base.clone(), rest)?)?;
            let Some(whole) = whole else { continue };
            exponent = number(Number::int(whole));
        }
        multiply_in(c, factors, power(base, exponent)?)?;
    }
    Some(())
}

/// Whether the number in the exponent of a number base comes out as a power of its own: for
/// a base that's a power of a smaller number, when there's more to the exponent. 4^(1/3) is
/// 2^(2/3), so 4^(x + 1/3) is 2^(2/3)·4^x however it was grouped.
fn constant_comes_out(base: &Canon, exponent: &Canon) -> bool {
    !exponent.terms.is_empty()
        // a whole one stays a power of the same base where it's too big to work out, and
        // would be merged back for ever: `whole_part` is the one that takes those
        && matches!(&exponent.constant, Number::Exact(q) if !q.is_integer())
        && smallest_base(base).is_some()
}

/// Multiplies `by` into the term c·factors.
fn multiply_in(c: &mut Number, factors: &mut SortedMap<Atom, i64>, by: Canon) -> Option<()> {
    let (mc, product) = into_factor(by);
    *c = Number::fold(BinOp::Mul, c, &mc)?;
    for (atom, k) in product.0 {
        add_power(factors, atom, k)?;
    }
    Some(())
}

/// A known-positive base whose powers in `factors` aren't in the one form
/// `merge_positive_power_bases` gives them. `expand`'s own fast multiply (`plus_product`,
/// expansion.rs) builds a product's factors directly and asks this to know when it needs
/// `from_term`, where they're merged: without it `expand` wasn't idempotent (found by
/// `expand_is_idempotent`).
pub(super) fn unmerged_base(factors: &SortedMap<Atom, i64>) -> Option<Canon> {
    let mut last = None;
    let rooted = factors.keys().any(|a| matches!(a, Atom::Call(Func::Sqrt, _)));
    for (atom, &k) in factors {
        let (base, to_settle) = match atom {
            Atom::Pow(base, exponent) => {
                // in atom order one base's powers are side by side
                let again = last.replace(base) == Some(base);
                let to_settle = k != 1
                    || again
                    || own_atom(base).is_some_and(|own| factors.contains_key(own))
                    || whole_part(base, exponent).is_some()
                    || constant_comes_out(base, exponent)
                    || rooted && taken_root(base, exponent, factors).is_some();
                (base, to_settle)
            }
            // π·√π is π^(3/2) and √π·√π is π; √m for a number m is `from_term`'s. 1/√(2π)
            // is √(2π)/(2π), as 1/√2 is √2/2: a whole part taken out of a product's exponent
            // can't be put back, so it always comes out (1/√π stays: π is an atom). An odd
            // power of the root of anything built up further stays (`rationalizes`)
            Atom::Call(Func::Sqrt, u) if u.as_number().is_none() => {
                let to_settle = match own_atom(u) {
                    Some(own) => k.unsigned_abs() != 1 || factors.contains_key(own),
                    None => k != 1 && (k % 2 == 0 || rationalizes(u)),
                };
                (u, to_settle)
            }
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
            | Atom::Analysis(..) => continue,
        };
        if to_settle && known_positive(base) {
            return Some((**base).clone());
        }
    }
    None
}

/// ±1 when the exponent is exactly ±1/2: a square root or its reciprocal, which is written
/// as `sqrt` however it came (`u^(1/2)`, `u^0.5`, `π^(1/4)·π^(1/4)`), so the two meet.
/// Every other power stays a power: `u^(1/3)` has no value below 0, where `cbrt(u)` has one,
/// and `u^(3/2)` reads better than `sqrt(u)^3`.
pub(super) fn half_power(exponent: &Canon) -> Option<i64> {
    let q = exponent.exact_number()?;
    (*q.denom() == Integer::from(2i64) && q.numer().abs() == Integer::ONE).then(|| i64::from(q.signum()))
}

/// The atom that is √base and the number q with that atom = √base/q: `sqrt(u)` and 1 for a
/// base that isn't a number, `sqrt(3)` and 2 for 12 (`radical`: √12 = 2√3). `None` where the
/// root is a number (√4) or the base has none (a negative one).
pub(super) fn square_root_of(base: &Canon) -> Option<(Rational, Atom)> {
    if base.as_number().is_none() {
        return Some((Rational::ONE, Atom::Call(Func::Sqrt, Box::new(base.clone()))));
    }
    let root = radical(base)?;
    let (product, Number::Exact(q)) = root.terms.iter().next()? else { return None };
    let (atom, _) = product.0.iter().next()?;
    Some((q.clone(), atom.clone()))
}

/// √base among `factors`, when base^exponent takes it in. A number that isn't squarefree
/// (12, whose root is 2·√3) takes it only for a number exponent: enough for
/// `12^(1/4)·12^(1/4)·12^(1/4)` to be `12^(3/4)` however it's grouped, while `sqrt(2)*8^x`
/// stays as written.
fn taken_root(base: &Canon, exponent: &Canon, factors: &SortedMap<Atom, i64>) -> Option<(Rational, Atom)> {
    square_root_of(base)
        .filter(|(q, root)| factors.contains_key(root) && (*q == Rational::ONE || exponent.terms.is_empty()))
}

/// Whether 1/√u is written √u/u, as 1/√2 is √2/2: for a u that is one term of numbers,
/// constants and roots or powers of those (2π, √π, π^(1/3), 3√2). Not for anything built up
/// further: it writes u twice, which a nest of them would double at every level.
fn rationalizes(u: &Canon) -> bool {
    let simple = |c: &Canon| c.as_number().is_some() || matches!(lone_atom(c), Some(Atom::Const(_)));
    let shallow = |a: &Atom| match a {
        Atom::Const(_) => true,
        Atom::Call(Func::Sqrt, u) => simple(u),
        Atom::Pow(base, exponent) => simple(base) && simple(exponent),
        Atom::Num(_)
        | Atom::Parity(_)
        | Atom::Var(_)
        | Atom::Call(..)
        | Atom::Call2(..)
        | Atom::Group(_)
        | Atom::Diff(..)
        | Atom::Integrate { .. }
        | Atom::RootSum { .. }
        | Atom::Analysis(..) => false,
    };
    let mut terms = u.terms.keys();
    is_zero(&u.constant)
        && matches!((terms.next(), terms.next()), (Some(product), None) if product.0.keys().all(shallow))
}

/// The atom a base is, when its own whole powers go in the exponent. Not another power's:
/// `π^(1/3)` is a power of π wherever it isn't a base, and so is `sqrt(π)` (an atom belongs
/// to one base, or how a product is grouped would decide which takes it).
fn own_atom(base: &Canon) -> Option<&Atom> {
    lone_atom(base).filter(|a| !matches!(a, Atom::Pow(..) | Atom::Call(Func::Sqrt, _)))
}

/// The whole number to take out of an exponent of a base that isn't an atom, leaving its
/// constant in [0, 1). `None` where there's nothing to take, where the constant isn't
/// exact, and past an i64, where the power couldn't be worked out anyway.
fn whole_part(base: &Canon, exponent: &Canon) -> Option<i64> {
    let Number::Exact(q) = &exponent.constant else { return None };
    if own_atom(base).is_some()
        || exponent.terms.is_empty() && q.is_integer() && whole_power(exponent).is_none()
    {
        return None;
    }
    q.floor()?.to_i64().filter(|&whole| whole != 0)
}

// These take what they combine instead of borrowing it: a canonical form holds everything
// inside it, so one copy per operation made a nest of calls cost the square of its depth
// (c1-canon.md, "Nests, as built").

pub(super) fn number(n: Number) -> Canon {
    Canon { terms: SortedMap::new(), constant: n }
}

pub(super) fn atom(a: Atom) -> Canon {
    let product = Product(SortedMap::one(a, 1));
    Canon { terms: SortedMap::one(product, Number::int(1)), constant: Number::int(0) }
}

/// a + b.
pub(super) fn add(mut a: Canon, b: Canon) -> Option<Canon> {
    a.constant = Number::fold(BinOp::Add, &a.constant, &b.constant)?;
    for (product, c) in b.terms {
        a.terms.add(product, c, |x, y| Number::fold(BinOp::Add, x, y), is_zero)?;
    }
    Some(a)
}

/// k·s, distributed over the terms. An exact 0 times anything is exactly 0.
pub(super) fn scale(mut s: Canon, k: &Number) -> Option<Canon> {
    if is_zero(k) {
        return Some(number(Number::int(0)));
    }
    if !is_zero(&s.constant) {
        s.constant = Number::fold(BinOp::Mul, k, &s.constant)?;
    }
    for c in s.terms.values_mut() {
        *c = Number::fold(BinOp::Mul, k, c)?;
    }
    Some(s)
}

/// a·b: coefficients multiply, powers of the same atom add.
pub(super) fn multiply(a: Canon, b: Canon) -> Option<Canon> {
    let ((ca, pa), (cb, pb)) = (into_factor(a), into_factor(b));
    if is_zero(&ca) || is_zero(&cb) {
        return Some(number(Number::int(0)));
    }
    let mut factors = pa.0;
    for (atom, k) in pb.0 {
        add_power(&mut factors, atom, k)?;
    }
    from_term(Number::fold(BinOp::Mul, &ca, &cb)?, factors)
}

/// a^b. Whole-number powers combine with the powers inside a product; any other power is
/// an atom, unless both are numbers and it works out (approx(2)^approx(0.5)).
pub(super) fn power(base: Canon, exponent: Canon) -> Option<Canon> {
    if let (Some(a), Some(b)) = (base.as_number(), exponent.as_number())
        && let Some(value) = Number::fold(BinOp::Pow, &a, &b)
    {
        return Some(number(value));
    }
    let Some(k) = whole_power(&exponent) else {
        if let Some(sign) = half_power(&exponent) {
            return power(call(Func::Sqrt, Box::new(base)), number(Number::int(sign)));
        }
        // 1ᵘ is 1 for every real u (what u itself needs stays a guard); left as a power, the
        // integrator read an exponential with ln 1 = 0 under it
        if is_one(&base) && is_real(&exponent) {
            return Some(base);
        }
        if let Some(value) = power_of_a_positive_power(&base, &exponent)
            .or_else(|| power_of_a_perfect_power(&base, &exponent.exact_number()?))
        {
            return Some(value);
        }
        return from_term(Number::int(1), SortedMap::one(Atom::Pow(Box::new(base), Box::new(exponent)), 1));
    };
    if k == 0 {
        return Some(number(Number::int(1)));
    }
    let (c, product) = into_factor(base);
    let mut factors = SortedMap::new();
    for (atom, power) in product.0 {
        factors.insert(atom, power.checked_mul(k)?);
    }
    let coefficient = match Number::fold(BinOp::Pow, &c, &Number::int(k)) {
        Some(value) => value,
        None => {
            add_power(&mut factors, Atom::Num(c), k)?; // 2^1000, 0^-1: kept as written
            Number::int(1)
        }
    };
    from_term(coefficient, factors)
}

/// Multiplies in atom^k: adds to its power, removing it if that makes 0.
pub(super) fn add_power(factors: &mut SortedMap<Atom, i64>, atom: Atom, k: i64) -> Option<()> {
    factors.add(atom, k, |a, b| a.checked_add(*b), |sum| *sum == 0)
}

/// A sum seen as a factor: a coefficient times a product. A sum of two or more parts is a
/// group atom with its leading coefficient taken out (2x + 2 is 2·(x + 1)).
pub(super) fn into_factor(mut s: Canon) -> (Number, Product) {
    if s.terms.is_empty() {
        return (s.constant, Product(SortedMap::new()));
    }
    if is_zero(&s.constant) {
        match s.terms.only() {
            Ok((product, c)) => return (c, product),
            Err(terms) => s.terms = terms,
        }
    }
    let lead = s.terms.values().next().expect("a group has a term").clone();
    let normalized = match &lead {
        Number::Exact(q) if *q == Rational::ONE => None,
        Number::Exact(q) => divide(&s, q).map(|group| (lead.clone(), group)),
        // dividing by an approximate number isn't exact, but negating is: the first
        // coefficient that isn't 0 is made positive, so a group and its negative meet
        Number::Approx(_) => {
            let mut coefficients = s.terms.values().chain([&s.constant]).map(|n| n.to_f64());
            let negative = coefficients.find(|&x| x != 0.0).is_some_and(|x| x < 0.0);
            negative.then(|| {
                let negated = scale(s.clone(), &Number::int(-1));
                (Number::int(-1), negated.expect("negating never overflows"))
            })
        }
    };
    // an exact lead of 1, a positive approximate one, or dividing overflowed: as it is
    let (c, group) = normalized.unwrap_or_else(|| (Number::int(1), s));
    // dividing can leave a part to multiply out (−2·(pi + approx(0)) − 2, over −2, has
    // 1·(pi + approx(0)) in it): then it's a different sum, seen as a factor afresh
    if !to_settle(&group).is_empty()
        && let Some(settled) = settle(group.clone())
        && settled != group
        && let (k, product) = into_factor(settled)
        && let Some(coefficient) = Number::fold(BinOp::Mul, &c, &k)
    {
        return (coefficient, product);
    }
    (c, Product(SortedMap::one(Atom::Group(Box::new(group)), 1)))
}

/// `s` with every term that is a lone group multiplied out, when its coefficient multiplies
/// in exactly (see `distribute`) and the group is part of a bigger sum or has no number to
/// take out (see `stays_a_product`). `from_term` does that as it builds a term, but adding
/// (3·G − 2·G is 1·G, G + 1) and dividing can make one later; left in, it would print as
/// a plain sum and read back as a different canonical form.
pub(super) fn settle(mut s: Canon) -> Option<Canon> {
    let ready = to_settle(&s);
    if ready.is_empty() {
        return Some(s);
    }
    for (product, distributed) in ready {
        s.terms.remove(&product);
        s = add(s, distributed)?;
    }
    // what was multiplied out can meet a term and make another (bounded: each round
    // takes a level of groups away)
    settle(s)
}

/// The terms `settle` multiplies out, each with what it becomes.
fn to_settle(s: &Canon) -> Vec<(Product, Canon)> {
    let alone = s.terms.len() == 1 && is_zero(&s.constant);
    s.terms
        .iter()
        .filter_map(|(product, c)| {
            let g = lone_group(product)?;
            if alone && stays_a_product(c, g) {
                return None;
            }
            distribute(c, g).map(|d| (product.clone(), d))
        })
        .collect()
}

/// The group a product is, when it's one group to the power 1.
pub(super) fn lone_group(product: &Product) -> Option<&Canon> {
    let mut atoms = product.0.iter();
    match (atoms.next(), atoms.next()) {
        (Some((Atom::Group(g), 1)), None) => Some(g),
        _ => None,
    }
}

/// s/q, keeping exact numbers exact (`None` if one overflows).
pub(super) fn divide(s: &Canon, q: &Rational) -> Option<Canon> {
    let divide = |n: &Number| match n {
        Number::Exact(r) => r.checked_div(q).map(Number::Exact),
        Number::Approx(_) => Number::fold(BinOp::Div, n, &Number::Exact(q.clone())),
    };
    let constant = if is_zero(&s.constant) { s.constant.clone() } else { divide(&s.constant)? };
    let mut terms = SortedMap::new();
    for (product, c) in &s.terms {
        terms.insert(product.clone(), divide(c)?);
    }
    Some(Canon { terms, constant })
}

/// A coefficient times a product, as a sum: a number power that now works out joins the
/// coefficient (2^1000·2^-999 is 2), and a lone group is distributed when it has no number
/// to take out (`(2x + 1)·1` is 2x + 1, but 2·(x + 1) stays: see `stays_a_product`) and
/// that can be undone exactly (see `distribute`).
pub(super) fn from_term(mut c: Number, mut factors: SortedMap<Atom, i64>) -> Option<Canon> {
    merge_positive_power_bases(&mut c, &mut factors)?;
    group_roots(&mut c, &mut factors)?;
    // (√m)^k = m^⌊k/2⌋ · √m^(k mod 2): √2·√2 is 2, 1/√2 is √2/2 (C4)
    let radicals: Vec<(Atom, Rational, i64)> = factors
        .iter()
        .filter(|&(_, &k)| k != 1)
        .filter_map(|(a, &k)| radical_base(a).map(|m| (a.clone(), m, k)))
        .collect();
    for (root, m, k) in radicals {
        let whole = i32::try_from(k.div_euclid(2)).ok();
        if let Some(value) =
            whole.and_then(|q| m.pow(q)).and_then(|v| Number::fold(BinOp::Mul, &c, &Number::Exact(v)))
        {
            c = value;
            if k.rem_euclid(2) == 0 {
                factors.remove(&root);
            } else {
                factors.insert(root, 1);
            }
        }
    }
    // iᵏ = (−1)^⌊k/2⌋ · i^(k mod 2): i² is −1, 1/i is −i (C4b)
    let i = Atom::Const(Constant::I);
    if let Some(&k) = factors.get(&i)
        && k != 1
    {
        if k.div_euclid(2).rem_euclid(2) == 1 {
            c = -c;
        }
        if k.rem_euclid(2) == 0 {
            factors.remove(&i);
        } else {
            factors.insert(i, 1);
        }
    }
    // ((−1)ⁿ)ᵏ is (−1)ⁿ for odd k, 1 for even (C4c)
    let even: Vec<(Atom, i64)> = factors
        .iter()
        .filter(|&(a, &k)| matches!(a, Atom::Parity(_)) && k != 1)
        .map(|(a, &k)| (a.clone(), k))
        .collect();
    for (parity, k) in even {
        if k.rem_euclid(2) == 0 {
            factors.remove(&parity);
        } else {
            factors.insert(parity, 1);
        }
    }
    if let Some(number) = gaussian_term(&mut c, &mut factors) {
        return Some(number);
    }
    let numbers: Vec<(Number, i64)> = factors
        .iter()
        .filter_map(|(atom, &k)| {
            let Atom::Num(n) = atom else { return None };
            Some((n.clone(), k))
        })
        .collect();
    for (n, k) in numbers {
        let worked_out =
            Number::fold(BinOp::Pow, &n, &Number::int(k)).and_then(|v| Number::fold(BinOp::Mul, &c, &v));
        if let Some(value) = worked_out {
            c = value;
            factors.remove(&Atom::Num(n));
        } else if n.to_f64() == 0.0 && k < -1 {
            // 0 to any negative power is the same hole: 1/0^2 would read back as 1/0
            factors.insert(Atom::Num(n), -1);
        }
    }
    if is_zero(&c) {
        return Some(number(Number::int(0)));
    }
    if factors.is_empty() {
        return Some(number(c));
    }
    if factors.len() == 1
        && let Some((Atom::Group(sum), 1)) = factors.iter().next()
        && !stays_a_product(&c, sum)
        && let Some(distributed) = distribute(&c, sum)
    {
        return Some(distributed);
    }
    Some(Canon { terms: SortedMap::one(Product(factors), c), constant: Number::int(0) })
}

/// An exact complex number a + b·i as a pair of rationals (C4b; values.md decision 4: the
/// exact complex numbers are Canon's a + b·i, `Number` is unchanged).
pub(super) type Gaussian = (Rational, Rational);

/// The groups of a term that are exact complex numbers a + b·i, multiplied into its
/// coefficient and its i (C4b): c·iᵉ·∏(a + b·i)ᵏ worked out exactly, so (1 + i)² is 2i and
/// 1/(1 + i) is 1/2 − i/2. A term that is that number alone is returned as the number;
/// with other factors (x·(1 + i)) what's left of it goes back into `c` and `factors`: a
/// real or imaginary number, or b times one group i + a/b (lead 1, like any group). `None`,
/// with nothing changed, when c is approximate, no group is such a number, or a number
/// overflows (past `MAX_BITS`, which also bounds the powers).
pub(super) fn gaussian_term(c: &mut Number, factors: &mut SortedMap<Atom, i64>) -> Option<Canon> {
    let Number::Exact(q) = &*c else { return None };
    let groups: Vec<(Atom, Gaussian, i64)> = factors
        .iter()
        .filter_map(|(a, &k)| {
            let Atom::Group(g) = a else { return None };
            gaussian(g).map(|z| (a.clone(), z, k))
        })
        .collect();
    if groups.is_empty() {
        return None;
    }
    let i = Atom::Const(Constant::I);
    let mut w =
        if factors.contains_key(&i) { (Rational::ZERO, q.clone()) } else { (q.clone(), Rational::ZERO) };
    for (_, z, k) in &groups {
        w = gaussian_mul(&w, &gaussian_pow(z, *k)?)?;
    }
    let (re, im) = w;
    let others = factors.len() - groups.len() - usize::from(factors.contains_key(&i));
    if others == 0 {
        return Some(gaussian_canon(re, im));
    }
    let lead_one = if re.is_zero() || im.is_zero() { None } else { Some(re.checked_div(&im)?) };
    for (a, ..) in groups {
        factors.remove(&a);
    }
    factors.remove(&i);
    match lead_one {
        None if im.is_zero() => *c = Number::Exact(re),
        None => {
            *c = Number::Exact(im);
            factors.insert(i, 1);
        }
        Some(ratio) => {
            *c = Number::Exact(im);
            factors.insert(Atom::Group(Box::new(gaussian_canon(ratio, Rational::ONE))), 1);
        }
    }
    None
}

/// The exact complex number a group is: a + b·i with a and b exact (b ≠ 0, since i is in it).
pub(super) fn gaussian(group: &Canon) -> Option<Gaussian> {
    let Number::Exact(a) = &group.constant else { return None };
    let [(product, Number::Exact(b))] = group.terms.iter().collect::<Vec<_>>()[..] else { return None };
    let i = Product(SortedMap::one(Atom::Const(Constant::I), 1));
    (*product == i).then(|| (a.clone(), b.clone()))
}

/// a + b·i as a canonical form.
pub(super) fn gaussian_canon(a: Rational, b: Rational) -> Canon {
    let mut terms = SortedMap::new();
    if !b.is_zero() {
        terms.insert(Product(SortedMap::one(Atom::Const(Constant::I), 1)), Number::Exact(b));
    }
    Canon { terms, constant: Number::Exact(a) }
}

/// (a + bi)(c + di) = (ac − bd) + (ad + bc)i.
pub(super) fn gaussian_mul((a, b): &Gaussian, (c, d): &Gaussian) -> Option<Gaussian> {
    let re = a.checked_mul(c)?.checked_sub(&b.checked_mul(d)?)?;
    let im = a.checked_mul(d)?.checked_add(&b.checked_mul(c)?)?;
    Some((re, im))
}

/// zᵏ by repeated squaring (at most 64 squarings; the numbers' size stops it sooner), for
/// z ≠ 0; a negative k is a power of 1/z = (a − bi)/(a² + b²).
pub(super) fn gaussian_pow(z: &Gaussian, k: i64) -> Option<Gaussian> {
    let mut base = if k < 0 {
        let (a, b) = z;
        let norm = a.checked_mul(a)?.checked_add(&b.checked_mul(b)?)?;
        (a.checked_div(&norm)?, (-b).checked_div(&norm)?)
    } else {
        z.clone()
    };
    let mut result = (Rational::ONE, Rational::ZERO);
    let mut k = k.unsigned_abs();
    while k > 0 {
        if k & 1 == 1 {
            result = gaussian_mul(&result, &base)?;
        }
        k >>= 1;
        if k > 0 {
            base = gaussian_mul(&base, &base)?;
        }
    }
    Some(result)
}

/// Whether c·(group), as a whole expression, stays a product (C2 decision 5): when it has a
/// number to take out, so 2·(x + 1) stays and `factor` can show its content. Not a sign
/// (−(x + 1) is −x − 1), nor what only clears the group's fractions: 2·(x + 1/2) is 2x + 1,
/// a sum with whole coefficients and nothing in common (see `whole_multiplier`). Inside a
/// bigger sum, a group is always multiplied out (`settle`), so x + 1 − (x + 1) cancels.
pub(super) fn stays_a_product(c: &Number, group: &Canon) -> bool {
    if c.is_int(1) || c.is_int(-1) {
        return false; // the sum itself (pi − 1/2 has 1/2 in common, but it's written as a sum)
    }
    let left = match (c, whole_multiplier(group)) {
        (Number::Exact(q), Some(m)) => q.checked_div(&m).map(Number::Exact),
        _ => Some(c.clone()),
    };
    !left.is_some_and(|n| n.is_int(1) || n.is_int(-1))
}

/// The smallest whole number m making every coefficient of `group` (lead 1) whole: the
/// lcm of their denominators, so m·group has whole coefficients with nothing in common
/// (the lead is m; every prime of m is all of some denominator's, which the numerator over
/// it doesn't share). `None` when a coefficient is approximate or the lcm overflows.
pub(super) fn whole_multiplier(group: &Canon) -> Option<Rational> {
    let mut m = Integer::ONE;
    for n in group.terms.values().chain([&group.constant]) {
        let Number::Exact(q) = n else { return None };
        m = m.checked_lcm(q.denom())?;
    }
    Some(Rational::from(m))
}

/// c·(sum) multiplied out, when taking c back out (as `as_factor` does when the sum is used
/// as a factor) gives back exactly the same sum; otherwise reading the printed form would
/// give a different canonical form. So: a sign, which is exact for any number, or an exact
/// c times exact numbers with nothing overflowing. `None` keeps c·(sum) as a term:
/// 3·approx(0.1)/3 isn't approx(0.1) in floats, and a product past `MAX_BITS` is no number.
pub(super) fn distribute(c: &Number, sum: &Canon) -> Option<Canon> {
    let q = match c {
        _ if c.is_int(1) || c.is_int(-1) => return scale(sum.clone(), c),
        Number::Exact(q) => q,
        Number::Approx(_) => return None,
    };
    let times = |n: &Number| match n {
        Number::Exact(r) => r.checked_mul(q).map(Number::Exact),
        Number::Approx(_) => None,
    };
    let constant = if is_zero(&sum.constant) { sum.constant.clone() } else { times(&sum.constant)? };
    let mut terms = SortedMap::new();
    for (product, coefficient) in &sum.terms {
        terms.insert(product.clone(), times(coefficient)?);
    }
    Some(Canon { terms, constant })
}
