//! Factors of low degree in one variable of a polynomial in several, over ℚ (C4l,
//! docs/design/cas/c4-solving.md): what `solve` needs to find the roots in x of
//! `(a*x - 1)*(x^2 + b)` that depend on the parameters.
//!
//! ```text
//! (a·x − 1)(x² + b)     a·x − 1   and   x² + b           (a factor is found by exact division only)
//! ```
//!
//! By Kronecker's method over the other variables. p is primitive (whole coefficients). A
//! factor f of p, primitive in x, has f(t) | p(t) for every integer t (Gauss's lemma, in
//! ℤ[params]), and a factor of degree d in x is the polynomial through its d + 1 values at
//! 0, 1, −1: so each choice of divisors of p(0), p(1) (and p(−1)) is one candidate, kept
//! when `MPoly::div_exact` says it divides. The divisors of a value p(t), a polynomial in
//! the others, come from the same search one variable down (`partial_factors`); a
//! polynomial in one variable is searched the same way (its values are numbers, divided
//! by `factor.rs`'s `divisors`). Before any divisors are tried, q is read modulo a prime at
//! numbers for the other variables (`Sample`): with no factor of degree d there, it has
//! none, and with one, only the divisors that agree with it are tried. What nothing splits is taken as
//! irreducible, which can only leave candidates out: every factor returned divides.
//!
//! Bounded: at most `MAX_VARS` variables, degree `MAX_DEGREE` in a variable searched, at
//! most `MAX_DIVISORS` divisors of one value, and `MAX_WORK` units of work all together
//! (each candidate costs the terms of what it builds, each division the product of the
//! terms of both). Past a bound the search ends with what it has found: never a false
//! factor, only fewer.

use std::collections::BTreeMap;

use crate::cas::factor::divisors;
use crate::cas::mpoly::MPoly;
use crate::cas::poly::Poly;
use crate::exact::{Field, Integer, ModP, Rational};

/// The most variables (x and the atoms of the parameters).
pub(crate) const MAX_VARS: usize = 8;
/// The highest degree in a variable that is searched for factors.
const MAX_DEGREE: u32 = 64;
/// The most divisors of one value worth trying (the candidates are their products).
const MAX_DIVISORS: usize = 256;
/// The work all the searches of one call may do together.
const MAX_WORK: usize = 2_000_000;
/// Integer divisors by trial division up to this (as `Poly::factor`'s roots).
const TRIAL: u64 = 1_000_000;

/// p = content · ∏ factorᵏ · rest, in the variable searched: `content` has no x, every
/// factor is primitive of degree 1 or 2 in it (irreducible if the search was complete),
/// and `rest` is what's left: degree 3 or more, or a number.
#[derive(Debug, Clone)]
pub(crate) struct Split {
    pub content: MPoly,
    pub factors: Vec<(MPoly, u32)>,
    pub rest: MPoly,
}

/// What's left of the work.
struct Budget {
    left: usize,
}

impl Budget {
    /// Spends `n`; `false` (and nothing left) when there isn't that much.
    fn spend(&mut self, n: usize) -> bool {
        if self.left < n {
            self.left = 0;
            return false;
        }
        self.left -= n;
        true
    }
}

/// The factors of degree 1 and 2 in variable `var` of `p` (not 0), with the content in
/// `var`, as far as the bounds allow. `None` when `p` is out of them to begin with.
pub(crate) fn low_degree_factors(p: &MPoly, var: usize) -> Option<Split> {
    if p.vars() > MAX_VARS || p.degree_in(var) > MAX_DEGREE || p.degree_in(var) == 0 {
        return None;
    }
    let (_, p) = p.primitive()?;
    split_in(&p, var, &mut Budget { left: MAX_WORK })
}

fn unit(vars: usize, var: usize, k: u32) -> MPoly {
    let mut m = vec![0; vars];
    m[var] = k;
    MPoly::term(m, Rational::ONE)
}

/// x_var − t.
fn var_minus(vars: usize, var: usize, t: i64) -> Option<MPoly> {
    unit(vars, var, 1).checked_sub(&MPoly::constant(vars, Rational::integer(i128::from(t))))
}

