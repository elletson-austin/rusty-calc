//! A definite integral split where the integrand or its antiderivative fails or jumps
//! (docs/design/cas/c3-integration.md, "Across a singularity or a jump"). The points found
//! here are only candidates: each piece is then proven continuous between its ends by the
//! same reading as a whole interval (`definite::on_interval`, `ends::inside`), so a point
//! that was missed leaves the integral undecided, never wrong.

use std::cmp::Ordering;

use super::definite::{
    Prospect, antiderivative_for, conditions_of, defined_everywhere, inverse_values, on_interval, prospect,
    without_root_sums,
};
use super::{Integrated, depends_on, mul, poly_in, rational, sqrt_of};
use crate::cas::calculus::{diff, substitute};
use crate::cas::enclose::{self, Fail};
use crate::cas::isolate::isolate;
use crate::cas::simplify::simplify;
use crate::exact::{Integer, Interval, Precision, Rational};
use crate::lang::error::MathError;
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Rel, children, free_vars, infinite_bound, mentions, size,
};
use crate::lang::number::Number;
use crate::lang::verdict::Verdict;

/// The most points an interval is split at.
const MAX_POINTS: usize = 32;

/// The members of a periodic family of roots read: n from −this to this.
const MAX_PERIODS: i64 = 40;

/// The largest integrand (in nodes) read piece by piece: each piece costs what the whole
/// did.
const MAX_SPLIT: usize = 100;

/// The most floors, ceils, signs and |·| of t an integrand may have: each is solved for and
/// then proven on every piece (90 nested floors took 3 s).
const MAX_STEPS: usize = 8;

/// The largest expression (in nodes) solved for its zeros.
const MAX_SOLVED: usize = 100;

const BITS: u64 = 64;

/// The antiderivative of a piece's integrand, as `antiderivative_verdict` gives it.
type Antiderivative = Result<Verdict<Integrated>, MathError>;

/// ∫ from lo to hi of f, piece by piece: split at the points between them where a condition
/// of f or F may fail and where a floor, ceil, sign or |·| of f changes, each of those
/// written as what it is on the piece. `own` is F for f itself, if it was already asked
/// for. Diverges when one piece does; the sum when every piece converges; `None` when there
/// is nothing to split or rewrite, the points can't be put in order or a piece that matters
/// isn't decided.
pub(super) fn split(
    f: &Expr,
    own: Option<Antiderivative>,
    t: &str,
    lo: &Expr,
    hi: &Expr,
) -> Option<Verdict<Expr>> {
    if size(f) > MAX_SPLIT || steps(f, t) > MAX_STEPS {
        return None;
    }
    let way = order(lo, hi)?;
    if way == Ordering::Equal {
        return None;
    }
    let mut candidates = Vec::new();
    for condition in conditions_of(f)? {
        zeros_of(&condition, t, &mut candidates);
    }
    step_points(f, t, lo, hi, &mut candidates)?;
    let outer = inside_in_order(candidates, lo, hi, way)?;
    // F for each integrand the pieces have, each asked for once
    let mut known: Vec<(Expr, Antiderivative)> = own.into_iter().map(|a| (f.clone(), a)).collect();
    let mut parts = Vec::new();
    for pair in outer.windows(2) {
        let [a, b] = pair else { return None };
        let on_piece = resolved(f, t, a, b)?;
        let found = match known.iter().position(|(g, _)| *g == on_piece) {
            Some(i) => known[i].1.clone(),
            None => {
                let found = antiderivative_for(&on_piece, t, lo, hi);
                known.push((on_piece.clone(), found.clone()));
                found
            }
        };
        let mut inner = Vec::new();
        if let Ok(Verdict::Found(found_f)) = &found {
            let unguarded = match &found_f.value.result {
                Expr::Guarded(value, _) => value,
                other => other,
            };
            for condition in conditions_of(&without_root_sums(unguarded))? {
                zeros_of(&condition, t, &mut inner);
            }
        }
        for sub in inside_in_order(inner, a, b, way)?.windows(2) {
            let [c, d] = sub else { return None };
            if parts.len() > MAX_POINTS {
                return None;
            }
            parts.push((on_piece.clone(), found.clone(), c.clone(), d.clone()));
        }
    }
    // the whole interval again, as it was
    if let [(g, ..)] = &parts[..]
        && g == f
    {
        return None;
    }
    sum(&parts, t)
}

