//! The Risch differential equation Dy + f·y = Σ cᵢgᵢ over a tower, in its parametric form
//! (I3f, docs/design/cas/i3-risch.md, "I3f decided" and "I3f2 as built"; Bronstein, *Symbolic
//! Integration I*, chapters 6 and 7): every rational c with a y in K_j, as a basis, each with
//! its y. What the exp case asks of every power tⁱ, i ≠ 0, of its Laurent polynomial
//! (D(y·tⁱ) = (Dy + i·Du·y)·tⁱ for t = e^u, so f = i·Du), and of every power of an exp level in
//! the parametric problem.
//!
//! f is never 0 here (that's the parametric problem itself, `parametric.rs`), and Dy + f·y = 0
//! has no solution y ≠ 0 in K_j: f is i·Du, and a solution would make y·tⁱ a constant, t
//! algebraic. Every f below keeps that, since each is the first one plus a logarithmic
//! derivative of a number of K_j (the substitutions y = z/q, z/h, Z/tᵐ, a·W + r), and it is what
//! the steps lean on: a level f and the g's don't reach is passed over (y can't reach it: its
//! top coefficient would solve the homogeneous equation), and a leading coefficient only
//! cancels where the degree bounds look for it.
//!
//! ```text
//! y = z/q          weak normalization: q = Π Pⁿ over f's simple poles P whose residue n is
//!                  a positive whole number (there Dy and f·y could cancel)
//! z = Z/h          the normal denominator: h = lcm(g_d)/gcd(lcm(g_d), f_d), its normal parts
//! Z/tᵐ             the special denominator, for an exp: m from t's valuations, or where
//!                  f(0) − m·η is a logarithmic derivative (`cancellation`)
//! a·DZ + b·Z = Σ cᵢCᵢ    polynomials in t; the degree bound n on Z
//! SPDE             while deg a > 0: Z = a·W + r, Cᵢ = b·rᵢ + a·sᵢ (Risch's reduction)
//! DW + b·W = Σ cᵢCᵢ      deg b > 0: W's coefficients from the top by division; b in K: each
//!                  coefficient by this same problem one level down (the cancellation case)
//! ```
//!
//! Over ℚ(x) (the base case, I3f1) this is: h, then n from the leading terms (deg q is
//! −lc(b)/lc(a) when deg b = deg a − 1, by limited integration over ℚ), then the reduction and
//! the division. A constant Z escapes the leading terms (a·Z′ = 0), so n is never below 0
//! (missed at first: ∫ D(x + e^(1/x)) was "none", the property test found it).

use crate::cas::poly::{MAX_POLY_DEGREE, Poly};
use crate::cas::risch::convert::{Undecided, bounded};
use crate::cas::risch::hermite::{t_power, t_valuation, without_t};
use crate::cas::risch::levels::{Levels, Monomial};
use crate::cas::risch::logderivative::cancellation;
use crate::cas::risch::parametric::{Solution, limited_integration};
use crate::cas::risch::rational::TRIAL_LIMIT;
use crate::cas::risch::structure::relations;
use crate::cas::risch::tower::{Tower, point};
use crate::exact::{Field, Rational};

/// How many points `positive_whole_residues` tries before it gives up (each a pole of some
/// coefficient, which is rare).
const POINT_TRIES: usize = 20;

fn zero() -> Tower {
    Tower::Number(Rational::ZERO)
}

fn one() -> Tower {
    Tower::Number(Rational::ONE)
}

