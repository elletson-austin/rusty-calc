//! An equation that is a polynomial in one function of x (C4n, docs/design/cas/
//! c4-solving.md): the function is called t, the polynomial in t solved, and each t = tᵢ
//! undone as C4d undoes it.
//!
//! ```text
//! e^(2x) − 3e^x + 2 = 0     t = e^x             t² − 3t + 2 = 0       x = 0 or ln(2)
//! e^(1−x) + e^x = 3         t = e^x             t² − 3t + e = 0       (none real)
//! cos(x)² = sin(x) + 1      t = sin(x)          cos² = 1 − t²         families
//! sin(x) = cos(x)           t = tan(x)          t − 1 = 0             x = π/4 + πn
//! sqrt(x + 1) = x           t = sqrt(x + 1)     t = t² − 1            x = t² − 1, t ≥ 0
//! ```
//!
//! t is b^w for one base b known positive (every exponent a whole multiple of w plus a
//! constant; bases that are powers of one number are that number, `bases.rs`), sin or cos
//! of one argument (with sin² + cos² = 1, and a·sin + b·cos = 0 through tan), tan or ln of
//! one argument, or the square root of something linear in x, where x itself is then a
//! polynomial in t. Anything else with x in it beside t isn't this. Sines and cosines of
//! several multiples of one angle, and a·sin + b·cos = c, are in `angles.rs`.

mod angles;
mod bases;
mod harmonic;

use crate::cas::calculus::substitute;
use crate::cas::canon::{Canon, expand};
use crate::cas::isolate::coefficients::coefficients_of;
use crate::cas::isolate::isolate;
use crate::cas::join::in_order;
use crate::cas::poly::MAX_POLY_DEGREE;
use crate::cas::simplify::{decided, domain, simplify};
use crate::cas::solve::{Solutions, solve_plain, take_cases, unguarded};
use crate::exact::{Integer, Rational};
use crate::lang::cause::Cause;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, free_vars};
use crate::lang::number::Number;
use crate::lang::verdict::{Stop, Stopped};

/// The equation `top` = 0 (over one denominator, x in it through one function) solved;
/// `None` when it isn't that shape. `conditions` are the domain's, checked at each root.
pub(crate) fn by_one_function(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let Some(terms) = read(top, x) else { return Ok(None) };
    let terms = bases::over_one_base(terms);
    if let Some(in_t) = as_polynomial(&terms, x)
        && let Some(found) = solved_in_t(&in_t, x, conditions)?
    {
        return Ok(Some(found));
    }
    angles::by_angles(&terms, x, conditions)
}

/// A function of x that may be t.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Atom {
    /// base^exponent, x in the exponent.
    Power {
        base: Expr,
        exponent: Expr,
    },
    /// x itself.
    Unknown,
    Sin(Expr),
    Cos(Expr),
    Tan(Expr),
    Ln(Expr),
    Sqrt(Expr),
}

/// One term: a factor free of x, times the atoms with x in them to their powers.
#[derive(Debug)]
pub(crate) struct Term {
    pub coefficient: Expr,
    pub atoms: Vec<(Atom, i64)>,
}

/// The terms of `top`; `None` when x is in some factor that is no `Atom`.
pub(crate) fn read(top: &Canon, x: &str) -> Option<Vec<Term>> {
    let mut terms = Vec::new();
    for (number, factors) in top.term_views() {
        let mut term = Term { coefficient: Expr::Num(number), atoms: Vec::new() };
        for (factor, k) in factors {
            let e = factor.to_expr()?;
            if !free_vars(&e).contains(x) {
                let power = if k == 1 { e } else { Expr::bin(BinOp::Pow, e, Expr::int(k)) };
                term.coefficient = times(term.coefficient, power);
                continue;
            }
            let (atom, k) = match e {
                Expr::Var(name) if name == x => (Atom::Unknown, k),
                Expr::Call(Func::Sin, v) => (Atom::Sin(*v), k),
                Expr::Call(Func::Cos, v) => (Atom::Cos(*v), k),
                Expr::Call(Func::Tan, v) => (Atom::Tan(*v), k),
                Expr::Call(Func::Ln | Func::Log, v) => (Atom::Ln(*v), k),
                Expr::Call(Func::Sqrt, v) => (Atom::Sqrt(*v), k),
                Expr::Call(Func::Exp, w) => (power_of(Expr::Const(Constant::E), *w, x)?, k),
                Expr::Bin(BinOp::Pow, b, w) => (power_of(*b, *w, x)?, k),
                // 1/b^w
                Expr::Bin(BinOp::Div, one, under) if one == Box::new(Expr::int(1)) => match *under {
                    Expr::Bin(BinOp::Pow, b, w) => (power_of(*b, Expr::Neg(w), x)?, k),
                    _other => return None,
                },
                _other => return None,
            };
            if k < 1 && !matches!(atom, Atom::Power { .. }) {
                return None;
            }
            term.atoms.push((atom, k));
        }
        terms.push(term);
    }
    Some(terms)
}

