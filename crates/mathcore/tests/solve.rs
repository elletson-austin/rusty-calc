//! Solving (C4, docs/design/cas/c4-solving.md): `solve(x^2 = 2, x)`, exact first. C4a:
//! polynomials over ℝ, by factoring and the quadratic formula. Planted roots are in
//! properties.rs.

mod common;

use common::p;
use mathcore::{
    Definitions, Expr, MathError, Solutions, expand, parse_definition, simplify, solve_with, substitute,
};

fn solve(args: &str) -> mathcore::Result<Solutions> {
    solve_with(&format!("solve({args})"), &Definitions::default())
}

/// `solve(args)`, printed. Also checks that each root makes the equation hold exactly.
fn solved(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let difference = match equation.split_once('=') {
        Some((lhs, rhs)) => p(&format!("({lhs}) - ({rhs})")),
        None => p(equation),
    };
    for root in found.roots.iter().chain(&found.non_real) {
        let at_root = substitute(&difference, &found.unknown, root).unwrap();
        assert_eq!(
            simplify(&expand(&at_root).unwrap()).expr,
            Expr::int(0),
            "solve({args}): {root} isn't a root"
        );
    }
    found.to_string()
}

fn refused(args: &str) -> String {
    let e: MathError = solve(args).expect_err(args);
    e.to_string()
}

