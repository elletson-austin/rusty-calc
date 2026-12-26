//! Solving with symbolic coefficients (C4f, docs/design/cas/c4-solving.md): the other
//! variables are parameters, and what a coefficient needs not to vanish is a guard in
//! braces: `solve(a*x = b, x)` is `x = b/a {a ≠ 0}`. Random cases are in properties.rs.

mod common;

use common::p;
use mathcore::{Definitions, Solutions, parse_definition, solve_with};

fn solve(args: &str) -> mathcore::Result<Solutions> {
    let answer = common::refusing(solve_with(&format!("solve({args})"), &Definitions::default()));
    let x = args.rsplit(',').next().expect("an unknown").trim();
    match &answer {
        Err(e) => Err(e.clone()),
        Ok(verdict) => Ok(common::equation_of(&answer, x)
            .unwrap_or_else(|| panic!("solve({args}) is one equation solved exactly, not {verdict}"))),
    }
}

/// `solve(args)`, printed, after checking that each root makes the equation hold at some
/// values of the parameters where its guards do (Canon can't cancel a fraction with a sum
/// in its denominator, so substituting symbolically proves nothing).
fn solved(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    if found.unknown == "x" && !args.contains('y') {
        for params in [[2.0, 7.0, 3.0], [-3.0, 5.0, 1.0]] {
            for r in residuals(args, params) {
                assert!(r.is_nan() || r.abs() < 1e-9, "solve({args}) at {params:?}: {r}");
            }
        }
    }
    found.to_string()
}

fn refused(args: &str) -> String {
    solve(args).expect_err(args).to_string()
}

/// Each root of `args` (an equation in x and the parameters a, b, c) at `params`: NaN where
/// a guard fails, else the difference lhs - rhs at the root (0 to rounding).
fn residuals(args: &str, params: [f64; 3]) -> Vec<f64> {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let (lhs, rhs) = equation.split_once('=').expect("an equation");
    let difference = p(&format!("({lhs}) - ({rhs})"));
    let f = mathcore::compile(&difference, &["x", "a", "b", "c"]).unwrap();
    found
        .roots
        .iter()
        .map(|root| {
            let value = mathcore::compile(root, &["a", "b", "c"]).unwrap().eval(&params);
            f.eval(&[value, params[0], params[1], params[2]])
        })
        .collect()
}

#[test]
fn parameters_in_linear_equations() {
    assert_eq!(solved("a*x = b, x"), "x = b/a {a ≠ 0}; for a = 0: (no solutions; for b = 0: every x)");
    assert_eq!(
        solved("a*x + b = c, x"),
        "x = (c - b)/a {a ≠ 0}; for a = 0: (no solutions; for b = c: every x)"
    );
    assert_eq!(solved("2*a*x + 3 = 7, x"), "x = 2/a {a ≠ 0}; for a = 0: no solutions");
    assert_eq!(solved("(a - 1)*x = 3, x"), "x = 3/(a - 1) {a - 1 ≠ 0}; for a = 1: no solutions");
    // x more than once: the coefficient is a sum
    assert_eq!(
        solved("a*x + b*x = c, x"),
        "x = c/(a + b) {a + b ≠ 0}; for a = -b: (no solutions; for c = 0: every x)"
    );
    assert_eq!(
        solved("a*x + x = b, x"),
        "x = b/(a + 1) {a + 1 ≠ 0}; for a = -1: (no solutions; for b = 0: every x)"
    );
    // a denominator with a parameter in it is a condition too
    assert_eq!(solved("x/a = b, x"), "x = a*b {a ≠ 0}; for a = 0: no solutions");
    assert_eq!(solved("1/x = a, x"), "x = 1/a {a ≠ 0}; for a = 0: no solutions");
    // what cancels is not a condition of its own
    assert_eq!(solved("a*x = a, x"), "x = 1 {a ≠ 0}; for a = 0: every x");
    assert_eq!(solved("a*x - a*x = 0, x"), "every x");
}

#[test]
fn parameters_in_quadratics() {
    assert_eq!(solved("x^2 = a, x"), "x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0}");
    assert_eq!(
        solved("a*x^2 + b*x + c = 0, x"),
        "x = (-b - sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0} or \
         x = (-b + sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0}; for a = 0: (x = -c/b {b ≠ 0}; for b = 0: (no solutions; for c = 0: every x))"
    );
    // no constant term: 0, and the other root needs a ≠ 0 alone
    assert_eq!(
        solved("a*x^2 + b*x = 0, x"),
        "x = 0 or x = -b/a {a ≠ 0}; for a = 0: (x = 0 {b ≠ 0}; for b = 0: every x)"
    );
    // a square: one root, no discriminant left
    assert_eq!(solved("x^2 - 2*a*x + a^2 = 0, x"), "x = a");
    // a leading 1 needs no guard
    let monic = solved("x^2 + b*x + 1 = 0, x");
    assert!(monic.contains("{b^2 - 4 ≥ 0}") && !monic.contains('≠'), "{monic}");
}

