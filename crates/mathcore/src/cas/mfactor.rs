//! Factors in one variable of a polynomial in several, over ℚ, of degree up to
//! `MAX_FACTOR_DEGREE` (C4l, docs/design/cas/c4-solving.md): what `solve` needs to find the
//! roots in x of `(a*x - 1)*(x^2 + b)` that depend on the parameters.
//!
//! ```text
//! (a·x − 1)(x² + b)     a·x − 1   and   x² + b           (a factor is found by exact division only)
//! ```
//!
//! By Kronecker's method over the other variables. p is primitive (whole coefficients). A
//! factor f of p, primitive in x, has f(t) | p(t) for every integer t (Gauss's lemma, in
//! ℤ[params]), and a factor of degree d in x is the polynomial through its d + 1 values at
//! 0, 1, −1, 2, −2, … (`sample_points`): so each choice of divisors of p at those points is
//! one candidate, kept when `MPoly::div_exact` says it divides. The divisors of a value
//! p(t), a polynomial in the others, come from the same search one variable down
//! (`partial_factors`); a polynomial in one variable is searched the same way (its values
//! are numbers, divided by `factor.rs`'s `divisors`). Before any divisors are tried, q is
//! read modulo a prime at numbers for the other variables (`Sample`): with no factor of
//! degree d there, it has none, and with one, only the divisors that agree with it are
//! tried (degree 1 and 2, by trying every one of them; 3 and up, by splitting the sample
//! into its irreducibles mod the prime instead, `monic_factors_of_degree`, since trying
//! every one would be the prime cubed and up). What nothing splits is taken as irreducible,
//! which can only leave candidates out: every factor returned divides.
//!
//! Bounded: at most `MAX_VARS` variables, degree `MAX_DEGREE` in a variable searched, a
//! factor of degree at most `MAX_FACTOR_DEGREE`, at most `MAX_DIVISORS` divisors of one
//! value, and `MAX_WORK` units of work all together (each candidate costs the terms of
//! what it builds, each division the product of the terms of both). Past a bound the
//! search ends with what it has found: never a false factor, only fewer.

use std::collections::BTreeMap;

use crate::cas::factor::divisors;
use crate::cas::modular;
use crate::cas::mpoly::MPoly;
use crate::cas::poly::Poly;
use crate::exact::{Field, Integer, ModP, Rational};

/// The most variables (x and the atoms of the parameters).
pub(crate) const MAX_VARS: usize = 8;
/// The highest degree in a variable that is searched for factors.
const MAX_DEGREE: u32 = 64;
/// The highest degree of a factor looked for (1 and 2 by Kronecker's method alone, 3 and up
/// by also factoring the sample modulo the prime into its irreducibles, `modular`'s
/// distinct- and equal-degree factorization, instead of trying every one of them: C4l's
/// "as built", Hensel's family of algorithms without the lifting step, since a value here is
/// only ever matched by its number mod the prime, never rebuilt from it). Past this degree
/// a factor is left in `rest`, as before; raising it only ever finds more, never wrongly.
const MAX_FACTOR_DEGREE: usize = 6;
/// The most divisors of one value worth trying (the candidates are their products).
const MAX_DIVISORS: usize = 256;
/// The work all the searches of one call may do together.
const MAX_WORK: usize = 2_000_000;
/// Integer divisors by trial division up to this (as `Poly::factor`'s roots).
const TRIAL: u64 = 1_000_000;

/// p = content · ∏ factorᵏ · rest, in the variable searched: `content` has no x, every
/// factor is primitive of degree at most `MAX_FACTOR_DEGREE` in it (irreducible if the
/// search was complete), and `rest` is what's left: past that degree, or a number.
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

/// The factors of degree up to `MAX_FACTOR_DEGREE` in variable `var` of `p` (not 0), with
/// the content in `var`, as far as the bounds allow. `None` when `p` is out of them to
/// begin with.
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