/// Every c with Dy + f·y = Σ cᵢgᵢ for a y in K_j, as a basis, each with its y (`Solution::b`).
/// f ≠ 0, and no y ≠ 0 in K_j has Dy + f·y = 0 (the module's comment). `Err(Cancellation)`
/// where a bound needs a cancellation this doesn't decide, `Err(TooBig)` past a bound.
pub fn prde(levels: &Levels, j: usize, f: &Tower, gs: &[Tower]) -> Result<Vec<Solution>, Undecided> {
    if f.is_zero() {
        return Err(Undecided::TooBig); // not reached: f = 0 is the parametric problem
    }
    let n = gs.len();
    if j == 0 {
        // ℚ, where D = 0: y = Σ cᵢgᵢ/f for every c
        let mut out = Vec::with_capacity(n);
        for (i, g) in gs.iter().enumerate() {
            out.push(Solution { c: unit(n, i), b: bounded(g.checked_div(f))? });
        }
        return Ok(out);
    }
    if f.level() < j && gs.iter().all(|g| g.level() < j) {
        return prde(levels, j - 1, f, gs);
    }
    let exp = matches!(levels.monomial(j), Monomial::Exp(_));
    let q = weak_normalizer(levels, j, f)?;
    let f1 = bounded(f.checked_sub(&log_derivative(levels, j, &q)?))?;
    let g1 = gs.iter().map(|g| times(j, g, &q)).collect::<Result<Vec<_>, _>>()?;
    let h = normal_denominator(levels, j, &f1, &g1)?;
    let f2 = bounded(f1.checked_sub(&log_derivative(levels, j, &h)?))?;
    let g2 = g1.iter().map(|g| times(j, g, &h)).collect::<Result<Vec<_>, _>>()?;
    let m = if exp { special_bound(levels, j, &f2, &g2)? } else { 0 };
    let t_m = bounded(t_power(m))?;
    let m_eta = bounded(levels.rate(j).times(bounded(i64::try_from(m).ok())?))?;
    let f3 = bounded(f2.checked_sub(&m_eta))?;
    let g3 = g2.iter().map(|g| times(j, g, &t_m)).collect::<Result<Vec<_>, _>>()?;
    // a·DZ + b·Z = Σ cᵢ·Cᵢ, all polynomials in t: f₃ and the g's over a common denominator
    let (f_num, f_den) = f3.parts(j);
    let mut common = f_den.clone();
    for g in &g3 {
        common = lcm(&common, &g.parts(j).1)?;
    }
    let b = bounded(bounded(common.exact_quotient(&f_den))?.checked_mul(&f_num))?;
    let mut entries = Vec::with_capacity(n);
    for (i, g) in g3.iter().enumerate() {
        let (g_num, g_den) = g.parts(j);
        let rhs = bounded(bounded(common.exact_quotient(&g_den))?.checked_mul(&g_num))?;
        entries.push(Entry { c: unit(n, i), rhs, z: Poly::zero(), w: Poly::zero() });
    }
    let bound = degree_bound(levels, j, &common, &b, &entries)?;
    let solved = solve_polynomial(levels, j, common, b, bound, entries)?;
    // y = Z/(q·h·tᵐ), each checked: Dy + f·y = Σ cᵢgᵢ
    let den = bounded(bounded(q.checked_mul(&h))?.checked_mul(&t_m))?;
    let mut out = Vec::with_capacity(solved.len());
    for (c, z) in solved {
        let y = bounded(Tower::of(j, z, den.clone()))?;
        let lhs = bounded(bounded(levels.derivative(&y))?.checked_add(&bounded(f.checked_mul(&y))?))?;
        let mut rhs = zero();
        for (ci, g) in c.iter().zip(gs).filter(|(ci, _)| !ci.is_zero()) {
            rhs = bounded(rhs.checked_add(&bounded(g.checked_mul(&Tower::Number(ci.clone())))?))?;
        }
        if lhs != rhs {
            return Err(Undecided::TooBig); // not reached: a bug, so not a wrong answer either
        }
        out.push(Solution { c, b: y });
    }
    Ok(out)
}

/// The i-th of n unit vectors.
fn unit(n: usize, i: usize) -> Vec<Rational> {
    let mut c = vec![Rational::ZERO; n];
    c[i] = Rational::ONE;
    c
}

/// g·p, p a polynomial in t_j.
fn times(j: usize, g: &Tower, p: &Poly<Tower>) -> Result<Tower, Undecided> {
    bounded(g.checked_mul(&bounded(Tower::poly(j, p.clone()))?))
}

/// D(p)/p, p a polynomial in t_j.
fn log_derivative(levels: &Levels, j: usize, p: &Poly<Tower>) -> Result<Tower, Undecided> {
    bounded(Tower::of(j, bounded(levels.derivative_poly(j, p))?, p.clone()))
}

/// The monic lcm of two polynomials.
fn lcm(a: &Poly<Tower>, b: &Poly<Tower>) -> Result<Poly<Tower>, Undecided> {
    let g = bounded(a.monic_gcd(b))?;
    bounded(bounded(a.exact_quotient(&g))?.checked_mul(b).and_then(|p| p.monic()))
}

