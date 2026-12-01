//! Helpers shared by the test files.
#![allow(dead_code)] // each test file uses a different subset

use mathcore::{BinOp, Expr, Number, Poly, Rational};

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