fn value_at(p: &MPoly, var: usize, t: i64) -> Option<MPoly> {
    p.eval(var, &Rational::integer(i128::from(t)))
}

fn size(p: &MPoly) -> usize {
    p.terms().count().max(1)
}

/// The same factor found twice is the same value: primitive, positive lead.
fn add_factor(factors: &mut Vec<(MPoly, u32)>, f: &MPoly, k: u32) -> Option<()> {
    let (_, f) = f.primitive()?;
    match factors.iter_mut().find(|(g, _)| *g == f) {
        Some((_, j)) => *j = j.checked_add(k)?,
        None => factors.push((f, k)),
    }
    Some(())
}

/// The factors of degree 1 and 2 in `var` of `p`, primitive overall (not 0, degree at least
/// 1 in `var`). `None` when the content in `var` can't be worked out.
fn split_in(p: &MPoly, var: usize, budget: &mut Budget) -> Option<Split> {
    let vars = p.vars();
    let coefficients = p.powers_of(var);
    let mut content = coefficients[0].clone();
    for c in &coefficients[1..] {
        content = content.gcd(c)?;
    }
    let one = MPoly::constant(vars, Rational::ONE);
    let (content, mut q) = if content.is_constant() {
        (one, p.clone())
    } else {
        let q = p.div_exact(&content)?;
        (content, q)
    };
    let mut factors: Vec<(MPoly, u32)> = Vec::new();
    // the roots 0, 1, −1 first: the values there are what the search needs not to be 0
    for t in [0i64, 1, -1] {
        let f = var_minus(vars, var, t)?;
        while q.degree_in(var) >= 1 && value_at(&q, var, t)?.is_zero() {
            q = q.div_exact(&f)?;
            add_factor(&mut factors, &f, 1)?;
        }
    }
    for d in [1usize, 2] {
        // each factor found divides out as many times as it goes
        // a factor of degree d leaves a cofactor of degree at least d (else q is irreducible)
        while q.degree_in(var) as usize >= 2 * d {
            let Some(f) = search(&q, var, d, budget) else { break };
            while let Some(quotient) = q.div_exact(&f) {
                q = quotient;
                add_factor(&mut factors, &f, 1)?;
                if q.degree_in(var) < 1 {
                    break;
                }
            }
        }
    }
    // what's left of degree 1 or 2 has no factor: it is one (primitive in var: the content is out)
    if (1..=2).contains(&q.degree_in(var)) {
        add_factor(&mut factors, &q, 1)?;
        q = one_of(vars);
    }
    Some(Split { content, factors, rest: q })
}

fn one_of(vars: usize) -> MPoly {
    MPoly::constant(vars, Rational::ONE)
}

/// Numbers the other variables are given to see q as a polynomial in one (`Sample`), and
/// the prime it is then read modulo: nothing grows there, and trying every factor of
/// degree 1 or 2 is cheap (at most PRIME² of them).
const SAMPLES: [[u64; MAX_VARS]; 3] =
    [[2, 3, 5, 7, 11, 13, 17, 19], [98, 5, 94, 2, 96, 3, 99, 7], [23, 72, 31, 64, 41, 58, 47, 48]];
const PRIME: u64 = 101;

/// q with numbers for the other variables, modulo `PRIME`. A factor f of q with whole
/// coefficients stays one there, of the same degree (q's lead isn't 0, so neither is
/// f's): f is a number times one of the monic factors g of that degree, and so
/// f(t) = f(0)·g(t)/g(0) there. That is what every candidate must agree with, and where q
/// has no such g, q has no such f.
struct Sample {
    numbers: [u64; MAX_VARS],
    /// (g(0), g(1), g(−1)) of each monic g of degree d dividing q here.
    factors: Vec<[ModP; 3]>,
    /// q at the other numbers: a candidate must divide it there too, which rejects almost
    /// every false one before the division in all the variables (that one can run long
    /// before it fails).
    checks: Vec<([u64; MAX_VARS], Poly<ModP>)>,
}

