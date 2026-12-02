//! Whether a new ln, exp or atan is new over a tower (I3d, docs/design/cas/i3-risch.md,
//! "I3d decided", decision 2): Risch's structure theorems (Bronstein, *Symbolic Integration
//! I*, ch. 9; Rosenlicht's form, as SymPy's `is_deriv_k` and `is_log_deriv_k_t_radical`
//! state it). Over a tower whose symbols are ln aᵢ, e^(bⱼ) and atan cₖ:
//!
//! ```text
//! ln u  is in the tower (up to a constant) ⇔ Du/u = Σ rᵢ·Daᵢ/aᵢ + Σ rⱼ·Dbⱼ + Σ rₖ·D atan cₖ
//! e^u   is a radical over it (up to one)   ⇔ Du   = the same, rational r's
//! ```
//!
//! with rational r's, and then ln u = Σ rᵢ ln aᵢ + Σ rⱼ bⱼ + … + c, a constant c (and e^u =
//! e^c·Π aᵢ^rᵢ·Π e^(rⱼbⱼ)). The idea of why: two functions with the same derivative differ
//! by a constant, so a relation between the symbols shows first as one between their
//! derivatives, and the theorem says it can only be this linear one. Atans enter because
//! atan c is (1/2i)·ln((1 + ic)/(1 − ic)), a log over ℂ, whose derivative is real.
//!
//! This file finds the r's: `relation(f, span)` decides whether f = Σ rⱼ·spanⱼ with rational
//! rⱼ. Every number in it is a rational function of x, t₂, t₃, …, which are independent
//! (the tower's symbols are transcendental), so a relation holds as an identity in them:
//!
//! 1. Evaluate f and the span at as many points (x, t₂, …) ∈ ℚⁿ as there are r's, giving a
//!    square linear system for them (`solve_linear`).
//! 2. If it has one solution, check it. A relation that holds would satisfy every point's
//!    equation, so it would be that solution: if the check fails, there's no relation. That
//!    is a proof, not a guess. The check is first at a few more points (one that fails
//!    is enough, and cheap), then exactly, in the tower (adding fractions across many
//!    levels is what costs: a wrong solution summed exactly hung a tower of eight levels).
//! 3. If the system is singular at those points, try others; after `TRIES`, undecided.

use crate::cas::linear::{nullspace, solve_linear};
use crate::cas::risch::tower::{Tower, point};
use crate::exact::{Field, Rational};

/// How many sets of points are tried before a relation is called undecided.
const TRIES: usize = 4;

/// How many points may be skipped (a pole of f or of the span) in one try, per unknown.
const SKIPS: usize = 4;

/// What `relation` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relation {
    /// f = Σ rⱼ·spanⱼ, with these r's.
    Holds(Vec<Rational>),
    /// No rational r's make it hold: proved.
    None,
    /// The points were singular every time, or the numbers got past a bound.
    Undecided,
}

/// Whether f = Σ rⱼ·spanⱼ for rational rⱼ (the module's comment). `top` is the tower's
/// highest level (each point has a value for every level).
pub fn relation(f: &Tower, span: &[Tower], top: usize) -> Relation {
    if span.is_empty() {
        return if f.is_zero() { Relation::Holds(Vec::new()) } else { Relation::None };
    }
    for attempt in 0..TRIES {
        let Some((rows, rhs)) = equations(f, span, top, attempt) else { return Relation::Undecided };
        let Some(r) = solve_linear(&rows, &rhs) else { continue }; // singular: other points
        if fails_somewhere(f, span, &r, top, attempt) {
            return Relation::None;
        }
        return match holds(f, span, &r) {
            Some(true) => Relation::Holds(r),
            Some(false) => Relation::None,
            None => Relation::Undecided,
        };
    }
    Relation::Undecided
}

/// One equation per unknown, Σ rⱼ·spanⱼ(p) = f(p), each at its own point p; points at a
/// pole are skipped. `None` when too many are, or a value is past a bound.
fn equations(
    f: &Tower,
    span: &[Tower],
    top: usize,
    attempt: usize,
) -> Option<(Vec<Vec<Rational>>, Vec<Rational>)> {
    let n = span.len();
    let (mut rows, mut rhs) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut index = attempt * n * SKIPS;
    let last = index + n * SKIPS;
    while rows.len() < n {
        if index >= last {
            return None;
        }
        let p = point(index, top)?;
        index += 1;
        let values: Option<Vec<Rational>> = span.iter().map(|s| s.value_at(&p)).collect();
        if let (Some(row), Some(b)) = (values, f.value_at(&p)) {
            rows.push(row);
            rhs.push(b);
        }
    }
    Some((rows, rhs))
}

/// How many points more than there are numbers `relations` evaluates at, per try.
const EXTRA_POINTS: usize = 2;