/// The normal part of a polynomial in t_j: without its power of t when t is an exp (t is the
/// special one there), all of it otherwise.
fn normal_part(levels: &Levels, j: usize, p: &Poly<Tower>) -> Result<Poly<Tower>, Undecided> {
    match levels.monomial(j) {
        Monomial::Exp(_) => bounded(without_t(p)),
        Monomial::X | Monomial::Log { .. } | Monomial::Atan(_) => Ok(p.clone()),
    }
}

/// q = Π Pⁿ over f's simple normal poles P whose residue n is a positive whole number
/// (Bronstein §6.1, weak normalization): there, y with a pole of order n has Dy and f·y
/// cancel in their poles of order n + 1, so the normal denominator's argument fails; with
/// y = z/q and f − Dq/q, those residues are 0.
fn weak_normalizer(levels: &Levels, j: usize, f: &Tower) -> Result<Poly<Tower>, Undecided> {
    let (num, den) = f.parts(j);
    let normal = normal_part(levels, j, &den)?;
    let unit = Poly::constant(one());
    if normal.degree() == Some(0) {
        return Ok(unit);
    }
    // d₁: the factors of multiplicity 1 (d/gcd(d, d′) has each factor once; those also in
    // gcd(d, d′) have more)
    let repeated = bounded(normal.monic_gcd(&bounded(normal.derivative())?))?;
    let once = bounded(normal.exact_quotient(&repeated))?;
    let d1 = bounded(bounded(once.exact_quotient(&bounded(once.monic_gcd(&repeated))?))?.monic())?;
    if d1.degree() == Some(0) {
        return Ok(unit);
    }
    // f = a₁/d₁ + (the rest over den/d₁): a₁·(den/d₁) ≡ num mod d₁
    let rest = bounded(den.exact_quotient(&d1))?;
    let (a1, _) = bounded(rest.solve_bezout(&d1, &num))?;
    let dd1 = bounded(levels.derivative_poly(j, &d1))?;
    let mut q = unit;
    for n in positive_whole_residues(&a1, &d1, &dd1)? {
        let n_dd = bounded(dd1.checked_scale(&Tower::Number(Rational::integer(i128::from(n)))))?;
        let p = bounded(d1.monic_gcd(&bounded(a1.checked_sub(&n_dd))?))?;
        for _ in 0..n {
            q = bounded(q.checked_mul(&p))?;
        }
    }
    Ok(q)
}

/// The residues of a/d (d square-free, coprime to a) that are positive whole numbers: the
/// roots n of r(z) = res_t(d, a − z·Dd) that are. Found where r is worked out at a point of
/// the tower (each value r(i), i = 0 … deg d, there, then interpolated): a constant root is
/// a root there too; each candidate is then checked exactly.
fn positive_whole_residues(
    a: &Poly<Tower>,
    d: &Poly<Tower>,
    dd: &Poly<Tower>,
) -> Result<Vec<u32>, Undecided> {
    let degree = bounded(d.degree())?;
    let at = |z: i64| -> Result<Tower, Undecided> {
        let g = bounded(
            a.checked_sub(&bounded(dd.checked_scale(&Tower::Number(Rational::integer(i128::from(z)))))?),
        )?;
        if g.is_zero() { Ok(zero()) } else { bounded(d.resultant(&g)) }
    };
    let mut values = Vec::with_capacity(degree + 1);
    for i in 0..=degree {
        values.push(at(bounded(i64::try_from(i).ok())?)?);
    }
    let top = values.iter().map(Tower::level).max().unwrap_or(0).max(1);
    for attempt in 0..POINT_TRIES {
        let p = bounded(point(attempt, top))?;
        let Some(here) = values.iter().map(|v| v.value_at(&p)).collect::<Option<Vec<_>>>() else { continue };
        let points: Vec<(Rational, Rational)> =
            here.into_iter().enumerate().map(|(i, v)| (Rational::integer(i as i128), v)).collect();
        let r = bounded(Poly::interpolate(&points))?;
        if r.is_zero() {
            continue; // a point where every coefficient vanishes
        }
        let mut roots = Vec::new();
        for (factor, _) in bounded(r.factor_trying(TRIAL_LIMIT))?.factors {
            let [c, b] = factor.coeffs() else { continue };
            let root = bounded((-c.clone()).checked_div(b))?;
            let Some(n) = root.to_integer().and_then(|n| n.to_i64()).and_then(|n| u32::try_from(n).ok())
            else {
                continue;
            };
            if n > 0 && n as usize <= MAX_POLY_DEGREE && at(i64::from(n))?.is_zero() {
                roots.push(n);
            }
        }
        return Ok(roots);
    }
    Err(Undecided::TooBig)
}