impl Sample {
    /// At the first numbers where q keeps its degree and isn't 0 at 0, 1 or −1. `None`
    /// when there are none, or the work is spent.
    fn of(q: &MPoly, var: usize, d: usize, budget: &mut Budget) -> Option<Sample> {
        let degree = q.degree_in(var) as usize;
        for numbers in SAMPLES {
            if !budget.spend(size(q)) {
                return None;
            }
            let at = reduced(q, var, &numbers)?;
            let points = [0, 1, PRIME - 1].map(|t| ModP::new(t, PRIME));
            if at.degree() != Some(degree) || points.iter().any(|t| at.eval(t).is_none_or(|v| v.is_zero())) {
                continue;
            }
            // every monic g of degree d: x + c, or x² + bx + c
            let tried = if d == 1 { PRIME } else { PRIME * PRIME };
            if !budget.spend(usize::try_from(tried).ok()?) {
                return None;
            }
            let mut factors = Vec::new();
            for n in 0..tried {
                let (c, b) = (ModP::new(n % PRIME, PRIME), ModP::new(n / PRIME, PRIME));
                let one = ModP::new(1, PRIME);
                let g = Poly::new(if d == 1 { vec![c, one] } else { vec![c, b, one] })?;
                if at.div_rem(&g)?.1.is_zero() {
                    let values = [g.eval(&points[0])?, g.eval(&points[1])?, g.eval(&points[2])?];
                    // g(0) isn't 0: q(0) isn't
                    factors.push(values);
                }
            }
            let mut checks = Vec::new();
            for other in SAMPLES.into_iter().filter(|&other| other != numbers) {
                checks.push((other, reduced(q, var, &other)?));
            }
            return Some(Sample { numbers, factors, checks });
        }
        None
    }

    /// The number a polynomial in the other variables is here.
    fn value(&self, p: &MPoly, var: usize) -> Option<ModP> {
        p.terms().try_fold(ModP::new(0, PRIME), |sum, (m, c)| Some(sum + residue(m, c, var, &self.numbers)?))
    }
}

/// A term's value modulo `PRIME`, `var` left out. `None` for a fraction over a multiple of
/// the prime.
fn residue(m: &[u32], c: &Rational, var: usize, numbers: &[u64; MAX_VARS]) -> Option<ModP> {
    let mut value = ModP::of(c.numer(), PRIME) * ModP::of(c.denom(), PRIME).inverse()?;
    for (v, (&k, &number)) in m.iter().zip(numbers).enumerate() {
        if v != var && k > 0 {
            value = value * ModP::new(number, PRIME).power(i64::from(k))?;
        }
    }
    Some(value)
}

/// q with the other variables given `numbers`, modulo `PRIME`.
fn reduced(q: &MPoly, var: usize, numbers: &[u64; MAX_VARS]) -> Option<Poly<ModP>> {
    let mut coefficients = vec![ModP::new(0, PRIME); q.degree_in(var) as usize + 1];
    for (m, c) in q.terms() {
        let k = m[var] as usize;
        coefficients[k] = coefficients[k] + residue(m, c, var, numbers)?;
    }
    Poly::new(coefficients)
}

impl Sample {
    /// Whether the polynomial with these coefficients (lowest first) divides q at each of
    /// the other numbers. A factor of q does.
    fn passes(&self, var: usize, coefficients: &[&MPoly]) -> Option<bool> {
        for (numbers, q) in &self.checks {
            let mut values = Vec::with_capacity(coefficients.len());
            for c in coefficients {
                let mut sum = ModP::new(0, PRIME);
                for (m, c) in c.terms() {
                    sum = sum + residue(m, c, var, numbers)?;
                }
                values.push(sum);
            }
            let f = Poly::new(values)?;
            let divides = if f.is_zero() { q.is_zero() } else { q.div_rem(&f)?.1.is_zero() };
            if !divides {
                return Some(false);
            }
        }
        Some(true)
    }
}

