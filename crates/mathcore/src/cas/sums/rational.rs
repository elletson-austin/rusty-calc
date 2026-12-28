//! The sums `sums.rs` splits by term don't reach (analysis.md, "Closed forms for sums"):
//! P(k)·rᵏ, by the antidifference Q(k)·rᵏ, and rational functions of k that telescope.

use std::collections::BTreeMap;

use super::*;
use crate::cas::apart::MAX_APART_DEGREE;
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::poly::Poly;
use crate::cas::simplify::simplify;

/// The most the roots of one class (those a whole number apart) may be from each other.
const MAX_ROOT_SPREAD: i64 = 32;

/// P(k)·rᵏ: P's coefficients, lowest first, and r (1 for a polynomial).
struct Weighted {
    p: Vec<Expr>,
    r: Expr,
}

/// `e` with nothing left to simplify, its conditions with it.
fn simplified(e: Expr) -> Expr {
    simplify(&e).to_expr()
}

fn number(q: Rational) -> Expr {
    Expr::Num(Number::Exact(q))
}

/// `e` as P(var)·r^var, P of degree at most `MAX_POWER` with coefficients free of var, and r
/// free of it. `None` for any other shape.
fn weighted(e: &Expr, var: &Var) -> Option<Weighted> {
    let plain = |p: Vec<Expr>| Some(Weighted { p, r: Expr::int(1) });
    if !depends(e, var) {
        return plain(vec![e.clone()]);
    }
    match e {
        Expr::Var(_) => plain(vec![Expr::int(0), Expr::int(1)]),
        Expr::Neg(a) => {
            let a = weighted(a, var)?;
            Some(Weighted { p: a.p.into_iter().map(Expr::negate).collect(), r: a.r })
        }
        Expr::Bin(op @ (BinOp::Add | BinOp::Sub), a, b) => {
            let (a, b) = (weighted(a, var)?, weighted(b, var)?);
            if a.r != b.r {
                return None;
            }
            let mut p = a.p;
            for (i, c) in b.p.into_iter().enumerate() {
                let c = if *op == BinOp::Sub { Expr::negate(c) } else { c };
                match p.get_mut(i) {
                    Some(slot) => *slot = add(slot.clone(), c),
                    None => p.push(c),
                }
            }
            Some(Weighted { p, r: a.r })
        }
        Expr::Bin(BinOp::Mul, a, b) => times(weighted(a, var)?, weighted(b, var)?),
        Expr::Bin(BinOp::Div, a, b) => {
            let (a, b) = (weighted(a, var)?, weighted(b, var)?);
            let [below] = &b.p[..] else { return None };
            let inverse = Weighted { p: vec![div(Expr::int(1), below.clone())], r: ratio(Expr::int(1), b.r) };
            times(a, inverse)
        }
        Expr::Bin(BinOp::Pow, base, exponent) if !depends(base, var) => {
            exponential(base.as_ref(), exponent, var)
        }
        Expr::Bin(BinOp::Pow, base, exponent) => {
            let n = whole_exponent(exponent)?;
            let base = weighted(base, var)?;
            let mut all = Weighted { p: vec![Expr::int(1)], r: Expr::int(1) };
            for _ in 0..n {
                all = times(all, Weighted { p: base.p.clone(), r: base.r.clone() })?;
            }
            Some(all)
        }
        Expr::Call(Func::Exp, u) => exponential(&Expr::Const(Constant::E), u, var),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// r·s, written as the other when one is 1.
fn ratio_times(r: Expr, s: Expr) -> Expr {
    if r == Expr::int(1) {
        s
    } else if s == Expr::int(1) {
        r
    } else {
        mul(r, s)
    }
}

/// r/s, r when s is 1.
fn ratio(r: Expr, s: Expr) -> Expr {
    if s == Expr::int(1) { r } else { div(r, s) }
}

fn times(a: Weighted, b: Weighted) -> Option<Weighted> {
    let degree = a.p.len() + b.p.len() - 2;
    if degree > MAX_POWER as usize {
        return None;
    }
    let mut p = vec![None::<Expr>; degree + 1];
    for (i, x) in a.p.iter().enumerate() {
        for (j, y) in b.p.iter().enumerate() {
            if *x == Expr::int(0) || *y == Expr::int(0) {
                continue;
            }
            let term = ratio_times(x.clone(), y.clone());
            p[i + j] = Some(match p[i + j].take() {
                Some(sum) => add(sum, term),
                None => term,
            });
        }
    }
    let p = p.into_iter().map(|c| c.unwrap_or_else(|| Expr::int(0))).collect();
    Some(Weighted { p, r: ratio_times(a.r, b.r) })
}

/// base^(c₁·var + c₀) as base^c₀ times (base^c₁)^var.
fn exponential(base: &Expr, exponent: &Expr, var: &Var) -> Option<Weighted> {
    let u = weighted(exponent, var)?;
    if u.r != Expr::int(1) || u.p.len() > 2 {
        return None;
    }
    let power = |c: &Expr| pow(base.clone(), c.clone());
    let constant = u.p.first()?;
    let coefficient = if *constant == Expr::int(0) { Expr::int(1) } else { power(constant) };
    let r = match u.p.get(1) {
        Some(c) if *c == Expr::int(1) => base.clone(),
        Some(c) => power(c),
        None => Expr::int(1),
    };
    Some(Weighted { p: vec![coefficient], r })
}

/// Σ_{k=first}^{last} P(k)·rᵏ for a term of that shape: Faulhaber's formula at r = 1, and
/// otherwise Q(last)·r^(last+1) − Q(first−1)·r^first, where r·Q(k) − Q(k−1) is P(k)·... the
/// coefficients found from the highest down: (r − 1)·qⱼ = pⱼ + Σ_{i>j} C(i, j)(−1)^(i−j) qᵢ.
pub(super) fn weighted_sum(term: &Expr, var: &Var, first: &Expr, last: &Expr) -> Option<Expr> {
    let Weighted { mut p, r } = weighted(term, var)?;
    let r = simplified(r);
    while p.len() > 1 && simplified(p[p.len() - 1].clone()) == Expr::int(0) {
        p.pop();
    }
    if r == Expr::int(1) {
        let terms = p.into_iter().enumerate().filter_map(|(j, c)| {
            let c = simplified(c);
            let j = u32::try_from(j).ok()?;
            (c != Expr::int(0)).then(|| coefficient(c, power_sum(j, first, last)))
        });
        return Some(sum_all(terms.collect()));
    }
    if r == Expr::int(0) {
        return None;
    }
    let table = pascal(p.len());
    let below = sub(r.clone(), Expr::int(1));
    let mut q = vec![Expr::int(0); p.len()];
    for j in (0..p.len()).rev() {
        let mut top = p[j].clone();
        for i in j + 1..p.len() {
            let c = Rational::from(table[i][j].clone());
            let c = if (i - j) % 2 == 1 { -&c } else { c };
            top = add(top, mul(number(c), q[i].clone()));
        }
        q[j] = simplified(div(top, below.clone()));
    }
    let at = |x: &Expr| {
        let terms = q.iter().enumerate().filter(|(_, c)| **c != Expr::int(0)).map(|(j, c)| {
            let j = i64::try_from(j).unwrap_or(0);
            if j == 0 {
                c.clone()
            } else if j == 1 {
                coefficient(c.clone(), x.clone())
            } else {
                coefficient(c.clone(), pow(x.clone(), Expr::int(j)))
            }
        });
        sum_all(terms.collect())
    };
    let upper = mul(at(last), pow(r.clone(), add(last.clone(), Expr::int(1))));
    let before = simplified(sub(first.clone(), Expr::int(1)));
    Some(sub(upper, mul(at(&before), pow(r.clone(), first.clone()))))
}

/// The denominators written in `e`: what's below a division and under a negative power.
fn denominators<'a>(e: &'a Expr, into: &mut Vec<&'a Expr>) {
    if let Expr::Bin(BinOp::Div, _, b) = e {
        into.push(b);
    }
    if let Expr::Bin(BinOp::Pow, b, k) = e
        && (matches!(&**k, Expr::Num(n) if n.is_negative()) || matches!(&**k, Expr::Neg(_)))
    {
        into.push(b);
    }
    for child in children(e) {
        denominators(child, into);
    }
}

/// The roots of `q` when it splits into distinct linear factors over the fractions.
fn roots(q: &Poly) -> Option<Vec<Rational>> {
    q.factor()?
        .factors
        .iter()
        .map(|(f, k)| {
            let ([c0, c1], 1) = (f.coeffs(), *k) else { return None };
            (-c0).checked_div(c1)
        })
        .collect()
}

/// Σ_{k=first}^{last} f(k) for a rational f whose denominator splits into distinct linear
/// factors, where the partial fractions of roots a whole number apart add to 0, and `first`
/// is an exact number past every root. Then the sum telescopes: with t the largest root of a
/// class and t − d another, Σ 1/(k − t + d) is Σ 1/(k − t) and d terms at each end.
pub(super) fn telescoping(f: &Expr, var: &Var, first: &Expr, last: &Expr) -> Option<Expr> {
    let Expr::Num(Number::Exact(first)) = simplify(first).expr else { return None };
    let x = Canon::of(&Expr::Var(var.clone()))?;
    let poly = |c: &Canon| Poly::of(c, &x);
    // what was written below, before anything cancels: a term with no value stays a sum
    let mut written = Vec::new();
    denominators(f, &mut written);
    for d in written {
        let d = poly(&Canon::of(d)?.expanded().ok()?)?;
        if d.degree()? == 0 {
            continue;
        }
        for (factor, _) in &d.factor()?.factors {
            let [c0, c1] = factor.coeffs() else { return None };
            if (-c0).checked_div(c1)? >= first {
                return None;
            }
        }
    }
    let (top, bottom) = over_one_denominator(&Canon::of(f)?)?;
    let (top, bottom) = (poly(&top)?, poly(&bottom)?);
    if bottom.degree()? == 0 || bottom.degree()? > MAX_APART_DEGREE {
        return None;
    }
    let common = top.gcd(&bottom)?;
    let (top, bottom) = (top.div_rem(&common)?.0, bottom.div_rem(&common)?.0);
    let (whole, rest) = top.div_rem(&bottom)?;
    let at_bottom = roots(&bottom)?;
    if at_bottom.iter().any(|a| *a >= first) {
        return None;
    }
    // the polynomial part, by Faulhaber
    let mut terms = Vec::new();
    for (j, c) in whole.coeffs().iter().enumerate() {
        let j = u32::try_from(j).ok().filter(|j| *j <= MAX_POWER)?;
        if !c.is_zero() {
            terms.push(coefficient(number(c.clone()), power_sum(j, &number(first.clone()), last)));
        }
    }
    // each root's residue, by the class it's in (its distance above a whole number)
    let slope = bottom.derivative()?;
    let mut classes: BTreeMap<Rational, Vec<(Rational, Rational)>> = BTreeMap::new();
    for a in at_bottom {
        let residue = rest.eval(&a)?.checked_div(&slope.eval(&a)?)?;
        let fraction = a.checked_sub(&Rational::from(a.floor()?))?;
        classes.entry(fraction).or_default().push((a, residue));
    }
    let mut constant = Rational::ZERO;
    for class in classes.into_values() {
        let t = class.iter().map(|(a, _)| a.clone()).max()?;
        let mut total = Rational::ZERO;
        let mut apart = Vec::new();
        for (a, residue) in &class {
            total = total.checked_add(residue)?;
            let d = t.checked_sub(a)?.to_integer()?.to_i64()?;
            if d > MAX_ROOT_SPREAD {
                return None;
            }
            apart.push((d, residue.clone()));
        }
        if !total.is_zero() {
            return None;
        }
        let most = apart.iter().map(|(d, _)| *d).max()?;
        for j in 1..=most {
            let mut c = Rational::ZERO;
            for (d, residue) in &apart {
                if *d >= j {
                    c = c.checked_add(residue)?;
                }
            }
            if c.is_zero() {
                continue;
            }
            let shift = Rational::integer(i128::from(j)).checked_sub(&t)?;
            let upper = if shift.is_zero() { last.clone() } else { add(last.clone(), number(shift.clone())) };
            terms.push(div(number(c.clone()), upper));
            let lower = first.checked_add(&shift)?.checked_sub(&Rational::ONE)?;
            constant = constant.checked_sub(&c.checked_div(&lower)?)?;
        }
    }
    if !constant.is_zero() {
        terms.push(number(constant));
    }
    Some(sum_all(terms))
}