/// base^exponent as an atom, for a base free of x and known positive, x in the exponent.
fn power_of(base: Expr, exponent: Expr, x: &str) -> Option<Atom> {
    let positive = Condition::Compare {
        sides: vec![base.clone(), Expr::int(0)],
        ops: vec![crate::lang::expr::Rel::Greater],
    };
    let not_one = Condition::NonZero(Expr::bin(BinOp::Sub, base.clone(), Expr::int(1)));
    (!free_vars(&base).contains(x) && decided(&positive) == Some(true) && decided(&not_one) == Some(true))
        .then_some(Atom::Power { base, exponent })
}

/// The equation as Σ coefficient·tᵈ = 0, with what t is.
struct InT {
    t: Expr,
    /// (d, coefficient) for each term, the coefficient free of x and of t's name.
    terms: Vec<(i64, Expr)>,
    /// The polynomial's variable, a name the coefficients don't use.
    name: String,
}

impl InT {
    fn new(t: Expr, x: &str, terms: Vec<(i64, Expr)>) -> InT {
        let mut name = "t".to_string();
        while name == x || terms.iter().any(|(_, c)| free_vars(c).contains(&name)) {
            name.push('\'');
        }
        InT { t, terms, name }
    }

    /// Σ coefficient·nameᵈ.
    fn polynomial(&self) -> Expr {
        let var = Expr::var(&self.name);
        let terms = self.terms.iter().map(|(d, c)| match d {
            0 => c.clone(),
            1 => times(c.clone(), var.clone()),
            d => times(c.clone(), Expr::bin(BinOp::Pow, var.clone(), Expr::int(*d))),
        });
        balanced_sum(terms.collect())
    }
}

/// The terms as a polynomial in one t, if they are one.
fn as_polynomial(terms: &[Term], x: &str) -> Option<InT> {
    let atoms = || terms.iter().flat_map(|t| t.atoms.iter().map(|(a, _)| a));
    if atoms().any(|a| matches!(a, Atom::Power { .. })) {
        in_power(terms, x)
    } else if atoms().any(|a| matches!(a, Atom::Sqrt(_))) {
        in_root(terms, x)
    } else if atoms().any(|a| matches!(a, Atom::Tan(_) | Atom::Ln(_))) {
        in_call(terms, x)
    } else {
        in_wave(terms, x)
    }
}

