//! Simplifying through the canonical form, with guards (Track C, C1d): the examples.

use mathcore::{Guard, compile, diff, parse, simplify};

/// The simplified text with its guards, as `show` prints it.
fn s(text: &str) -> String {
    simplify(&parse(text).unwrap()).to_string()
}

#[test]
fn identities_and_like_terms() {
    assert_eq!(s("0 + x*1"), "x");
    assert_eq!(s("x - x"), "0");
    assert_eq!(s("2*3 + x^0"), "7");
    assert_eq!(s("x*2"), "2*x");
    assert_eq!(s("x + x"), "2*x");
    assert_eq!(s("x*x"), "x^2");
    assert_eq!(s("1 + x + x^2 + 2*x"), "x^2 + 3*x + 1");
    assert_eq!(s("x + 1 - (1 + x)"), "0");
    assert_eq!(s("0.1*x + 0.2*x - 0.3*x"), "0");
    assert_eq!(s("1/x + 1/x"), "2/x"); // nothing cancelled: no guard
}

#[test]
fn cancelled_denominators_become_guards() {
    assert_eq!(s("x/x"), "1 {x ≠ 0}");
    assert_eq!(s("x^2/x"), "x {x ≠ 0}");
    assert_eq!(s("(x + 1)/(x + 1)"), "1 {x + 1 ≠ 0}");
    assert_eq!(s("(2*x + 2)/(x + 1)"), "2 {x + 1 ≠ 0}");
    assert_eq!(s("x*y/(x*y)"), "1 {x ≠ 0}{y ≠ 0}");
    assert_eq!(s("x*y/x"), "y {x ≠ 0}");
}

/// The three rules the old simplify had that lost the hole at x = 0 now keep it.
#[test]
fn the_old_rules_that_lost_holes_keep_them() {
    assert_eq!(s("0*(1/x)"), "0 {x ≠ 0}");
    assert_eq!(s("(1/x)^0"), "1 {x ≠ 0}");
    assert_eq!(s("1/x - 1/x"), "0 {x ≠ 0}");
}

#[test]
fn vanished_partial_functions_become_guards() {
    assert_eq!(s("ln(x) - ln(x)"), "0 {x > 0}");
    assert_eq!(s("sqrt(x) - sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("asin(x) - asin(x)"), "0 {-1 ≤ x ≤ 1}");
    assert_eq!(s("x^(1/3) - x^(1/3)"), "0 {x ≥ 0}");
    assert_eq!(s("x^(-1/2) - x^(-1/2)"), "0 {x > 0}");
    assert_eq!(s("tan(x) - tan(x)"), "0 {tan(x) defined}");
    // a nonzero denominator already says it's defined
    assert_eq!(s("sqrt(x)/sqrt(x)"), "1 {sqrt(x) ≠ 0}");
    // total functions need no guard
    assert_eq!(s("sin(x) - sin(x)"), "0");
    assert_eq!(s("0*exp(x)"), "0");
}

#[test]
fn guards_that_always_hold_are_dropped() {
    assert_eq!(s("sqrt(2) - sqrt(2)"), "0");
    assert_eq!(s("2/2"), "1");
    assert_eq!(s("pi/pi"), "1");
}

#[test]
fn undefined_stays_written() {
    assert_eq!(s("1/0"), "1/0");
    assert_eq!(s("x/0"), "x/0");
}

#[test]
fn guards_are_expressions() {
    let simplified = simplify(&parse("ln(x)/x - ln(x)/x").unwrap());
    assert_eq!(simplified.expr.to_string(), "0");
    assert_eq!(
        simplified.guards,
        vec![Guard::NonZero(parse("x").unwrap()), Guard::Defined(parse("ln(x)").unwrap())]
    );
}

/// A derivative that cancels keeps its hole when it's drawn: diff gives the tree as
/// differentiated when simplifying it would lose something, and `show` finds the guards.
#[test]
fn derivatives_keep_their_holes() {
    let d = diff(&parse("x^2/x").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    assert!(!f.eval(&[0.0]).is_finite(), "{d} at 0");
    assert_eq!(f.eval(&[3.0]), 1.0);
    assert_eq!(simplify(&d).to_string(), "1 {x ≠ 0}");
    // nothing cancelled: the simplified derivative
    assert_eq!(diff(&parse("x^3 + 1/x").unwrap(), "x").unwrap().to_string(), "3*x^2 - 1/x^2");
}
