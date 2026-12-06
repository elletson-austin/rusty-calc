//! Factoring (Track C, C2c): the examples. The rules for every input (it keeps the value,
//! expanding it gives back the expanded input, planted roots are found) are in
//! properties.rs; huge inputs in stress.rs.

mod common;

use common::p;
use mathcore::{Poly, Rational, factor, parse, simplify};

/// `factor` of the text, printed.
fn factored(text: &str) -> String {
    factor(&p(text)).unwrap_or_else(|e| panic!("factor({text}) failed: {e}")).to_string()
}

fn refused(text: &str) -> String {
    match factor(&p(text)) {
        Ok(e) => panic!("factor({text}) should fail, gave {e}"),
        Err(e) => e.message,
    }
}

#[test]
fn the_designs_examples() {
    assert_eq!(factored("2*x^3 - 2*x"), "2*x*(x - 1)*(x + 1)");
    assert_eq!(factored("4*x^2 - 4*x + 1"), "(2*x - 1)^2");
    assert_eq!(factored("x^2 - y^2"), "(x - y)*(x + y)");
    assert_eq!(factored("x^2 - 2"), "x^2 - 2");
}

#[test]
fn the_common_factor() {
    assert_eq!(factored("6*x^2*y + 4*x*y"), "2*x*y*(3*x + 2)");
    assert_eq!(factored("2*x + 2"), "2*(x + 1)");
    assert_eq!(factored("x/2 + 1/3"), "(3*x + 2)/6");
    assert_eq!(factored("x^3 + x^2"), "x^2*(x + 1)");
    // many atoms, not homogeneous: only the common factor
    assert_eq!(factored("x^2 + x*y + x + y"), "x^2 + x*y + x + y");
    assert_eq!(factored("x^2*y + x*y + x"), "x*(x*y + y + 1)");
}

#[test]
fn rational_roots_with_multiplicities() {
    assert_eq!(factored("x^2 - 3*x + 2"), "(x - 2)*(x - 1)");
    assert_eq!(factored("6*x^2 - x - 1"), "(2*x - 1)*(3*x + 1)");
    assert_eq!(factored("x^3 - 3*x^2 + 3*x - 1"), "(x - 1)^3");
    assert_eq!(factored("(x - 1)^2*(x + 2) + 0"), "(x - 1)^2*(x + 2)");
    assert_eq!(factored("x^4 - 1"), "(x^2 + 1)*(x - 1)*(x + 1)");
    assert_eq!(factored("x^3 - 8"), "(x^2 + 2*x + 4)*(x - 2)");
}

#[test]
fn what_stays_unfactored() {
    // irreducible over the rationals
    assert_eq!(factored("x^2 + 1"), "x^2 + 1");
    assert_eq!(factored("x^3 + x + 1"), "x^3 + x + 1");
    // (x³ + x + 1)(x³ − x + 1), only into cubics: not found (Hensel, later if ever)
    assert_eq!(factored("x^6 + 2x^3 - x^2 + 1"), "x^6 + 2*x^3 - x^2 + 1");
}

#[test]
fn quadratic_factors_are_found() {
    // Kronecker's method (C4), for what has no rational root
    assert_eq!(factored("x^4 + 4"), "(x^2 - 2*x + 2)*(x^2 + 2*x + 2)");
    assert_eq!(factored("x^4 + 3x^3 - 3x^2 + 6x - 10"), "(x^2 + 2)*(x^2 + 3*x - 5)");
    assert_eq!(factored("(x - 1)*(x^4 + 4)"), "(x^2 - 2*x + 2)*(x^2 + 2*x + 2)*(x - 1)");
    // nothing to do
    assert_eq!(factored("x"), "x");
    assert_eq!(factored("7"), "7");
    assert_eq!(factored("sin(x)"), "sin(x)");
}