/// The pieces' answer, `None` when they give none. A proof of continuity is the dear part
/// (some 100 ms beside a pole), so each piece's ends are read first: only those that can
/// diverge are proven, up to the first that does; and nothing more when some end can't be
/// read, or some piece isn't shown continuous.
fn sum(parts: &[(Expr, Antiderivative, Expr, Expr)], t: &str) -> Option<Verdict<Expr>> {
    // a piece the integrand has no value on makes it no integral at all
    let undefined = !parts.iter().all(|(f, _, a, b)| has_value_between(f, t, a, b));
    let prove = |(f, antiderivative, a, b): &(Expr, Antiderivative, Expr, Expr)| {
        on_interval(f, &mut || antiderivative.clone(), t, a, b)
    };
    let prospects: Vec<Prospect> = parts.iter().map(|(_, found, a, b)| prospect(found, t, a, b)).collect();
    let mut may_diverge: Vec<usize> =
        (0..parts.len()).filter(|&i| prospects[i] == Prospect::MayDiverge).collect();
    // an end piece first: it has one point to be proven beside, not two
    may_diverge.sort_by_key(|&i| i != 0 && i + 1 != parts.len());
    let mut unproven = false;
    for part in may_diverge.into_iter().map(|i| &parts[i]) {
        match prove(part) {
            // one infinite piece is enough (there is no principal value)
            Verdict::None(proof) => return (!undefined).then_some(Verdict::None(proof)),
            Verdict::Found(_) | Verdict::CantTell(_) => unproven = true,
        }
    }
    if unproven || prospects.contains(&Prospect::Hopeless) {
        return None;
    }
    let mut total = Vec::new();
    for part in parts {
        let Verdict::Found(found) = prove(part) else { return None };
        total.push(found.value);
    }
    let exact = total.into_iter().reduce(|a, b| Expr::bin(BinOp::Add, a, b))?;
    let exact = simplify(&exact).to_expr();
    let written = inverse_values(&exact);
    let exact = if written == exact { exact } else { simplify(&written).to_expr() };
    defined_everywhere(&exact).then(|| Verdict::exact(exact))
}

// --- the points ------------------------------------------------------------------------

/// Which of two bounds is greater; `None` when that isn't decided.
fn order(a: &Expr, b: &Expr) -> Option<Ordering> {
    let (to_a, to_b) = (infinite_bound(a), infinite_bound(b));
    if to_a.is_some() || to_b.is_some() {
        return Some(to_a.unwrap_or(0).cmp(&to_b.unwrap_or(0)));
    }
    if !free_vars(a).is_empty()
        || !free_vars(b).is_empty()
        || mentions(a, Constant::I)
        || mentions(b, Constant::I)
    {
        return None;
    }
    let difference = simplify(&Expr::bin(BinOp::Sub, a.clone(), b.clone())).to_expr();
    if matches!(&difference, Expr::Num(n) if n.is_int(0)) {
        return Some(Ordering::Equal);
    }
    enclose::sign(&difference)
}

/// lo, the candidates strictly between lo and hi from lo to hi (each once), hi. `None` when
/// one can't be placed, or there are too many.
fn inside_in_order(candidates: Vec<Expr>, lo: &Expr, hi: &Expr, way: Ordering) -> Option<Vec<Expr>> {
    let mut points: Vec<Expr> = vec![lo.clone()];
    let mut placed = 1;
    'next: for p in candidates {
        // not a real number (ln of a negative root): no point
        if mentions(&p, Constant::I) || !enclose::is_defined(&p) {
            continue;
        }
        // `way` is lo against hi: a point between is on hi's side of lo and lo's of hi
        let (from_lo, from_hi) = (order(&p, lo)?, order(&p, hi)?);
        if from_lo != way.reverse() || from_hi != way {
            continue;
        }
        let mut at = 1;
        while at < placed {
            match order(&p, &points[at])? {
                Ordering::Equal => continue 'next,
                side @ (Ordering::Less | Ordering::Greater) if side == way => break,
                Ordering::Less | Ordering::Greater => at += 1,
            }
        }
        points.insert(at, p);
        placed += 1;
        if placed > MAX_POINTS {
            return None;
        }
    }
    points.push(hi.clone());
    Some(points)
}

/// The points where what `condition` needs to be nonzero or positive may be 0.
fn zeros_of(condition: &Condition, t: &str, found: &mut Vec<Expr>) {
    for need in super::ends::needs(condition) {
        zeros(&need.d, t, found);
    }
}