/// A basis of the rational r with Σ rᵢ·valuesᵢ = 0: every rational relation among
/// `values` (I3e2, the parametric problem; `relation` is the case of one f over a span).
/// A relation holds at every point, so it solves the linear system of the values at points:
/// that system's solutions (`nullspace`) are all the relations, and maybe more where the
/// points happen to satisfy one that isn't. So each is checked exactly, in the tower; if one
/// fails, more points are added, until `TRIES`. `None` then, or past a bound.
pub fn relations(values: &[Tower]) -> Option<Vec<Vec<Rational>>> {
    let n = values.len();
    let top = values.iter().map(Tower::level).max().unwrap_or(0).max(1);
    let (mut rows, mut index) = (Vec::new(), 0);
    for _ in 0..TRIES {
        let wanted = rows.len() + n + EXTRA_POINTS;
        let last = index + (n + EXTRA_POINTS) * SKIPS;
        while rows.len() < wanted {
            if index >= last {
                return None; // poles everywhere
            }
            let p = point(index, top)?;
            index += 1;
            if let Some(row) = values.iter().map(|v| v.value_at(&p)).collect::<Option<Vec<_>>>() {
                rows.push(row);
            }
        }
        let basis = nullspace(&rows, n)?;
        let mut all_hold = true;
        for r in &basis {
            all_hold &= holds(&Tower::Number(Rational::ZERO), values, r)?;
        }
        if all_hold {
            return Some(basis);
        }
    }
    None
}

/// Whether f = Σ rⱼ·spanⱼ exactly, in the tower; `None` past a bound.
fn holds(f: &Tower, span: &[Tower], r: &[Rational]) -> Option<bool> {
    let mut sum = f.zero();
    for (s, r) in span.iter().zip(r).filter(|(_, r)| !r.is_zero()) {
        sum = sum.checked_add(&s.checked_mul(&Tower::Number(r.clone()))?)?;
    }
    Some(sum == *f)
}

/// How many points past a try's own the solution is checked at, before exactly.
const CHECKS: usize = 3;

/// Whether f = Σ rⱼ·spanⱼ fails at one of `CHECKS` points past those the try solved at
/// (their own points, `equations`, use indices up to the next try's start). Points at a
/// pole, or past a bound, show nothing.
fn fails_somewhere(f: &Tower, span: &[Tower], r: &[Rational], top: usize, attempt: usize) -> bool {
    let first = TRIES * span.len() * SKIPS + attempt * CHECKS;
    (first..first + CHECKS).any(|i| {
        let check = || -> Option<bool> {
            let p = point(i, top)?;
            let mut sum = Rational::ZERO;
            for (s, r) in span.iter().zip(r) {
                sum = Field::checked_add(&sum, &Field::checked_mul(&s.value_at(&p)?, r)?)?;
            }
            Some(sum != f.value_at(&p)?)
        };
        check() == Some(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Tower {
        Tower::Number(Rational::integer(n))
    }

    #[test]
    fn relations_are_found_or_proved_absent() {
        // over level 3: span 1/t₁ and t₂·t₁ (any numbers of the tower will do here)
        let (t1, t2, t3) = (Tower::symbol(1), Tower::symbol(2), Tower::symbol(3));
        let a = q(1).checked_div(&t1).unwrap();
        let b = t2.checked_mul(&t1).unwrap();
        let span = [a.clone(), b.clone()];
        // 3/t₁ − (1/2)·t₂t₁
        let half = Rational::new(1, 2).unwrap();
        let f =
            a.times(3).unwrap().checked_sub(&b.checked_mul(&Tower::Number(half.clone())).unwrap()).unwrap();
        assert_eq!(relation(&f, &span, 3), Relation::Holds(vec![Rational::integer(3), -half]));
        // t₃ isn't a combination of them, nor is 1, nor t₁/t₁² + t₁
        assert_eq!(relation(&t3, &span, 3), Relation::None);
        assert_eq!(relation(&q(1), &span, 3), Relation::None);
        assert_eq!(relation(&a.checked_add(&t1).unwrap(), &span, 3), Relation::None);
        // with nothing to combine, only 0 is a combination
        assert_eq!(relation(&q(0), &[], 1), Relation::Holds(Vec::new()));
        assert_eq!(relation(&t1, &[], 1), Relation::None);
    }

    #[test]
    fn all_relations_among_numbers() {
        let (t1, t2) = (Tower::symbol(1), Tower::symbol(2));
        let a = q(1).checked_div(&t1).unwrap();
        let b = t2.checked_mul(&t1).unwrap();
        let ints = |v: &[i128]| v.iter().map(|&n| Rational::integer(n)).collect::<Vec<_>>();
        // a, b, 3a − b, t₂: one relation
        let c = a.times(3).unwrap().checked_sub(&b).unwrap();
        assert_eq!(relations(&[a.clone(), b.clone(), c, t2.clone()]), Some(vec![ints(&[-3, 1, 1, 0])]));
        // independent numbers: none
        assert_eq!(relations(&[a, b, t2]), Some(vec![]));
        // rationals: the 0 is one relation, 2 and 3 another
        let r = relations(&[q(2), q(0), q(3)]).unwrap();
        assert_eq!(
            r,
            vec![ints(&[0, 1, 0]), vec![Rational::new(-3, 2).unwrap(), Rational::ZERO, Rational::ONE]]
        );
        // nothing: no relations
        assert_eq!(relations(&[]), Some(vec![]));
    }

    #[test]
    fn a_dependent_span_is_undecided_not_wrong() {
        // t₁ and 2t₁: every point's system is singular
        let t1 = Tower::symbol(1);
        assert_eq!(relation(&t1, &[t1.clone(), t1.times(2).unwrap()], 1), Relation::Undecided);
    }
}