#[test]
fn signs_go_out_front() {
    assert_eq!(factored("1 - x^2"), "-(x - 1)*(x + 1)");
    assert_eq!(factored("2 - 2*x"), "-2*(x - 1)");
    assert_eq!(factored("-(x - 1)^2 + 0"), "-(x - 1)^2");
    // a sign on one factor alone is that sum (decided 2026-11-23: Canon doesn't change)
    assert_eq!(factored("1 - x"), "-x + 1");
}

#[test]
fn in_any_one_atom() {
    assert_eq!(factored("sin(x)^2 - 1"), "(sin(x) - 1)*(sin(x) + 1)");
    assert_eq!(factored("pi^2 + 2*pi + 1"), "(pi + 1)^2");
    // what's inside an atom isn't touched, expanded or factored
    assert_eq!(factored("sin(x^2 - 1)"), "sin(x^2 - 1)");
    assert_eq!(factored("sin((x + 1)^2) + sin((x + 1)^2)*x"), "sin((x + 1)^2)*(x + 1)");
}

#[test]
fn homogeneous_in_two_atoms() {
    assert_eq!(factored("x^3 + y^3"), "(x^2 - x*y + y^2)*(x + y)");
    assert_eq!(factored("x^2 + 2*x*y + y^2"), "(x + y)^2");
    assert_eq!(factored("6*x^2 + x*y - y^2"), "(3*x - y)*(2*x + y)");
    assert_eq!(factored("x^2*y - y^3"), "y*(x - y)*(x + y)");
}

#[test]
fn products_are_factored_factor_by_factor() {
    assert_eq!(factored("(x^2 - 1)*(x + 1)"), "(x - 1)*(x + 1)^2");
    assert_eq!(factored("(x^2 - 1)^2"), "(x - 1)^2*(x + 1)^2");
    // it expands what it's given first
    assert_eq!(factored("(x + 1)^2 - 1"), "x*(x + 2)");
    assert_eq!(factored("x*(x + 3) + 2"), "(x + 1)*(x + 2)");
}

#[test]
fn fractions_factor_above_and_below_and_cancel_nothing() {
    assert_eq!(factored("(x^2 - 1)/(x^2 + 2*x + 1)"), "(x - 1)*(x + 1)/(x + 1)^2");
    assert_eq!(factored("1/(x^2 - 1)"), "1/((x - 1)*(x + 1))");
    assert_eq!(factored("x + 1/x"), "(x^2 + 1)/x");
    assert_eq!(factored("1/(x + 1) + 1/(x - 1)"), "2*x/((x - 1)*(x + 1))");
    // cancelling is simplify's, which keeps the hole as a guard
    let f = factor(&p("(x^2 - 1)/(x + 1)")).unwrap();
    assert_eq!(f.to_string(), "(x - 1)*(x + 1)/(x + 1)");
    assert_eq!(simplify(&f).to_string(), "x - 1 {x + 1 ≠ 0}");
}

#[test]
fn two_atoms_with_powers_of_each_pulled_out() {
    assert_eq!(factored("x^3*y - x*y^3"), "x*y*(x - y)*(x + y)");
    assert_eq!(factored("x^2*y^3 - x^3*y^2"), "-x^2*y^2*(x - y)");
    assert_eq!(factored("x^3*y^2 + x^2*y^3"), "x^2*y^2*(x + y)");
    assert_eq!(factored("x^4 - y^4"), "(x^2 + y^2)*(x - y)*(x + y)");
    assert_eq!(factored("2*x^2*y - 2*y^3"), "2*y*(x - y)*(x + y)");
    assert_eq!(factored("x^2*y - y"), "y*(x - 1)*(x + 1)");
    // negative powers: the fraction's denominator
    assert_eq!(factored("1/x^2 + 1/x"), "(x + 1)/x^2");
    assert_eq!(factored("y/x^2 - y/x^3"), "y*(x - 1)/x^3");
}