/// The divisors of q(t), with both signs, by their number at the sample.
fn by_value(
    divisors: &[MPoly],
    sample: &Sample,
    var: usize,
    budget: &mut Budget,
) -> Option<BTreeMap<u64, Vec<MPoly>>> {
    let mut map: BTreeMap<u64, Vec<MPoly>> = BTreeMap::new();
    for p in divisors {
        if !budget.spend(size(p).saturating_mul(2)) {
            return None;
        }
        let value = sample.value(p, var)?;
        map.entry(value.value()).or_default().push(p.clone());
        map.entry((ModP::new(0, PRIME) - value).value()).or_default().push(p.negate());
    }
    Some(map)
}

/// A factor of degree `d` in `var` of `q` (whose values at 0, 1, −1 aren't 0), or `None`.
/// The divisor A of q(0) is chosen freely; a factor g of q at the sample then fixes what
/// the values at 1 (and −1) are there, A·g(t)/g(0), so only the divisors with those
/// numbers are tried. Where q has no factor of degree d at the sample, nothing is.
fn search(q: &MPoly, var: usize, d: usize, budget: &mut Budget) -> Option<MPoly> {
    let sample = Sample::of(q, var, d, budget)?;
    if sample.factors.is_empty() {
        return None;
    }
    let first = divisor_polys(&value_at(q, var, 0)?, budget)?;
    let at_one = by_value(&divisor_polys(&value_at(q, var, 1)?, budget)?, &sample, var, budget)?;
    let at_minus_one = if d == 2 {
        by_value(&divisor_polys(&value_at(q, var, -1)?, budget)?, &sample, var, budget)?
    } else {
        BTreeMap::new()
    };
    let lead = q.powers_of(var).pop()?;
    let half = Rational::ONE.checked_div(&Rational::integer(2))?;
    let none = Vec::new();
    for a in &first {
        let a_there = sample.value(a, var)?;
        for g in &sample.factors {
            if !budget.spend(size(a)) {
                return None;
            }
            // A·g(t)/g(0), the value f must have at t
            let scale = a_there * g[0].inverse()?;
            let ones = at_one.get(&(scale * g[1]).value()).unwrap_or(&none);
            let minus_ones =
                if d == 2 { at_minus_one.get(&(scale * g[2]).value()).unwrap_or(&none) } else { &none };
            for u in ones {
                if d == 1 {
                    let slope = u.checked_sub(a)?;
                    if let Some(f) = candidate(q, var, &lead, &sample, &[a, &slope], budget)? {
                        return Some(f);
                    }
                    continue;
                }
                for v in minus_ones {
                    let linear = u.checked_sub(v)?.checked_scale(&half)?;
                    let square = u.checked_add(v)?.checked_scale(&half)?.checked_sub(a)?;
                    if let Some(f) = candidate(q, var, &lead, &sample, &[a, &linear, &square], budget)? {
                        return Some(f);
                    }
                }
            }
        }
    }
    None
}

/// The polynomial in `var` with these coefficients, lowest first, if it divides q. The
/// outer `None`: the work is spent, or a number too big.
fn candidate(
    q: &MPoly,
    var: usize,
    lead: &MPoly,
    sample: &Sample,
    coefficients: &[&MPoly],
    budget: &mut Budget,
) -> Option<Option<MPoly>> {
    let top = *coefficients.last()?;
    if !budget.spend(coefficients.iter().map(|c| size(c)).sum::<usize>() + size(lead)) {
        return None;
    }
    if top.is_zero() || !sample.passes(var, coefficients)? || lead.div_exact(top).is_none() {
        return Some(None);
    }
    let mut f = MPoly::zero(q.vars());
    for (k, c) in coefficients.iter().enumerate() {
        f = f.checked_add(&c.times_power(var, u32::try_from(k).ok()?)?)?;
    }
    Some(divides(q, &f, budget)?.then_some(f))
}

/// Whether `f` divides `q` exactly; `None` when the work is spent.
fn divides(q: &MPoly, f: &MPoly, budget: &mut Budget) -> Option<bool> {
    if !budget.spend(size(q).saturating_mul(size(f))) {
        return None;
    }
    Some(q.div_exact(f).is_some())
}