/// Candidates for the zeros of `d`: of each factor, of a polynomial's factors of degree 1
/// and 2, and where t is written once, what undoing gives. Bounded by the tree and by
/// `MAX_POINTS`.
fn zeros(d: &Expr, t: &str, found: &mut Vec<Expr>) {
    if !depends_on(d, t) || found.len() > 4 * MAX_POINTS {
        return;
    }
    match d {
        Expr::Neg(u) | Expr::Call(Func::Abs | Func::Sqrt | Func::Cbrt, u) => zeros(u, t, found),
        Expr::Bin(BinOp::Mul | BinOp::Div, a, b) => {
            zeros(a, t, found);
            zeros(b, t, found);
        }
        Expr::Bin(BinOp::Pow, u, r) if !depends_on(r, t) => zeros(u, t, found),
        other => {
            if !polynomial_zeros(other, t, found) && size(other) <= MAX_SOLVED {
                solved_zeros(other, t, found);
            }
        }
    }
}

/// The roots of a polynomial with exact coefficients; false when `d` isn't one, or has a
/// factor of degree 3 or more (t³ − 2 is left to `solved_zeros`).
fn polynomial_zeros(d: &Expr, t: &str, found: &mut Vec<Expr>) -> bool {
    let Some(factored) = poly_in(d, t).and_then(|p| p.factor()) else { return false };
    let mut all = true;
    for (factor, _) in &factored.factors {
        match factor.coeffs() {
            [b, a] => found.extend((-b).checked_div(a).map(rational)),
            [c, b, a] => found.extend(quadratic_roots(a, b, c).into_iter().flatten()),
            // a constant, or degree 3 and up
            [] | [_] | [_, _, _, _, ..] => all = false,
        }
    }
    all
}

fn quadratic_roots(a: &Rational, b: &Rational, c: &Rational) -> Option<[Expr; 2]> {
    let four_ac = Rational::integer(4).checked_mul(a)?.checked_mul(c)?;
    let discriminant = b.checked_mul(b)?.checked_sub(&four_ac)?;
    if discriminant.signum() < 0 {
        return None;
    }
    let twice = Rational::integer(2).checked_mul(a)?;
    let middle = rational((-b).checked_div(&twice)?);
    let half = mul(rational(twice.recip()?), sqrt_of(discriminant));
    Some([BinOp::Add, BinOp::Sub].map(|op| simplify(&Expr::bin(op, middle.clone(), half.clone())).to_expr()))
}

/// d = 0 by undoing (`isolate`), a periodic family's members near 0; else d linear in t
/// with a constant slope (t − π is written once, 2t − πt isn't).
fn solved_zeros(d: &Expr, t: &str, found: &mut Vec<Expr>) {
    let tidy = |e: Expr| simplify(&e).to_expr();
    if let Ok(Some(solved)) = isolate(d, &Expr::int(0), t) {
        for case in &solved.cases {
            match &solved.integer {
                None => found.push(tidy(case.root.clone())),
                Some(n) => {
                    for k in -MAX_PERIODS..=MAX_PERIODS {
                        if let Ok(root) = substitute(&case.root, n, &Expr::int(k)) {
                            found.push(tidy(root));
                        }
                    }
                }
            }
        }
        return;
    }
    let Ok(slope) = diff(d, t) else { return };
    if depends_on(&slope, t) || enclose::sign(&slope).is_none() {
        return;
    }
    let Ok(at_zero) = substitute(d, t, &Expr::int(0)) else { return };
    found.push(tidy(Expr::negate(Expr::bin(BinOp::Div, at_zero, slope))));
}

/// An interval of each bound, the lower first.
fn hull(lo: &Expr, hi: &Expr) -> Option<Interval> {
    let number = |e: &Expr| enclose::over(e, Precision::new(BITS), "", &Interval::point(Rational::ZERO)).ok();
    Some(number(lo)?.hull(&number(hi)?))
}

/// How many floors, ceils, signs and |·| of t `e` has.
fn steps(e: &Expr, t: &str) -> usize {
    let own =
        matches!(e, Expr::Call(Func::Floor | Func::Ceil | Func::Sign | Func::Abs, g) if depends_on(g, t));
    children(e).into_iter().map(|c| steps(c, t)).sum::<usize>() + usize::from(own)
}