#[test]
fn cyclotomic_and_repeated_factors() {
    // x⁶ − 1 = Φ₁Φ₂Φ₃Φ₆ and x⁸ − 1 = Φ₁Φ₂Φ₄Φ₈
    assert_eq!(factored("x^6 - 1"), "(x^2 - x + 1)*(x^2 + x + 1)*(x - 1)*(x + 1)");
    assert_eq!(factored("x^8 - 1"), "(x^4 + 1)*(x^2 + 1)*(x - 1)*(x + 1)");
    // Sophie Germain: x⁴ + 4 = (x² − 2x + 2)(x² + 2x + 2)
    assert_eq!(factored("x^4 + 4"), "(x^2 - 2*x + 2)*(x^2 + 2*x + 2)");
    assert_eq!(factored("x^4 + x^2 + 1"), "(x^2 - x + 1)*(x^2 + x + 1)");
    assert_eq!(factored("6*x^2 + 5*x - 4"), "(2*x - 1)*(3*x + 4)");
    assert_eq!(factored("x^4 + 4*x^3 + 6*x^2 + 4*x + 1"), "(x + 1)^4");
    assert_eq!(factored("(x^2 - 1)^3*(x + 2)^2"), "(x - 1)^3*(x + 1)^3*(x + 2)^2");
}

#[test]
fn approximate_numbers_are_refused() {
    assert_eq!(refused("approx(2)*x^2 - 2"), "factor needs exact numbers");
    assert_eq!(refused("x^2 - approx(2)"), "factor needs exact numbers");
    // inside an atom is fine: the atom is one thing
    assert_eq!(
        factored("sin(approx(2)*x)^2 - 1"),
        "(sin(2*x) - 1)*(sin(2*x) + 1)".replace("2*x", "approx(2)*x")
    );
}

#[test]
fn factor_is_a_function_while_parsing() {
    assert_eq!(parse("factor(x^2 - 1)").unwrap().to_string(), "(x - 1)*(x + 1)");
    assert_eq!(parse("factor(x^2 - 1) + 1").unwrap().to_string(), "(x - 1)*(x + 1) + 1");
    assert!(parse("factor(x, y)").is_err());
}

#[test]
fn the_result_reads_back_as_itself() {
    for text in ["2*x^3 - 2*x", "1 - x^2", "x/2 + 1/3", "x^3 + y^3", "1/(x^2 - 1)"] {
        let once = factored(text);
        assert_eq!(factored(&once), once, "{text}");
    }
}

// ---- Poly::factor ------------------------------------------------------------

fn poly(coeffs: &[i128]) -> Poly {
    Poly::new(coeffs.iter().map(|&c| Rational::integer(c)).collect()).unwrap()
}

#[test]
fn poly_factor_gives_content_and_primitive_factors() {
    let f = poly(&[-2, 0, 2]).factor().unwrap(); // 2x² − 2
    assert_eq!(f.content, Rational::integer(2));
    assert_eq!(f.factors, vec![(poly(&[-1, 1]), 1), (poly(&[1, 1]), 1)]);
    let f = poly(&[1, -4, 4]).factor().unwrap(); // (2x − 1)²
    assert_eq!(f.factors, vec![(poly(&[-1, 2]), 2)]);
    let f = poly(&[0, 0, 1, 1]).factor().unwrap(); // x²(x + 1)
    assert_eq!(f.factors, vec![(poly(&[1, 1]), 1), (poly(&[0, 1]), 2)]);
    let f = Poly::zero().factor().unwrap();
    assert_eq!((f.content, f.factors), (Rational::ZERO, vec![]));
}

#[test]
fn big_constant_terms_only_try_small_divisors() {
    // (x − 3)(x² + 10^30): a constant past 10^12, so only divisors up to 10^6 are tried:
    // 3 is one of them
    let big = 10i128.pow(30);
    let f = poly(&[-3 * big, big, -3, 1]).factor().unwrap();
    assert_eq!(f.factors, vec![(poly(&[-3, 1]), 1), (poly(&[big, 0, 1]), 1)]);
}