/// The divisors of `value` (not 0) as polynomials, positive sign only (f and −f are one
/// factor): an integer divisor of its content times a product of powers of its factors.
/// `None` past `MAX_DIVISORS`, or when the work is spent.
fn divisor_polys(value: &MPoly, budget: &mut Budget) -> Option<Vec<MPoly>> {
    let vars = value.vars();
    let (content, primitive) = value.primitive()?;
    let mut polys = vec![one_of(vars)];
    for (f, k) in partial_factors(&primitive, budget, 0)? {
        let mut next = Vec::new();
        let mut power = one_of(vars);
        for _ in 0..=k {
            for p in &polys {
                next.push(p.checked_mul(&power)?);
            }
            if next.len() > MAX_DIVISORS {
                return None;
            }
            power = power.checked_mul(&f)?;
        }
        polys = next;
    }
    let integers: Vec<Integer> = divisors(content.numer().clone(), TRIAL);
    if polys.len().saturating_mul(integers.len()) > MAX_DIVISORS {
        return None;
    }
    let mut all = Vec::with_capacity(polys.len() * integers.len());
    for n in &integers {
        let n = Rational::from(n.clone());
        for p in &polys {
            all.push(p.checked_scale(&n)?);
        }
    }
    Some(all)
}

/// Whether the split found a factor besides the polynomial itself: a quadratic in one
/// variable with no factor there is given back as its own factor, and it may still split
/// in another variable (4a² − 4ac + c² + 2a − c + … in a, not in b).
fn split_something(s: &Split) -> bool {
    let itself = s.rest.is_constant() && matches!(s.factors[..], [(_, 1)]);
    !s.content.is_constant() || !(s.factors.is_empty() || itself)
}