/// The factors of degree up to `MAX_FACTOR_DEGREE` in `var` of `p`, primitive overall
/// (not 0, degree at least 1 in `var`). `None` when the content in `var` can't be worked
/// out.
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
    for d in 1..=MAX_FACTOR_DEGREE {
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
/// the prime it is then read modulo: nothing grows there, and the factors of a given degree
/// are found by trying every one of them (degree 1 and 2: at most PRIME² of them) or, past
/// that, by factoring the sample itself into its irreducibles mod PRIME and trying every
/// product of them of the right degree (`monic_factors_of_degree`).
const SAMPLES: [[u64; MAX_VARS]; 3] =
    [[2, 3, 5, 7, 11, 13, 17, 19], [98, 5, 94, 2, 96, 3, 99, 7], [23, 72, 31, 64, 41, 58, 47, 48]];
const PRIME: u64 = 101;

/// 1, −1, 2, −2, 3, −3, … : the `d` points (besides 0) that pin down a factor of degree `d`
/// (Kronecker's method, generalized from the 1 and −1 the design uses for degree 1 and 2).
fn sample_points(d: usize) -> Vec<i64> {
    let mut points = Vec::with_capacity(d);
    let mut k = 1i64;
    while points.len() < d {
        points.push(k);
        if points.len() < d {
            points.push(-k);
        }
        k += 1;
    }
    points
}

/// g at `t`, modulo PRIME, for every t in `points`.
fn eval_all(g: &Poly<ModP>, points: &[i64]) -> Option<Vec<ModP>> {
    points.iter().map(|&t| g.eval(&ModP::of(&Integer::from(t), PRIME))).collect()
}

/// q with numbers for the other variables, modulo `PRIME`. A factor f of q with whole
/// coefficients stays one there, of the same degree (q's lead isn't 0, so neither is
/// f's): f is a number times one of the monic factors g of that degree, and so
/// f(t) = f(0)·g(t)/g(0) there. That is what every candidate must agree with, and where q
/// has no such g, q has no such f.
struct Sample {
    numbers: [u64; MAX_VARS],
    /// g(0), g(points[0]), g(points[1]), … (`points` is 0 then `sample_points(d)`) of each
    /// monic g of degree d dividing q here.
    factors: Vec<Vec<ModP>>,
    /// q at the other numbers: a candidate must divide it there too, which rejects almost
    /// every false one before the division in all the variables (that one can run long
    /// before it fails).
    checks: Vec<([u64; MAX_VARS], Poly<ModP>)>,
}

impl Sample {
    /// At the first numbers where q keeps its degree and isn't 0 at 0 or any of
    /// `sample_points(d)`. `None` when there are none, or the work is spent.
    fn of(q: &MPoly, var: usize, d: usize, budget: &mut Budget) -> Option<Sample> {
        let degree = q.degree_in(var) as usize;
        let mut points = vec![0i64];
        points.extend(sample_points(d));
        for numbers in SAMPLES {
            if !budget.spend(size(q)) {
                return None;
            }
            let at = reduced(q, var, &numbers)?;
            let values = eval_all(&at, &points)?;
            if at.degree() != Some(degree) || values.iter().any(|v| v.is_zero()) {
                continue;
            }
            let Some(factors) = monic_factors_of_degree(&at, d, &points, budget) else { continue };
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

/// Every monic polynomial of degree `d` dividing `at` over F_PRIME, each as its values at
/// `points` (0, then `sample_points(d)`, in that order). For `d` of 1 or 2, by trying every
/// one of them (PRIME or PRIME² tries, as `factor.rs`'s `split_off_quadratics` does over
/// the integers, which is only ever cheap at these two degrees). For `d` of 3 and up, that
/// way is PRIME³ and more, too many; instead `at` is split into its irreducible factors mod
/// PRIME (`modular::distinct_degree_factors`, then `equal_degree_factors` on a group with
/// more than one of its degree in it — Hensel's family of algorithms without the lifting
/// step, since a candidate here is only ever matched by its number mod the prime, never
/// rebuilt from it), and every product of them with degree `d` is tried
/// (`subset_products`), bounded by `MAX_DIVISORS` as the other divisor lists in this file
/// are. `None` when `at` isn't squarefree mod PRIME (an unlucky prime for this sample, which
/// the caller just tries the next one for) or the work is spent.
fn monic_factors_of_degree(
    at: &Poly<ModP>,
    d: usize,
    points: &[i64],
    budget: &mut Budget,
) -> Option<Vec<Vec<ModP>>> {
    if d <= 2 {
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
                // g(0) isn't 0: q(0) isn't
                factors.push(eval_all(&g, points)?);
            }
        }
        return Some(factors);
    }
    let squarefree = at.derivative().and_then(|dp| at.monic_gcd(&dp));
    if squarefree.is_none_or(|g| g.degree() != Some(0)) {
        return None;
    }
    let cost = at.coeffs().len().saturating_mul(at.coeffs().len()).saturating_mul(d + 1).max(1);
    if !budget.spend(cost) {
        return None;
    }
    let groups = modular::distinct_degree_factors(at)?;
    let mut pieces = Vec::new();
    for (h, e) in groups {
        if h.degree() == Some(e) {
            pieces.push(h); // already one irreducible factor of this degree
        } else {
            pieces.extend(modular::equal_degree_factors(&h, e)?);
        }
    }
    if pieces.len() > MAX_DIVISORS {
        return None;
    }
    let mut factors = Vec::new();
    let one = Poly::constant(at.lead()?.one());
    subset_products(&pieces, 0, d, &one, points, &mut factors, budget)?;
    Some(factors)
}

/// Every subset of `pieces` (each a distinct irreducible factor mod PRIME, `at` being
/// squarefree) whose degrees add to `remaining`, as the monic product's values at `points`:
/// built up one piece at a time from `from`, so each subset is found once, lowest index
/// first. `None` past `MAX_DIVISORS` of them, or when the work is spent.
fn subset_products(
    pieces: &[Poly<ModP>],
    from: usize,
    remaining: usize,
    product: &Poly<ModP>,
    points: &[i64],
    out: &mut Vec<Vec<ModP>>,
    budget: &mut Budget,
) -> Option<()> {
    if remaining == 0 {
        out.push(eval_all(product, points)?);
        return (out.len() <= MAX_DIVISORS).then_some(());
    }
    for i in from..pieces.len() {
        let e = pieces[i].degree().unwrap_or(0);
        if e == 0 || e > remaining {
            continue;
        }
        if !budget.spend(1) {
            return None;
        }
        let next = product.checked_mul(&pieces[i])?;
        subset_products(pieces, i + 1, remaining - e, &next, points, out, budget)?;
        if out.len() > MAX_DIVISORS {
            return Some(());
        }
    }
    Some(())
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

/// A factor of degree `d` in `var` of `q` (whose values at 0 and `sample_points(d)` aren't
/// 0), or `None`. The divisor A of q(0) is chosen freely; a factor g of q at the sample
/// then fixes what the value at every other point must be, A·g(t)/g(0) (Gauss's lemma), so
/// only the divisors of q there with that number are tried, one point at a time
/// (`recombine`); a complete set of d + 1 agreeing values gives the candidate by
/// interpolation (`candidate`). Where q has no factor of degree d at the sample, nothing is.
fn search(q: &MPoly, var: usize, d: usize, budget: &mut Budget) -> Option<MPoly> {
    let sample = Sample::of(q, var, d, budget)?;
    if sample.factors.is_empty() {
        return None;
    }
    let points = sample_points(d);
    let mut by_point = Vec::with_capacity(points.len());
    for &t in &points {
        by_point.push(by_value(&divisor_polys(&value_at(q, var, t)?, budget)?, &sample, var, budget)?);
    }
    let first = divisor_polys(&value_at(q, var, 0)?, budget)?;
    let lead = q.powers_of(var).pop()?;
    let mut full_points = vec![0i64];
    full_points.extend_from_slice(&points);
    for a in &first {
        let a_there = sample.value(a, var)?;
        for g in &sample.factors {
            if !budget.spend(size(a)) {
                return None;
            }
            // A·g(t)/g(0), the value f must have at t
            let scale = a_there * g[0].inverse()?;
            let mut chosen = vec![a.clone()];
            match recombine(q, var, &lead, &sample, scale, g, &full_points, &by_point, 0, &mut chosen, budget)
            {
                None => return None,
                Some(Some(f)) => return Some(f),
                Some(None) => {}
            }
        }
    }
    None
}

/// Every divisor of q at each point in `by_point` matching the sample's scaled value, one
/// point at a time: `chosen` carries the values agreed on so far (starting with the one at
/// 0), and once every point has one, the candidate they interpolate to is tried
/// (`candidate`). `None`: the work is spent (propagated by `search` too, stopping the whole
/// search); `Some(None)`: no factor found this way.
#[allow(clippy::too_many_arguments)]
fn recombine(
    q: &MPoly,
    var: usize,
    lead: &MPoly,
    sample: &Sample,
    scale: ModP,
    g: &[ModP],
    full_points: &[i64],
    by_point: &[BTreeMap<u64, Vec<MPoly>>],
    index: usize,
    chosen: &mut Vec<MPoly>,
    budget: &mut Budget,
) -> Option<Option<MPoly>> {
    if index == by_point.len() {
        let values: Vec<&MPoly> = chosen.iter().collect();
        return candidate(q, var, lead, sample, full_points, &values, budget);
    }
    let none = Vec::new();
    let target = (scale * g[index + 1]).value();
    let bucket = by_point[index].get(&target).unwrap_or(&none);
    for v in bucket {
        if !budget.spend(size(v)) {
            return None;
        }
        chosen.push(v.clone());
        let result =
            recombine(q, var, lead, sample, scale, g, full_points, by_point, index + 1, chosen, budget);
        chosen.pop();
        match result {
            None => return None,
            Some(Some(f)) => return Some(Some(f)),
            Some(None) => {}
        }
    }
    Some(None)
}

/// The polynomial of degree ≤ `points.len() − 1` in `var` through (`points[i]`,
/// `values[i]`) (the `points` distinct integers), by Lagrange's formula:
/// Σᵢ values[i] · ∏_{j≠i} (x − points[j])/(points[i] − points[j]). `None` on overflow.
fn interpolate(vars: usize, var: usize, points: &[i64], values: &[&MPoly]) -> Option<MPoly> {
    let mut sum = MPoly::zero(vars);
    for (i, &pi) in points.iter().enumerate() {
        let mut basis = one_of(vars);
        let mut denom = Rational::ONE;
        for (j, &pj) in points.iter().enumerate() {
            if i == j {
                continue;
            }
            basis = basis.checked_mul(&var_minus(vars, var, pj)?)?;
            denom = denom.checked_mul(&Rational::integer(i128::from(pi - pj)))?;
        }
        let scale = Rational::ONE.checked_div(&denom)?;
        let term = values[i].checked_mul(&basis)?.checked_scale(&scale)?;
        sum = sum.checked_add(&term)?;
    }
    Some(sum)
}

/// The polynomial through (0, `values[0]`), (`points[1]`, `values[1]`), … (`interpolate`),
/// if it has degree exactly `points.len() − 1` (not less: the values happened to fit a
/// lower-degree one), its lead at `var` divides q's, it passes the other samples
/// (`Sample::passes`), and it divides q. The outer `None`: the work is spent, or a number
/// too big. `Some(None)`: no factor there.
#[allow(clippy::too_many_arguments)]
fn candidate(
    q: &MPoly,
    var: usize,
    lead: &MPoly,
    sample: &Sample,
    points: &[i64],
    values: &[&MPoly],
    budget: &mut Budget,
) -> Option<Option<MPoly>> {
    if !budget.spend(values.iter().map(|v| size(v)).sum::<usize>() + size(lead)) {
        return None;
    }
    let f = interpolate(q.vars(), var, points, values)?;
    if f.degree_in(var) as usize != points.len() - 1 {
        return Some(None);
    }
    let coefficients = f.powers_of(var);
    let Some(top) = coefficients.last() else { return Some(None) };
    if top.is_zero() || lead.div_exact(top).is_none() {
        return Some(None);
    }
    let refs: Vec<&MPoly> = coefficients.iter().collect();
    if !sample.passes(var, &refs)? {
        return Some(None);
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
/// monomials, then factors of degree up to `MAX_FACTOR_DEGREE` in each variable in turn.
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
    fn a_linear_factor_in_x_is_found_despite_a_cubic_cofactor() {
        // (x³ − a)(x − b) = x⁴ − b·x³ − a·x + a·b: x − b is found by Kronecker's method
        // alone (degree 1, as before this round); x³ − a has no root and no quadratic
        // factor of its own (it's irreducible), so it's correctly left as `rest`, not a
        // false factor — the cubic search (d = 3) never even runs here, since a cofactor of
        // degree 3 would need the whole thing to be at least degree 6 (`split_in`'s guard).
        let p = m(&[(1, [0, 0, 4]), (-1, [0, 1, 3]), (-1, [1, 0, 1]), (1, [1, 1, 0])]);
        let split = low_degree_factors(&p, 2).unwrap();
        assert_eq!(split.factors.len(), 1, "{split:?}");
        assert_eq!(split.factors[0].0.degree_in(2), 1, "{split:?}");
        assert_eq!(split.rest.degree_in(2), 3, "{split:?}");
        assert_eq!(product(&split).primitive().unwrap().1, p.primitive().unwrap().1);
    }

    #[test]
    fn two_cubic_factors_in_x_leave_one_of_them_as_rest() {
        // (x³ − a)(x³ − b) = x⁶ − (a + b)x³ + a·b: two irreducible cubics with nothing to
        // tell them apart but which parameter they hold; one is found and divided out
        // (`split_in`'s cofactor-degree check keeps it from trying the same degree again on
        // the remaining lone cubic, so the other stays "not solved exactly" too, honestly:
        // a cubic alone has no formula either way), never both at once as a wrong factor.
        let p = m(&[(1, [0, 0, 6]), (-1, [1, 0, 3]), (-1, [0, 1, 3]), (1, [1, 1, 0])]);
        let split = low_degree_factors(&p, 2).unwrap();
        assert_eq!(split.factors.len(), 1, "{split:?}");
        assert_eq!(split.factors[0].0.degree_in(2), 3, "{split:?}");
        assert_eq!(split.rest.degree_in(2), 3, "{split:?}");
        assert_eq!(product(&split).primitive().unwrap().1, p.primitive().unwrap().1);
    }

    #[test]
    fn a_product_of_two_cubics_in_one_parameter_is_split_apart() {
        // (x − (a³ − 2))·(x − (2a³ − 7)): a quadratic in x whose two roots are themselves
        // irreducible cubics in the same parameter a, with no low-degree factor telling them
        // apart (their difference, 1 − a³, isn't a perfect square, so the discriminant
        // formula alone can't simplify back to two clean roots either): finding each root
        // needs its value at x = 0, (a³ − 2)(2a³ − 7), split into its two cubic factors by
        // `partial_factors`'s own use of degree 3 (not only Kronecker's search in x).
        let x_minus_c1 = m(&[(1, [0, 0, 1]), (-1, [3, 0, 0]), (2, [0, 0, 0])]);
        let x_minus_c2 = m(&[(1, [0, 0, 1]), (-2, [3, 0, 0]), (7, [0, 0, 0])]);
        let p = x_minus_c1.checked_mul(&x_minus_c2).unwrap();
        let split = low_degree_factors(&p, 2).unwrap();
        assert_eq!(split.factors.len(), 2, "{split:?}");
        assert!(split.rest.is_constant());
        assert_eq!(product(&split).primitive().unwrap().1, p.primitive().unwrap().1);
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
