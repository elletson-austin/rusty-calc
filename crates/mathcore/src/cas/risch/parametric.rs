//! The parametric problem over a tower of ln and atan (I3e2, docs/design/cas/i3-risch.md,
//! "I3e2 as built"; Bronstein, *Symbolic Integration I*, §7.1–7.2 and §5.8, its primitive
//! case written for any number of unknowns): given f₁ … fₙ in K_j (the tower up to level
//! j), every rational c = (c₁ … cₙ) with Σ cᵢfᵢ = Db for some b in K_j itself, no new
//! logs. The answer is a basis of those c, each with its b. Limited integration (f = Db +
//! c·w, what polynomial reduction asks at every power) is the case n = 2.
//!
//! ```text
//! level 0, ℚ          Db = 0: the c with Σ cᵢfᵢ = 0              (`relations`)
//! level j, t = x, ln u or atan u, so Dt ∈ K_{j−1}:
//!   fᵢ = Dgᵢ + hᵢ + pᵢ     Hermite (`split`): hᵢ proper with a square-free denominator,
//!                          pᵢ a polynomial in t
//!   Σ cᵢhᵢ = 0             a nonzero proper fraction with a square-free denominator is D
//!                          of nothing in K_j (D of a fraction has a pole of order 2 or
//!                          more, D of a polynomial is one): relations among the hᵢ
//!   Σ cᵢpᵢ = D(Σ bₖtᵏ)     from the top power m down: tᵐ's coefficient in D(b) is
//!                          D(bₘ) + (m + 1)·b_{m+1}·Dt, with b_{m+1} a constant (a higher
//!                          coefficient's D is 0), so Σ cᵢpᵢₘ − e·Dt = D(bₘ): the problem
//!                          one level down with one unknown more, e; then
//!                          D(bₘtᵐ + e·tᵐ⁺¹/(m + 1)) is taken off and m lowered
//! ```
//!
//! Each step keeps every solution: the solutions of a step are combinations of the ones
//! before it, and the problem one level down returns all of its own. An exp level that no
//! fᵢ reaches is passed over: b can't have it (D(bₖtᵏ) = (Dbₖ + k·bₖ·Du)tᵏ still has tᵏ for
//! k ≠ 0, and a fraction's D a pole of higher order); one an fᵢ reaches is I3f's.

use crate::cas::poly::Poly;
use crate::cas::risch::convert::{Undecided, bounded};
use crate::cas::risch::hermite::{Split, split};
use crate::cas::risch::levels::{Levels, Monomial};
use crate::cas::risch::structure::relations;
use crate::cas::risch::tower::Tower;
use crate::exact::{Field, Rational};

/// One solution of the parametric problem: Db = Σ cᵢfᵢ.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    pub c: Vec<Rational>,
    pub b: Tower,
}

/// A solution on the way down the powers of t: Σ cᵢfᵢ = Db + p, p a polynomial in t whose
/// powers above the current one are done.
struct Entry {
    c: Vec<Rational>,
    p: Poly<Tower>,
    b: Tower,
}

fn zero() -> Tower {
    Tower::Number(Rational::ZERO)
}