/// h: every normal pole of z = y·q has its order in h (Bronstein §6.1, the normal
/// denominator). At a normal P where y has a pole of order m ≥ 1, Dy has one of order m + 1;
/// f₁ has none there, or one of order k ≥ 2 (then f₁·y's is m + k, past it), or a simple one
/// whose residue isn't m (weakly normalized): either way the sum has a pole of order m + 1 or
/// m + k, and Σ cᵢgᵢ must too. So m < ord_P(g_d) where f has no pole, m ≤ ord_P(g_d) − k
/// where it has: both at most ord_P of h = lcm(g_d)/gcd(lcm(g_d), f_d), normal parts.
fn normal_denominator(levels: &Levels, j: usize, f: &Tower, gs: &[Tower]) -> Result<Poly<Tower>, Undecided> {
    let mut d_g = Poly::constant(one());
    for g in gs {
        d_g = lcm(&d_g, &normal_part(levels, j, &g.parts(j).1)?)?;
    }
    let d_f = normal_part(levels, j, &f.parts(j).1)?;
    bounded(bounded(d_g.exact_quotient(&bounded(d_g.monic_gcd(&d_f))?))?.monic())
}

/// The valuation at t = 0 of a number of K_j: t's power in its numerator less in its
/// denominator. `None` for 0.
fn valuation(j: usize, x: &Tower) -> Option<i64> {
    if x.is_zero() {
        return None;
    }
    let (num, den) = x.parts(j);
    Some(i64::try_from(t_valuation(&num)).ok()? - i64::try_from(t_valuation(&den)).ok()?)
}

/// m, the most a solution z can have of t⁻¹ (t = e^u, its special place t = 0; Bronstein
/// §6.2). D keeps a Laurent term's order (D(a·tᵏ) = (Da + k·η·a)·tᵏ, not 0 for k ≠ 0), so with
/// φ = ν(f) and ν(z) = −m < 0: φ < 0 makes f·z's order φ − m the lowest, so that's ν(g), and
/// m = φ − ν(g); φ > 0 leaves Dz's, m = −ν(g); φ = 0 too, unless the lowest terms cancel:
/// D(z₋ₘ) + (f(0) − m·η)·z₋ₘ = 0, which needs −f(0) + m·η to be Dz/z in K (`cancellation`).
fn special_bound(levels: &Levels, j: usize, f: &Tower, gs: &[Tower]) -> Result<usize, Undecided> {
    let phi = bounded(valuation(j, f))?;
    let Some(nu_g) = gs.iter().filter_map(|g| valuation(j, g)).min() else { return Ok(0) };
    let m = match phi.cmp(&0) {
        std::cmp::Ordering::Less => phi - nu_g,
        std::cmp::Ordering::Greater => -nu_g,
        std::cmp::Ordering::Equal => {
            let (num, den) = f.parts(j);
            let at_0 = bounded(
                bounded(num.coeffs().first().cloned())?.checked_div(&bounded(den.coeffs().first().cloned())?),
            )?;
            let eta = levels.rate(j);
            let cancels = match cancellation(levels, j - 1, &at_0.negate(), Some(&eta))? {
                // −f(0) − r·η ∈ 𝓛 with r = −m
                Some(r) => whole(&-r).unwrap_or(-1),
                None => -1,
            };
            (-nu_g).max(cancels)
        }
    };
    let m = usize::try_from(m).unwrap_or(0);
    if m > MAX_POLY_DEGREE {
        return Err(Undecided::TooBig);
    }
    Ok(m)
}

/// r as an i64 when it's a whole number.
fn whole(r: &Rational) -> Option<i64> {
    r.to_integer().and_then(|n| n.to_i64())
}

