//! Helpers shared by the test files.
#![allow(dead_code)] // each test file uses a different subset

use mathcore::{BinOp, Expr, Number, Poly, Rational};

/// The values `found`'s roots take: each root once, each family (C4d) at its whole number
/// n = -`reach`..=`reach`. `bare`: without their conditions (NaN where one fails, else).
/// Panics if one can't be compiled.
pub fn root_values(found: &mathcore::Solutions, reach: i32, bare: bool) -> Vec<(String, f64)> {
    let n = if found.unknown == "n" { "k" } else { "n" };
    let value = |e: &Expr| match e {
        Expr::Guarded(v, _) if bare => (**v).clone(),
        e => e.clone(),
    };
    let mut values = Vec::new();
    for root in &found.roots {
        let f = mathcore::compile(&value(root), &[]).unwrap_or_else(|e| panic!("{root}: {e}"));
        values.push((root.to_string(), f.eval(&[])));
    }
    for family in &found.families {
        let f = mathcore::compile(&value(family), &[n]).unwrap_or_else(|e| panic!("{family}: {e}"));
        for k in -reach..=reach {
            values.push((format!("{family} at {n} = {k}"), f.eval(&[f64::from(k)])));
        }
    }
    values
}

/// `found`'s spans as their ends, −∞ and ∞ where there is none.
pub fn span_values(found: &mathcore::Solutions) -> Vec<(f64, f64)> {
    let at = |end: &Option<mathcore::End>, without: f64| {
        end.as_ref().map_or(without, |e| mathcore::compile(&e.at, &[]).expect("an end").eval(&[]))
    };
    found.intervals.iter().map(|s| (at(&s.lo, f64::NEG_INFINITY), at(&s.hi, f64::INFINITY))).collect()
}

/// Whether each root `found` gives (families at n = -2..=2) is a number where
/// `difference` (lhs - rhs) is 0, to within rounding. A family's conditions may fail at
/// some n (ln(2πn + π/6) {2πn + π/6 > 0}), but not at all five. `Err` names the first
/// that fails.
pub fn roots_hold(found: &mathcore::Solutions, difference: &Expr) -> Result<(), String> {
    let f = mathcore::compile(difference, &[found.unknown.as_str()]).map_err(|e| e.to_string())?;
    let holds = |root: &str, value: f64| {
        let at = f.eval(&[value]);
        if at.is_nan() || at.abs() > 1e-8 * (1.0 + value.abs()) {
            return Err(format!("{root} = {value} gives {at}"));
        }
        Ok(())
    };
    // each span's ends (where included) and a number inside solve it
    for (lo, hi) in span_values(found) {
        let (a, b) = (lo.max(hi.min(0.0) - 10.0), hi.min(lo.max(0.0) + 10.0));
        for x in [a + (b - a) / 3.0, a + (b - a) * 2.0 / 3.0] {
            holds("inside a span", x)?;
        }
    }
    for span in &found.intervals {
        for end in [&span.lo, &span.hi].into_iter().flatten().filter(|e| e.included) {
            let value = mathcore::compile(&end.at, &[]).map_err(|e| e.to_string())?.eval(&[]);
            holds("a span's end", value)?;
        }
    }
    let n = if found.unknown == "n" { "k" } else { "n" };
    for root in &found.roots {
        let value = mathcore::compile(root, &[]).map_err(|e| e.to_string())?.eval(&[]);
        if !value.is_finite() {
            return Err(format!("{root} is {value}"));
        }
        holds(&root.to_string(), value)?;
    }
    for family in &found.families {
        let g = mathcore::compile(family, &[n]).map_err(|e| e.to_string())?;
        let values: Vec<f64> = (-2..=2).map(|k| g.eval(&[f64::from(k)])).filter(|v| v.is_finite()).collect();
        if values.is_empty() {
            return Err(format!("{family} has no value at {n} = -2..=2"));
        }
        for value in values {
            holds(&family.to_string(), value)?;
        }
    }
    Ok(())
}

/// The number as it would be typed: `num(0.15)` is exactly 15/100, as `parse("0.15")` gives.
pub fn num(value: f64) -> Expr {
    Expr::Num(Number::from_f64(value))
}

pub fn var(name: &str) -> Expr {
    Expr::var(name)
}

pub fn bin(op: BinOp, a: Expr, b: Expr) -> Expr {
    Expr::bin(op, a, b)
}

pub fn p(text: &str) -> Expr {
    mathcore::parse(text).unwrap_or_else(|e| panic!("parse({text:?}) failed: {e}"))
}

/// |a - b| ≤ abs_tol + rel_tol·|b|, like pytest.approx / numpy's allclose.
#[track_caller]
pub fn assert_close(actual: f64, expected: f64, rel_tol: f64, abs_tol: f64) {
    let ok = (actual - expected).abs() <= abs_tol + rel_tol * expected.abs();
    assert!(ok, "{actual} is not close to {expected} (rel {rel_tol}, abs {abs_tol})");
}

#[track_caller]
pub fn assert_points_close(actual: &[[f64; 3]], expected: &[[f64; 3]], tol: f64) {
    assert_eq!(actual.len(), expected.len(), "different number of points");
    for (a, e) in actual.iter().zip(expected) {
        for k in 0..3 {
            assert_close(a[k], e[k], 0.0, tol);
        }
    }
}

// ---- oracles for resultants and subresultants (I3b): determinants, no PRS ----------