/// Every c with Σ cᵢfᵢ = Db for b in K_j, as a basis, each with its b (the module's
/// comment). `Err(Exp)` when an fᵢ reaches an exp level; `Err(TooBig)` past a bound.
pub fn parametric(levels: &Levels, j: usize, fs: &[Tower]) -> Result<Vec<Solution>, Undecided> {
    if j == 0 {
        let basis = bounded(relations(fs))?;
        return Ok(basis.into_iter().map(|c| Solution { c, b: zero() }).collect());
    }
    let reached = fs.iter().any(|f| f.level() == j);
    match levels.monomial(j) {
        Monomial::Exp(_) if reached => return Err(Undecided::Exp),
        Monomial::Exp(_) => return parametric(levels, j - 1, fs),
        Monomial::X | Monomial::Log { .. } | Monomial::Atan(_) => {}
    }
    let splits = fs.iter().map(|f| split(levels, j, f)).collect::<Result<Vec<Split>, _>>()?;
    let mut hs = Vec::with_capacity(splits.len());
    for s in &splits {
        hs.push(bounded(Tower::of(j, s.a.clone(), s.d.clone()))?);
    }
    let mut entries = Vec::new();
    for c in bounded(relations(&hs))? {
        // Σ cᵢfᵢ = D(Σ cᵢgᵢ) + Σ cᵢpᵢ, now that Σ cᵢhᵢ = 0
        let (mut b, mut p) = (zero(), Poly::zero());
        for (ci, s) in c.iter().zip(&splits).filter(|(ci, _)| !ci.is_zero()) {
            let ci = Tower::Number(ci.clone());
            for g in &s.fractions {
                b = bounded(b.checked_add(&bounded(g.checked_mul(&ci))?))?;
            }
            p = bounded(p.checked_add(&bounded(s.p.checked_scale(&ci))?))?;
        }
        entries.push(Entry { c, p, b });
    }
    let dt = bounded(levels.dt(j))?;
    let top = entries.iter().filter_map(|e| e.p.degree()).max().unwrap_or(0);
    for m in (0..=top).rev() {
        let mut leads: Vec<Tower> =
            entries.iter().map(|e| e.p.coeffs().get(m).cloned().unwrap_or_else(zero)).collect();
        if leads.iter().all(Tower::is_zero) {
            continue; // nothing to take off (and e = 0: Dt is D of nothing in K_{j−1})
        }
        leads.push(dt.negate());
        let below = parametric(levels, j - 1, &leads)?;
        entries = below.iter().map(|s| lower(levels, j, m, &entries, s)).collect::<Result<_, _>>()?;
    }
    Ok(entries.into_iter().map(|e| Solution { c: e.c, b: e.b }).collect())
}

/// The entry a solution one level down makes at power m: its unknowns w (one per entry)
/// and e, with Σ wₖ·(entry k's tᵐ coefficient) − e·Dt = Dβ, give Σ wₖ·entryₖ with
/// q = β·tᵐ + e·tᵐ⁺¹/(m + 1) moved from p to b: D(q)'s tᵐ coefficient is Dβ + e·Dt, so p's
/// is then 0.
fn lower(levels: &Levels, j: usize, m: usize, entries: &[Entry], s: &Solution) -> Result<Entry, Undecided> {
    let (w, e) = s.c.split_at(entries.len());
    let n = entries.first().map_or(0, |entry| entry.c.len());
    let (mut c, mut p, mut b) = (vec![Rational::ZERO; n], Poly::zero(), zero());
    for (wk, entry) in w.iter().zip(entries).filter(|(wk, _)| !wk.is_zero()) {
        for (ci, ei) in c.iter_mut().zip(&entry.c) {
            *ci = bounded(ci.checked_add(&bounded(wk.checked_mul(ei))?))?;
        }
        let wk = Tower::Number(wk.clone());
        p = bounded(p.checked_add(&bounded(entry.p.checked_scale(&wk))?))?;
        b = bounded(b.checked_add(&bounded(entry.b.checked_mul(&wk))?))?;
    }
    let mut q = vec![zero(); m + 2];
    q[m] = s.b.clone();
    let m_plus_one = Rational::integer(bounded(i128::try_from(m + 1).ok())?);
    q[m + 1] = Tower::Number(bounded(e[0].checked_div(&m_plus_one))?);
    let q = bounded(Poly::new(q))?;
    p = bounded(p.checked_sub(&bounded(levels.derivative_poly(j, &q))?))?;
    if p.coeffs().get(m).is_some_and(|c| !c.is_zero()) {
        return Err(Undecided::TooBig); // not reached: D(q) cancels tᵐ
    }
    b = bounded(b.checked_add(&bounded(Tower::poly(j, q))?))?;
    Ok(Entry { c, p, b })
}