/// The points where a step or |·| of `e` may change: where g is a whole number for
/// floor(g) and ceil(g), 0 for sign(g) and |g|. `None` when there are too many to list.
fn step_points(e: &Expr, t: &str, lo: &Expr, hi: &Expr, found: &mut Vec<Expr>) -> Option<()> {
    for child in children(e) {
        step_points(child, t, lo, hi, found)?;
    }
    match e {
        Expr::Call(Func::Sign | Func::Abs, g) => zeros(g, t, found),
        Expr::Call(Func::Floor | Func::Ceil, g) => {
            if !depends_on(g, t) {
                return Some(());
            }
            let range = enclose::over(g, Precision::new(BITS), t, &hull(lo, hi)?).ok()?;
            let mut k = range.lo().floor()?;
            let last = range.hi().floor()?;
            let mut count = 0;
            while k <= last {
                count += 1;
                if count > MAX_POINTS {
                    return None;
                }
                let whole = rational(Rational::of(k.clone(), Integer::from(1_i64))?);
                zeros(&Expr::bin(BinOp::Sub, (**g).clone(), whole), t, found);
                k = k.checked_add(&Integer::from(1_i64))?;
            }
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {}
    }
    Some(())
}

// --- one piece -------------------------------------------------------------------------

/// A point strictly between a and b.
fn middle(a: &Expr, b: &Expr) -> Option<Rational> {
    let out = |toward: i64, from: &Expr| {
        let from = hull(from, from)?;
        let edge = if toward > 0 { from.hi() } else { from.lo() };
        edge.checked_add(&Rational::integer(i128::from(toward)))
    };
    match (infinite_bound(a), infinite_bound(b)) {
        (Some(_), Some(_)) => return Some(Rational::ZERO),
        (Some(toward), None) => return out(toward, b),
        (None, Some(toward)) => return out(toward, a),
        (None, None) => {}
    }
    let (a, b) = (hull(a, a)?, hull(b, b)?);
    let (low, high) = if a.hi() < b.lo() {
        (a.hi(), b.lo())
    } else if b.hi() < a.lo() {
        (b.hi(), a.lo())
    } else {
        return None;
    };
    low.checked_add(high)?.checked_div(&Rational::integer(2))
}

/// Whether `f` has a value in the middle of the piece.
fn has_value_between(f: &Expr, t: &str, a: &Expr, b: &Expr) -> bool {
    middle(a, b).is_some_and(|m| {
        let found = enclose::over(f, Precision::new(BITS), t, &Interval::point(m));
        !matches!(found, Err(Fail::Undefined))
    })
}

/// `e` with each floor, ceil, sign and |·| of t written as what it is all over (a, b): the
/// value read in the middle, then proven. `None` when a step isn't one value there; a |g|
/// whose sign isn't shown stays as it is.
fn resolved(e: &Expr, t: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let parts = children(e);
    if parts.is_empty() || !depends_on(e, t) {
        return Some(e.clone());
    }
    let parts: Option<Vec<Expr>> = parts.into_iter().map(|c| resolved(c, t, a, b)).collect();
    let e = e.with_children(parts?);
    let Expr::Call(f @ (Func::Floor | Func::Ceil | Func::Sign | Func::Abs), g) = &e else {
        return Some(e);
    };
    if !depends_on(g, t) {
        return Some(e);
    }
    let above = |greater: Expr, less: Expr| Condition::Compare {
        sides: vec![greater, less],
        ops: vec![Rel::Greater],
    };
    let at_middle =
        middle(a, b).and_then(|m| enclose::over(g, Precision::new(BITS), t, &Interval::point(m)).ok());
    let holds = |conditions: &[Condition]| super::ends::inside(conditions, t, a, b);
    if matches!(f, Func::Floor | Func::Ceil) {
        let v = at_middle?;
        let k = v.lo().floor()?;
        if v.hi().floor()? != k {
            return None;
        }
        let k = Rational::of(k, Integer::from(1_i64))?;
        let next = k.checked_add(&Rational::ONE)?;
        let (low, high) = (rational(k.clone()), rational(next.clone()));
        if !holds(&[above((**g).clone(), low), above(high, (**g).clone())]) {
            return None;
        }
        return Some(Expr::Num(Number::Exact(if *f == Func::Ceil { next } else { k })));
    }
    // sign g and |g|
    let sign = at_middle.and_then(|v| v.sign()).and_then(|s| match s {
        Ordering::Greater => Some(1),
        Ordering::Less => Some(-1),
        Ordering::Equal => None,
    });
    let proven = sign.filter(|&s| {
        let signed = if s > 0 { (**g).clone() } else { Expr::negate((**g).clone()) };
        holds(&[above(signed, Expr::int(0))])
    });
    if *f == Func::Sign {
        return proven.map(Expr::int);
    }
    match proven {
        Some(s) if s > 0 => Some((**g).clone()),
        Some(_) => Some(Expr::negate((**g).clone())),
        None => Some(e.clone()),
    }
}