#[test]
fn the_answer_holds_where_its_guards_do() {
    for (args, params) in [
        ("a*x + b = c, x", [2.0, 3.0, 11.0]),
        ("a*x + b*x = c, x", [2.0, 3.0, 11.0]),
        ("a*x^2 + b*x + c = 0, x", [1.0, -5.0, 6.0]),
        ("a*x^2 + b*x + c = 0, x", [-2.0, 1.0, 3.0]),
        ("a*x^2 + b*x = c, x", [2.0, 3.0, 5.0]),
        ("x^2 = a, x", [9.0, 0.0, 0.0]),
    ] {
        for r in residuals(args, params) {
            assert!(r.abs() < 1e-9, "{args} at {params:?}: {r}");
        }
    }
    // the guards fail: no value there (a = 0, a negative discriminant)
    assert!(residuals("a*x = b, x", [0.0, 1.0, 0.0])[0].is_nan());
    assert!(residuals("a*x^2 + b*x + c = 0, x", [1.0, 0.0, 1.0]).iter().all(|r| r.is_nan()));
    assert!(residuals("x^2 = a, x", [-4.0, 0.0, 0.0]).iter().all(|r| r.is_nan()));
}

#[test]
fn what_is_printed_reads_back() {
    for args in ["a*x + b = c, x", "a*x^2 + b*x + c = 0, x", "a*x^2 + b*x = 0, x", "x/a = b, x"] {
        for root in solve(args).unwrap().roots {
            assert_eq!(p(&root.to_string()), root, "{args}: {root}");
        }
    }
}

#[test]
fn only_the_unknown_is_solved_for() {
    // the other variable is a parameter, whichever way round
    assert_eq!(solved("x + y = 1, x"), "x = 1 - y");
    assert_eq!(solved("x + y = 1, y"), "y = 1 - x");
    // a parameter that is defined is its value, not a parameter
    let defs = Definitions::new(&[parse_definition("a = 2").unwrap()]).unwrap();
    assert_eq!(solve_with("solve(a*x = 6, x)", &defs).unwrap().to_string(), "x = 3");
}

#[test]
fn what_has_no_formula_is_refused() {
    // x must occur
    assert!(refused("a = b, x").contains("x doesn't occur"), "{}", refused("a = b, x"));
    assert!(refused("a*x^2 + sin(x) = 0, x").contains("exactly yet"));
    // a factor x comes out: 0, and the rest said unsolved
    assert!(solved("a*x^2 + x*sin(x) = 0, x").starts_with("x = 0; not solved exactly: a*x + sin(x) = 0"));
}

#[test]
fn degree_three_and_up_with_parameters() {
    // x taken out when the low coefficients vanish: 0, then the quadratic as C4f writes it
    assert_eq!(
        solved("a*x^3 + x = 0, x"),
        "x = 0 or x = -sqrt(-1/a) {a ≠ 0}{-1/a ≥ 0} or x = sqrt(-1/a) {a ≠ 0}{-1/a ≥ 0}; for a = 0: x = 0"
    );
    assert_eq!(
        solved("a*x^3 + b*x^2 = 0, x"),
        "x = 0 or x = -b/a {a ≠ 0}; for a = 0: (x = 0 {b ≠ 0}; for b = 0: every x)"
    );
    assert_eq!(
        solved("a*x^3 + b*x^2 + c*x = 0, x"),
        "x = 0 or x = (-b - sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0} or \
         x = (-b + sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0}; for a = 0: (x = 0 or x = -c/b {b ≠ 0}; for b = 0: (x = 0 {c ≠ 0}; for c = 0: every x))"
    );
    assert_eq!(solved("x^4 + a*x^2 = 0, x"), "x = 0 or x = -sqrt(-a) {-a ≥ 0} or x = sqrt(-a) {-a ≥ 0}");
    // a content in the parameters: the guard is what keeps the equation from being 0 = 0
    assert_eq!(
        solved("a*x^3 - a*x = 0, x"),
        "x = -1 {a ≠ 0} or x = 0 {a ≠ 0} or x = 1 {a ≠ 0}; for a = 0: every x"
    );
    assert_eq!(
        solved("(a + 1)*x^3 - (a + 1)*x = 0, x"),
        "x = -1 {a + 1 ≠ 0} or x = 0 {a + 1 ≠ 0} or x = 1 {a + 1 ≠ 0}; for a = -1: every x"
    );
    // a rational factor in x, whatever the parameters are
    assert_eq!(solved("(x - 1)*(x^2 - a) = 0, x"), "x = 1 or x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0}");
    assert_eq!(solved("x^3 - a*x = 0, x"), "x = 0 or x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0}");
    assert_eq!(solved("a*(x - b)*(x^2 - 1) = 0, x"), "x = -1 or x = 1 or x = b {a ≠ 0}; for a = 0: every x");
    assert_eq!(solved("(x^2 + 1)*(x - a) = 0, x"), "x = a; in ℂ also: x = -i or x = i");
    // no factor in x: unsolved, as an irreducible rational cubic is
    assert_eq!(
        solved("a*x^3 + b*x + 1 = 0, x"),
        "not solved exactly: 1 + b*x + a*x^3 = 0 (numeric roots need values for the parameters)"
    );
    assert_eq!(
        solved("(x - 1)*(a*x^3 + b*x + 1) = 0, x"),
        "x = 1; not solved exactly: 1 + b*x + a*x^3 = 0 (numeric roots need values for the parameters)"
    );
}