/// t = b^w: each term's exponent is d·w + a constant, d whole.
fn in_power(terms: &[Term], x: &str) -> Option<InT> {
    let mut base: Option<&Expr> = None;
    // each term's (the part of its exponent with x, the rest)
    let mut exponents: Vec<(Canon, Expr)> = Vec::new();
    for term in terms {
        let mut exponent = Expr::int(0);
        for (atom, k) in &term.atoms {
            let Atom::Power { base: b, exponent: w } = atom else { return None };
            if base.is_some_and(|base| base != b) {
                return None;
            }
            base = Some(b);
            exponent = Expr::bin(BinOp::Add, exponent, times(Expr::int(*k), w.clone()));
        }
        let all = Canon::of(&expand(&exponent).ok()?)?;
        let (mut with, mut without) = (Vec::new(), Expr::int(0));
        for (number, factors) in all.term_views() {
            let part = Canon::product(number, &factors)?;
            let e = part.to_expr()?;
            if free_vars(&e).contains(x) {
                with.push(part);
            } else {
                without = Expr::bin(BinOp::Add, without, e);
            }
        }
        exponents.push((Canon::sum(&with)?, simplify(&without).expr));
    }
    let base = base?.clone();
    // every part with x a rational multiple of the first
    let parts: Vec<Canon> = exponents.iter().map(|(u, _)| u.clone()).collect();
    let (w, degrees) = multiples(&parts)?;
    let low = degrees.iter().copied().min()?;
    let mut in_t = Vec::new();
    for ((term, d), (_, constant)) in terms.iter().zip(degrees).zip(&exponents) {
        let d = d.checked_sub(low)?;
        if d > i64::try_from(MAX_POLY_DEGREE).ok()? {
            return None;
        }
        let mut coefficient = term.coefficient.clone();
        if *constant != Expr::int(0) {
            coefficient = times(coefficient, Expr::bin(BinOp::Pow, base.clone(), constant.clone()));
        }
        in_t.push((d, coefficient));
    }
    Some(InT::new(Expr::bin(BinOp::Pow, base, w), x, in_t))
}

/// The largest w that every one of `parts` is a whole multiple of (w's first coefficient
/// positive), and those multiples; `None` when they aren't rational multiples of each
/// other, or all are 0.
fn multiples(parts: &[Canon]) -> Option<(Expr, Vec<i64>)> {
    let zero = Canon::of(&Expr::int(0))?;
    let first = parts.iter().find(|u| **u != zero)?;
    let lead = |u: &Canon| match u.term_views().first() {
        Some((Number::Exact(q), _)) => Some(q.clone()),
        Some((Number::Approx(_), _)) | None => None,
    };
    let mut ratios = Vec::new();
    for u in parts {
        if *u == zero {
            ratios.push(Rational::ZERO);
            continue;
        }
        let ratio = lead(u)?.checked_div(&lead(first)?)?;
        let scaled: Vec<Canon> = first
            .term_views()
            .into_iter()
            .map(|(n, factors)| {
                let Number::Exact(q) = n else { return None };
                Canon::product(Number::Exact(q.checked_mul(&ratio)?), &factors)
            })
            .collect::<Option<_>>()?;
        if Canon::sum(&scaled)? != *u {
            return None;
        }
        ratios.push(ratio);
    }
    // the largest step that every ratio is a whole number of, so w = step·first
    let (mut over, mut under) = (Integer::from(0i64), Integer::ONE);
    for r in &ratios {
        over = over.gcd(r.numer());
        under = under.checked_lcm(r.denom())?;
    }
    let mut step = Rational::from(over).checked_div(&Rational::from(under))?;
    // w with a positive first coefficient: e^x, not e^(-x)
    if lead(first)?.signum() < 0 {
        step = -&step;
    }
    let mut degrees = Vec::new();
    for r in &ratios {
        degrees.push(r.checked_div(&step)?.to_integer()?.to_i64()?);
    }
    let w = simplify(&times(Expr::Num(Number::Exact(step)), first.to_expr()?)).expr;
    Some((w, degrees))
}

/// t = tan(v) or ln(v), the only atom in any term.
fn in_call(terms: &[Term], x: &str) -> Option<InT> {
    let mut t: Option<&Atom> = None;
    let mut in_t = Vec::new();
    for term in terms {
        let mut degree = 0i64;
        for (atom, k) in &term.atoms {
            if t.is_some_and(|t| t != atom) {
                return None;
            }
            t = Some(atom);
            degree = degree.checked_add(*k)?;
        }
        if degree > i64::try_from(MAX_POLY_DEGREE).ok()? {
            return None;
        }
        in_t.push((degree, term.coefficient.clone()));
    }
    let t = match t? {
        Atom::Tan(v) => Expr::call(Func::Tan, v.clone()),
        Atom::Ln(v) => Expr::call(Func::Ln, v.clone()),
        Atom::Power { .. } | Atom::Unknown | Atom::Sin(_) | Atom::Cos(_) | Atom::Sqrt(_) => return None,
    };
    Some(InT::new(t, x, in_t))
}