/// b in K_j and a constant c with f = Db + c·w, or `Ok(None)` when there are none
/// (limited integration, Bronstein §7.2): the parametric problem for f and −w, and a
/// solution with c₁ ≠ 0 divided by it (c₁f − c₂w = Db).
pub fn limited_integration(
    levels: &Levels,
    j: usize,
    f: &Tower,
    w: &Tower,
) -> Result<Option<(Tower, Rational)>, Undecided> {
    let solutions = parametric(levels, j, &[f.clone(), w.negate()])?;
    let Some(s) = solutions.iter().find(|s| !s.c[0].is_zero()) else { return Ok(None) };
    let b = bounded(s.b.checked_div(&Tower::Number(s.c[0].clone())))?;
    Ok(Some((b, bounded(s.c[1].checked_div(&s.c[0]))?)))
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

    /// Each solution's b has D(b) = Σ cᵢfᵢ.
    fn check(levels: &Levels, fs: &[Tower], solutions: &[Solution]) {
        for s in solutions {
            let mut sum = q(0);
            for (c, f) in s.c.iter().zip(fs) {
                sum = sum.checked_add(&f.checked_mul(&Tower::Number(c.clone())).unwrap()).unwrap();
            }
            assert_eq!(levels.derivative(&s.b).unwrap(), sum, "{s:?}");
        }
    }

    #[test]
    fn over_q_of_x() {
        let levels = Levels::new("x");
        let x = Tower::symbol(1);
        // 2x, 1/x, 1/(x + 1), 1/x²: 2x = D(x²), 1/x² = D(−1/x); no mix of the logs
        let fs = [
            x.times(2).unwrap(),
            div(&q(1), &x),
            div(&q(1), &x.checked_add(&q(1)).unwrap()),
            div(&q(1), &x.checked_mul(&x).unwrap()),
        ];
        let solutions = parametric(&levels, 1, &fs).unwrap();
        // a basis of the span of (1, 0, 0, 0) and (0, 0, 0, 1)
        assert_eq!(solutions.len(), 2);
        assert!(solutions.iter().all(|s| s.c[1].is_zero() && s.c[2].is_zero()), "{solutions:?}");
        check(&levels, &fs, &solutions);
    }

    #[test]
    fn up_a_tower_of_ln_and_atan() {
        // t₂ = ln x, t₃ = atan x, t₄ = ln(t₂)
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let ln = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let atan = levels.push(Monomial::Atan(x.clone())).unwrap();
        let lnln = levels.push(Monomial::Log { arg: Tower::symbol(ln), abs: false }).unwrap();
        let (t2, t3) = (Tower::symbol(ln), Tower::symbol(atan));
        let x2_1 = x.checked_mul(&x).unwrap().checked_add(&q(1)).unwrap();
        // 1/x (= D ln x), 1/(x² + 1) (= D atan x), 1/(x ln x) (= D ln ln x), ln x (= D(x ln x − x)),
        // 1/ln x (none), atan(x)/(x² + 1) (= D(atan²/2))
        let fs = [
            div(&q(1), &x),
            div(&q(1), &x2_1),
            div(&q(1), &x.checked_mul(&t2).unwrap()),
            t2.clone(),
            div(&q(1), &t2),
            div(&t3, &x2_1),
        ];
        let solutions = parametric(&levels, lnln, &fs).unwrap();
        check(&levels, &fs, &solutions);
        assert_eq!(solutions.len(), 5);
        assert!(solutions.iter().all(|s| s.c[4].is_zero()), "1/ln x isn't D of anything: {solutions:?}");
        // below ln ln x, 1/(x ln x) is no derivative
        let solutions = parametric(&levels, atan, &fs[..4]).unwrap();
        check(&levels, &fs[..4], &solutions);
        assert_eq!(solutions.len(), 3);
        assert!(solutions.iter().all(|s| s.c[2].is_zero()));
    }

    #[test]
    fn limited_integration_in_a_tower() {
        let mut levels = Levels::new("x");
        let x = Tower::symbol(1);
        let ln = levels.push(Monomial::Log { arg: x.clone(), abs: false }).unwrap();
        let t2 = Tower::symbol(ln);
        // 1/(x + 1) isn't Db + c/x over ℚ(x) (I3e1's ln(x)/(x + 1))
        let w = div(&q(1), &x);
        assert_eq!(
            limited_integration(&levels, 1, &div(&q(1), &x.checked_add(&q(1)).unwrap()), &w),
            Ok(None)
        );
        // 2x + 3/x = D(x²) + 3·(1/x) over ℚ(x)
        let f = x.times(2).unwrap().checked_add(&div(&q(3), &x)).unwrap();
        let (b, c) = limited_integration(&levels, 1, &f, &w).unwrap().unwrap();
        assert_eq!(c, Rational::integer(3));
        assert_eq!(b, x.checked_mul(&x).unwrap());
        // ln x + 1/(x² + 1) over ℚ(x, ln x) with w = 1/(x² + 1) (D atan x, not D of anything
        // here): c = 1, b = x ln x − x
        let w = div(&q(1), &x.checked_mul(&x).unwrap().checked_add(&q(1)).unwrap());
        let (b, c) = limited_integration(&levels, ln, &t2.checked_add(&w).unwrap(), &w).unwrap().unwrap();
        assert_eq!(c, Rational::ONE);
        assert_eq!(levels.derivative(&b).unwrap(), t2);
    }
}