#[test]
fn roots_that_depend_on_the_parameters_are_found() {
    // C4l: factors u·x − v with u, v polynomials in the parameters, found by Kronecker's
    // method and proven by exact division
    assert_eq!(solved("x^3 - b*x^2 + x - b = 0, x"), "x = b; in ℂ also: x = -i or x = i");
    // (x − a)(x − b)(x + 1): the quadratic is split, so no discriminant guard
    assert_eq!(solved("(x - a)*(x - b)*(x + 1) = 0, x"), "x = -1 or x = a or x = b");
    assert_eq!(
        solved("x^3 - (a + b + c)*x^2 + (a*b + a*c + b*c)*x - a*b*c = 0, x"),
        "x = a or x = b or x = c"
    );
    // (a·x − 1)(x² + b): the root 1/a needs a ≠ 0, and a = 0 is a case of its own
    assert_eq!(
        solved("(a*x - 1)*(x^2 + b) = 0, x"),
        "x = 1/a {a ≠ 0} or x = -sqrt(-b) {-b ≥ 0} or x = sqrt(-b) {-b ≥ 0}; \
         for a = 0: x = -sqrt(-b) {-b ≥ 0} or x = sqrt(-b) {-b ≥ 0}"
    );
    // a quartic in two quadratics with parameters
    assert_eq!(
        solved("(x^2 - a)*(x^2 - b) = 0, x"),
        "x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0} or x = -sqrt(b) {b ≥ 0} or x = sqrt(b) {b ≥ 0}"
    );
    assert_eq!(solved("(x^2 - a^2)*(x^2 - b^2) = 0, x"), "x = -a or x = a or x = -b or x = b");
    assert_eq!(solved("x^4 - a^2*x^2 = 0, x"), "x = 0 or x = -a or x = a");
    // a content in the parameters is a guard on every root
    assert_eq!(
        solved("(a + 1)*(x - a)*(x^2 + b) = 0, x"),
        "x = a {a + 1 ≠ 0} or x = -sqrt(-b) {-b ≥ 0}{a + 1 ≠ 0} or x = sqrt(-b) {-b ≥ 0}{a + 1 ≠ 0}; for a = -1: every x"
    );
    // the eigenvalue cubic of [[a, 1, 0], [1, a, 0], [0, 0, a]]
    assert_eq!(solved("x^3 - 3*a*x^2 + (3*a^2 - 1)*x - a^3 + a = 0, x"), "x = a or x = a - 1 or x = a + 1");
    // no factor of degree 1 or 2 in x: not solved, and no false factor
    assert_eq!(
        solved("x^3 + a*x + b = 0, x"),
        "not solved exactly: b + a*x + x^3 = 0 (numeric roots need values for the parameters)"
    );
    assert_eq!(
        solved("(x^2 + a)*(x^2 + b) = 0, x"),
        "x = -sqrt(-a) {-a ≥ 0} or x = sqrt(-a) {-a ≥ 0} or x = -sqrt(-b) {-b ≥ 0} or x = sqrt(-b) {-b ≥ 0}"
    );
    assert!(
        solved("x^3 - (a + b)*x^2 + (a*b - 1)*x + a + b - a*b + 1 = 0, x").starts_with("not solved exactly")
    );
}

#[test]
fn a_quadratic_in_one_parameter_still_splits_in_another() {
    // (b·x − v)(x² + v)(x − v), v = 2a − c: the value at 1, (b − v)(1 + v), is a quadratic
    // in a with no factor in a, and was once taken whole, so b·x − v was missed
    let found = solved(
        "8*a^3 - 4*a^2*b*x - 12*a^2*c + 4*a^2*x^2 - 4*a^2*x + 4*a*b*c*x - 2*a*b*x^3 + 2*a*b*x^2 + 6*a*c^2 - 4*a*c*x^2 + 4*a*c*x - 2*a*x^3 - b*c^2*x + b*c*x^3 - b*c*x^2 + b*x^4 - c^3 + c^2*x^2 - c^2*x + c*x^3 = 0, x",
    );
    assert!(
        found.starts_with("x = (2*a - c)/b {b ≠ 0} or x = 2*a - c")
            || found.starts_with("x = 2*a - c or x = (2*a - c)/b {b ≠ 0}"),
        "{found}"
    );
}
