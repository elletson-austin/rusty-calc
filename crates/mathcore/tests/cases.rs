//! The special cases of a solve with parameters (C4i, docs/design/cas/c4-solving.md): the
//! main answer, then each special value of the parameters on the same answer:
//! `x = 1/a {a ≠ 0}; for a = 0: no solutions`. Random systems are in properties.rs.

mod common;

use mathcore::{Definitions, Solved, Verdict, solve_with};

fn solve(args: &str) -> mathcore::Result<Verdict<Solved>> {
    common::refusing(solve_with(&format!("solve({args})"), &Definitions::default()))
}

/// `solve(args)`, printed.
fn solved(args: &str) -> String {
    solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}")).to_string()
}

/// C4i, the bug: `a*x + y = 1, 2*a*x + 2*y = 3` has no solutions for any a (row 2 - 2·row 1
/// is 0 = 1), but eliminating on the pivot a leaves the row `0 = a`, which said "solutions
/// only where a = 0"; at a = 0 the system is y = 1, 2y = 3: none either.
#[test]
fn a_leftover_row_that_is_a_pivot_multiple_means_no_solutions() {
    assert_eq!(solved("a*x + y = 1, 2*a*x + 2*y = 3, x, y"), "no solutions");
}

/// The leftover 3 - 2a isn't the pivot's: solutions exist at a = 3/2 only, an equality the
/// answer states as the case it is.
#[test]
fn a_leftover_row_that_is_a_parameter_equation_gives_its_case() {
    assert_eq!(solved("x + y = a, 2x + 2y = 3, x, y"), "no solutions; for a = 1.5: x = 1.5 - y; y free");
}

/// C4j: a case's answer may split on another parameter. `a*x = b` at a = 0 is `0 = b`: no
/// solutions, except where b = 0 (every x). A case inside a case prints in parentheses.
#[test]
fn a_leftover_equation_in_the_parameters_is_a_case_of_its_own() {
    assert_eq!(solved("a*x = b, x"), "x = b/a {a ≠ 0}; for a = 0: (no solutions; for b = 0: every x)");
    // the condition may have two parameters: it is solved for one
    assert_eq!(
        solved("a*x + b = c, x"),
        "x = (c - b)/a {a ≠ 0}; for a = 0: (no solutions; for b = c: every x)"
    );
    // x cancels out (0*x): it holds for every x where its parameters say so
    assert_eq!(solved("0*x + a + b = 2, x"), "no solutions; for a = 2 - b: every x");
}

/// The quadratic ends where nothing is left: a = 0, then b = 0, then c = 0.
#[test]
fn the_quadratic_splits_down_to_the_constant() {
    let text = solved("a*x^2 + b*x + c = 0, x");
    assert!(
        text.ends_with("for a = 0: (x = -c/b {b ≠ 0}; for b = 0: (no solutions; for c = 0: every x))"),
        "{text}"
    );
}

/// A guard with several parameters is a case for one of them, shown with its own guard; the
/// d = 0 branch of that value is not a case (the answer doesn't claim it).
#[test]
fn a_guard_of_several_parameters_is_a_case_for_one() {
    assert_eq!(
        solved("(a*d - b*c)*x = 1, x"),
        "x = 1/(a*d - b*c) {a*d - b*c ≠ 0}; for a = b*c/d {d ≠ 0}: no solutions"
    );
    assert_eq!(
        solved("a*b*x = c, x"),
        "x = c/(a*b) {a*b ≠ 0}; for a = 0: (no solutions; for c = 0: every x); for b = 0: (no solutions; for c = 0: every x)"
    );
}

/// No parameter of the guard can be solved for exactly: it stays the guard alone.
#[test]
fn a_guard_with_no_exact_value_stays_the_guard() {
    assert_eq!(solved("(a^2 + b^2)*x = 1, x"), "x = 1/(a^2 + b^2) {a^2 + b^2 ≠ 0}");
}

/// A condition on the parameters that can't be found whole is "can't tell", never "no
/// solutions": `a^2 + b^2 = 0` has solutions in a and b (a = b = 0), not found here.
#[test]
fn an_equation_among_parameters_that_cant_be_stated_is_refused() {
    let error = solve("0*x + a^2 + b^2 = 1, x").expect_err("a condition solve can't state");
    assert!(error.to_string().contains("among the parameters"), "{error}");
}

/// Cases nest at most MAX_LEVELS deep, and 8 cases in all.
#[test]
fn nested_cases_are_bounded() {
    let text = solved("a*x^3 + b*x^2 + c*x + d = 0, x");
    assert!(text.matches("; for ").count() <= 8, "{text}");
}