/// t = sqrt(a·x + b): the other places x stands are x = (t² − b)/a.
fn in_root(terms: &[Term], x: &str) -> Option<InT> {
    let under = terms.iter().flat_map(|t| &t.atoms).find_map(|(a, _)| match a {
        Atom::Sqrt(u) => Some(u),
        Atom::Power { .. } | Atom::Unknown | Atom::Sin(_) | Atom::Cos(_) | Atom::Tan(_) | Atom::Ln(_) => None,
    })?;
    let unknown = Canon::of(&Expr::var(x))?;
    let line = coefficients_of(&Canon::of(under)?, &unknown, x).ok()??;
    let [b, a] = line.as_slice() else { return None };
    let (b, a) = (b.to_expr()?, a.to_expr()?);
    if decided(&Condition::NonZero(a.clone())) != Some(true) {
        return None;
    }
    let mut polynomial = Vec::new();
    for term in terms {
        let (mut in_t, mut xs) = (0, 0);
        for (atom, k) in &term.atoms {
            match atom {
                Atom::Sqrt(u) if u == under => in_t += k,
                Atom::Unknown => xs += k,
                Atom::Sqrt(_)
                | Atom::Power { .. }
                | Atom::Sin(_)
                | Atom::Cos(_)
                | Atom::Tan(_)
                | Atom::Ln(_) => return None,
            }
        }
        polynomial.push((in_t, xs, term.coefficient.clone()));
    }
    // each term tʲ·((t² − b)/a)ᵏ, multiplied out in a name of its own
    let t = "t''''";
    let square = Expr::bin(BinOp::Pow, Expr::var(t), Expr::int(2));
    let x_in_t = Expr::bin(BinOp::Div, Expr::bin(BinOp::Sub, square, b), a);
    let mut sum = Vec::new();
    for (j, k, coefficient) in polynomial {
        if k > 32 || j > 64 {
            return None;
        }
        let mut product = times(coefficient, Expr::bin(BinOp::Pow, Expr::var(t), Expr::int(j)));
        product = times(product, Expr::bin(BinOp::Pow, x_in_t.clone(), Expr::int(k)));
        sum.push(product);
    }
    let canon = Canon::of(&balanced_sum(sum))?.expanded_on_top().ok()?;
    let by_degree = coefficients_of(&canon, &Canon::of(&Expr::var(t))?, t).ok()??;
    let mut in_t = Vec::new();
    for (d, c) in by_degree.iter().enumerate() {
        in_t.push((i64::try_from(d).ok()?, c.to_expr()?));
    }
    Some(InT::new(Expr::call(Func::Sqrt, under.clone()), x, in_t))
}

/// t = sin(v) or cos(v), or tan(v) for a·sin(v) + b·cos(v) = 0.
fn in_wave(terms: &[Term], x: &str) -> Option<InT> {
    let mut argument: Option<&Expr> = None;
    // each term's powers of sin and cos
    let mut powers: Vec<(i64, i64, &Expr)> = Vec::new();
    for term in terms {
        let (mut s, mut c) = (0i64, 0i64);
        for (atom, k) in &term.atoms {
            let (v, power) = match atom {
                Atom::Sin(v) => (v, &mut s),
                Atom::Cos(v) => (v, &mut c),
                Atom::Unknown | Atom::Power { .. } | Atom::Sqrt(_) | Atom::Tan(_) | Atom::Ln(_) => {
                    return None;
                }
            };
            if argument.is_some_and(|a| a != v) {
                return None;
            }
            argument = Some(v);
            *power = power.checked_add(*k)?;
        }
        if s > 64 || c > 64 {
            return None;
        }
        powers.push((s, c, &term.coefficient));
    }
    let v = argument?.clone();
    let one_of = |sine: bool| -> Option<InT> {
        let f = if sine { Func::Sin } else { Func::Cos };
        let mut in_t = Vec::new();
        for &(s, c, coefficient) in &powers {
            let (own, other) = if sine { (s, c) } else { (c, s) };
            if other % 2 != 0 {
                return None;
            }
            // other² = 1 − t², multiplied out by the binomial theorem
            let half = other / 2;
            let mut binomial = 1i128;
            for i in 0..=half {
                let signed = if i % 2 == 0 { binomial } else { -binomial };
                let n = Expr::Num(Number::Exact(Rational::integer(signed)));
                in_t.push((own + 2 * i, times(n, coefficient.clone())));
                binomial = binomial.checked_mul(i128::from(half - i))? / i128::from(i + 1);
            }
        }
        Some(InT::new(Expr::call(f, v.clone()), x, in_t))
    };
    if let Some(found) = one_of(true).or_else(|| one_of(false)) {
        return Some(found);
    }
    // a·sin(v) + b·cos(v) = 0: cos(v) = 0 would need sin(v) = 0 too, so tan(v) = −b/a
    if !powers.iter().all(|&(s, c, _)| (s, c) == (1, 0) || (s, c) == (0, 1)) {
        return None;
    }
    let in_t = powers.iter().map(|&(s, _, coefficient)| (s, coefficient.clone())).collect();
    Some(InT::new(Expr::call(Func::Tan, v), x, in_t))
}