/// The determinant of a square matrix, by elimination over the fractions (the oracle for
/// the resultant: no subresultant algorithm in it).
pub fn determinant(mut m: Vec<Vec<Rational>>) -> Rational {
    let n = m.len();
    let mut det = Rational::ONE;
    for col in 0..n {
        let Some(pivot) = (col..n).find(|&r| !m[r][col].is_zero()) else { return Rational::ZERO };
        if pivot != col {
            m.swap(col, pivot);
            det = -det;
        }
        let lead = m[col][col].clone();
        det = det.checked_mul(&lead).unwrap();
        let pivot_row = m[col].clone();
        for row in &mut m[col + 1..] {
            let factor = row[col].checked_div(&lead).unwrap();
            for (entry, p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                *entry = entry.checked_sub(&factor.checked_mul(p).unwrap()).unwrap();
            }
        }
    }
    det
}

/// The rows x^(k−1)·a, …, x·a, a, each written as the coefficients of x^(width−1) down to
/// x⁰: Sylvester's rows for a.
pub fn shifted_rows(a: &Poly, k: usize, width: usize) -> Vec<Vec<Rational>> {
    (0..k)
        .rev()
        .map(|shift| {
            (0..width)
                .rev()
                .map(|power| {
                    power
                        .checked_sub(shift)
                        .and_then(|i| a.coeffs().get(i))
                        .cloned()
                        .unwrap_or(Rational::ZERO)
                })
                .collect()
        })
        .collect()
}

/// The j-th subresultant of a and b (deg a = m ≥ deg b = n > j), by its definition: the
/// rows x^(n−j−1)·a … a and x^(m−j−1)·b … b, the first m + n − 2j − 1 columns (the powers
/// down to x^(j+1)), and one more, x^i's, for each i ≤ j: Sⱼ = Σ det(that matrix)·xⁱ.
pub fn subresultant_by_determinants(a: &Poly, b: &Poly, j: usize) -> Poly {
    let (m, n) = (a.degree().unwrap(), b.degree().unwrap());
    let width = m + n - j;
    let rows: Vec<Vec<Rational>> = [shifted_rows(a, n - j, width), shifted_rows(b, m - j, width)].concat();
    let coeffs = (0..=j)
        .map(|i| {
            let column = width - 1 - i; // where x^i is
            let pick = |row: &Vec<Rational>| {
                let mut kept = row[..m + n - 2 * j - 1].to_vec();
                kept.push(row[column].clone());
                kept
            };
            determinant(rows.iter().map(pick).collect())
        })
        .collect();
    Poly::new(coeffs).unwrap()
}

/// res(a, b) as the determinant of Sylvester's matrix.
pub fn resultant_by_sylvester(a: &Poly, b: &Poly) -> Rational {
    let (m, n) = (a.degree().unwrap(), b.degree().unwrap());
    determinant([shifted_rows(a, n, m + n), shifted_rows(b, m, m + n)].concat())
}

/// What `solve_equation` found, its roots listed (O9a): none as nothing listed. Panics on an
/// error or a can't-tell, saying which.
pub fn solutions(
    answer: mathcore::Result<mathcore::Verdict<mathcore::Solutions>>,
    x: &str,
) -> mathcore::Solutions {
    match answer {
        Ok(mathcore::Verdict::Found(found)) => found.value,
        Ok(mathcore::Verdict::None(proof)) => mathcore::Solutions {
            unknown: x.to_string(),
            roots: Vec::new(),
            everything: None,
            intervals: Vec::new(),
            unsolved: Vec::new(),
            non_real: Vec::new(),
            families: Vec::new(),
            not_real: proof == mathcore::Proof::NotReal,
            unlisted_non_real: false,
            cases: Vec::new(),
            decimals: Vec::new(),
            within: None,
            nonzero: Vec::new(),
        },
        other => panic!("solving for {x}: {other:?}"),
    }
}

/// A solve's system answer (found or none), if it is one.
pub fn system_of(
    answer: &mathcore::Result<mathcore::Verdict<mathcore::Solved>>,
) -> Option<mathcore::Verdict<mathcore::SystemSolutions>> {
    match answer {
        Ok(mathcore::Verdict::Found(mathcore::Found {
            value: mathcore::Solved::System(s),
            exactness,
            coverage,
        })) => Some(mathcore::Verdict::Found(mathcore::Found {
            value: s.clone(),
            exactness: *exactness,
            coverage: coverage.clone(),
        })),
        Ok(mathcore::Verdict::None(proof)) => Some(mathcore::Verdict::None(proof.clone())),
        Ok(mathcore::Verdict::Found(_) | mathcore::Verdict::CantTell(_)) | Err(_) => None,
    }
}

/// A solve's one-equation answer, its roots listed (none as nothing listed), if it is one.
pub fn equation_of(
    answer: &mathcore::Result<mathcore::Verdict<mathcore::Solved>>,
    x: &str,
) -> Option<mathcore::Solutions> {
    match answer {
        Ok(mathcore::Verdict::Found(mathcore::Found { value: mathcore::Solved::Equation(s), .. })) => {
            Some(s.clone())
        }
        Ok(mathcore::Verdict::None(proof)) => Some(solutions(Ok(mathcore::Verdict::None(proof.clone())), x)),
        Ok(mathcore::Verdict::Found(_) | mathcore::Verdict::CantTell(_)) | Err(_) => None,
    }
}

/// A solve that can't tell, as the refusal these tests read: since 2026-12-23 it's an answer
/// with its reason, not an error.
#[allow(dead_code)]
pub fn refusing(
    answer: mathcore::Result<mathcore::Verdict<mathcore::Solved>>,
) -> mathcore::Result<mathcore::Verdict<mathcore::Solved>> {
    match answer {
        Ok(mathcore::Verdict::CantTell(why)) => Err(mathcore::MathError::new(why.to_string())),
        other => other,
    }
}