/// (k, not e: e is Euler's number, a constant decided nonzero, so `0 = e` has no solutions.)
/// C4k: a root whose guard is decided false is dropped. The coefficient of x in
/// `(b*c/d*d - b*c)*x = e` is 0 where d ≠ 0 (Canon leaves it unreduced, simplifying makes it
/// `0`), so undoing's root `k/0 {0 ≠ 0}` is no root. What is left is `0 = k`, an equation
/// among the parameters, said so rather than "no solutions" (it holds where k = 0).
#[test]
fn a_root_whose_guard_is_decided_false_is_dropped() {
    for input in ["(b*c/d*d - b*c)*x = k, x", "(d/d - 1)*x = k, x"] {
        let answer = solve(input).map(|a| a.to_string());
        let shown = format!("{answer:?}");
        assert!(!shown.contains("0 ≠ 0") && !shown.contains("e/0"), "{input}: {shown}");
        let message = answer.expect_err("0 = k is not a root of anything");
        assert!(message.message.contains("holds for every x when -k is 0"), "{input}: {message}");
    }
}

/// C4k: a parameter in a system's denominator is cleared; where it is 0 the system is
/// defined nowhere, a case of its own. A system defined nowhere has no solutions, and so
/// has an equation (`x/0 = 1` said "every x {0 ≠ 0}").
#[test]
fn a_parameter_in_a_systems_denominator_is_cleared() {
    assert_eq!(
        solved("x/a + y = 1, x - y = 2, x, y"),
        "x = 3*a/(a + 1), y = (a - 2)/(a + 1) {a + 1 ≠ 0}{a ≠ 0}; for a = -1: no solutions; for a = 0: no solutions"
    );
    // a leftover that is the denominator itself is a value the system is undefined at
    assert_eq!(solved("x/a + y = 1, x/a + y = 2, x, y"), "no solutions");
    assert_eq!(solved("x/0 + y = 1, x - y = 2, x, y"), "no solutions");
    assert_eq!(solved("x/0 = 1, x"), "no solutions");
}

/// C4k: a system's cases nest like an equation's. The leftover `0 = a*(b - 2)` has a case at
/// b = 2, the pivot a one at a = 0, and each splits again on the other parameter. A leftover
/// with two parameters (`a - b`) is solved for the first, as a guard's value is.
#[test]
fn a_systems_cases_have_cases_of_their_own() {
    assert_eq!(
        solved("a*x + y = 1, 2*a*x + 2*y = b, x, y"),
        "no solutions; for a = 0: (no solutions; for b = 2: y = 1; x free); \
         for b = 2: (x = (-y + 1)/a; y free {a ≠ 0}; for a = 0: y = 1; x free)"
    );
    assert_eq!(solved("x + y = a, x + y = b, x, y"), "no solutions; for a = b: x = b - y; y free");
    // two leftover rows: each factor is a case, and what it leaves is one again
    assert_eq!(
        solved("x + y + z = a, x + y + z = b, x + y + z = c, x, y, z"),
        "no solutions; for a = b: (no solutions; for b = c: x = c - y - z; y, z free); \
         for a = c: (no solutions; for b = c: x = c - y - z; y, z free)"
    );
}

/// C4k: at the deepest level a leftover is the old refusal, said, never a wrong answer.
#[test]
fn a_system_too_deep_for_its_cases_says_so() {
    let e = solve("a*x + b*y = c, 2*a*x + 2*b*y = d, x, y").expect_err("four levels");
    assert!(e.message.contains("can't state yet"), "{e}");
}

/// A zero coefficient keeps the parameter on the right as a case: `0*x = b` has no solutions
/// except where b = 0 (every x). (The Todos line wrote `0*x = e`, but `e` is Euler's number:
/// that equation really has no solutions.)
#[test]
fn a_zero_coefficient_leaves_the_right_side_as_a_case() {
    assert_eq!(solved("0*x = b, x"), "no solutions; for b = 0: every x");
    assert_eq!(solved("0*x = b^2, x"), "no solutions; for b = 0: every x");
    assert_eq!(solved("0*x = b*c, x"), "no solutions; for b = 0: every x; for c = 0: every x");
    assert_eq!(solved("0*x = 0, x"), "every x");
    assert_eq!(solved("0*x = c - c, x"), "every x");
    // e is the constant: -e is never 0
    assert_eq!(solved("0*x = e, x"), "no solutions");
    assert_eq!(solved("a*x = e, x"), "x = e/a {a ≠ 0}; for a = 0: no solutions");
}
