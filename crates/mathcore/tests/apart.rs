//! Partial fractions (Track C, C2e): the examples. The rules for every input (the parts
//! add back up to the input exactly, planted denominators split) are in properties.rs; the
//! limits in stress.rs; the linear solver in tests/linear.rs.

mod common;

use common::p;
use mathcore::{apart, parse};

/// `apart` of the text, printed.
fn split(text: &str) -> String {
    apart(&p(text), None).unwrap_or_else(|e| panic!("apart({text}) failed: {e}")).to_string()
}

fn refused(text: &str) -> String {
    match apart(&p(text), None) {
        Ok(e) => panic!("apart({text}) should fail, gave {e}"),
        Err(e) => e.message,
    }
}

#[test]
fn the_designs_example() {
    assert_eq!(split("1/(x^2 - 1)"), "1/(2*(x - 1)) - 1/(2*(x + 1))");
}

#[test]
fn distinct_linear_factors() {
    assert_eq!(split("(3*x + 5)/((x + 1)*(x + 2))"), "2/(x + 1) + 1/(x + 2)");
    assert_eq!(split("1/(x*(x - 1))"), "-1/x + 1/(x - 1)");
}

#[test]
fn repeated_factors_get_one_part_per_power() {
    assert_eq!(split("1/(x^2*(x + 1))"), "-1/x + 1/x^2 + 1/(x + 1)");
    assert_eq!(split("(x + 2)/(x + 1)^2"), "1/(x + 1) + 1/(x + 1)^2");
}

#[test]
fn quadratic_factors_get_a_linear_numerator() {
    assert_eq!(split("1/(x*(x^2 + 1))"), "1/x - x/(x^2 + 1)");
    assert_eq!(split("(x^3 + 1)/(x^2 + 1)^2"), "x/(x^2 + 1) - (x - 1)/(x^2 + 1)^2");
    // irreducible over the rationals, though it has real roots: kept whole (decision 1)
    assert_eq!(split("1/(x*(x^2 - 2))"), "-1/(2*x) + x/(2*(x^2 - 2))");
}

#[test]
fn a_polynomial_part_comes_first() {
    assert_eq!(split("x^3/(x^2 - 1)"), "x + 1/(2*(x - 1)) + 1/(2*(x + 1))");
    assert_eq!(split("(x^2 + 1)/1"), "x^2 + 1");
    assert_eq!(split("1/x"), "1/x");
}

#[test]
fn the_variable_is_given_or_the_only_one() {
    let e = p("1/(t^2 - t)");
    assert_eq!(apart(&e, Some("t")).unwrap().to_string(), "-1/t + 1/(t - 1)");
    assert_eq!(apart(&e, None).unwrap().to_string(), "-1/t + 1/(t - 1)");
    assert_eq!(parse("apart(1/(t^2 - t), t)").unwrap().to_string(), "-1/t + 1/(t - 1)");
    assert!(apart(&p("1/(x*y)"), None).unwrap_err().message.contains("apart(f, x)"));
    assert!(apart(&p("1/(x^2 - a)"), Some("x")).unwrap_err().message.contains("a"));
}

#[test]
fn what_it_cant_split() {
    assert!(refused("1/(x^3 + x + 1)").contains("x^3 + x + 1"));
    assert!(refused("sin(x)/(x + 1)").contains("polynomials"));
    assert!(refused("1/(x^2 - approx(2))").contains("exact"));
    assert!(refused("7").contains("variable"));
}

#[test]
fn holes_stay() {
    // x/x cancelled while reading: the hole is a condition (C2c′)
    assert_eq!(split("x/(x*(x - 1))"), "1/(x - 1) {x ≠ 0}");
}

#[test]
fn many_distinct_linear_factors() {
    // O4c (docs/design/numbers.md): 15 distinct roots used to say "the numbers got too
    // big" (the elimination over fractions passed i128); the solver works modulo primes now
    for n in [15, 20] {
        let roots: Vec<String> = (1..=n).map(|k| format!("(x - {k})")).collect();
        let parts = split(&format!("1/({})", roots.join("*")));
        // the cover-up rule: the part over x − k is 1/∏_{j≠k}(k − j); for k = n that's
        // 1/(n − 1)!, first in textbook order (19! prints in e-notation, so check 15's)
        let last: i128 = (1..n).product();
        assert!(n != 15 || parts.starts_with(&format!("1/({last}*(x - {n}))")), "{n} roots: {parts}");
        assert_eq!(parts.matches("/(").count(), n as usize, "{n} roots: one part each: {parts}");
    }
}