/// The most deg Z can be, for a·DZ + b·Z = Σ cᵢCᵢ (Bronstein §6.3, by the monomial's kind):
/// where the leading terms of a·DZ and b·Z have different degrees, the larger is deg C; where
/// they can cancel, by how (the module's comment for x, limited integration for a ln or atan,
/// `cancellation` for an exp, and for a ln or atan with deg b = deg a, undecided if it can).
fn degree_bound(
    levels: &Levels,
    j: usize,
    a: &Poly<Tower>,
    b: &Poly<Tower>,
    entries: &[Entry],
) -> Result<i64, Undecided> {
    let degree = |p: &Poly<Tower>| p.degree().and_then(|d| i64::try_from(d).ok());
    let (Some(da), Some(db)) = (degree(a), degree(b)) else {
        return Err(Undecided::TooBig); // not reached: b = 0 would solve the homogeneous equation
    };
    let Some(dc) = entries.iter().filter_map(|e| degree(&e.rhs)).max() else { return Ok(0) };
    let alpha = || -> Result<Tower, Undecided> {
        bounded(bounded(b.lead())?.checked_div(&bounded(a.lead())?)).map(|x| x.negate())
    };
    let n = match levels.monomial(j) {
        Monomial::X | Monomial::Log { .. } | Monomial::Atan(_) => {
            if db > da {
                dc - db
            } else if db + 1 < da {
                dc - da + 1
            } else if db + 1 == da {
                // a constant Z_n: n·Z_n·Dt + DZ_(n−1) cancels lc(b)/lc(a)·Z_n when α = −lc(b)/lc(a)
                // is n·Dt + Dv
                let dt = bounded(levels.dt(j))?;
                let cancels = match limited_integration(levels, j - 1, &alpha()?, &dt)? {
                    Some((_, c)) => whole(&c).unwrap_or(-1),
                    None => -1,
                };
                (dc - da + 1).max(cancels)
            } else {
                // lc(a)·DZ_n + lc(b)·Z_n cancels when α is DZ_n/Z_n: not decided here
                if cancellation(levels, j - 1, &alpha()?, None)?.is_some() {
                    return Err(Undecided::Cancellation);
                }
                dc - db
            }
        }
        Monomial::Exp(_) => {
            if db > da {
                dc - db
            } else if db < da {
                dc - da
            } else {
                // lc(a)·(DZ_n + n·η·Z_n) + lc(b)·Z_n cancels when α − n·η is DZ_n/Z_n
                let cancels = match cancellation(levels, j - 1, &alpha()?, Some(&levels.rate(j)))? {
                    Some(r) => whole(&r).unwrap_or(-1),
                    None => -1,
                };
                (dc - db).max(cancels)
            }
        }
    };
    if n > i64::try_from(MAX_POLY_DEGREE).unwrap_or(i64::MAX) {
        return Err(Undecided::TooBig);
    }
    Ok(n.max(0))
}

/// One combination of the right-hand sides on the way: its c (over the g's), what's left of
/// its right-hand side `rhs` for the current equation in W, and Z = α·W + z with W = w so far.
#[derive(Clone)]
struct Entry {
    c: Vec<Rational>,
    rhs: Poly<Tower>,
    z: Poly<Tower>,
    w: Poly<Tower>,
}

/// Σ μₑ·entryₑ.
fn combine(entries: &[Entry], mu: &[Rational]) -> Result<Entry, Undecided> {
    let n = entries.first().map_or(0, |e| e.c.len());
    let mut out = Entry { c: vec![Rational::ZERO; n], rhs: Poly::zero(), z: Poly::zero(), w: Poly::zero() };
    for (m, e) in mu.iter().zip(entries).filter(|(m, _)| !m.is_zero()) {
        for (o, ei) in out.c.iter_mut().zip(&e.c) {
            *o = bounded(o.checked_add(&bounded(m.checked_mul(ei))?))?;
        }
        let k = Tower::Number(m.clone());
        out.rhs = bounded(out.rhs.checked_add(&bounded(e.rhs.checked_scale(&k))?))?;
        out.z = bounded(out.z.checked_add(&bounded(e.z.checked_scale(&k))?))?;
        out.w = bounded(out.w.checked_add(&bounded(e.w.checked_scale(&k))?))?;
    }
    Ok(out)
}

/// The combinations of `entries` (a basis of them) with Σ μₑ·xₑ = 0, x a polynomial in t_j
/// per entry.
fn constrain(j: usize, entries: Vec<Entry>, xs: &[Poly<Tower>]) -> Result<Vec<Entry>, Undecided> {
    if entries.is_empty() || xs.iter().all(Poly::is_zero) {
        return Ok(entries);
    }
    let values = xs.iter().map(|x| bounded(Tower::poly(j, x.clone()))).collect::<Result<Vec<_>, _>>()?;
    let basis = bounded(relations(&values))?;
    basis.iter().map(|mu| combine(&entries, mu)).collect()
}

