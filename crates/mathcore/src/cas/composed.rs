//! A factor that is a polynomial in x^k (docs/design/cas/c4-solving.md, "What C4n left"):
//! f(x) = g(x^k) with deg g ≤ 3. g(t) = 0 is solved by the formulas, then x^k = t for each
//! real root t:
//!
//! ```text
//! x^4 - 5x^2 + 3     t² − 5t + 3, k = 2     x = ±sqrt((5 ∓ sqrt(13))/2)
//! x^4 + x^2 - 1      t² + t − 1             ±sqrt((sqrt(5) − 1)/2), and i times the others
//! x^6 - 3x^3 + 1     t² − 3t + 1, k = 3     x = ((3 ∓ sqrt(5))/2)^(1/3); more in ℂ
//! ```
//!
//! The real roots are all listed. Of the others, those of x² = t < 0 are too (±sqrt(−t)·i);
//! any other (k ≥ 3, or t not real) is only said to exist. Not the quartic formula: any
//! other polynomial of degree 4 stays unsolved.

use crate::cas::cubic::cubic_roots;
use crate::cas::poly::Poly;
use crate::cas::simplify::decided;
use crate::cas::solve::{Listed, Root, linear_root, quadratic_roots};
use crate::exact::{Integer, Rational};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Rel};
use crate::lang::number::Number;

/// The roots of one factor, as far as they're listed.
pub(crate) struct Composed {
    /// Every real root, and the non-real ones of x² = t < 0.
    pub(crate) roots: Vec<Listed>,
    /// Whether there are roots in ℂ that aren't in `roots`.
    pub(crate) unlisted_non_real: bool,
}

/// The roots of the irreducible `f` (degree 4 and up) as a polynomial in x^k; `None` when
/// it isn't one of degree at most 3, or the sign of a t can't be decided.
pub(crate) fn composed_roots(f: &Poly) -> Option<Composed> {
    let degree = f.degree()?;
    // k: the gcd of the powers that are there
    let k = f.coeffs().iter().enumerate().filter(|(_, c)| !c.is_zero()).fold(0, |k, (i, _)| gcd(k, i));
    if k < 2 || degree / k > 3 {
        return None;
    }
    let g = Poly::new(f.coeffs().iter().step_by(k).cloned().collect())?;
    // each t with −t as it reads
    let written = |r: Root| Some((r.listed()?, r.negated().to_expr()?));
    let ts: Vec<(Listed, Expr)> = match g.degree()? {
        1 => vec![written(linear_root(&g)?)?],
        2 => quadratic_roots(&g)?.into_iter().map(written).collect::<Option<_>>()?,
        3 => cubic_roots(&g)?
            .into_iter()
            .map(|t| {
                let minus = Expr::negate(t.value.clone());
                (t, minus)
            })
            .collect(),
        0 | 4.. => return None,
    };
    let mut found = Composed { roots: Vec::new(), unlisted_non_real: false };
    for (t, minus_t) in ts {
        if t.imaginary {
            found.unlisted_non_real = true;
            continue;
        }
        let positive = is_positive(&t.value)?;
        let k_wide = u32::try_from(k).ok()?;
        // x^k = t has k roots, of which these are real
        let real = if k % 2 == 1 { 1 } else { 2 * usize::from(positive) };
        let size = if positive { t.value.clone() } else { minus_t };
        let root = root_of(size, k_wide)?;
        let key = t.key.0.abs().powf(1.0 / f64::from(k_wide));
        if real == 2 {
            found.roots.push(listed((-key, 0.0), false, Expr::negate(root.clone())));
            found.roots.push(listed((key, 0.0), false, root));
        } else if real == 1 && positive {
            found.roots.push(listed((key, 0.0), false, root));
        } else if real == 1 {
            found.roots.push(listed((-key, 0.0), false, Expr::negate(root)));
        } else if k == 2 {
            // ±sqrt(−t)·i; for a rational t as C4b writes it, sqrt(2)*i/2
            if let Some(q) = rational(&t.value) {
                let zero = Rational::ZERO;
                let p = Rational::from(q.denom().clone());
                let minus_q = Rational::from((-&q).numer().clone());
                let square = Poly::new(vec![minus_q, zero, p])?;
                for r in quadratic_roots(&square)? {
                    found.roots.push(r.listed()?);
                }
            } else {
                let times_i = |e: Expr| Expr::bin(BinOp::Mul, e, Expr::Const(Constant::I));
                found.roots.push(listed((0.0, -key), true, times_i(Expr::negate(root.clone()))));
                found.roots.push(listed((0.0, key), true, times_i(root)));
            }
            continue;
        }
        // the k − real roots left
        found.unlisted_non_real |= k > real;
    }
    Some(found)
}

fn listed(key: (f64, f64), imaginary: bool, value: Expr) -> Listed {
    Listed { key, imaginary, value, conditions: None }
}

fn gcd(a: usize, b: usize) -> usize {
    let (a, b) = (Integer::from(i64::try_from(a).unwrap_or(0)), Integer::from(i64::try_from(b).unwrap_or(0)));
    a.gcd(&b).to_i64().and_then(|g| usize::try_from(g).ok()).unwrap_or(0)
}

/// The k-th root of t > 0 as undoing a power writes it: sqrt(t), t^(1/3).
fn root_of(t: Expr, k: u32) -> Option<Expr> {
    if k == 2 {
        return Some(Expr::call(Func::Sqrt, t));
    }
    let power = Rational::new(1, i128::from(k))?;
    Some(Expr::bin(BinOp::Pow, t, Expr::Num(Number::Exact(power))))
}

fn rational(e: &Expr) -> Option<Rational> {
    match e {
        Expr::Num(Number::Exact(q)) => Some(q.clone()),
        _other => None,
    }
}

/// Whether the number t (not 0: f is irreducible) is positive, when that's decided.
fn is_positive(t: &Expr) -> Option<bool> {
    decided(&Condition::Compare { sides: vec![t.clone(), Expr::int(0)], ops: vec![Rel::Greater] })
}
