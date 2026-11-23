//! Helpers shared by the test files.
#![allow(dead_code)] // each test file uses a different subset

use mathcore::{BinOp, Expr, Number};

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