/// p with y added at tᵏ.
fn with_term(p: &Poly<Tower>, k: usize, y: Tower) -> Result<Poly<Tower>, Undecided> {
    let mut coeffs = vec![zero(); k + 1];
    coeffs[k] = y;
    bounded(p.checked_add(&bounded(Poly::new(coeffs))?))
}

/// A c and its Z, for `solve_polynomial`.
type Solved = (Vec<Rational>, Poly<Tower>);

/// Every (c, Z) with a·DZ + b·Z = Σ cᵢCᵢ and deg Z ≤ n (the module's comment: Risch's
/// reduction while deg a > 0, then division or the cancellation case).
fn solve_polynomial(
    levels: &Levels,
    j: usize,
    mut a: Poly<Tower>,
    mut b: Poly<Tower>,
    mut n: i64,
    mut entries: Vec<Entry>,
) -> Result<Vec<Solved>, Undecided> {
    let mut alpha = Poly::constant(one());
    let finish = |entries: Vec<Entry>, alpha: &Poly<Tower>| -> Result<Vec<Solved>, Undecided> {
        entries
            .into_iter()
            .map(|e| Ok((e.c, bounded(bounded(alpha.checked_mul(&e.w))?.checked_add(&e.z))?)))
            .collect()
    };
    // SPDE (Bronstein §6.4): each round lowers n by deg a
    for _ in 0..=MAX_POLY_DEGREE + 1 {
        if b.is_zero() {
            return Err(Undecided::TooBig); // not reached: the homogeneous equation would have W = 1
        }
        if n < 0 {
            // W = 0: what's left must be
            let rhs: Vec<_> = entries.iter().map(|e| e.rhs.clone()).collect();
            return finish(constrain(j, entries, &rhs)?, &alpha);
        }
        // a and b coprime: what gcd(a, b) divides on the left it must on the right
        let g = bounded(a.monic_gcd(&b))?;
        if g.degree() > Some(0) {
            let remainders = entries
                .iter()
                .map(|e| bounded(e.rhs.div_rem(&g)).map(|(_, r)| r))
                .collect::<Result<Vec<_>, _>>()?;
            entries = constrain(j, entries, &remainders)?;
            for e in &mut entries {
                e.rhs = bounded(e.rhs.exact_quotient(&g))?;
            }
            a = bounded(a.exact_quotient(&g))?;
            b = bounded(b.exact_quotient(&g))?;
        }
        if a.degree() == Some(0) {
            break;
        }
        // Cᵢ = b·rᵢ + a·sᵢ, deg rᵢ < deg a: then a | W − Σ cᵢrᵢ, and W = a·W′ + Σ cᵢrᵢ has
        // a·DW′ + (b + Da)·W′ = Σ cᵢ(sᵢ − Drᵢ)
        for e in &mut entries {
            let (r, s) = if e.rhs.is_zero() {
                (Poly::zero(), Poly::zero())
            } else {
                bounded(b.solve_bezout(&a, &e.rhs))?
            };
            e.rhs = bounded(s.checked_sub(&bounded(levels.derivative_poly(j, &r))?))?;
            e.z = bounded(e.z.checked_add(&bounded(alpha.checked_mul(&r))?))?;
        }
        b = bounded(b.checked_add(&bounded(levels.derivative_poly(j, &a))?))?;
        alpha = bounded(alpha.checked_mul(&a))?;
        n -= bounded(a.degree().and_then(|d| i64::try_from(d).ok()))?;
    }
    if n < 0 {
        let rhs: Vec<_> = entries.iter().map(|e| e.rhs.clone()).collect();
        return finish(constrain(j, entries, &rhs)?, &alpha);
    }
    // a is a number of K: DW + b·W = Σ cᵢCᵢ, divided through
    let lead = bounded(a.lead())?;
    let inverse = bounded(lead.one().checked_div(&lead))?;
    b = bounded(b.checked_scale(&inverse))?;
    for e in &mut entries {
        e.rhs = bounded(e.rhs.checked_scale(&inverse))?;
    }
    let n = bounded(usize::try_from(n).ok())?;
    let db = bounded(b.degree())?;
    if db > 0 {
        entries = no_cancellation(levels, j, &b, n, entries)?;
    } else {
        entries = cancellation_case(levels, j, &bounded(b.lead())?, n, entries)?;
    }
    finish(entries, &alpha)
}