/// The factors of `q` found (each primitive with its multiplicity; a number is no factor):
/// monomials, then factors of degree 1 and 2 in each variable in turn, and a polynomial
/// Whatever isn't split is one factor. `None` only on
/// overflow. `searched` is the variables already found to have none.
fn partial_factors(q: &MPoly, budget: &mut Budget, searched: u32) -> Option<Vec<(MPoly, u32)>> {
    let (_, mut q) = q.primitive()?;
    let vars = q.vars();
    let mut out: Vec<(MPoly, u32)> = Vec::new();
    // a variable in every term
    for v in 0..vars {
        let lowest = q.terms().map(|(m, _)| m[v]).min().unwrap_or(0);
        if lowest > 0 {
            add_factor(&mut out, &unit(vars, v, 1), lowest)?;
            q = q.div_exact(&unit(vars, v, lowest))?;
        }
    }
    if q.is_constant() {
        return Some(out);
    }
    let present: Vec<usize> = (0..vars).filter(|&v| q.degree_in(v) > 0).collect();
    let mut searched = searched;
    for &v in &present {
        if searched & (1 << v) != 0 || q.degree_in(v) > MAX_DEGREE || budget.left == 0 {
            continue;
        }
        let split = split_in(&q, v, budget);
        if let Some(s) = split
            && split_something(&s)
        {
            for (f, k) in s.factors {
                add_factor(&mut out, &f, k)?;
            }
            for (f, k) in partial_factors(&s.content, budget, 0)? {
                add_factor(&mut out, &f, k)?;
            }
            for (f, k) in partial_factors(&s.rest, budget, searched | (1 << v))? {
                add_factor(&mut out, &f, k)?;
            }
            return Some(out);
        }
        searched |= 1 << v;
    }
    add_factor(&mut out, &q, 1)?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A polynomial in a, b, x (x last) from (coefficient, [ea, eb, ex]) terms.
    fn m(terms: &[(i128, [u32; 3])]) -> MPoly {
        let mut sum = MPoly::zero(3);
        for &(c, e) in terms {
            sum = sum.checked_add(&MPoly::term(e.to_vec(), Rational::integer(c))).unwrap();
        }
        sum
    }

    fn product(split: &Split) -> MPoly {
        let mut p = split.content.checked_mul(&split.rest).unwrap();
        for (f, k) in &split.factors {
            for _ in 0..*k {
                p = p.checked_mul(f).unwrap();
            }
        }
        p
    }

    #[test]
    fn linear_factors_with_parameters_are_found() {
        // (a·x − 1)(x² + b) = a·x³ − x² + a·b·x − b
        let p = m(&[(1, [1, 0, 3]), (-1, [0, 0, 2]), (1, [1, 1, 1]), (-1, [0, 1, 0])]);
        let split = low_degree_factors(&p, 2).unwrap();
        assert_eq!(split.factors.len(), 2, "{split:?}");
        let degrees: Vec<u32> = split.factors.iter().map(|(f, _)| f.degree_in(2)).collect();
        assert!(degrees.contains(&1) && degrees.contains(&2), "{degrees:?}");
        assert!(split.rest.is_constant() && split.content.is_constant());
        assert!(p.div_exact(&m(&[(1, [1, 0, 1]), (-1, [0, 0, 0])])).is_some());
        assert_eq!(product(&split).primitive().unwrap().1, p.primitive().unwrap().1);
    }

    #[test]
    fn what_has_no_factor_gets_none() {
        // x³ + a·x + b has no factor of degree 1 or 2 in x: the cubic is left whole, no
        // false factor
        let p = m(&[(1, [0, 0, 3]), (1, [1, 0, 1]), (1, [0, 1, 0])]);
        let split = low_degree_factors(&p, 2).unwrap();
        assert!(split.factors.is_empty(), "{split:?}");
        assert_eq!(split.rest, p);
        // a quadratic nothing splits is its own factor
        let q = m(&[(1, [0, 0, 2]), (1, [1, 0, 0])]);
        assert_eq!(low_degree_factors(&q, 2).unwrap().factors.len(), 1);
    }

    #[test]
    fn a_content_in_the_parameters_is_taken_off() {
        // (a + b)(x − 1)(x + 2)(x + 3)
        let ab = m(&[(1, [1, 0, 0]), (1, [0, 1, 0])]);
        let roots = [(-1i128, 1), (2, 1), (3, 1)].map(|(c, _)| m(&[(1, [0, 0, 1]), (c, [0, 0, 0])]));
        let mut p = ab.clone();
        for r in &roots {
            p = p.checked_mul(r).unwrap();
        }
        let split = low_degree_factors(&p, 2).unwrap();
        assert_eq!(split.content, ab);
        assert_eq!(split.factors.len(), 3);
    }

    #[test]
    fn past_the_bounds_the_answer_is_fewer_factors_never_a_wrong_one() {
        // too many variables, and a degree past the limit: nothing is attempted
        assert!(low_degree_factors(&MPoly::term(vec![1; MAX_VARS + 1], Rational::ONE), 0).is_none());
        let high = MPoly::term(vec![0, 0, MAX_DEGREE + 1], Rational::ONE);
        assert!(low_degree_factors(&high, 2).is_none());
    }

    /// A factor with small coefficients in a, b and x, of degree 1 or 2 in x.
    fn factor() -> impl Strategy<Value = MPoly> {
        let c = (-3i128..=3, 0u32..=1, 0u32..=1);
        (prop::collection::vec(c, 1..=3), 1u32..=2, 1i128..=3).prop_map(|(lower, d, lead)| {
            let mut p = MPoly::term(vec![0, 0, d], Rational::integer(lead));
            for (k, ea, eb) in lower {
                p = p.checked_add(&MPoly::term(vec![ea, eb, d - 1], Rational::integer(k))).unwrap();
            }
            p
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

        /// Whatever is multiplied out is split into factors whose product is the original
        /// (so every one divides it), and each factor of the product is found when it has
        /// degree 1 or 2 in x: the planted factors divide the product of those found.
        #[test]
        fn the_factors_found_multiply_back(f in factor(), g in factor(), h in factor()) {
            let p = f.checked_mul(&g).unwrap().checked_mul(&h).unwrap();
            let split = low_degree_factors(&p, 2).unwrap();
            prop_assert_eq!(product(&split).primitive().unwrap().1, p.primitive().unwrap().1);
            for (found, _) in &split.factors {
                prop_assert!(p.div_exact(found).is_some(), "{:?} doesn't divide", found);
            }
        }
    }
}