/// The polynomial in t solved, and t = each root undone.
fn solved_in_t(in_t: &InT, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let t_found = match solve_plain(&in_t.polynomial(), &Expr::int(0), &in_t.name) {
        Ok(found) => found,
        // no method for this polynomial (letters at degree 3, approximate numbers): the
        // equation as it was written is what's refused
        Err(Stop::CantTell(_)) => return Ok(None),
        Err(error @ Stop::Error(_)) => return Err(error),
    };
    let mut solutions = Solutions::none(x);
    // (a polynomial in t has no domain to make a span of)
    if t_found.everything.is_some() || !t_found.intervals.is_empty() {
        solutions.every(conditions.to_vec());
        return Ok(Some(solutions));
    }
    // t may have values no real x gives, and complex ones weren't looked for: nothing
    // listed is not "no solutions", only none real
    solutions.not_real = true;
    for factor in &t_found.unsolved {
        solutions.unsolved.push(substitute(factor, &in_t.name, &in_t.t)?);
    }
    // tan(v) and ln(v) are defined wherever x was found by undoing them
    let tan_or_ln = matches!(in_t.t, Expr::Call(Func::Tan | Func::Ln, _));
    let by_construction = if tan_or_ln { domain(&in_t.t).unwrap_or_default() } else { Vec::new() };
    let conditions: Vec<Condition> =
        conditions.iter().filter(|c| !by_construction.contains(c)).cloned().collect();
    for root in t_found.roots {
        let (value, own) = unguarded(root);
        let Some(mut found) = isolate(&in_t.t, &value, x)? else { return Ok(None) };
        solutions.unlisted_non_real |= found.unlisted_non_real;
        let mut checked = conditions.clone();
        checked.append(&mut found.guards);
        take_cases(found, x, &checked, &own, &mut solutions)?;
    }
    // ln(1 - x) falls, and ln(x^2) goes both ways: by value, not by t
    if tan_or_ln {
        solutions.roots = in_order(std::mem::take(&mut solutions.roots));
    }
    if solutions.families.len() > crate::cas::isolate::MAX_CASES
        || solutions.roots.len() > crate::cas::isolate::MAX_CASES
    {
        return Err(Cause::TooManySolveCases.into());
    }
    Ok(Some(solutions))
}

/// The parts added in order, as a tree as shallow as it can be. A chain is as deep as it is
/// long, and every walk of it recurses that deep: sin(12x)⁵ + cos(x) in sin(x) is hundreds
/// of terms, which overflowed the 1 MB stack as a chain.
fn balanced_sum(mut parts: Vec<Expr>) -> Expr {
    // each round halves the count
    while parts.len() > 1 {
        let mut pairs = Vec::with_capacity(parts.len().div_ceil(2));
        let mut left = parts.into_iter();
        while let Some(a) = left.next() {
            pairs.push(match left.next() {
                Some(b) => Expr::bin(BinOp::Add, a, b),
                None => a,
            });
        }
        parts = pairs;
    }
    parts.pop().unwrap_or_else(|| Expr::int(0))
}

fn times(a: Expr, b: Expr) -> Expr {
    if a == Expr::int(1) { b } else { Expr::bin(BinOp::Mul, a, b) }
}