/// DW + b·W = Σ cᵢCᵢ with deg b > 0 (Bronstein §6.5, no cancellation): b·W's degree is past
/// DW's (D doesn't raise it, for these monomials), so W's coefficient of tᵏ is the right side's
/// of t^(k + deg b) over lc(b), from the top; what's left at the end must be 0.
fn no_cancellation(
    levels: &Levels,
    j: usize,
    b: &Poly<Tower>,
    n: usize,
    mut entries: Vec<Entry>,
) -> Result<Vec<Entry>, Undecided> {
    let db = bounded(b.degree())?;
    let lead = bounded(b.lead())?;
    for k in (0..=n).rev() {
        for e in &mut entries {
            let top = e.rhs.coeffs().get(k + db).cloned().unwrap_or(zero());
            if top.is_zero() {
                continue;
            }
            let wk = bounded(top.checked_div(&lead))?;
            let term = with_term(&Poly::zero(), k, wk.clone())?;
            let taken = bounded(
                bounded(levels.derivative_poly(j, &term))?.checked_add(&bounded(b.checked_mul(&term))?),
            )?;
            e.rhs = bounded(e.rhs.checked_sub(&taken))?;
            e.w = with_term(&e.w, k, wk)?;
        }
    }
    let rhs: Vec<_> = entries.iter().map(|e| e.rhs.clone()).collect();
    constrain(j, entries, &rhs)
}