#[test]
fn linear_and_quadratic() {
    assert_eq!(solved("2x + 3 = 7, x"), "x = 2");
    assert_eq!(solved("x^2 = 2, x"), "x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(solved("x^2 = 8, x"), "x = -2*sqrt(2) or x = 2*sqrt(2)");
    assert_eq!(solved("x^2 = 1/2, x"), "x = -sqrt(2)/2 or x = sqrt(2)/2");
    assert_eq!(solved("x^2 - 3x + 1 = 0, x"), "x = (3 - sqrt(5))/2 or x = (3 + sqrt(5))/2");
    assert_eq!(solved("x^2 - 5x + 6 = 0, x"), "x = 2 or x = 3");
    // no '=' means = 0
    assert_eq!(solved("x^2 - 2, x"), "x = -sqrt(2) or x = sqrt(2)");
}

#[test]
fn factoring_first() {
    assert_eq!(solved("x^3 - 2x = 0, x"), "x = -sqrt(2) or x = 0 or x = sqrt(2)");
    assert_eq!(solved("(x - 1)^2 = 0, x"), "x = 1");
    assert_eq!(solved("(x^2 - 2)*(x - 3) = 0, x"), "x = -sqrt(2) or x = sqrt(2) or x = 3");
    // a factor of degree 3 without a rational root has no formula here (yet)
    assert_eq!(solved("(x - 1)*(x^3 - x - 1) = 0, x"), "x = 1; not solved exactly: x^3 - x - 1 = 0");
    assert_eq!(solved("x^5 - x - 1 = 0, x"), "not solved exactly: x^5 - x - 1 = 0");
}

#[test]
fn no_real_roots() {
    assert_eq!(solved("x = x + 1, x"), "no solutions");
}

/// C4b, decision 6: the unknown ranges over ℝ, and the non-real roots are noted after the
/// real ones, exact (each checked to make the equation exactly 0 by `solved`).
#[test]
fn complex_roots_are_noted() {
    assert_eq!(solved("x^2 + 1 = 0, x"), "no real solutions; in ℂ: x = -i or x = i");
    assert_eq!(solved("x^3 = 1, x"), "x = 1; in ℂ also: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2");
    assert_eq!(solved("(x^2 + 1)*(x - 2) = 0, x"), "x = 2; in ℂ also: x = -i or x = i");
    assert_eq!(solved("x^2 + 2x + 5 = 0, x"), "no real solutions; in ℂ: x = -1 - 2*i or x = -1 + 2*i");
    assert_eq!(solved("x^2 = -2, x"), "no real solutions; in ℂ: x = -sqrt(2)*i or x = sqrt(2)*i");
    assert_eq!(solved("4x^2 + 1 = 0, x"), "no real solutions; in ℂ: x = -i/2 or x = i/2");
    assert_eq!(solved("x^2 + 8 = 0, x"), "no real solutions; in ℂ: x = -2*sqrt(2)*i or x = 2*sqrt(2)*i");
    assert_eq!(solved("2x^2 - 2x + 1 = 0, x"), "no real solutions; in ℂ: x = (1 - i)/2 or x = (1 + i)/2");
    // two pairs, by real part, then imaginary part
    assert_eq!(
        solved("(x^2 + 4)*(x^2 - 2x + 2) = 0, x"),
        "no real solutions; in ℂ: x = -2*i or x = 2*i or x = 1 - i or x = 1 + i"
    );
    // an unsolved factor may have real roots: no "no real solutions"
    assert_eq!(
        solved("(x^2 + 1)*(x^5 - x - 1) = 0, x"),
        "in ℂ: x = -i or x = i; not solved exactly: x^5 - x - 1 = 0"
    );
}

#[test]
fn conditions_are_decided_at_complex_roots() {
    // x ≠ 0 holds at ±i: a + b·i with b ≠ 0 isn't 0
    assert_eq!(solved("(x^2 + 1)/x = 0, x"), "no real solutions; in ℂ: x = -i or x = i");
    assert_eq!(
        solved("(x^2 + x + 1)/(x - 1) = 0, x"),
        "no real solutions; in ℂ: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2"
    );
    // ln(x) needs x > 0, which no non-real number is
    assert_eq!(solved("ln(x) + x^2 + 1 = ln(x), x"), "no solutions");
}

#[test]
fn i_is_not_an_unknown() {
    assert!(refused("i^2 = 1, i").contains("variable name"), "{}", refused("i^2 = 1, i"));
    // an equation with i in it isn't a polynomial with rational coefficients (yet)
    assert!(refused("x^2 = i, x").contains("exactly"), "{}", refused("x^2 = i, x"));
}

#[test]
fn the_domain_holds() {
    // x^2/x isn't defined at 0, its only root
    assert_eq!(solved("x^2/x = 0, x"), "no solutions");
    assert_eq!(solved("x/x = 1, x"), "every x {x ≠ 0}");
    assert_eq!(solved("x = x, x"), "every x");
    assert_eq!(solved("1/x = 2, x"), "x = 0.5");
    assert_eq!(solved("(x^2 - 1)/(x - 1) = 0, x"), "x = -1");
}

#[test]
fn what_it_refuses() {
    assert!(refused("x^2 = 2").contains("solve(x^2 = 2, x)"), "{}", refused("x^2 = 2"));
    assert!(refused("a*x = 1, x").contains("a would be a parameter"), "{}", refused("a*x = 1, x"));
    assert!(refused("sin(x) = 1/2, x").contains("exactly"), "{}", refused("sin(x) = 1/2, x"));
    assert!(refused("x = 1 = 2, x").contains("one '='"));
    assert!(refused("x^2 = 2, 3").contains("unknown"));
    // approximate numbers are for Step 7c's numeric roots (decision 1)
    assert!(refused("x^2 = approx(2), x").contains("exact"), "{}", refused("x^2 = approx(2), x"));
}

#[test]
fn definitions_are_inlined() {
    let defs = Definitions::new(&[parse_definition("f(t) = t^2 - 4").unwrap()]).unwrap();
    let found = solve_with("solve(f(x) = 0, x)", &defs).unwrap();
    assert_eq!(found.to_string(), "x = -2 or x = 2");
    let defs = Definitions::new(&[parse_definition("a = 2").unwrap()]).unwrap();
    assert!(solve_with("solve(a^2 = 4, a)", &defs).is_err());
}

#[test]
fn conditions_are_decided_at_irrational_roots() {
    // x - 2 ≠ 0 at (3 ± √5)/2, decided exactly (Canon knows the sign of a + b√m)
    assert_eq!(solved("(x^2 - 3x + 1)/(x - 2) = 0, x"), "x = (3 - sqrt(5))/2 or x = (3 + sqrt(5))/2");
    // ln(x) needs x > 0: only one of ±√2 is a root
    assert_eq!(solved("ln(x) + x^2 - 2 = ln(x), x"), "x = sqrt(2)");
}