/// DW + b·W = Σ cᵢCᵢ with b in K (Bronstein §6.6, the cancellation case), coefficient by
/// coefficient one level down: for an exp, D(Wₖtᵏ) = (DWₖ + k·η·Wₖ)tᵏ, so DWₖ + (b + k·η)Wₖ = Cₖ;
/// for a ln, atan or x, D(Wₖtᵏ) also gives k·Wₖ·Dt·tᵏ⁻¹, so from the top DWₖ + b·Wₖ =
/// Cₖ − (k + 1)·Dt·Wₖ₊₁. Each is this problem again, with f = b + k·η or b: a logarithmic
/// derivative away from the first f, so with no homogeneous solution either.
fn cancellation_case(
    levels: &Levels,
    j: usize,
    b: &Tower,
    n: usize,
    entries: Vec<Entry>,
) -> Result<Vec<Entry>, Undecided> {
    // the right side's powers past n have no W to meet them
    let high: Vec<Poly<Tower>> = entries
        .iter()
        .map(|e| {
            bounded(Poly::new(
                e.rhs
                    .coeffs()
                    .iter()
                    .enumerate()
                    .map(|(i, c)| if i > n { c.clone() } else { zero() })
                    .collect(),
            ))
        })
        .collect::<Result<_, _>>()?;
    let mut entries = constrain(j, entries, &high)?;
    let exp = matches!(levels.monomial(j), Monomial::Exp(_));
    let dt = bounded(levels.dt(j))?;
    let eta = levels.rate(j);
    let order: Vec<usize> = if exp { (0..=n).collect() } else { (0..=n).rev().collect() };
    for k in order {
        if entries.is_empty() {
            break;
        }
        let mut xs = Vec::with_capacity(entries.len());
        for e in &entries {
            let mut x = e.rhs.coeffs().get(k).cloned().unwrap_or(zero());
            if !exp {
                let above = e.w.coeffs().get(k + 1).cloned().unwrap_or(zero());
                let k1 = bounded(i64::try_from(k + 1).ok())?;
                x = bounded(x.checked_sub(&bounded(bounded(dt.checked_mul(&above))?.times(k1))?))?;
            }
            xs.push(x);
        }
        let f = if exp {
            bounded(b.checked_add(&bounded(eta.times(bounded(i64::try_from(k).ok())?))?))?
        } else {
            b.clone()
        };
        if xs.iter().all(Tower::is_zero) {
            continue; // Wₖ = 0, the only solution (no homogeneous one)
        }
        let solutions = prde(levels, j - 1, &f, &xs)?;
        let mut next = Vec::with_capacity(solutions.len());
        for s in solutions {
            let mut e = combine(&entries, &s.c)?;
            e.w = with_term(&e.w, k, s.b)?;
            next.push(e);
        }
        entries = next;
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    fn div(a: &Tower, b: &Tower) -> Tower {
        a.checked_div(b).unwrap()
    }

    /// y with Dy + f·y = g, `None` when there's none.
    fn rde(levels: &Levels, j: usize, f: &Tower, g: &Tower) -> Option<Tower> {
        let solutions = prde(levels, j, f, std::slice::from_ref(g)).unwrap();
        let s = solutions.into_iter().find(|s| !s.c[0].is_zero())?;
        Some(div(&s.b, &Tower::Number(s.c[0].clone())))
    }

    #[test]
    fn over_q_of_x() {
        let levels = Levels::new("x");
        let x = Tower::symbol(1);
        let two_x = x.times(2).unwrap();
        let x2 = x.checked_mul(&x).unwrap();
        // y′ + 2x·y = 1: none (∫ e^(x²))
        assert_eq!(rde(&levels, 1, &two_x, &q(1)), None);
        // y′ + y = 1/x, 1/(x + 1): none (∫ eˣ/x, ∫ eˣ/(x + 1))
        assert_eq!(rde(&levels, 1, &q(1), &div(&q(1), &x)), None);
        assert_eq!(rde(&levels, 1, &q(1), &div(&q(1), &x.checked_add(&q(1)).unwrap())), None);
        // y′ − y/x² = x²: none (∫ x²·e^(1/x))
        assert_eq!(rde(&levels, 1, &div(&q(-1), &x2), &x2), None);
        // y′ − y/x² = −1/x²: y = 1, a constant (the property test's find)
        assert_eq!(rde(&levels, 1, &div(&q(-1), &x2), &div(&q(-1), &x2)), Some(q(1)));
        // y′ + 2x·y = 2 − 1/x²: y = 1/x (∫ = e^(x²)/x)
        let g = q(2).checked_sub(&div(&q(1), &x2)).unwrap();
        assert_eq!(rde(&levels, 1, &two_x, &g), Some(div(&q(1), &x)));
        // y′ + y = x²: y = x² − 2x + 2
        let expected = x2.checked_sub(&two_x).unwrap().checked_add(&q(2)).unwrap();
        assert_eq!(rde(&levels, 1, &q(1), &x2), Some(expected));
        // y′ + 2x·y = D(x/(x + 1)) + 2x²/(x + 1): y = x/(x + 1)
        let y = div(&x, &x.checked_add(&q(1)).unwrap());
        let g = levels.derivative(&y).unwrap().checked_add(&two_x.checked_mul(&y).unwrap()).unwrap();
        assert_eq!(rde(&levels, 1, &two_x, &g), Some(y));
    }

    #[test]
    fn weak_normalization_over_a_log() {
        // t = ln x, e^(x + ln x) is x·eˣ, new when eˣ isn't there: y′ + (1 + 1/x)·y = 1 has
        // y = 1 − 1/x, a pole at 0 that 1 doesn't have (residue 1 of f)
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let ln = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let f = q(1).checked_add(&div(&q(1), &x)).unwrap();
        let y = rde(&levels, ln, &f, &q(1)).unwrap();
        assert_eq!(y, q(1).checked_sub(&div(&q(1), &x)).unwrap());
    }

    #[test]
    fn over_an_exp() {
        // ℚ(x, eˣ): y′ + (eˣ + 1)·y = 1 has y = e^(−x) (∫ e^(eˣ + x) = e^(eˣ)), a special
        // denominator with the lowest terms cancelling (f(0) = 1 = η)
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let e = levels.push(Monomial::Exp(x.clone())).unwrap();
        let t = Tower::symbol(e);
        let f = t.checked_add(&q(1)).unwrap();
        assert_eq!(rde(&levels, e, &f, &q(1)), Some(div(&q(1), &t)));
        // y′ + eˣ·y = 1: none (∫ e^(eˣ))
        assert_eq!(rde(&levels, e, &t, &q(1)), None);
        // y′ + eˣ·y = eˣ: y = 1 (∫ eˣ·e^(eˣ))
        assert_eq!(rde(&levels, e, &t, &t), Some(q(1)));
        // over a ln: y′ + y = ln x: none (∫ eˣ·ln x), y′ + y = ln x + 1/x: y = ln x
        let mut levels = Levels::new("x");
        let ln = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let l = Tower::symbol(ln);
        assert_eq!(rde(&levels, ln, &q(1), &l), None);
        assert_eq!(rde(&levels, ln, &q(1), &l.checked_add(&div(&q(1), &x)).unwrap()), Some(l));
    }
}
